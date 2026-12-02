# Build on Windows x64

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
`--preview-menu` to save a BMP of the main menu. FFmpeg is optional for video
recording.

## Checks and packages

```powershell
.\tools\check-windows.ps1
.\tools\check-windows.ps1 -Desktop -NoBuild
.\tools\package-demo.ps1 -OutputDirectory build/release -SetupFont 'C:\path\to\AardvarkMono-Regular.ttf' -NoBuild
.\tools\check-package.ps1 -PackageDirectory build/release
```

The first check runs the Rust tests and scripted playthroughs of the four maps,
including campaign saves and recovery. `-Desktop` also exercises Windows
frame presentation in a hidden window and sends a buffer to the default audio
device. The package check uses a temporary installation and test shortcuts.
The installer embeds the desktop font from the separate [Aardvark Mono release](https://github.com/MaxmilianBaron/Aardvark-Mono/releases/tag/v1.1.0).

Run the game executable directly to try a local build. Installed builds and
the portable package use the launcher, which can run with `--offline`.
Official release updates require the signed manifest and matching package
checksum. The Windows build workflow compiles and verifies unsigned test
packages. Official release signing happens separately.
