use crate::file_store;
use std::fs::{self, File, OpenOptions};
use std::io;
#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

const LIMIT: u64 = 8 * 1024;
type Parse<T> = fn(&str) -> Option<T>;

pub fn default_directory() -> Option<std::path::PathBuf> {
    use std::{env, path::PathBuf};
    #[cfg(windows)]
    return env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Aardvarkland"));
    #[cfg(target_os = "macos")]
    return env::var_os("HOME").map(|p| PathBuf::from(p).join("Library/Application Support/Aardvarkland"));
    #[cfg(target_os = "linux")]
    return env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
        .map(|p| p.join("aardvarkland-anthill"));
}

pub fn lock(file: &Path) -> io::Result<File> {
    let dir = file.parent().ok_or_else(|| io::Error::other("Missing profile folder"))?;
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        let handle =
            OpenOptions::new().read(true).write(true).create(true).truncate(false).open(dir.join("profile.lock"))?;
        handle.try_lock().map_err(|failure| match failure {
            std::fs::TryLockError::WouldBlock => {
                io::Error::new(io::ErrorKind::WouldBlock, "Aardvarkland: Anthill is already using this profile.")
            }
            std::fs::TryLockError::Error(error) => error,
        })?;
        return Ok(handle);
    }
    #[cfg(windows)]
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(dir.join("profile.lock"))
        .map_err(|error| {
            if error.raw_os_error() == Some(32) {
                io::Error::new(io::ErrorKind::WouldBlock, "Aardvarkland: Anthill is already using this profile.")
            } else {
                error
            }
        })
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid profile data")
}

fn decode<T>(bytes: &[u8], parse: Parse<T>) -> io::Result<T> {
    parse(std::str::from_utf8(bytes).map_err(|_| invalid())?).ok_or_else(invalid)
}

pub fn load<T>(path: &Path, parse: Parse<T>) -> io::Result<Option<T>> {
    let read = |file| file_store::read(file, LIMIT).and_then(|bytes| decode(&bytes, parse));
    match read(path) {
        Ok(data) => Ok(Some(data)),
        Err(primary) if matches!(primary.kind(), io::ErrorKind::NotFound | io::ErrorKind::InvalidData) => {
            match read(&path.with_extension("bak")) {
                Ok(data) => Ok(Some(data)),
                Err(backup)
                    if primary.kind() == io::ErrorKind::NotFound && backup.kind() == io::ErrorKind::NotFound =>
                {
                    Ok(None)
                }
                Err(backup) if primary.kind() == io::ErrorKind::NotFound => Err(backup),
                Err(_) => Err(primary),
            }
        }
        Err(failure) => Err(failure),
    }
}

pub fn save<T>(path: &Path, bytes: &[u8], parse: Parse<T>) -> io::Result<()> {
    if bytes.len() as u64 > LIMIT {
        return Err(invalid());
    }
    decode(bytes, parse)?;
    match file_store::read(path, LIMIT) {
        Ok(previous) if previous == bytes => return Ok(()),
        Ok(previous) if decode(&previous, parse).is_ok() => file_store::write(&path.with_extension("bak"), &previous)?,
        Ok(_) => {}
        Err(failure) if matches!(failure.kind(), io::ErrorKind::NotFound | io::ErrorKind::InvalidData) => {}
        Err(failure) => return Err(failure),
    }
    file_store::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_ownership_and_recovery() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("anthill-profile-{}", file_store::nonce()));
        let path = dir.join("profile.txt");
        let hold = lock(&path)?;
        assert!(matches!(lock(&path), Err(error) if error.kind() == io::ErrorKind::WouldBlock));
        let parse = |text: &str| text.parse::<u32>().ok();
        save(&path, b"1", parse)?;
        save(&path, b"2", parse)?;
        assert_eq!(save(&path, b"broken", parse).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert_eq!(load(&path, parse)?, Some(2));
        assert_eq!(fs::read(path.with_extension("bak"))?, b"1");
        fs::write(&path, "broken")?;
        assert_eq!(load(&path, parse)?, Some(1));
        save(&path, b"3", parse)?;
        assert_eq!(load(&path, parse)?, Some(3));
        fs::remove_file(&path)?;
        assert_eq!(load(&path, parse)?, Some(1));
        drop(hold);
        drop(lock(&path)?);
        fs::remove_dir_all(&dir)
    }
}
