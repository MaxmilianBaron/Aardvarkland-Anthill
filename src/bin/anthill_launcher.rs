#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
#[path = "anthill_launcher/windows.rs"]
mod windows;
#[cfg(windows)]
use windows::*;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    windows::main()
}

#[cfg(unix)]
fn main() -> std::io::Result<std::convert::Infallible> {
    use std::os::unix::process::CommandExt;
    let game = std::env::current_exe()?.with_file_name("aardvarkland");
    Err(std::process::Command::new(game).args(std::env::args_os().skip(1)).exec())
}
