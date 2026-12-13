#[path = "../../changelog.rs"]
pub(super) mod changelog;
#[path = "../../desktop_error.rs"]
pub(super) mod desktop_error;
#[path = "../../desktop_shortcuts.rs"]
pub(super) mod desktop_shortcuts;
#[path = "../../file_store.rs"]
pub(super) mod file_store;
#[path = "../../release_install.rs"]
pub(super) mod release_install;
#[path = "../../release_paths.rs"]
pub(super) mod release_paths;
#[path = "status.rs"]
pub(super) mod status;
#[path = "verification.rs"]
pub(super) mod verification;

#[cfg(feature = "win7")]
#[path = "stored_zip.rs"]
mod stored_zip;

#[cfg(not(feature = "win7"))]
use release_install::FILES;
use release_install::{InstallLock, Release, Stage, GAME, LAUNCHER, MANIFEST, PACKAGE, SIGNATURE};
use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const RELEASES_URL: &str = "https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases";
const CHANGELOG_URL: &str = "https://raw.githubusercontent.com/MaxmilianBaron/Aardvarkland-Anthill/refs/tags";
const HIDDEN: u32 = 0x0800_0000;

fn system(name: &str) -> io::Result<Command> {
    let win = std::env::var_os("SystemRoot").ok_or_else(|| io::Error::other("Missing Windows folder"))?;
    let mut command = Command::new(PathBuf::from(win).join("System32").join(name));
    command.creation_flags(HIDDEN);
    Ok(command)
}

fn output(mut command: Command, status: Option<&status::Status>) -> io::Result<Vec<u8>> {
    use std::process::Stdio;
    let result = if let Some(status) = status {
        let mut child = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        while child.try_wait()?.is_none() {
            if status.cancelled() {
                let _ = child.kill();
                let _ = child.wait();
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Offline play selected"));
            }
            std::thread::sleep(std::time::Duration::from_millis(32));
        }
        child.wait_with_output()?
    } else {
        command.output()?
    };
    if result.status.success() {
        return Ok(result.stdout);
    }
    let message = String::from_utf8_lossy(&result.stderr);
    Err(io::Error::other(format!("{} {}", result.status, message.trim())))
}

fn download(url: &str, path: Option<&Path>, seconds: &str, limit: u64, status: &status::Status) -> io::Result<Vec<u8>> {
    let mut curl = system("curl.exe")?;
    if !Path::new(curl.get_program()).is_file() {
        let mut ps = system("WindowsPowerShell/v1.0/powershell.exe")?;
        ps.args(["-NoProfile", "-NoLogo", "-NonInteractive", "-Command", include_str!("download.ps1")]);
        ps.env("ANTHILL_FETCH_URL", url)
            .env("ANTHILL_FETCH_TIMEOUT", seconds)
            .env("ANTHILL_FETCH_LIMIT", limit.to_string())
            .env_remove("ANTHILL_FETCH_FILE");
        if let Some(file) = path {
            ps.env("ANTHILL_FETCH_FILE", file);
        }
        return output(ps, Some(status));
    }
    curl.args([
        "--disable",
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--max-redirs",
        "6",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--connect-timeout",
        "6",
        "--max-time",
        seconds,
        "--max-filesize",
    ])
    .arg(limit.to_string());
    if let Some(path) = path {
        curl.arg("--output").arg(path);
    }
    curl.arg(url);
    output(curl, Some(status))
}

fn verify_package(path: &Path, digest: [u8; 32]) -> io::Result<()> {
    if verification::hash(&file_store::read(path, verification::MAX_PACKAGE_BYTES)?)? != digest {
        return Err(io::Error::other("Download SHA-256 did not match the signed manifest"));
    }
    Ok(())
}

fn finish_update(
    root: &Path,
    stage: &Stage,
    tag: &str,
    checksum: [u8; 32],
    status: Option<&status::Status>,
) -> io::Result<()> {
    let zip = stage.dir.join(PACKAGE);
    verify_package(&zip, checksum)?;
    if let Some(status) = status {
        status.installing();
        if status.cancelled() {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "Offline play selected"));
        }
    }
    #[cfg(feature = "win7")]
    stored_zip::extract(&zip, &stage.dir)?;
    #[cfg(not(feature = "win7"))]
    {
        let mut tar = system("tar.exe")?;
        if Path::new(tar.get_program()).is_file() {
            tar.arg("-xf").arg(&zip).arg("-C").arg(&stage.dir).args(FILES);
            output(tar, None)?;
        } else {
            let mut ps = system("WindowsPowerShell/v1.0/powershell.exe")?;
            ps.args(["-NoProfile", "-NoLogo", "-NonInteractive", "-Command", include_str!("extract.ps1")])
                .env("ANTHILL_ARCHIVE", &zip)
                .env("ANTHILL_STAGE", &stage.dir)
                .env("ANTHILL_MEMBERS", FILES.join("|"));
            output(ps, None)?;
        }
    }
    let _lock = InstallLock::acquire(10_000)?;
    let installed = installed_release(root)?;
    // A second updater may have published while this package was prepared.
    // A local explicit reinstall still validates the installed payload.
    if status.is_some() && !is_newer(tag, &installed) {
        return Ok(());
    }
    release_install::publish(root, stage, tag, false)?;
    if desktop_shortcuts::is_registered(root) {
        if let Err(failure) = desktop_shortcuts::shortcuts(root, None, tag) {
            release_install::log(root, format!("Updated to {tag}. Windows integration: {failure}"));
            return Ok(());
        }
    }
    release_install::log(root, format!("Updated to {tag}."));
    Ok(())
}

