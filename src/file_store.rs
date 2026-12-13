use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn nonce() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    format!("{}-{}-{}", std::process::id(), time.as_nanos(), NEXT.fetch_add(1, Ordering::Relaxed))
}

pub fn read(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "File exceeds supported size"));
    }
    Ok(bytes)
}

#[cfg(unix)]
pub fn move_file(source: &Path, target: &Path, replace: bool) -> io::Result<()> {
    if replace {
        fs::rename(source, target)?;
    } else {
        fs::hard_link(source, target)?;
        fs::remove_file(source)?;
    }
    File::open(target.parent().ok_or_else(|| io::Error::other("Missing parent"))?)?.sync_all()
}

#[cfg(windows)]
pub fn move_file(source: &Path, target: &Path, replace: bool) -> io::Result<()> {
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(source: *const u16, target: *const u16, flags: u32) -> i32;
    }
    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain([0]).collect()
    }
    const WRITE_THROUGH: u32 = 8;
    const REPLACE_EXISTING: u32 = 1;
    let flags = WRITE_THROUGH | if replace { REPLACE_EXISTING } else { 0 };
    if unsafe { MoveFileExW(wide(source).as_ptr(), wide(target).as_ptr(), flags) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path.parent().ok_or_else(|| io::Error::other("Missing file folder"))?;
    fs::create_dir_all(dir)?;
    let temporary = dir.join(format!(".anthill-write-{}.tmp", nonce()));
    let mut file = OpenOptions::new().write(true).create_new(true).open(&temporary)?;
    let result = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| move_file(&temporary, path, true));
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}
