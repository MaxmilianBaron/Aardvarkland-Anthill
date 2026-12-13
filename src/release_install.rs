use crate::{
    file_store,
    release_paths::{marker_path, LEGACY_MARKER},
};
use std::ffi::c_void;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub use crate::release_paths::{parse_version, GAME, LAUNCHER, MARKER, NOTES_FROM, RELEASES};
// Keep the original x64 channel so previously installed launchers can upgrade.
macro_rules! channels {
    ($suffix:literal, $zip:literal) => {
        pub const PROTOCOL: &str = concat!("anthill-update-2", $suffix);
        pub const PACKAGE: &str = concat!("Aardvarkland-Anthill-Windows", $zip, ".zip");
        const LEGACY_PACKAGE: &str = concat!("Aardvarkland-Demo-Windows", $zip, ".zip");
        pub const MANIFEST: &str = concat!("Aardvarkland-Anthill-Update-v2", $suffix, ".txt");
        pub const SIGNATURE: &str = concat!("Aardvarkland-Anthill-Update-v2", $suffix, ".sig");
    };
}
#[cfg(all(target_arch = "x86_64", not(feature = "win7")))]
channels!("", "");
#[cfg(all(target_arch = "x86_64", feature = "win7"))]
channels!("-win7-x64", "-win7-x64");
#[cfg(all(target_arch = "x86", feature = "win7"))]
channels!("-win7-x86", "-win7-x86");
#[cfg(all(target_arch = "x86", not(feature = "win7")))]
channels!("-x86", "-x86");
#[cfg(target_arch = "aarch64")]
channels!("-arm64", "-arm64");
pub const FILES: [&str; 5] = [GAME, LAUNCHER, MARKER, "LICENSE.txt", "START-HERE.txt"];
const ACTIVE: &str = "ACTIVE-VERSION.txt";
const BACKUP: &str = "ACTIVE-VERSION.bak";
const LEGACY_STAGE_PREFIX: &str = ".anthill-stage-";
const INCOMING_PREFIX: &str = ".anthill-incoming-";

type Handle = *mut c_void;

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attributes: Handle, initial_owner: i32, name: *const u16) -> Handle;
    fn CreateEventW(attributes: Handle, manual_reset: i32, initial_state: i32, name: *const u16) -> Handle;
    fn SetLastError(code: u32);
    fn GetLastError() -> u32;
    fn WaitForSingleObject(handle: Handle, timeout_ms: u32) -> u32;
    fn ReleaseMutex(handle: Handle) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
}

pub struct InstallLock(Handle);

impl InstallLock {
    pub fn acquire(timeout_ms: u32) -> io::Result<Self> {
        // The PowerShell uninstaller uses the same mutex. Keep this on its acquiring thread.
        let name: Vec<_> = "Local\\Aardvarkland.Anthill.Install.1".encode_utf16().chain([0]).collect();
        let handle = unsafe { CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let wait = unsafe { WaitForSingleObject(handle, timeout_ms) };
        if wait == 0 || wait == 0x80 {
            return Ok(Self(handle));
        }
        let failure = if wait == 0x102 {
            io::Error::new(io::ErrorKind::WouldBlock, "Another Aardvarkland installation is in progress")
        } else {
            io::Error::last_os_error()
        };
        unsafe {
            CloseHandle(handle);
        }
        Err(failure)
    }
}

impl Drop for InstallLock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

fn plain(path: &Path, directory: bool) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| {
        metadata.file_attributes() & 0x400 == 0 && if directory { metadata.is_dir() } else { metadata.is_file() }
    })
}

