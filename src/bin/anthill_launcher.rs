#![windows_subsystem = "windows"]

#[path = "../desktop_error.rs"]
mod desktop_error;
#[path = "../desktop_shortcuts.rs"]
mod desktop_shortcuts;

use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

const RELEASES: &str = "https://github.com/MaxmilianBaron/Aardvarkland-Anthill-Demo/releases";
const GAME: &str = "Aardvarkland.exe";
const MARKER: &str = "DEMO-VERSION.txt";
const PACKAGE: &str = "Aardvarkland-Demo-Windows.zip";

fn error(message: impl Into<String>) -> io::Error { io::Error::other(message.into()) }

fn system(name: &str) -> io::Result<Command> {
    let win = std::env::var_os("SystemRoot").ok_or_else(|| error("Missing Windows folder"))?;
    let mut command = Command::new(PathBuf::from(win).join("System32").join(name));
    command.creation_flags(0x0800_0000);
    Ok(command)
}

fn output(mut command: Command) -> io::Result<Vec<u8>> {
    let result = command.output()?;
    if result.status.success() { return Ok(result.stdout); }
    Err(error(String::from_utf8_lossy(&result.stderr).trim().to_owned()))
}

fn download(url: &str, path: Option<&Path>, seconds: &str) -> io::Result<Vec<u8>> {
    let mut curl = system("curl.exe")?;
    curl.args(["--fail", "--silent", "--show-error", "--location", "--proto", "=https",
        "--proto-redir", "=https", "--connect-timeout", "6", "--max-time", seconds]);
    if let Some(path) = path { curl.arg("--output").arg(path); }
    curl.arg(url);
    output(curl)
}

fn version(tag: &str) -> Option<[u32; 3]> {
    let mut parts = tag.strip_prefix('v')?.split('.');
    let result = [parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?];
    parts.next().is_none().then_some(result)
}

fn install(dir: &Path) -> io::Result<()> {
    let manifest = download(&format!("{RELEASES}/latest/download/Aardvarkland-Demo-Update.txt"), None, "12")?;
    let manifest = std::str::from_utf8(&manifest).map_err(|_| error("Invalid release metadata"))?;
    let mut fields = manifest.split_ascii_whitespace();
    let tag = fields.next().ok_or_else(|| error("Missing release version"))?;
    let latest = version(tag).ok_or_else(|| error("Invalid release version"))?;
    let sha = fields.next().filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| error("Missing or invalid checksum"))?;
    if fields.next().is_some() { return Err(error("Unexpected release metadata")); }
    let marker = dir.join(MARKER);
    let installed = std::fs::read_to_string(&marker).ok().and_then(|s| version(s.trim()));
    if dir.join(GAME).is_file() && installed.is_some_and(|v| v >= latest) {
        println!("Aardvarkland is up to date.");
        return Ok(());
    }

    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| error(e.to_string()))?.as_nanos();
    let stage = dir.join(format!(".aardvark-update-{}-{nonce}", std::process::id()));
    std::fs::create_dir(&stage)?;
    let result = (|| {
        println!("Downloading Aardvarkland {tag}...");
        let zip = stage.join(PACKAGE);
        download(&format!("{RELEASES}/download/{tag}/{PACKAGE}"), Some(&zip), "120")?;
        let mut certutil = system("certutil.exe")?;
        certutil.arg("-hashfile").arg(&zip).arg("SHA256");
        let digest = output(certutil)?;
        if !String::from_utf8_lossy(&digest).lines().any(|line| line.trim().eq_ignore_ascii_case(sha)) {
            return Err(error("Download checksum did not match."));
        }
        let mut tar = system("tar.exe")?;
        tar.arg("-xf").arg(&zip).arg("-C").arg(&stage).args([GAME, MARKER]);
        output(tar)?;
        if std::fs::read_to_string(stage.join(MARKER))?.trim() != tag {
            return Err(error("Package version did not match."));
        }
        if std::fs::metadata(stage.join(GAME))?.len() < 4096 { return Err(error("Invalid game file.")); }
        let pending=dir.join("UPDATE-FROM.txt");
        if let Some([major,minor,patch])=installed {
            // Keep the oldest unseen starting point if several updates run before play.
            if !pending.is_file() {
                std::fs::write(&pending,format!("v{major}.{minor}.{patch}"))?;
            }
        }
        std::fs::rename(stage.join(GAME), dir.join(GAME))?;
        std::fs::rename(stage.join(MARKER), marker)?;
        println!("Updated to {tag}.");
        Ok(())
    })();
    for file in [PACKAGE, GAME, MARKER] {
        let _ = std::fs::remove_file(stage.join(file));
    }
    let _ = std::fs::remove_dir(stage);
    result
}

fn start() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().ok_or_else(|| error("Missing install folder"))?;
    let mode = std::env::args_os().nth(1);
    if mode.as_deref().is_some_and(|arg| arg == "--uninstall") {
        if dir.file_name().is_none_or(|name|name!=desktop_shortcuts::INSTALL_DIR) {
            return Err(error("This copy is outside the installed game folder."));
        }
        if desktop_error::confirm_uninstall() {
            desktop_shortcuts::uninstall_command(dir,None,Some(std::process::id()))?.spawn()?;
        }
        return Ok(());
    }
    let only = mode.as_deref().is_some_and(|arg| arg == "--update-only");
    println!("Checking Aardvarkland updates...");
    if let Err(failure) = install(dir) {
        if only || !dir.join(GAME).is_file() { return Err(failure); }
        eprintln!("Update unavailable. Launching the installed game. ({failure})");
    }
    if !only { Command::new(dir.join(GAME)).current_dir(dir).creation_flags(0x0800_0000).spawn()?; }
    Ok(())
}

fn main() -> ExitCode {
    if let Err(failure) = start() {
        if std::env::args_os().skip(1).all(|arg| arg != "--update-only") {
            desktop_error::show_error(&failure);
        }
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
