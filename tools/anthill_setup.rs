#![windows_subsystem = "windows"]

#[path = "../src/desktop_error.rs"]
mod desktop_error;
#[path = "../src/desktop_shortcuts.rs"]
mod desktop_shortcuts;
#[path = "../src/file_store.rs"]
mod file_store;
#[allow(dead_code)]
#[path = "../src/release_install.rs"]
mod release_install;
#[allow(dead_code)]
#[path = "../src/release_paths.rs"]
mod release_paths;
mod setup_ui;
use desktop_shortcuts::{shortcuts, INSTALL_DIR};
use release_install::{InstallLock, Stage, GAME, LAUNCHER, MARKER};

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const TAG: &str = include_str!(concat!(env!("ANTHILL_PAYLOAD"), "/VERSION.txt"));
const PAYLOAD: &[(&str, &[u8])] = &[
    (GAME, include_bytes!(concat!(env!("ANTHILL_PAYLOAD"), "/Aardvarkland.exe"))),
    (LAUNCHER, include_bytes!(concat!(env!("ANTHILL_PAYLOAD"), "/Aardvarkland-Launcher.exe"))),
    ("LICENSE.txt", include_bytes!(concat!(env!("ANTHILL_PAYLOAD"), "/LICENSE.txt"))),
    ("START-HERE.txt", include_bytes!(concat!(env!("ANTHILL_PAYLOAD"), "/START-HERE.txt"))),
    (MARKER, TAG.as_bytes()),
];

fn folder(name: &str) -> io::Result<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).ok_or_else(|| io::Error::other(format!("{name} is unavailable")))
}

fn copy_payload(install: &Path) -> io::Result<String> {
    let tag = TAG.trim();
    let bundled = release_install::parse_version(tag).ok_or_else(|| io::Error::other("Invalid setup version"))?;
    if let Some(installed) = release_install::current(install) {
        if release_install::parse_version(&installed.tag).is_some_and(|current| current > bundled) {
            return Ok(installed.tag);
        }
    } else if release_install::marker(install).is_none() {
        for &(name, payload) in PAYLOAD {
            let file = install.join(name);
            if std::fs::symlink_metadata(&file).is_ok()
                && !(name == LAUNCHER
                    && file_store::read(&file, payload.len() as u64).is_ok_and(|data| data == payload))
            {
                return Err(io::Error::other("Choose a folder without files from another installation."));
            }
        }
    }
    std::fs::create_dir_all(install)?;
    release_install::cleanup(install);
    let stage = Stage::new(install)?;
    release_install::write_payload(&stage, PAYLOAD)?;
    release_install::publish(install, &stage, tag, true)?;
    Ok(tag.to_owned())
}

fn run() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    let from_download = first.as_deref() == Some(std::ffi::OsStr::new("--from-download"));
    let testing = match first {
        None => None,
        Some(_) if from_download && args.next().is_none() => None,
        Some(arg) if arg == "--test-directory" => {
            let path = PathBuf::from(args.next().ok_or_else(|| io::Error::other("Missing test folder"))?);
            if !path.is_absolute() || args.next().is_some() {
                return Err(io::Error::other("Expected an absolute test directory"));
            }
            Some(path)
        }
        Some(_) => return Err(io::Error::other("Unexpected setup option")),
    };
    let install = if let Some(path) = &testing {
        path.join("Programs").join(INSTALL_DIR)
    } else {
        let default = folder("LOCALAPPDATA")?.join("Programs").join(INSTALL_DIR);
        match setup_ui::choose(&default)? {
            setup_ui::Choice::Cancel => return Ok(()),
            setup_ui::Choice::Uninstall(existing) => {
                Command::new(existing.join(LAUNCHER)).arg("--uninstall").current_dir(&existing).spawn()?;
                return Ok(());
            }
            setup_ui::Choice::Install(path) => path,
        }
    };
    if !install.is_absolute() || install.file_name().is_none_or(|name| name != INSTALL_DIR) {
        return Err(io::Error::other("Choose a dedicated Aardvarkland Anthill installation folder."));
    }
    use std::os::windows::fs::MetadataExt;
    if std::fs::symlink_metadata(&install).is_ok_and(|metadata| metadata.file_attributes() & 0x400 != 0) {
        return Err(io::Error::other("Choose a folder that is not a Windows directory link."));
    }
    println!("Installing Aardvarkland: Anthill...");
    let lock = InstallLock::acquire(10_000)?;
    let tag = copy_payload(&install)?;
    shortcuts(&install, testing.as_deref(), &tag)?;
    drop(lock);
    println!("Installed to {}", install.display());
    if testing.is_none() {
        Command::new(install.join(LAUNCHER)).current_dir(&install).spawn()?;
        if from_download {
            // Signal a completed install to the downloading setup. A cancelled dialog returns zero.
            std::process::exit(17);
        }
        let _ = setup_ui::delete_after_exit(&std::env::current_exe()?);
    }
    Ok(())
}

fn main() -> ExitCode {
    if let Err(failure) = run() {
        if std::env::args_os().len() == 1
            || std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--from-download"))
        {
            desktop_error::show_error(&failure);
        } else {
            eprintln!("Setup could not complete: {failure}");
        }
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
