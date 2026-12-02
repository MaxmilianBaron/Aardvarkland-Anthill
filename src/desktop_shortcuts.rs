use std::io;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

pub const INSTALL_DIR: &str = "Aardvarkland Anthill";

fn desktop_command(install: &Path, testing: Option<&Path>) -> io::Result<Command> {
    let win = std::env::var_os("SystemRoot").ok_or_else(|| io::Error::other("Missing Windows folder"))?;
    let powershell = Path::new(&win).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut command = Command::new(powershell);
    command.creation_flags(0x0800_0000);
    command.current_dir(std::env::temp_dir());
    command.env("ANTHILL_SETUP_HOME", install);
    if let Some(testing) = testing { command.env("ANTHILL_SHORTCUT_TEST_ROOT", testing); }
    else { command.env_remove("ANTHILL_SHORTCUT_TEST_ROOT"); }
    Ok(command)
}

const DESKTOP_CONTEXT: &str = r#"
$ErrorActionPreference = 'Stop'
$homePath = $env:ANTHILL_SETUP_HOME
$launcher = Join-Path $homePath 'Aardvarkland-Launcher.exe'
$game = Join-Path $homePath 'Aardvarkland.exe'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\AardvarklandAnthill'
if ($env:ANTHILL_SHORTCUT_TEST_ROOT) {
    $desktop = Join-Path $env:ANTHILL_SHORTCUT_TEST_ROOT 'Desktop'
    $programs = Join-Path $env:ANTHILL_SHORTCUT_TEST_ROOT 'Programs'
    $testName = Split-Path -Leaf $env:ANTHILL_SHORTCUT_TEST_ROOT
    if ($testName -notmatch '^(anthill-desktop-|setup-test-)[a-zA-Z0-9-]+$') {
        throw 'Invalid integration test directory.'
    }
    $key = 'HKCU:\Software\Aardvarkland\IntegrationTests\' + $testName
} else {
    $desktop = [Environment]::GetFolderPath('DesktopDirectory')
    $programs = [Environment]::GetFolderPath('Programs')
}
$linkName = 'Aardvarkland ' + [char]0x2013 + ' Anthill.lnk'
"#;

#[allow(dead_code)]
pub fn shortcuts(install: &Path, testing: Option<&Path>) -> io::Result<()> {
    let mut command = desktop_command(install, testing)?;
    let script = r#"
if (!$desktop -or !$programs) { throw 'Windows shortcut folders are unavailable.' }
$shell = New-Object -ComObject WScript.Shell
foreach ($directory in @($desktop, $programs) | Select-Object -Unique) {
    [IO.Directory]::CreateDirectory($directory) | Out-Null
    $path = Join-Path $directory $linkName
    $previous = Join-Path $directory 'Aardvarkland Anthill.lnk'
    $link = $shell.CreateShortcut($path)
    $link.TargetPath = $launcher
    $link.IconLocation = $game + ',0'
    $link.WorkingDirectory = $homePath
    $link.Description = 'Play and update Aardvarkland: Anthill Demo'
    $link.Save()
    if ((Test-Path -LiteralPath $previous -PathType Leaf) -and
        ($shell.CreateShortcut($previous).TargetPath -eq $launcher)) {
        Remove-Item -LiteralPath $previous
    }
}
New-Item -Path $key -Force | Out-Null
$version = (Get-Content -LiteralPath (Join-Path $homePath 'DEMO-VERSION.txt') -Raw).Trim().TrimStart('v')
$uninstall = '"' + $launcher + '" --uninstall'
foreach ($entry in @{
    DisplayName = 'Aardvarkland: Anthill'
    DisplayVersion = $version
    DisplayIcon = $game + ',0'
    Publisher = 'Aardvarkland'
    InstallLocation = $homePath
    UninstallString = $uninstall
}.GetEnumerator()) {
    New-ItemProperty -LiteralPath $key -Name $entry.Key -Value $entry.Value -PropertyType String -Force | Out-Null
}
foreach ($name in 'NoModify','NoRepair') {
    New-ItemProperty -LiteralPath $key -Name $name -Value 1 -PropertyType DWord -Force | Out-Null
}
"#;
    let result = command.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", &format!("{DESKTOP_CONTEXT}{script}")]).output()?;
    if result.status.success() { Ok(()) }
    else { Err(io::Error::other(String::from_utf8_lossy(&result.stderr).trim().to_owned())) }
}

