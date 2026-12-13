# Building Aardvarkland: Anthill

## Windows x64

Install Rust with Cargo and the [LLVM-MinGW UCRT toolchain](https://github.com/mstorsjo/llvm-mingw).
Put the toolchain's bin directory on PATH so that `clang.exe` and `llvm-windres.exe`
are available. From PowerShell in the repository root:

```powershell
rustup target add x86_64-pc-windows-gnullvm
.\build.ps1
.\build\Aardvarkland.exe
```

Both executables build offline without external Cargo dependencies. The game
uses the original Aardvark Mono bitmap display face. Run the game with
`--preview-menu` to save a BMP of the main menu.

## Checks and packages

```powershell
.\tools\check-windows.ps1
.\tools\check-windows.ps1 -Desktop -NoBuild
.\tools\package-windows.ps1 -OutputDirectory build/release -SetupFont 'C:\path\to\AardvarkMono-Regular.ttf' -NoBuild
.\tools\check-package.ps1 -PackageDirectory build/release
```

The first check runs Rust tests and checks the seven campaign maps, workshops,
combat, legacy saves, recovery and finale completion. `-Desktop` also exercises Windows
frame presentation in a hidden window and sends a buffer to the default audio
device. The package check uses a temporary installation and test shortcuts.
The installer embeds the desktop font from the separate [Aardvark Mono release](https://github.com/MaxmilianBaron/Aardvark-Mono/releases/tag/v1.1.0).

Run the game executable directly to try a local build. Installed builds and
the portable package use the launcher, which can run with `--offline`.
Official release updates require the signed manifest and matching package
checksum. The Windows build workflow compiles and verifies unsigned test
packages. Official release signing happens separately.

## Additional Windows architectures

`tools/desktop/windows-package.ps1` builds modern x86, x64 and ARM64 game, launcher and offline setup. Install the matching Rust GNULLVM target and LLVM-MinGW. For example:

```powershell
rustup target add aarch64-pc-windows-gnullvm
./tools/desktop/windows-package.ps1 -Architecture arm64 -OutputDirectory build/arm64 -SetupFont C:/fonts/AardvarkMono-Regular.ttf
```

Windows 7 SP1 through 8.1 use separate x86 and x64 builds with a statically linked Microsoft C runtime. The Desktop packages workflow builds the Rust standard library for the Win7 target and inspects PE imports. The online setup is a small x86 Win32 application. Its release header pins the version, size and SHA-256 digest of every offline installer. Modern x64 retains the original signed update channel.

### Windows update compatibility

The regular portable ZIP includes `VERSION.txt`. Sign each architecture's ZIP using `tools/sign-update.ps1`. The x64 channel has no filename suffix.

For the transition in v0.1.19, run `python tools/desktop/legacy-update.py <package-directory>` and sign each resulting ZIP with `-PreviousLauncher` and its architecture. These five packages use the member names expected by launchers through v0.1.18. Keep their packages and signatures attached to that tag. Include the five small signed-manifest text files from the compatibility set in each subsequent latest release. Older installations then download v0.1.19 through their original URLs before joining the current update channel.

Launchers v0.1.6–v0.1.11 use the original x64 manifest. Keep the compatibility manifest `Aardvarkland-Demo-Update.txt` from v0.1.19 in each subsequent latest release alongside those five signed-channel manifests. It contains the bridge tag and the SHA-256 of its existing compatibility ZIP. These launchers update the game but cannot replace themselves. To switch such an installation to signed updates, run the current Windows installer and choose the existing installation folder. Campaign data is stored separately.

## Linux

Use Rust 1.100.1, a C compiler, the X11 and ALSA development headers, and `ar`. On Debian or Ubuntu the build dependencies include `build-essential libx11-dev libasound2-dev`.

```sh
cargo build --release --locked --offline --bin aardvarkland
./target/release/aardvarkland
```

The Linux build uses X11 (including XWayland) and the default ALSA PCM device. The release workflow tests the game, installs its DEB, and builds the equivalent RPM and portable package. The per-user installer is selected explicitly with `--portable` or automatically on distributions without a supported native package manager. Profiles are stored under `$XDG_DATA_HOME/aardvarkland-anthill` or `~/.local/share/aardvarkland-anthill`.

## Signed Linux and macOS updates

The release builds set ANTHILL_DESKTOP_UPDATES=1 at compile time. Local source builds, command-line diagnostics and isolated save profiles do not request updates. Each architecture uses a signed manifest with the version, SHA-256 digests of the archive and executable, and release notes. The public verification key is shared with the Windows launcher.

The Linux updater extracts only the game executable from the matching tar archive. macOS mounts the verified disk image read-only, copies the app and checks its code signature. Both keep up to two builds in the profile's updates directory, outside the system installation. At startup the game verifies the signature and executable before starting a newer build. Removing the updates directory while the game is closed restores the system installation without removing saves.

## macOS

Install Rust and the Xcode Command Line Tools, then run the same Cargo command as on Linux. The Cocoa window and Core Audio output use system frameworks. On an Intel Mac set `MACOSX_DEPLOYMENT_TARGET=10.13` when building for the release baseline. For Apple Silicon set it to `11.0`.

The desktop workflow tests each native executable on its own processor, combines the two slices with `lipo`, ad-hoc signs the app and verifies a copy installed from the mounted DMG. The profile lives in `~/Library/Application Support/Aardvarkland`. The `AARDVARKLAND_SAVE_DIR` override works on every platform for isolated tests.

Use PowerShell 7 and `tools/sign-update.ps1` with `-Architecture` set to `linux-x64`, `linux-x86`, `linux-arm64`, `linux-armhf` or `macos`. Pass the distribution archive as `-Package` and the executable extracted from it as `-GameExecutable`. For macOS use the universal executable in the signed app. Publish both `Aardvarkland-Anthill-Update-v2-<channel>.txt` and its matching `.sig` alongside the package for each channel.
