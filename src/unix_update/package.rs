#[cfg(target_os = "macos")]
use super::run;
#[cfg(target_os = "linux")]
use super::CHANNEL;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "linux")]
pub(super) fn name() -> String {
    format!(
        "Anthill-Linux-{}.tar.gz",
        CHANNEL.strip_prefix("linux-").unwrap()
    )
}
#[cfg(target_os = "linux")]
pub(super) fn binary(dir: &Path) -> PathBuf {
    dir.join("aardvarkland")
}

#[cfg(target_os = "linux")]
pub(super) fn unpack(archive: &Path, dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Stdio;
    let exe = binary(dir);
    let output = fs::File::create_new(&exe)?;
    let tar = if Path::new("/usr/bin/tar").exists() {
        "/usr/bin/tar"
    } else {
        "/bin/tar"
    };
    let status = Command::new(tar)
        .env_remove("TAR_OPTIONS")
        .env("PATH", "/usr/bin:/bin")
        .arg("-xOzf")
        .arg(archive)
        .arg("usr/lib/aardvarkland-anthill/aardvarkland")
        .stdin(Stdio::null())
        .stdout(output)
        .status()?;
    if !status.success() {
        return Err(super::invalid());
    }
    fs::set_permissions(exe, fs::Permissions::from_mode(0o755))
}

#[cfg(target_os = "macos")]
pub(super) fn name() -> String {
    "Aardvarkland-Anthill-Mac.dmg".into()
}
#[cfg(target_os = "macos")]
const APP: &str = "Aardvarkland Anthill.app";
#[cfg(target_os = "macos")]
pub(super) fn binary(dir: &Path) -> PathBuf {
    dir.join(APP).join("Contents/MacOS/aardvarkland")
}

#[cfg(target_os = "macos")]
pub(super) fn unpack(archive: &Path, dir: &Path) -> io::Result<()> {
    let volume = dir.join("volume");
    let app = dir.join(APP);
    fs::create_dir(&volume)?;
    run(Command::new("/usr/bin/hdiutil")
        .args(["attach", "-quiet", "-readonly", "-nobrowse", "-mountpoint"])
        .arg(&volume)
        .arg(archive))?;
    let copied = run(Command::new("/usr/bin/ditto")
        .arg(volume.join(APP))
        .arg(&app));
    run(Command::new("/usr/bin/hdiutil")
        .args(["detach", "-quiet"])
        .arg(&volume))?;
    if volume.exists() {
        fs::remove_dir(volume)?;
    }
    copied?;
    run(Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict"])
        .arg(&app))
}
