use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const GAME: &str = "Aardvarkland.exe";
pub const LAUNCHER: &str = "Aardvarkland-Launcher.exe";
pub const MARKER: &str = "VERSION.txt";
pub const LEGACY_MARKER: &str = "DEMO-VERSION.txt";
pub const NOTES_FROM: &str = "UPDATE-FROM.txt";
pub const RELEASES: &str = ".anthill-releases";

pub fn parse_version(tag: &str) -> Option<[u32; 3]> {
    fn component(value: &str) -> Option<u32> {
        if value.is_empty()
            || value.len() > 10
            || !value.bytes().all(|b| b.is_ascii_digit())
            || (value.len() > 1 && value.starts_with('0'))
        {
            return None;
        }
        value.parse().ok()
    }
    let mut parts = tag.strip_prefix('v')?.split('.');
    let result = [component(parts.next()?)?, component(parts.next()?)?, component(parts.next()?)?];
    parts.next().is_none().then_some(result)
}

/// Older launchers extract only the marker they shipped with. Prefer the current
/// marker whenever it exists, including when its contents fail validation.
pub fn marker_path(directory: &Path) -> PathBuf {
    let path = directory.join(MARKER);
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => directory.join(LEGACY_MARKER),
        _ => path,
    }
}

pub fn install_root(exe_dir: &Path) -> &Path {
    exe_dir
        .parent()
        .filter(|dir| dir.file_name().is_some_and(|name| name == RELEASES))
        .and_then(Path::parent)
        .filter(|_| exe_dir.file_name().and_then(|tag| tag.to_str()).and_then(parse_version).is_some())
        .unwrap_or(exe_dir)
}
