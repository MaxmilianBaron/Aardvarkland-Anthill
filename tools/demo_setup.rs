#![windows_subsystem = "windows"]

#[path = "../src/desktop_error.rs"]
mod desktop_error;
#[path = "../src/desktop_shortcuts.rs"]
mod desktop_shortcuts;
use desktop_shortcuts::{shortcuts, INSTALL_DIR};

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const GAME: &str = "Aardvarkland.exe";
const LAUNCHER: &str = "Aardvarkland-Launcher.exe";
const VERSION: &str = "DEMO-VERSION.txt";
const PAYLOAD: &[(&str, &[u8])] = &[
    (GAME, include_bytes!(concat!(env!("ANTHILL_PAYLOAD"), "/Aardvarkland.exe"))),
    (LAUNCHER, include_bytes!(concat!(env!("ANTHILL_PAYLOAD"), "/Aardvarkland-Launcher.exe"))),
    ("LICENSE.txt", include_bytes!(concat!(env!("ANTHILL_PAYLOAD"), "/LICENSE.txt"))),
    ("START-HERE.txt", include_bytes!(concat!(env!("ANTHILL_PAYLOAD"), "/START-HERE.txt"))),
    (VERSION, include_bytes!(concat!(env!("ANTHILL_PAYLOAD"), "/DEMO-VERSION.txt"))),
];

fn folder(name: &str) -> io::Result<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
        .ok_or_else(|| io::Error::other(format!("{name} is unavailable")))
}

fn version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.trim().strip_prefix('v')?.split('.');
    let values = [parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?];
    parts.next().is_none().then_some(values)
}

fn copy_payload(install: &Path) -> io::Result<()> {
    std::fs::create_dir_all(install)?;
    let installed = std::fs::read_to_string(install.join(VERSION)).ok().and_then(|s| version(&s));
    let bundled = version(include_str!(concat!(env!("ANTHILL_PAYLOAD"), "/DEMO-VERSION.txt")))
        .ok_or_else(|| io::Error::other("Invalid setup version"))?;
    if installed.is_some_and(|v| v > bundled) && install.join(GAME).is_file()
        && install.join(LAUNCHER).is_file() {
        println!("Keeping the newer installed version.");
        return Ok(());
    }

    // Stage each file on the same volume before replacing its installed copy.
    let stage = install.join(format!(".setup-{}", std::process::id()));
    std::fs::create_dir(&stage)?;
    let result = (|| {
        for (name, bytes) in PAYLOAD {
            use std::io::Write;
            let mut file = std::fs::File::create(stage.join(name))?;
            file.write_all(bytes)?;
            file.sync_all()?;
        }
        for (name, _) in PAYLOAD {
            std::fs::rename(stage.join(name), install.join(name))?;
        }
        Ok(())
    })();
    for (name, _) in PAYLOAD { let _ = std::fs::remove_file(stage.join(name)); }
    let _ = std::fs::remove_dir(stage);
    result
}

fn run() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let testing = match args.next() {
        None => None,
        Some(arg) if arg == "--test-directory" => {
            let path = PathBuf::from(args.next().ok_or_else(|| io::Error::other("Missing test folder"))?);
            if !path.is_absolute() || args.next().is_some() {
                return Err(io::Error::other("Expected an absolute test directory"));
            }
            Some(path)
        }
        Some(_) => return Err(io::Error::other("Unexpected setup option")),
    };
    let location = if let Some(path) = &testing { path.clone() } else { folder("LOCALAPPDATA")? };
    let install = location.join("Programs").join(INSTALL_DIR);
    println!("Installing Aardvarkland: Anthill Demo...");
    copy_payload(&install)?;
    shortcuts(&install, testing.as_deref())?;
    println!("Installed to {}", install.display());
    if testing.is_none() {
        Command::new(install.join(LAUNCHER)).current_dir(&install).spawn()?;
    }
    Ok(())
}

fn main() -> ExitCode {
    if let Err(failure) = run() {
        if std::env::args_os().len() == 1 {
            desktop_error::show_error(&failure);
        } else {
            eprintln!("Setup could not complete: {failure}");
        }
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