fn installed_release(root: &Path) -> io::Result<Release> {
    release_install::current(root)
        .ok_or_else(|| io::Error::other("Game files are incomplete. Run setup again or extract a fresh portable ZIP."))
}

fn is_newer(tag: &str, installed: &Release) -> bool {
    release_install::parse_version(tag) > release_install::parse_version(&installed.tag)
}

fn log_update(root: &Path, message: impl std::fmt::Display) {
    // A diagnostic must not recreate a removed installation directory.
    if let Ok(_lock) = InstallLock::acquire(0) {
        if release_install::current(root).is_some() {
            release_install::log(root, message);
        }
    }
}

fn offer_update(root: &Path, tag: &str, status: &status::Status) -> io::Result<bool> {
    let remote = (|| -> io::Result<String> {
        let stage = Stage::new(root)?;
        let file = stage.dir.join(".update-notes.md");
        download(&format!("{CHANGELOG_URL}/{tag}/CHANGELOG.md"), Some(&file), "6", changelog::MAX_NOTES_BYTES, status)?;
        let bytes = file_store::read(&file, changelog::MAX_NOTES_BYTES)?;
        String::from_utf8(bytes).map_err(io::Error::other)
    })()
    .unwrap_or_default();
    if status.cancelled() {
        return Ok(false);
    }
    let (subtitle, mut prompt) = {
        // Pin the currently active executable until it has started. The player
        // may take any amount of time to choose while other launches proceed.
        let _lock = InstallLock::acquire(10_000)?;
        let installed = installed_release(root)?;
        if !is_newer(tag, &installed) {
            return Ok(false);
        }
        let from = changelog::version(&installed.tag).ok_or_else(|| io::Error::other("Invalid installed version"))?;
        let through = changelog::version(tag).ok_or_else(|| io::Error::other("Invalid available version"))?;
        // Keep the child environment small and let the game display notes as plain text.
        let notes: String = changelog::notes(&remote, from, through).chars().take(12_000).collect();
        status.waiting_for_choice();
        let subtitle = format!("{} -> {tag}", installed.tag);
        let prompt = Command::new(installed.dir.join(GAME))
            .arg("--offer-update")
            .current_dir(root)
            .creation_flags(HIDDEN)
            .env("ANTHILL_OFFER_VERSION", &subtitle)
            .env("ANTHILL_OFFER_NOTES", notes)
            .spawn()?;
        (subtitle, prompt)
    };
    let result = prompt.wait()?;
    let accepted = changelog::choice(result.code()).unwrap_or_else(|_| desktop_error::confirm_update(&subtitle));
    if !accepted {
        log_update(root, format!("Skipped {tag}. Playing the installed version."));
    }
    Ok(accepted)
}

fn update(root: &Path, installed: &Release, status: &status::Status, consent: bool) -> io::Result<()> {
    let latest = format!("{RELEASES_URL}/latest/download");
    let bytes = download(&format!("{latest}/{MANIFEST}"), None, "10", verification::MANIFEST_BYTES, status)?;
    // Fetch by the version URL after parsing only the canonical version field.
    // Publication of a newer tag during this check cannot mix two releases.
    let tag = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|text| text.lines().nth(1))
        .filter(|tag| release_install::parse_version(tag).is_some())
        .ok_or_else(|| io::Error::other("Invalid update metadata"))?;
    let signature = download(
        &format!("{RELEASES_URL}/download/{tag}/{SIGNATURE}"),
        None,
        "10",
        verification::SIGNATURE_BYTES,
        status,
    )?;
    let (tag, checksum) = verification::manifest(&bytes, &signature)?;
    if !is_newer(tag, installed) {
        log_update(root, format!("Installed version {} is up to date.", installed.tag));
        return Ok(());
    }
    if consent && !offer_update(root, tag, status)? {
        return Ok(());
    }
    status.downloading();
    let stage = Stage::new(root)?;
    let zip = stage.dir.join(PACKAGE);
    download(
        &format!("{RELEASES_URL}/download/{tag}/{PACKAGE}"),
        Some(&zip),
        "120",
        verification::MAX_PACKAGE_BYTES,
        status,
    )?;
    finish_update(root, &stage, tag, checksum, Some(status))
}

