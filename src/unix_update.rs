//! Signed per-user builds. The package manager's installation stays usable offline.
use crate::{changelog, desktop, file_store, menu, HEIGHT, WIDTH};
use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

mod package;

const RELEASES: &str = "https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases";
const PIN: &[u8] = include_bytes!("../assets/update-rsa-public.pem");
const MAX_NOTES: u64 = 16 * 1024;
const MAX_ARCHIVE: u64 = 160 * 1024 * 1024;
const CHANNEL: &str = if cfg!(target_os = "macos") {
    "macos"
} else if cfg!(target_arch = "aarch64") {
    "linux-arm64"
} else if cfg!(target_arch = "arm") {
    "linux-armhf"
} else if cfg!(target_arch = "x86") {
    "linux-x86"
} else {
    "linux-x64"
};
type Version = [u32; 3];

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid Anthill update")
}

#[derive(Debug)]
struct Release {
    tag: String,
    version: Version,
    archive: String,
    binary: String,
    notes: String,
}

impl Release {
    fn parse(bytes: &[u8]) -> io::Result<Self> {
        let mut lines = std::str::from_utf8(bytes)
            .map_err(|_| invalid())?
            .splitn(5, '\n');
        let header = lines.next().ok_or_else(invalid)?;
        let tag = lines.next().ok_or_else(invalid)?;
        let version = changelog::version(tag).ok_or_else(invalid)?;
        let [a, b, c] = version;
        if tag != format!("v{a}.{b}.{c}") || header != format!("anthill-update-2-{CHANNEL}") {
            return Err(invalid());
        }
        let mut hash = || {
            let text = lines.next().ok_or_else(invalid)?;
            if text.len() != 64 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(invalid());
            }
            Ok(text.to_ascii_lowercase())
        };
        let archive = hash()?;
        let binary = hash()?;
        let notes = lines.next().ok_or_else(invalid)?.trim();
        if notes.contains('\0') {
            return Err(invalid());
        }
        Ok(Self {
            tag: tag.into(),
            version,
            archive,
            binary,
            notes: notes.into(),
        })
    }
}

