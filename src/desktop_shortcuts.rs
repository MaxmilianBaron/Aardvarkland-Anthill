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
    if let Some(testing) = testing {
        command.env("ANTHILL_SHORTCUT_TEST_ROOT", testing);
    } else {
        command.env_remove("ANTHILL_SHORTCUT_TEST_ROOT");
    }
    Ok(command)
}

const DESKTOP_CONTEXT: &str = r#"
$ErrorActionPreference = 'Stop'
$homePath = $env:ANTHILL_SETUP_HOME
$launcher = Join-Path $homePath 'Aardvarkland-Launcher.exe'
function Get-LongPath([string]$path) {
    if (!('Anthill.ShortcutPaths' -as [type])) {
Add-Type -Namespace Anthill -Name ShortcutPaths -MemberDefinition @'
[DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
public static extern uint GetLongPathName(string shortPath, System.Text.StringBuilder longPath, uint capacity);
'@
    }
    $path = [IO.Path]::GetFullPath([Environment]::ExpandEnvironmentVariables($path))
    $buffer = New-Object Text.StringBuilder 32768
    $length = [Anthill.ShortcutPaths]::GetLongPathName($path, $buffer, [uint32]$buffer.Capacity)
    if ($length -gt 0 -and $length -lt $buffer.Capacity) { $buffer.ToString() } else { $path }
}
function Test-LauncherLink($shell, [string]$file) {
    if (!(Test-Path -LiteralPath $file -PathType Leaf)) { return $false }
    try {
        $target = $shell.CreateShortcut($file).TargetPath
        $target -and (Get-LongPath $target) -eq (Get-LongPath $launcher)
    } catch { $false }
}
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
pub fn shortcuts(install: &Path, testing: Option<&Path>, tag: &str) -> io::Result<()> {
    let mut command = desktop_command(install, testing)?;
    command.env("ANTHILL_SETUP_VERSION", tag.trim_start_matches('v'));
    let script = r#"
if (!$desktop -or !$programs) { throw 'Windows shortcut folders are unavailable.' }
$shell = New-Object -ComObject WScript.Shell
foreach ($directory in @($desktop, $programs) | Select-Object -Unique) {
    [IO.Directory]::CreateDirectory($directory) | Out-Null
    $path = Join-Path $directory $linkName
    $previous = Join-Path $directory 'Aardvarkland Anthill.lnk'
    $link = $shell.CreateShortcut($path)
    $link.TargetPath = $launcher
    $link.IconLocation = $launcher + ',0'
    $link.WorkingDirectory = $homePath
    $link.Description = 'Play and update Aardvarkland: Anthill'
    $link.Save()
    if (Test-LauncherLink $shell $previous) {
        Remove-Item -LiteralPath $previous
    }
}
New-Item -Path $key -Force | Out-Null
$version = $env:ANTHILL_SETUP_VERSION
$uninstall = '"' + $launcher + '" --uninstall'
foreach ($entry in @{
    DisplayName = 'Aardvarkland: Anthill'
    DisplayVersion = $version
    DisplayIcon = $launcher + ',-102'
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
    let result = command
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", &format!("{DESKTOP_CONTEXT}{script}")])
        .output()?;
    if result.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(String::from_utf8_lossy(&result.stderr).trim().to_owned()))
    }
}

#[allow(dead_code)]
pub fn uninstall_command(install: &Path, testing: Option<&Path>, launcher_pid: Option<u32>) -> io::Result<Command> {
    let mut command = desktop_command(install, testing)?;
    if let Some(pid) = launcher_pid {
        command.env("ANTHILL_UNINSTALL_PID", pid.to_string());
    } else {
        command.env_remove("ANTHILL_UNINSTALL_PID");
    }
    let script = r#"
$shell = New-Object -ComObject WScript.Shell
$mutex = New-Object Threading.Mutex($false, 'Local\Aardvarkland.Anthill.Install.1')
$locked = $false
function Remove-ManagedFiles($directory, $names) {
    foreach ($name in $names) {
        $path = Join-Path $directory $name
        $item = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
        if ($item -and !$item.PSIsContainer -and !($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            Remove-Item -LiteralPath $path -Force
        }
    }
}
function Remove-EmptyDir($directory) {
    if (!(Get-ChildItem -LiteralPath $directory -Force | Select-Object -First 1)) {
        [IO.Directory]::Delete($directory)
    }
}
try {
    if ($env:ANTHILL_UNINSTALL_PID) {
        Wait-Process -Id ([int]$env:ANTHILL_UNINSTALL_PID) -Timeout 10 -ErrorAction SilentlyContinue
    }
    try { $locked = $mutex.WaitOne(10000) } catch [Threading.AbandonedMutexException] { $locked = $true }
    if (!$locked) { throw 'Another Aardvarkland installation is in progress.' }
    $expected = (Get-ItemProperty -LiteralPath $key -ErrorAction Stop).InstallLocation
    if (!$expected) { throw 'The installation is not registered.' }
    if ((Get-LongPath $homePath) -ne (Get-LongPath $expected)) {
        throw 'Unexpected installation folder.'
    }
    $item = Get-Item -LiteralPath $homePath
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected installation folder link.' }
    $prefix = (Get-LongPath $homePath).TrimEnd('\') + '\'
    if (Get-Process -Name 'Aardvarkland','Aardvarkland-Launcher' -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) }) {
        throw 'Close Aardvarkland: Anthill before uninstalling.'
    }
    # Resolve links while the target exists. The shell can return a different
    # path or an empty result once the launcher file has been removed.
    $ownedLinks = @(
        foreach ($directory in @($desktop, $programs) | Where-Object { $_ } | Select-Object -Unique) {
            foreach ($name in @($linkName, 'Aardvarkland Anthill.lnk')) {
                $link = Join-Path $directory $name
                if (Test-LauncherLink $shell $link) { $link }
            }
        }
    )
    $payload = @('Aardvarkland.exe','Aardvarkland-Launcher.exe','VERSION.txt','DEMO-VERSION.txt','LICENSE.txt','START-HERE.txt')
    $archives = @(
        foreach ($prefix in 'Aardvarkland-Anthill-Windows','Aardvarkland-Demo-Windows') {
            foreach ($suffix in '','-x86','-arm64','-win7-x64','-win7-x86') { "$prefix$suffix.zip" }
        }
    )
    $legacy = @('DESKTOP-VERSION.txt','UPDATE-FROM.txt','CHANGELOG-SEEN.txt','FONT-LICENSE.txt','ASSET-LICENSE.md') + $archives
    $releases = Join-Path $homePath '.anthill-releases'
    $item = Get-Item -LiteralPath $releases -Force -ErrorAction SilentlyContinue
    if ($item -and $item.PSIsContainer -and !($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        foreach ($version in Get-ChildItem -LiteralPath $releases -Force | Where-Object { $_.PSIsContainer }) {
            if (!($version.Attributes -band [IO.FileAttributes]::ReparsePoint) -and
                $version.Name -match '^v(0|[1-9][0-9]{0,9})\.(0|[1-9][0-9]{0,9})\.(0|[1-9][0-9]{0,9})$') {
                Remove-ManagedFiles $version.FullName $payload
                Remove-EmptyDir $version.FullName
            }
        }
        Remove-EmptyDir $releases
    }
    foreach ($entry in Get-ChildItem -LiteralPath $homePath -Force) {
        if ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
        if (!$entry.PSIsContainer -and $entry.Name -match '^\.(launcher-[0-9]+|anthill-write-[0-9]+-[0-9]+-[0-9]+)\.tmp$') {
            Remove-Item -LiteralPath $entry.FullName -Force
        }
        if (!$entry.PSIsContainer) { continue }
        $lease = $null
        if ($entry.Name -match '^\.anthill-incoming-([0-9]+-[0-9]+-[0-9]+)$') {
            # Match the ownership event used by the launcher.
            $created = $false
            $name = 'Local\Aardvarkland.Anthill.Stage.1.' + $Matches[1]
            $lease = New-Object Threading.EventWaitHandle($false, [Threading.EventResetMode]::ManualReset, $name, [ref]$created)
            if (!$created) { $lease.Dispose(); continue }
        } elseif ($entry.Name -notmatch '^\.(setup-[0-9]+|aardvark-update-[0-9]+-[0-9]+|anthill-stage-[0-9]+-[0-9]+-[0-9]+)$') { continue }
        try {
            Remove-ManagedFiles $entry.FullName ($payload + $legacy + @('.update-notes.md'))
            Remove-EmptyDir $entry.FullName
        } finally { if ($lease) { $lease.Dispose() } }
    }
    Remove-ManagedFiles $homePath ($payload + $legacy + @('ACTIVE-VERSION.txt','ACTIVE-VERSION.bak','LAUNCHER-STATUS.txt'))
    foreach ($link in $ownedLinks) { Remove-Item -LiteralPath $link -Force }
    Remove-EmptyDir $homePath
    if (Test-Path -LiteralPath $key) { Remove-Item -LiteralPath $key }
} catch {
    if (!$env:ANTHILL_SHORTCUT_TEST_ROOT) {
        $null = $shell.Popup($_.Exception.Message, 0, 'Aardvarkland: Anthill', 16)
    }
    throw
} finally {
    if ($locked) { $mutex.ReleaseMutex() }
    $mutex.Dispose()
}
"#;
    command.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", &format!("{DESKTOP_CONTEXT}{script}")]);
    Ok(command)
}

#[allow(dead_code)]
pub fn registered_location() -> Option<std::path::PathBuf> {
    let win = std::env::var_os("SystemRoot")?;
    let powershell = Path::new(&win).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let script = r#"
[Console]::OutputEncoding = New-Object Text.UTF8Encoding($false)
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\AardvarklandAnthill'
[Console]::Write((Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue).InstallLocation)
"#;
    let result = Command::new(powershell)
        .creation_flags(0x0800_0000)
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .ok()?;
    let path = std::path::PathBuf::from(String::from_utf8(result.stdout).ok()?);
    (result.status.success() && path.is_absolute()).then_some(path)
}

#[allow(dead_code)]
pub fn is_registered(install: &Path) -> bool {
    install.file_name().is_some_and(|name| name == INSTALL_DIR)
        && registered_location()
            .and_then(|path| path.canonicalize().ok())
            .zip(install.canonicalize().ok())
            .is_some_and(|(path, install)| path == install)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn uninstall_cleans_versioned_files_and_preserves_unmanaged_data() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("anthill-desktop-{}", crate::file_store::nonce()));
        let install = root.join("Programs").join(INSTALL_DIR);
        let release = install.join(".anthill-releases/v1.0.0");
        fs::create_dir_all(&release)?;
        let orphan = install.join(format!(".anthill-incoming-{}", crate::file_store::nonce()));
        fs::create_dir(&orphan)?;
        fs::write(orphan.join(".update-notes.md"), b"unfinished download")?;
        for (dir, names) in [
            (&install, &["Aardvarkland-Launcher.exe", "ACTIVE-VERSION.txt"][..]),
            (&release, &["Aardvarkland-Launcher.exe", "Aardvarkland.exe", "VERSION.txt"][..]),
        ] {
            for name in names {
                fs::write(dir.join(name), b"game")?;
            }
        }
        fs::write(install.join("my-file.txt"), b"keep")?;
        fs::write(root.join("campaign-v1.txt"), b"player progress")?;
        shortcuts(&install, Some(&root), "v1.0.0")?;
        let link = "Aardvarkland \u{2013} Anthill.lnk";
        assert!(root.join("Desktop").join(link).is_file());
        let result = uninstall_command(&install, Some(&root), None)?.output()?;
        if !result.status.success() {
            return Err(io::Error::other(String::from_utf8_lossy(&result.stderr).into_owned()));
        }
        assert!(!install.join(".anthill-releases").exists());
        assert!(!orphan.exists());
        assert!(!install.join("ACTIVE-VERSION.txt").exists());
        assert!(!install.join("Aardvarkland-Launcher.exe").exists());
        assert!(!root.join("Desktop").join(link).exists());
        assert!(!root.join("Programs").join(link).exists());
        assert_eq!(fs::read(install.join("my-file.txt"))?, b"keep");
        assert_eq!(fs::read(root.join("campaign-v1.txt"))?, b"player progress");
        fs::remove_dir_all(&root)
    }
}