fn directory(path: &Path) -> io::Result<()> {
    if !plain(path, true) {
        return Err(io::Error::other("Choose a regular Aardvarkland folder"));
    }
    Ok(())
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

pub fn marker(dir: &Path) -> Option<String> {
    let file = marker_path(dir);
    if !plain(&file, false) {
        return None;
    }
    let tag = String::from_utf8(file_store::read(&file, 64).ok()?).ok()?;
    parse_version(tag.trim())?;
    Some(tag.trim().to_owned())
}

#[derive(Debug)]
pub struct Release {
    pub tag: String,
    pub dir: PathBuf,
}

impl Release {
    fn reference(&self, root: &Path) -> &str {
        if self.dir == root {
            "legacy"
        } else {
            &self.tag
        }
    }
}

fn executable(path: &Path) -> bool {
    if !plain(path, false) {
        return false;
    }
    let mut magic = [0; 2];
    File::open(path).and_then(|mut file| file.read_exact(&mut magic)).is_ok() && magic == *b"MZ"
}

fn complete(dir: &Path, tag: &str) -> bool {
    plain(dir, true)
        && FILES.iter().filter(|&&name| name != MARKER).all(|name| plain(&dir.join(name), false))
        && marker(dir).as_deref() == Some(tag)
        && executable(&dir.join(GAME))
        && executable(&dir.join(LAUNCHER))
}

fn resolve(root: &Path, reference: &str) -> Option<Release> {
    if reference == "legacy" {
        let tag = marker(root)?;
        return executable(&root.join(GAME)).then(|| Release { tag, dir: root.into() });
    }
    parse_version(reference)?;
    let releases = root.join(RELEASES);
    directory(&releases).ok()?;
    let dir = releases.join(reference);
    complete(&dir, reference).then(|| Release { tag: reference.to_owned(), dir })
}

pub fn current(root: &Path) -> Option<Release> {
    if !plain(root, true) {
        return None;
    }
    for name in [ACTIVE, BACKUP] {
        let path = root.join(name);
        if !plain(&path, false) {
            continue;
        }
        let Ok(bytes) = file_store::read(&path, 128) else {
            continue;
        };
        let Ok(text) = std::str::from_utf8(&bytes) else {
            continue;
        };
        let mut lines = text.lines();
        let (Some(active), Some(previous), None) = (lines.next(), lines.next(), lines.next()) else {
            continue;
        };
        if let Some(release) = resolve(root, active).or_else(|| resolve(root, previous)) {
            return Some(release);
        }
    }
    resolve(root, "legacy")
}

pub fn log(root: &Path, message: impl std::fmt::Display) {
    let path = root.join("LAUNCHER-STATUS.txt");
    if !exists(&path) || plain(&path, false) {
        let _ = file_store::write(&path, format!("{message}\n").as_bytes());
    }
}

struct StageLease(Handle);

impl StageLease {
    // The presence of the Windows event marks a live owner. The kernel drops
    // it after the last handle closes, even if the updater is interrupted.
    fn claim(id: &str) -> io::Result<Option<Self>> {
        const ALREADY_EXISTS: u32 = 183;
        // The PowerShell uninstaller uses the same event name.
        let name: Vec<_> = format!("Local\\Aardvarkland.Anthill.Stage.1.{id}").encode_utf16().chain([0]).collect();
        let (handle, result) = unsafe {
            SetLastError(0);
            let handle = CreateEventW(std::ptr::null_mut(), 1, 0, name.as_ptr());
            (handle, GetLastError())
        };
        if handle.is_null() {
            return Err(io::Error::from_raw_os_error(result as i32));
        }
        let lease = Self(handle);
        Ok((result != ALREADY_EXISTS).then_some(lease))
    }
}

impl Drop for StageLease {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub struct Stage {
    pub dir: PathBuf,
    _lease: StageLease,
}

impl Stage {
    pub fn new(root: &Path) -> io::Result<Self> {
        directory(root)?;
        // Older launchers delete .anthill-stage-* while holding the global
        // lock. Keep concurrent preparation outside their cleanup namespace.
        let id = file_store::nonce();
        let lease = StageLease::claim(&id)?.ok_or_else(|| io::Error::other("Update staging is already in use"))?;
        let dir = root.join(format!("{INCOMING_PREFIX}{id}"));
        fs::create_dir(&dir)?;
        Ok(Self { dir, _lease: lease })
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        remove_managed_dir(&self.dir, true);
    }
}

fn remove_managed_dir(dir: &Path, stage: bool) {
    if !plain(dir, true) {
        return;
    }
    for name in FILES
        .into_iter()
        .chain([LEGACY_MARKER])
        .chain(stage.then_some([PACKAGE, LEGACY_PACKAGE, ".update-notes.md"]).into_iter().flatten())
    {
        let path = dir.join(name);
        if plain(&path, false) {
            let _ = fs::remove_file(path);
        }
    }
    let _ = fs::remove_dir(dir);
}

/// Call under InstallLock because older launchers rely on it to protect their stages.
pub fn cleanup(root: &Path) {
    if !plain(root, true) {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if stage_id(name, LEGACY_STAGE_PREFIX).is_some() {
            remove_managed_dir(&entry.path(), true);
        } else if let Some(id) = stage_id(name, INCOMING_PREFIX) {
            if let Ok(Some(_lease)) = StageLease::claim(id) {
                remove_managed_dir(&entry.path(), true);
            }
        }
    }
}

fn stage_id<'a>(name: &'a str, prefix: &str) -> Option<&'a str> {
    let id = name.strip_prefix(prefix)?;
    let mut parts = id.split('-');
    let valid = (0..3)
        .all(|_| parts.next().is_some_and(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())));
    (valid && parts.next().is_none()).then_some(id)
}

