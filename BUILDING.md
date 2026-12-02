# Build on Windows x64

Install Rust with Cargo and the [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw)
UCRT toolchain. Put the toolchain's bin directory on PATH so that both clang.exe
and g++.exe are available. From PowerShell in the repository root:

```powershell
rustup target add x86_64-pc-windows-gnullvm
.\build.ps1
.\build\Aardvarkland.exe
```

The game and launcher have no external Cargo dependencies. The build uses the
checked-in runtime assets. FFmpeg is optional and used only by video recording
commands. Running the game executable directly uses your local build. The
launcher checks for official release updates and may replace the local game
executable with an official build.

The game uses the original Aardvark Mono bitmap display face. Run the game
with `--preview-menu` to save a BMP of the main menu.

```powershell
.\build\Aardvarkland.exe --check
.\build\Aardvarkland.exe --check-run
.\build\Aardvarkland.exe --check-combat
.\build\Aardvarkland.exe --check-descent
```

The setup source is in tools/demo_setup.rs. It is compiled separately with
ANTHILL_PAYLOAD pointing to a directory containing Aardvarkland.exe,
Aardvarkland-Launcher.exe, LICENSE.txt, START-HERE.txt, and
DEMO-VERSION.txt. The build script produces both executables.

Compile assets/anthill.rc to a COFF resource with llvm-windres and pass the resulting object to rustc with -C link-arg when building the setup executable.

Set ANTHILL_SETUP_FONT to the absolute path of AardvarkMono-Regular.ttf from the [Aardvark Mono release](https://github.com/MaxmilianBaron/Aardvark-Mono/releases/latest). Only the setup UI embeds this desktop font.
