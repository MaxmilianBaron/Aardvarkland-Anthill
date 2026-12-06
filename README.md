<h1><img src="media/anthill-readme-header.svg" alt="Aardvarkland: Anthill" width="960"></h1>

**You're an aardvark with a cigar, a long tongue, and an anthill full of trouble.**

[**Download for your device**](https://maxmilianbaron.github.io/Aardvarkland-Anthill/)

<a href="https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Aardvarkland-Anthill-Setup.exe"><img src="media/install-windows-amber.svg" alt="Windows installer" height="38"></a> <a href="https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Aardvarkland-Anthill-Linux.sh"><img src="media/installer-linux-amber.svg" alt="Linux installer" height="38"></a> <a href="https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Aardvarkland-Anthill-Mac.dmg"><img src="media/installer-mac-amber.svg" alt="macOS installer" height="38"></a>

A single-player retro FPS set beneath Aardvarkland. Follow the missing signals through six campaign maps, find the hidden passage to Elara’s Lost Survey, and face the Flood Regent in The Last Spillway. Your health, armor, and gear carry into the next map. The current source adds the torchlit stone halls of `Ancient Burrow`, climbable stairs, lifts, and a new metal soundtrack.

[Gameplay](#gameplay) · [Desktop installers](#desktop-installers) · [Controls](#controls) · [Updates](#updates) · [Feedback](#feedback) · [Build from source](#build-from-source) · [License](#license)

<a name="gameplay"></a>

<h2><img src="media/readme/gameplay.svg" alt="Gameplay" width="960"></h2>

Ants dig out of the floor in Elara’s Lost Survey. The Riveter hits hard up close, and the Repeater keeps pressure on the Flood Regent between acid volleys. The video and screenshots below show an earlier release.

https://github.com/user-attachments/assets/7001068f-30a9-42c8-9ff2-0c709bed2458

| <img src="media/readme/elara-survey.svg" alt="Elara’s Lost Survey" width="520"> | <img src="media/readme/riveter-foundry.svg" alt="Riveter in the foundry" width="520"> |
| --- | --- |
| ![A worker ant pulling itself out of a burrow in Elara’s Lost Survey](media/gameplay/elara-burrow.png) | ![The Riveter firing into a charging guard in The Molting Works](media/gameplay/riveter-foundry.png) |
| <img src="media/readme/acid-volley.svg" alt="Acid volley" width="520"> | <img src="media/readme/flood-regent.svg" alt="Repeater vs. Flood Regent" width="520"> |
| ![An acid spitter firing at the player in The Echo Relay](media/gameplay/acid-spitter.png) | ![Flood Regent closing in on the Repeater in The Last Spillway](media/gameplay/flood-regent.png) |

The game contains stylized insect violence and gore.

<a name="desktop-installers"></a>

<h2><img src="media/readme/desktop-installers.svg" alt="Desktop installers" width="960"></h2>

| Platform | Getting started |
| --- | --- |
| **Windows** | Run `Aardvarkland-Anthill-Setup.exe` and choose an installation folder. Setup selects the right build for your PC. Supports Windows 7 SP1 and newer on `x86` and `x64`, and Windows 10 or newer on `ARM64`. |
| **Linux** | In your download folder, run `sh Aardvarkland-Anthill-Linux.sh`. It detects your CPU and installs a `.deb`, `.rpm` or per-user package. On x64 you can also open the [Debian/Ubuntu package](https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Anthill-Linux-x64.deb) or [Fedora/openSUSE package](https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Anthill-Linux-x64.rpm) directly. |
| **macOS** | Open `Aardvarkland-Anthill-Mac.dmg` and drag the game into `Applications`. One app supports Intel Macs running macOS 10.13+ and Apple Silicon running macOS 11+. |

**Linux requirements.** The game supports x86 with SSE2, x64, ARMv7 hard-float and ARM64 desktops with `glibc 2.31+`, X11 or XWayland, and ALSA. Pass `--uninstall` to the installer to remove the game.

**Mac first launch.** The app is ad-hoc signed. Gatekeeper may ask you to approve it on first launch. [Apple’s guide](https://support.apple.com/en-us/102445)

<a name="controls"></a>

<h2><img src="media/readme/controls.svg" alt="Controls" width="960"></h2>

Start with `New Campaign`. Use `WASD` to move and the mouse to aim. Hold the left mouse button to keep firing and press `Space` to use doors and levers. Switch between unlocked weapons with the mouse wheel or `1`–`4`. Press `Tab` to open the automap. While it is open, scroll up for a closer view around you or down for the whole level. Use the green, yellow, and red switches in order. At the marked `EXIT`, press `Space` to finish the map. Press `Space` on the results screen to continue. Customize the gameplay controls in `Keybinds`.

<a name="updates"></a>

<h2><img src="media/readme/updates.svg" alt="Updates" width="960"></h2>

- **Windows.** Launch the game from the desktop shortcut. The current launcher verifies signed updates and lets you choose `Update` or `Continue Without Update`.
- **Windows v0.1.6–v0.1.11.** These launchers can download the v0.1.19 game, but cannot replace themselves. To switch to the signed update channel, run the [current Windows installer](https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Aardvarkland-Anthill-Setup.exe) once and select your existing installation folder. This also refreshes the desktop shortcut.
- **Linux.** Run the latest installer again. **macOS.** Replace the app in `Applications` with the one from the latest disk image.

Your campaign, controls, and sound settings are stored separately from the game files. Older checkpoints still load, and the final exit saves your completed campaign and total time. [Release notes](CHANGELOG.md) · [All downloads](https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest)

<a name="feedback"></a>

<h2><img src="media/readme/feedback.svg" alt="Feedback" width="960"></h2>

[Report a bug or share feedback](https://github.com/MaxmilianBaron/Aardvarkland-Anthill/issues/new/choose). You can also choose `Feedback` from the main menu.

<a name="build-from-source"></a>

<h2><img src="media/readme/build-from-source.svg" alt="Build from source" width="960"></h2>

See [desktop build instructions](BUILDING.md) to compile the Rust game and launcher from this repository.

<a name="license"></a>

<h2><img src="media/readme/license.svg" alt="License" width="960"></h2>

The game, code, game assets and font are distributed under the
[proprietary Aardvarkland license](LICENSE.txt). Prior licenses remain
applicable to copies received under their respective terms.
