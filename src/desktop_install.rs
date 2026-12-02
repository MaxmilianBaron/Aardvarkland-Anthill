use std::{io, path::Path};

#[cfg(feature = "bundled-launcher")]
const LAUNCHER: &[u8] = include_bytes!(env!("ANTHILL_LAUNCHER_PAYLOAD"));

pub fn refresh(install: &Path, testing: Option<&Path>) -> io::Result<()> {
    let stamp = install.join("DESKTOP-VERSION.txt");
    let version = env!("CARGO_PKG_VERSION");
    let marker = std::fs::read_to_string(install.join("DEMO-VERSION.txt"))?;
    if marker.trim().strip_prefix('v') != Some(version) { return Ok(()); }
    if std::fs::read_to_string(&stamp).is_ok_and(|value| value == version) {
        return Ok(());
    }

    #[cfg(feature = "bundled-launcher")]
    {
        let launcher = install.join("Aardvarkland-Launcher.exe");
        if !std::fs::read(&launcher).is_ok_and(|bytes| bytes == LAUNCHER) {
            let temporary = install.join(format!(".launcher-{}.tmp",std::process::id()));
            std::fs::write(&temporary,LAUNCHER)?;
            // The updater that launched the game may still be exiting.
            let mut result = std::fs::rename(&temporary,&launcher);
            for _ in 0..20 {
                if result.is_ok() { break; }
                std::thread::sleep(std::time::Duration::from_millis(50));
                result = std::fs::rename(&temporary,&launcher);
            }
            if result.is_err() { let _ = std::fs::remove_file(&temporary); }
            result?;
        }
    }

    crate::desktop_shortcuts::shortcuts(install,testing)?;
    std::fs::write(stamp,version)
}

pub fn refresh_installed_game() {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(install) = exe.parent() else { return };
    if install.file_name().is_none_or(|name|name!=crate::desktop_shortcuts::INSTALL_DIR)
        || !install.join("DEMO-VERSION.txt").is_file() { return; }
    let install=install.to_owned();
    std::thread::spawn(move || {
        let Some(local)=std::env::var_os("LOCALAPPDATA") else { return };
        let default=Path::new(&local).join("Programs").join(crate::desktop_shortcuts::INSTALL_DIR);
        let same=|path:&Path| path.canonicalize().ok().zip(install.canonicalize().ok())
            .is_some_and(|(path,installed)| path==installed);
        if same(&default) || crate::desktop_shortcuts::registered_location().is_some_and(|path|same(&path)) {
            // A failed migration can be retried on the next launch.
            let _=refresh(&install,None);
        }
    });
}

#[cfg(all(test, feature = "bundled-launcher"))]
mod tests {
    use super::*;
    use std::{fs, time::{SystemTime, UNIX_EPOCH}};

    #[test]
    fn migrates_existing_install_and_shortcuts() -> io::Result<()> {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("anthill-desktop-{nonce}"));
        let install = root.join("Custom Games").join(crate::desktop_shortcuts::INSTALL_DIR);
        fs::create_dir_all(&install)?;
        fs::write(install.join("DEMO-VERSION.txt"), format!("v{}",env!("CARGO_PKG_VERSION")))?;
        fs::write(install.join("Aardvarkland-Launcher.exe"), b"previous launcher")?;
        refresh(&install, Some(&root))?;
        assert_eq!(fs::read(install.join("Aardvarkland-Launcher.exe"))?, LAUNCHER);
        for folder in ["Desktop","Programs"] {
            assert!(root.join(folder).join("Aardvarkland \u{2013} Anthill.lnk").is_file());
        }
        refresh(&install, Some(&root))?;
        let cache=install.join(".aardvark-update-123-456");
        fs::create_dir(&cache)?;
        fs::write(cache.join("Aardvarkland-Demo-Windows.zip"), b"staged zip")?;
        fs::write(install.join("Aardvarkland.exe"), b"downloaded game")?;
        fs::write(install.join("LICENSE.txt"), b"downloaded license")?;
        let save=root.join("campaign-v1.txt");
        fs::write(&save,b"player progress")?;
        let result=crate::desktop_shortcuts::uninstall_command(&install,Some(&root),None)?.output()?;
        if !result.status.success() {
            return Err(io::Error::other(String::from_utf8_lossy(&result.stderr).into_owned()));
        }
        assert!(!install.exists());
        assert_eq!(fs::read(&save)?,b"player progress");
        for folder in ["Desktop","Programs"] {
            assert!(!root.join(folder).join("Aardvarkland \u{2013} Anthill.lnk").exists());
        }
        fs::remove_dir_all(&root)
    }
}
