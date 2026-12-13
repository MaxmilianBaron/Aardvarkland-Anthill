use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub enum Choice {
    Install(PathBuf),
    Uninstall(PathBuf),
    Cancel,
}

const FONT: &[u8] = include_bytes!(env!("ANTHILL_SETUP_FONT"));

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let a = usize::from(chunk[0]);
        let b = usize::from(chunk.get(1).copied().unwrap_or(0));
        let c = usize::from(chunk.get(2).copied().unwrap_or(0));
        encoded.push(ALPHABET[a >> 2] as char);
        encoded.push(ALPHABET[(a & 3) << 4 | b >> 4] as char);
        encoded.push(if chunk.len() > 1 { ALPHABET[(b & 15) << 2 | c >> 6] as char } else { '=' });
        encoded.push(if chunk.len() > 2 { ALPHABET[c & 63] as char } else { '=' });
    }
    encoded
}

pub fn choose(default: &Path) -> io::Result<Choice> {
    let win = std::env::var_os("SystemRoot").ok_or_else(|| io::Error::other("Missing Windows folder"))?;
    let powershell = Path::new(&win).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let script = include_str!("setup_window.ps1");
    let result = Command::new(powershell)
        .creation_flags(0x0800_0000)
        .env("ANTHILL_DEFAULT_INSTALL", default)
        .env("ANTHILL_SETUP_ICON", std::env::current_exe()?)
        .env("ANTHILL_SETUP_TYPEFACE", base64(FONT))
        .env_remove("ANTHILL_SETUP_PREVIEW")
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-STA", "-Command", script])
        .output()?;
    if !result.status.success() {
        return Err(io::Error::other(String::from_utf8_lossy(&result.stderr).trim().to_owned()));
    }
    let choice = String::from_utf8(result.stdout).map_err(io::Error::other)?;
    let choice = choice.trim_end_matches(['\r', '\n']);
    if let Some(path) = choice.strip_prefix("install\n") {
        return Ok(Choice::Install(PathBuf::from(path)));
    }
    if let Some(path) = choice.strip_prefix("uninstall\n") {
        return Ok(Choice::Uninstall(PathBuf::from(path)));
    }
    if choice == "cancel" {
        Ok(Choice::Cancel)
    } else {
        Err(io::Error::other("Invalid setup selection"))
    }
}

pub fn delete_after_exit(path: &Path) -> io::Result<()> {
    let win = std::env::var_os("SystemRoot").ok_or_else(|| io::Error::other("Missing Windows folder"))?;
    let powershell = Path::new(&win).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let script = r#"
Wait-Process -Id ([int]$env:ANTHILL_SETUP_PID) -Timeout 15 -ErrorAction SilentlyContinue
for ($attempt=0; $attempt -lt 12; $attempt++) {
    try {
        Remove-Item -LiteralPath $env:ANTHILL_SETUP_SELF -ErrorAction Stop
        break
    } catch { Start-Sleep -Milliseconds 250 }
}
"#;
    Command::new(powershell)
        .creation_flags(0x0800_0000)
        .current_dir(std::env::temp_dir())
        .env("ANTHILL_SETUP_PID", std::process::id().to_string())
        .env("ANTHILL_SETUP_SELF", path)
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script])
        .spawn()?;
    Ok(())
}