fn clean_versions(releases: &Path, tag: &str, previous: &str) {
    let Ok(entries) = fs::read_dir(releases) else {
        return;
    };
    for entry in entries.flatten() {
        if entry
            .file_name()
            .to_str()
            .is_some_and(|name| name != tag && name != previous && parse_version(name).is_some())
        {
            remove_managed_dir(&entry.path(), false);
        }
    }
}

/// Only the caller holding InstallLock may publish. Nothing points to the new
/// directory until it contains the complete payload for this exact version.
pub fn publish(root: &Path, stage: &Stage, tag: &str, refresh_bootstrap: bool) -> io::Result<()> {
    if parse_version(tag).is_none() || !plain(&stage.dir.join(MARKER), false) || !complete(&stage.dir, tag) {
        return Err(io::Error::other("Incomplete release payload"));
    }
    let installed = current(root);
    if installed.as_ref().is_some_and(|release| parse_version(&release.tag) > parse_version(tag)) {
        return Err(io::Error::other("A newer release is already installed"));
    }
    let releases = root.join(RELEASES);
    if !exists(&releases) {
        fs::create_dir(&releases)?;
    }
    directory(&releases)?;
    let target = releases.join(tag);
    if complete(&target, tag) {
        for name in FILES {
            let staged = fs::read(stage.dir.join(name))?;
            let path = if name == MARKER { marker_path(&target) } else { target.join(name) };
            if file_store::read(&path, staged.len() as u64)? != staged {
                return Err(io::Error::other("Installed files differ from this release"));
            }
        }
    } else {
        let archive = stage.dir.join(PACKAGE);
        if plain(&archive, false) {
            fs::remove_file(archive)?;
        }
        for name in FILES {
            OpenOptions::new().write(true).open(stage.dir.join(name))?.sync_all()?;
        }
        if exists(&target) {
            // This version is incomplete. Keep the intact fallback available while
            // moving the damaged copy aside, preserving any unrelated files it holds.
            directory(&target)?;
            let quarantine = root.join(format!("{LEGACY_STAGE_PREFIX}{}", file_store::nonce()));
            file_store::move_file(&target, &quarantine, false)?;
            if let Err(failure) = file_store::move_file(&stage.dir, &target, false) {
                let _ = file_store::move_file(&quarantine, &target, false);
                return Err(failure);
            }
            remove_managed_dir(&quarantine, true);
        } else {
            file_store::move_file(&stage.dir, &target, false)?;
        }
    }
    if refresh_bootstrap {
        replace_bootstrap(root, &target.join(LAUNCHER))?;
    }
    if !executable(&root.join(LAUNCHER)) {
        return Err(io::Error::other("Missing launcher bootstrap"));
    }
    if installed.as_ref().is_some_and(|release| release.dir == target) {
        return Ok(());
    }
    let previous = installed.as_ref().map(|release| release.reference(root)).unwrap_or("-");
    let pointer = format!("{tag}\n{previous}\n");
    if previous != "-" {
        file_store::write(&root.join(BACKUP), format!("{previous}\n-\n").as_bytes())?;
    }
    if let Some(release) = installed.as_ref().filter(|release| release.tag != tag) {
        let notes_from = root.join(NOTES_FROM);
        if !exists(&notes_from) {
            file_store::write(&notes_from, release.tag.as_bytes())?;
        }
    }
    file_store::write(&root.join(ACTIVE), pointer.as_bytes())?;
    clean_versions(&releases, tag, previous);
    Ok(())
}

