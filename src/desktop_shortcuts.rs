use std::io;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

pub const INSTALL_DIR: &str = "Aardvarkland Anthill";

pub fn shortcuts(install: &Path, testing: Option<&Path>) -> io::Result<()> {
    let win = std::env::var_os("SystemRoot").ok_or_else(|| io::Error::other("Missing Windows folder"))?;
    let powershell = Path::new(&win).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut create = Command::new(powershell);
    create.creation_flags(0x0800_0000);
    create.env("ANTHILL_SETUP_HOME", install);
    if let Some(testing) = testing { create.env("ANTHILL_SHORTCUT_TEST_ROOT", testing); }
    else { create.env_remove("ANTHILL_SHORTCUT_TEST_ROOT"); }
    let script = r#"
$ErrorActionPreference = 'Stop'
if ($env:ANTHILL_SHORTCUT_TEST_ROOT) {
    $desktop = Join-Path $env:ANTHILL_SHORTCUT_TEST_ROOT 'Desktop'
    $programs = Join-Path $env:ANTHILL_SHORTCUT_TEST_ROOT 'Programs'
} else {
    $desktop = [Environment]::GetFolderPath('DesktopDirectory')
    $programs = [Environment]::GetFolderPath('Programs')
}
if (!$desktop -or !$programs) { throw 'Windows shortcut folders are unavailable.' }
$shell = New-Object -ComObject WScript.Shell
$launcher = Join-Path $env:ANTHILL_SETUP_HOME 'Aardvarkland-Launcher.exe'
foreach ($directory in @($desktop, $programs) | Select-Object -Unique) {
    [IO.Directory]::CreateDirectory($directory) | Out-Null
    $path = Join-Path $directory ('Aardvarkland ' + [char]0x2013 + ' Anthill.lnk')
    $previous = Join-Path $directory 'Aardvarkland Anthill.lnk'
    $link = $shell.CreateShortcut($path)
    $link.TargetPath = $launcher
    $link.IconLocation = (Join-Path $env:ANTHILL_SETUP_HOME 'Aardvarkland.exe') + ',0'
    $link.WorkingDirectory = $env:ANTHILL_SETUP_HOME
    $link.Description = 'Play and update Aardvarkland: Anthill Demo'
    $link.Save()
    if ((Test-Path -LiteralPath $previous -PathType Leaf) -and
        ($shell.CreateShortcut($previous).TargetPath -eq $launcher)) {
        Remove-Item -LiteralPath $previous
    }
}
"#;
    let result = create.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script]).output()?;
    if result.status.success() { Ok(()) }
    else { Err(io::Error::other(String::from_utf8_lossy(&result.stderr).trim().to_owned())) }
}