struct Temp(PathBuf);
impl Temp {
    fn new(root: &Path) -> io::Result<Self> {
        let path = root.join(format!(".stage-{}", file_store::nonce()));
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// Stream into a new staging file with an actual byte ceiling even without Content-Length.
fn download(relative: &str, path: &Path, max: u64) -> io::Result<()> {
    let mut output = fs::File::create_new(path)?;
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--max-redirs",
            "5",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "3",
            "--max-time",
            if max == MAX_ARCHIVE { "180" } else { "5" },
        ])
        .arg(format!("{RELEASES}/{relative}"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let received = io::copy(&mut child.stdout.take().unwrap().take(max + 1), &mut output);
    if !matches!(received,Ok(n) if n<=max) {
        let _ = child.kill();
    }
    let status = child.wait()?;
    if !status.success() || received? > max {
        return Err(invalid());
    }
    output.sync_all()
}

fn run(cmd: &mut Command) -> io::Result<()> {
    if cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()?
        .success()
    {
        Ok(())
    } else {
        Err(invalid())
    }
}

fn digest(file: &Path) -> io::Result<String> {
    if !file.symlink_metadata()?.is_file() {
        return Err(invalid());
    }
    let sum = Command::new("/usr/bin/openssl")
        .args(["dgst", "-sha256", "-binary"])
        .arg(file)
        .output()?;
    if !sum.status.success() || sum.stdout.len() != 32 {
        return Err(invalid());
    }
    Ok(sum.stdout.iter().map(|b| format!("{b:02x}")).collect())
}

// Always supply the compiled-in public key, including when re-opening an offline install.
fn authenticate(dir: &Path, key: &Path) -> io::Result<Release> {
    let manifest = dir.join("release.txt");
    let sig = dir.join("release.sig");
    if !manifest.symlink_metadata()?.is_file()
        || !sig.symlink_metadata()?.is_file()
        || sig.metadata()?.len() != 384
    {
        return Err(invalid());
    }
    let bytes = file_store::read(&manifest, MAX_NOTES)?;
    run(Command::new("/usr/bin/openssl")
        .args(["dgst", "-sha256", "-verify"])
        .arg(key)
        .arg("-signature")
        .arg(sig)
        .arg(&manifest))?;
    if file_store::read(&manifest, MAX_NOTES)? != bytes {
        return Err(invalid());
    }
    Release::parse(&bytes)
}

fn check(
    dir: &Path,
    key: &Path,
    current: Version,
    get: impl Fn(&str, &Path, u64) -> io::Result<()>,
) -> io::Result<Option<Release>> {
    let name = format!("Aardvarkland-Anthill-Update-v2-{CHANNEL}");
    let manifest = dir.join("release.txt");
    get(&format!("latest/download/{name}.txt"), &manifest, MAX_NOTES)?;
    let candidate = Release::parse(&file_store::read(&manifest, MAX_NOTES)?)?;
    if candidate.version <= current {
        return Ok(None);
    }
    get(
        &format!("download/{}/{name}.sig", candidate.tag),
        &dir.join("release.sig"),
        384,
    )?;
    let release = authenticate(dir, key)?;
    if release.version != candidate.version {
        return Err(invalid());
    }
    Ok(Some(release))
}

fn checked_exe(dir: &Path, release: &Release) -> io::Result<PathBuf> {
    let exe = package::binary(dir);
    if digest(&exe)? != release.binary {
        return Err(invalid());
    }
    Ok(exe)
}

// Both slots are private to the current user. A partial download is never a candidate.
fn slots(root: &Path) -> [PathBuf; 2] {
    [root.join("a"), root.join("b")]
}

fn cached(root: &Path, key: &Path, current: Version) -> Option<PathBuf> {
    let mut installed: Vec<_> = slots(root)
        .into_iter()
        .filter_map(|dir| {
            if !dir.symlink_metadata().ok()?.is_dir() {
                return None;
            }
            let info = authenticate(&dir, key).ok()?;
            (info.version > current).then_some((dir, info))
        })
        .collect();
    installed.sort_by_key(|(_, r)| std::cmp::Reverse(r.version));
    installed
        .into_iter()
        .find_map(|(dir, info)| checked_exe(&dir, &info).ok())
}

fn install(
    stage: Temp,
    slot: &Path,
    info: &Release,
    get: impl Fn(&str, &Path, u64) -> io::Result<()>,
) -> io::Result<PathBuf> {
    let archive = stage.0.join(package::name());
    get(
        &format!("download/{}/{}", info.tag, package::name()),
        &archive,
        MAX_ARCHIVE,
    )?;
    if digest(&archive)? != info.archive {
        return Err(invalid());
    }
    package::unpack(&archive, &stage.0)?;
    fs::remove_file(archive)?;
    let exe = checked_exe(&stage.0, info)?;
    run(Command::new(&exe)
        .arg("--check-installed-version")
        .arg(&info.tag))?;
    if slot.try_exists()? {
        if !slot.symlink_metadata()?.is_dir()
            || !(slot.join("release.sig").is_file() || slot.join("release.txt").is_file())
        {
            return Err(invalid());
        }
        fs::remove_dir_all(slot)?;
    }
    fs::rename(&stage.0, slot)?;
    Ok(package::binary(slot))
}

fn start(exe: &Path, installed: bool) -> io::Error {
    let mut child = Command::new(exe);
    if installed {
        child.env("ANTHILL_JUST_INSTALLED", "1");
    }
    child.exec()
}

// Called with the profile lock held. exec releases the close-on-exec lock before restart.
pub(super) fn prepare(profile: &Path) -> Option<PathBuf> {
    if option_env!("ANTHILL_DESKTOP_UPDATES") != Some("1")
        || std::env::args_os().len() != 1
        || std::env::var_os("AARDVARKLAND_SAVE_DIR").is_some()
    {
        return None;
    }
    let current = changelog::version(env!("CARGO_PKG_VERSION"))?;
    let root = profile.join("updates").join(CHANNEL);
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&root)
        .ok()?;
    let root = root.canonicalize().ok()?;
    if !root.starts_with(profile.canonicalize().ok()?) {
        return None;
    }
    let scratch = Temp::new(&root).ok()?;
    let key = scratch.0.join("key.pem");
    fs::write(&key, PIN).ok()?;
    if let Some(exe) = cached(&root, &key, current) {
        drop(scratch);
        eprintln!("Could not start saved update: {}", start(&exe, false));
    }
    if std::env::var_os("ANTHILL_JUST_INSTALLED").is_some() {
        return None;
    }
    Some(root)
}

pub(super) fn startup(root: PathBuf, win: &mut desktop::Window, frame: &mut [u32]) -> bool {
    let current = changelog::version(env!("CARGO_PKG_VERSION")).unwrap();
    let Ok(stage) = Temp::new(&root) else {
        return true;
    };
    let query = thread::spawn(move || -> io::Result<_> {
        let key = stage.0.join("key.pem");
        fs::write(&key, PIN)?;
        let result = check(&stage.0, &key, current, download)?;
        fs::remove_file(key)?;
        Ok((stage, result))
    });
    match wait(win, frame, &query, "Checking for updates", true) {
        Progress::Closed => return false,
        Progress::Skipped => return true,
        Progress::Ready => {}
    }
    let Ok(Ok((stage, Some(info)))) = query.join() else {
        return true;
    };
    let subtitle = format!("v{} -> {}", env!("CARGO_PKG_VERSION"), info.tag);
    if !menu::update_screen(win, frame, &subtitle, &info.notes, true) {
        return true;
    }
    let [a, b] = slots(&root);
    let Ok(exe) = std::env::current_exe().and_then(|p| p.canonicalize()) else {
        return true;
    };
    let slot = if exe.starts_with(&a) { b } else { a };
    let work = thread::spawn(move || install(stage, &slot, &info, download));
    let keep_open = wait(win, frame, &work, "Installing update", false);
    let result = work.join().unwrap_or_else(|_| Err(invalid()));
    if matches!(keep_open, Progress::Closed) {
        return false;
    }
    let err = match result {
        Ok(exe) => start(&exe, true),
        Err(err) => err,
    };
    eprintln!("Update failed: {err}");
    menu::update_failure(win, frame)
}

enum Progress {
    Ready,
    Skipped,
    Closed,
}

fn wait<T>(
    win: &mut desktop::Window,
    frame: &mut [u32],
    job: &thread::JoinHandle<T>,
    label: &str,
    skip: bool,
) -> Progress {
    let mut pacer = desktop::FramePacer::new();
    let start = std::time::Instant::now();
    while !job.is_finished() {
        if !win.poll() {
            return Progress::Closed;
        }
        if skip && win.pressed(27) {
            return Progress::Skipped;
        }
        menu::update_progress(frame, label, skip, start.elapsed().as_millis());
        win.present(frame, WIDTH, HEIGHT);
        pacer.wait();
    }
    Progress::Ready
}

#[cfg(test)]
mod tests;