pub fn replace_bootstrap(root: &Path, source: &Path) -> io::Result<()> {
    let target = root.join(LAUNCHER);
    let contents = file_store::read(source, 8 * 1024 * 1024)?;
    if plain(&target, false) && file_store::read(&target, contents.len() as u64).is_ok_and(|bytes| bytes == contents) {
        return Ok(());
    }
    file_store::write(&target, &contents)
}

#[allow(dead_code)]
pub fn write_payload(stage: &Stage, payload: &[(&str, &[u8])]) -> io::Result<()> {
    for &(name, bytes) in payload {
        let mut file = OpenOptions::new().write(true).create_new(true).open(stage.dir.join(name))?;
        file.write_all(bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;
    use std::sync::Mutex;

    static SERIAL: Mutex<()> = Mutex::new(());

    fn stage(root: &Path, tag: &str) -> io::Result<Stage> {
        let stage = Stage::new(root)?;
        write_payload(
            &stage,
            &[
                (GAME, b"MZgame"),
                (LAUNCHER, b"MZlauncher"),
                (MARKER, tag.as_bytes()),
                ("LICENSE.txt", b"License"),
                ("START-HERE.txt", b"Guide"),
            ],
        )?;
        Ok(stage)
    }

    #[test]
    fn locked_pointer_keeps_old_release_and_allows_retry() -> io::Result<()> {
        let _serial = SERIAL.lock().unwrap();
        let root = std::env::temp_dir().join(format!("anthill-install-{}", file_store::nonce()));
        fs::create_dir(&root)?;
        let _lock = InstallLock::acquire(10_000)?;
        publish(&root, &stage(&root, "v1.0.0")?, "v1.0.0", true)?;
        let frozen = OpenOptions::new().read(true).share_mode(1).open(root.join(ACTIVE))?;
        assert!(publish(&root, &stage(&root, "v1.0.1")?, "v1.0.1", false).is_err());
        assert_eq!(current(&root).unwrap().tag, "v1.0.0");
        drop(frozen);
        publish(&root, &stage(&root, "v1.0.1")?, "v1.0.1", false)?;
        assert_eq!(current(&root).unwrap().tag, "v1.0.1");
        assert!(publish(&root, &stage(&root, "v1.0.0")?, "v1.0.0", false).is_err());
        fs::remove_file(root.join(RELEASES).join("v1.0.1").join(GAME))?;
        assert_eq!(current(&root).unwrap().tag, "v1.0.0");
        fs::write(root.join(ACTIVE), b"corrupted")?;
        assert_eq!(current(&root).unwrap().tag, "v1.0.0");
        publish(&root, &stage(&root, "v1.0.1")?, "v1.0.1", false)?;
        assert_eq!(current(&root).unwrap().tag, "v1.0.1");
        fs::remove_dir_all(&root)
    }

    #[test]
    fn migrated_version_can_be_reinstalled_and_used_for_rollback() -> io::Result<()> {
        let _serial = SERIAL.lock().unwrap();
        let root = std::env::temp_dir().join(format!("anthill-migrate-{}", file_store::nonce()));
        fs::create_dir(&root)?;
        let _lock = InstallLock::acquire(10_000)?;
        let tag = "v0.1.19";
        publish(&root, &stage(&root, tag)?, tag, true)?;
        let migrated = root.join(RELEASES).join(tag);
        fs::rename(migrated.join(MARKER), migrated.join(LEGACY_MARKER))?;
        assert_eq!(current(&root).unwrap().tag, tag);
        publish(&root, &stage(&root, tag)?, tag, true)?;
        publish(&root, &stage(&root, "v0.1.20")?, "v0.1.20", true)?;
        fs::remove_file(root.join(RELEASES).join("v0.1.20").join(GAME))?;
        assert_eq!(current(&root).unwrap().tag, tag);
        fs::write(migrated.join(MARKER), b"invalid")?;
        assert!(current(&root).is_none());
        fs::remove_dir_all(root)
    }

    #[test]
    fn install_lock_serializes_threads() -> io::Result<()> {
        let _serial = SERIAL.lock().unwrap();
        let _lock = InstallLock::acquire(10_000)?;
        let blocked = std::thread::spawn(|| {
            matches!(
            InstallLock::acquire(0), Err(error) if error.kind() == io::ErrorKind::WouldBlock)
        });
        assert!(blocked.join().unwrap());
        Ok(())
    }

    #[test]
    fn cleanup_preserves_live_preparation_and_removes_abandoned_stages() -> io::Result<()> {
        let _serial = SERIAL.lock().unwrap();
        let root = std::env::temp_dir().join(format!("anthill-incoming-{}", file_store::nonce()));
        fs::create_dir(&root)?;
        let live = stage(&root, "v1.0.0")?;
        let orphan = root.join(format!("{INCOMING_PREFIX}{}", file_store::nonce()));
        fs::create_dir(&orphan)?;
        fs::write(orphan.join(PACKAGE), b"partial download")?;
        let legacy = root.join(format!("{LEGACY_STAGE_PREFIX}{}", file_store::nonce()));
        fs::create_dir(&legacy)?;
        fs::write(legacy.join(PACKAGE), b"previous updater download")?;
        let cleanup_root = root.clone();
        std::thread::spawn(move || {
            let _lock = InstallLock::acquire(10_000)?;
            cleanup(&cleanup_root);
            Ok::<_, io::Error>(())
        })
        .join()
        .unwrap()?;
        assert!(live.dir.join(MARKER).is_file());
        assert!(!orphan.exists());
        assert!(!legacy.exists());
        let dir = live.dir.clone();
        drop(live);
        assert!(!dir.exists());
        fs::remove_dir(&root)
    }

    #[test]
    fn locked_legacy_launcher_leaves_installation_playable() -> io::Result<()> {
        let _serial = SERIAL.lock().unwrap();
        let root = std::env::temp_dir().join(format!("anthill-install-{}", file_store::nonce()));
        fs::create_dir(&root)?;
        let _lock = InstallLock::acquire(10_000)?;
        fs::write(root.join(GAME), b"MZold-game")?;
        fs::write(root.join(LAUNCHER), b"MZold-launcher")?;
        fs::write(root.join(MARKER), b"v1.0.0")?;
        let frozen = OpenOptions::new().read(true).share_mode(1).open(root.join(LAUNCHER))?;
        assert!(publish(&root, &stage(&root, "v1.0.1")?, "v1.0.1", true).is_err());
        assert_eq!(current(&root).unwrap().tag, "v1.0.0");
        assert_eq!(fs::read(root.join(GAME))?, b"MZold-game");
        drop(frozen);
        publish(&root, &stage(&root, "v1.0.1")?, "v1.0.1", true)?;
        assert_eq!(current(&root).unwrap().tag, "v1.0.1");
        fs::remove_dir_all(&root)
    }

    #[test]
    fn only_canonical_version_paths_are_accepted() {
        for invalid in ["v0.1.1/../../exe", "v0.1.01", "v0.1.+1", "v0.1.0.1", "v0.1.4294967296"] {
            assert!(parse_version(invalid).is_none(), "{invalid}");
        }
        assert_eq!(parse_version("v0.1.12"), Some([0, 1, 12]));
    }
}