#[allow(dead_code)]
pub fn uninstall_command(install: &Path, testing: Option<&Path>, launcher_pid: Option<u32>) -> io::Result<Command> {
    let mut command = desktop_command(install, testing)?;
    if let Some(pid) = launcher_pid { command.env("ANTHILL_UNINSTALL_PID",pid.to_string()); }
    else { command.env_remove("ANTHILL_UNINSTALL_PID"); }
    let script = r#"
$shell = New-Object -ComObject WScript.Shell
try {
    if ($env:ANTHILL_UNINSTALL_PID) {
        Wait-Process -Id ([int]$env:ANTHILL_UNINSTALL_PID) -Timeout 10 -ErrorAction SilentlyContinue
    }
    $expected = (Get-ItemProperty -LiteralPath $key -ErrorAction Stop).InstallLocation
    if (!$expected) { throw 'The installation is not registered.' }
    if ([IO.Path]::GetFullPath($homePath) -ne [IO.Path]::GetFullPath($expected)) {
        throw 'Unexpected installation folder.'
    }
    $item = Get-Item -LiteralPath $homePath
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected installation folder link.' }
    if (Get-Process -Name 'Aardvarkland' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $game }) {
        throw 'Close Aardvarkland: Anthill before uninstalling.'
    }
    foreach ($directory in @($desktop, $programs) | Where-Object { $_ } | Select-Object -Unique) {
        foreach ($name in @($linkName, 'Aardvarkland Anthill.lnk')) {
            $link = Join-Path $directory $name
            if ((Test-Path -LiteralPath $link -PathType Leaf) -and
                ($shell.CreateShortcut($link).TargetPath -eq $launcher)) {
                Remove-Item -LiteralPath $link -Force
            }
        }
    }
    $managed = @('Aardvarkland.exe','Aardvarkland-Launcher.exe','DEMO-VERSION.txt','DESKTOP-VERSION.txt',
        'LICENSE.txt','START-HERE.txt','UPDATE-FROM.txt','CHANGELOG-SEEN.txt','FONT-LICENSE.txt','ASSET-LICENSE.md','Aardvarkland-Demo-Windows.zip')
    foreach ($name in $managed) {
        $path = Join-Path $homePath $name
        if (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path -Force }
    }
    foreach ($entry in Get-ChildItem -LiteralPath $homePath -Force) {
        if (!$entry.PSIsContainer -and $entry.Name -match '^\.launcher-[0-9]+\.tmp$') {
            Remove-Item -LiteralPath $entry.FullName -Force
        }
        if ($entry.PSIsContainer -and !($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) -and
            $entry.Name -match '^\.(setup-[0-9]+|aardvark-update-[0-9]+-[0-9]+)$') {
            foreach ($name in $managed) {
                $path = Join-Path $entry.FullName $name
                if (Test-Path -LiteralPath $path -PathType Leaf) { Remove-Item -LiteralPath $path -Force }
            }
            if (!(Get-ChildItem -LiteralPath $entry.FullName -Force | Select-Object -First 1)) {
                [IO.Directory]::Delete($entry.FullName)
            }
        }
    }
    if (!(Get-ChildItem -LiteralPath $homePath -Force | Select-Object -First 1)) {
        [IO.Directory]::Delete($homePath)
    }
    if (Test-Path -LiteralPath $key) { Remove-Item -LiteralPath $key }
} catch {
    if (!$env:ANTHILL_SHORTCUT_TEST_ROOT) {
        $null = $shell.Popup($_.Exception.Message, 0, 'Aardvarkland: Anthill', 16)
    }
    throw
}
"#;
    command.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", &format!("{DESKTOP_CONTEXT}{script}")]);
    Ok(command)
}

#[allow(dead_code)]
pub fn registered_location() -> Option<std::path::PathBuf> {
    let win=std::env::var_os("SystemRoot")?;
    let powershell=Path::new(&win).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let script=r#"
[Console]::OutputEncoding = New-Object Text.UTF8Encoding($false)
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\AardvarklandAnthill'
[Console]::Write((Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue).InstallLocation)
"#;
    let result=Command::new(powershell).creation_flags(0x0800_0000)
        .args(["-NoLogo","-NoProfile","-NonInteractive","-Command",script]).output().ok()?;
    let path=std::path::PathBuf::from(String::from_utf8(result.stdout).ok()?);
    (result.status.success() && path.is_absolute()).then_some(path)
}