fn launch(file: &Path, root: &Path, args: &[std::ffi::OsString]) -> io::Result<()> {
    Command::new(file).args(args).current_dir(root).creation_flags(HIDDEN).spawn()?;
    Ok(())
}

// A launcher through v0.1.18 created the old marker and shortcut description.
// Upgrade them once, after that launcher has activated this release.
fn adopt_installed_marker(root: &Path, installed: &Release) -> io::Result<()> {
    let marker = installed.dir.join(release_paths::MARKER);
    if installed.tag != concat!("v", env!("CARGO_PKG_VERSION")) || marker.try_exists()? {
        return Ok(());
    }
    if desktop_shortcuts::is_registered(root) {
        desktop_shortcuts::shortcuts(root, None, &installed.tag)?;
    }
    file_store::write(&marker, format!("{}\n", installed.tag).as_bytes())
}

fn disk_manifest(args: &[std::ffi::OsString]) -> io::Result<(String, [u8; 32])> {
    let [manifest, signature] = args else {
        return Err(io::Error::other("Expected a manifest and signature"));
    };
    let bytes = file_store::read(Path::new(manifest), verification::MANIFEST_BYTES)?;
    let signature = file_store::read(Path::new(signature), verification::SIGNATURE_BYTES)?;
    let (tag, digest) = verification::manifest(&bytes, &signature)?;
    Ok((tag.to_owned(), digest))
}

fn start() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let exe_dir = exe.parent().ok_or_else(|| io::Error::other("Missing installation folder"))?;
    let root = release_paths::install_root(exe_dir);
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let mode = args.first().and_then(|arg| arg.to_str()).unwrap_or("");
    if mode == "--verify-update" && args.len() == 4 {
        let (_, digest) = disk_manifest(&args[1..3])?;
        return verify_package(Path::new(&args[3]), digest);
    }
    if mode == "--uninstall" && args.len() == 1 {
        let lock = InstallLock::acquire(10_000)?;
        if !desktop_shortcuts::is_registered(root) {
            return Err(io::Error::other("This copy is outside the registered installation folder."));
        }
        if exe_dir == root {
            if let Some(active) = release_install::current(root).filter(|release| release.dir != root) {
                return launch(&active.dir.join(LAUNCHER), root, &args);
            }
        }
        drop(lock);
        if desktop_error::confirm_uninstall() {
            desktop_shortcuts::uninstall_command(root, None, Some(std::process::id()))?.spawn()?;
        }
        return Ok(());
    }
    let only = mode == "--update-only";
    let offline = mode == "--offline";
    let package = mode == "--install-package";
    if !args.is_empty() && !((only || offline) && args.len() == 1 || package && args.len() == 4) {
        return Err(io::Error::other("Unexpected launcher option"));
    }
    let installed = {
        let lock = InstallLock::acquire(10_000)?;
        release_install::cleanup(root);
        let installed = installed_release(root)?;
        if exe_dir == root && installed.dir != root && !offline {
            let mut active = Command::new(installed.dir.join(LAUNCHER))
                .args(&args)
                .current_dir(root)
                .creation_flags(HIDDEN)
                .spawn()?;
            drop(lock);
            return if (only || package) && !active.wait()?.success() {
                Err(io::Error::other("Update failed"))
            } else {
                Ok(())
            };
        }
        if exe_dir == installed.dir && exe_dir != root {
            // A running bootstrap can be read but may not be replaceable until it exits.
            // The active release stays usable and normal launches can retry the refresh.
            let _ = release_install::replace_bootstrap(root, &exe);
        }
        if let Err(error) = adopt_installed_marker(root, &installed) {
            release_install::log(root, format!("Could not refresh the installed version marker: {error}"));
        }
        installed
    };
    if package {
        let (tag, digest) = disk_manifest(&args[1..3])?;
        let stage = Stage::new(root)?;
        let bytes = file_store::read(Path::new(&args[3]), verification::MAX_PACKAGE_BYTES)?;
        std::fs::write(stage.dir.join(PACKAGE), bytes)?;
        return finish_update(root, &stage, &tag, digest, None);
    }
    if !offline {
        let status = status::Status::new(!only);
        if let Err(failure) = update(root, &installed, &status, !only) {
            log_update(root, format!("Update unavailable. {failure}"));
            if only {
                return Err(failure);
            }
        }
    }
    if !only {
        let _lock = InstallLock::acquire(10_000)?;
        let playable = installed_release(root)?;
        launch(&playable.dir.join(GAME), root, &[])?;
    }
    Ok(())
}

pub(super) fn main() -> ExitCode {
    if let Err(failure) = start() {
        if std::env::args_os().len() == 1
            || std::env::args_os().nth(1).is_some_and(|arg| arg == "--offline" || arg == "--uninstall")
        {
            desktop_error::show_error(&failure);
        }
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
