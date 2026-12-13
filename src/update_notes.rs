use super::*;
use changelog::{notes, version};

use crate::release_paths::{install_root, marker_path, NOTES_FROM};
const SEEN: &str = "CHANGELOG-SEEN.txt";
const HISTORY: &str = include_str!("../CHANGELOG.md");

pub fn show_pending(win: &mut desktop::Window, frame: &mut [u32]) -> bool {
    let Ok(exe) = std::env::current_exe() else { return true };
    let Some(release) = exe.parent() else { return true };
    let install = install_root(release);
    let current = env!("CARGO_PKG_VERSION");
    let Some(through) = version(current) else { return true };
    let read_version = |name| std::fs::read_to_string(install.join(name)).ok().and_then(|value| version(&value));
    let installed = crate::file_store::read(&marker_path(release), 64)
        .ok()
        .and_then(|bytes| std::str::from_utf8(&bytes).ok().and_then(version));
    if installed != Some(through) || read_version(SEEN) == Some(through) {
        return true;
    }
    let from = read_version(NOTES_FROM).or_else(|| read_version("DESKTOP-VERSION.txt"));
    let Some(from) = from.filter(|old| *old < through) else { return true };
    let message = notes(HISTORY, from, through);
    if !message.is_empty() {
        let title = format!("Installed v{current}");
        if !menu::update_screen(win, frame, &title, &message, false) {
            return false;
        }
        if crate::file_store::write(&install.join(SEEN), current.as_bytes()).is_ok() {
            let _ = std::fs::remove_file(install.join(NOTES_FROM));
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_include_each_skipped_version_in_order() {
        let changes = notes(HISTORY, [0, 1, 6], [0, 1, 9]);
        let versions: Vec<_> = changes.lines().filter(|line| line.starts_with('v')).collect();
        assert_eq!(versions, ["v0.1.7", "v0.1.8", "v0.1.9"]);
        assert!(notes(HISTORY, [0, 1, 9], [0, 1, 9]).is_empty());
    }
}
