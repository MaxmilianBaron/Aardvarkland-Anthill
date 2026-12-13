<h1><img src="media/anthill-readme-header.svg" alt="Aardvarkland: Anthill" width="960"></h1>

**You're an aardvark with a cigar, a long tongue, and an anthill full of trouble.**

[**Download for your device**](https://maxmilianbaron.github.io/Aardvarkland-Anthill/)

<a href="https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Aardvarkland-Anthill-Setup.exe"><img src="media/install-windows-amber.svg" alt="Windows installer" height="38"></a> <a href="https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Aardvarkland-Anthill-Linux.sh"><img src="media/installer-linux-amber.svg" alt="Linux installer" height="38"></a> <a href="https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Aardvarkland-Anthill-Mac.dmg"><img src="media/installer-mac-amber.svg" alt="macOS installer" height="38"></a>

A single-player retro FPS set beneath Libertaria. Elara has gone missing on a survey of Ancient Burrow. Pick up the Resonator in the first chamber, follow her signal through seven maps and take on the Flood Regent. Your health, armor and equipment carry over between maps.

[Gameplay](#gameplay) · [Desktop installers](#desktop-installers) · [Controls](#controls) · [Updates](#updates) · [Feedback](#feedback) · [Build from source](#build-from-source) · [License](#license)

<a name="gameplay"></a>

<h2><img src="media/readme/gameplay.svg" alt="Gameplay" width="960"></h2>

https://github.com/user-attachments/assets/ed7ad95b-d884-46de-bb90-f010af9a7f34

[What changed in v0.2.0](CHANGELOG.md#v020)

Build the Riveter at the amber press. Cool your first vest at just the right moment for a spare repair plate. Deep in Whispering Roots, a workbench tangled in vines holds the parts for the Repeater.

Elara’s Lost Survey is now the fourth stop on the main route. Use her instruments to track a signal, match the waves at The Echo Relay and meter out four litres in The Signal Vault. Each puzzle unlocks a different upgrade before the final fight.

| **The Amber Run** | **The Amber Workshop** |
| --- | --- |
| ![The first patrol comes through the amber colonnade](media/gameplay/first-patrol.png) | ![Stamping a batch of rivets at the press](media/gameplay/riveter-press.png) |
| **The Molting Works** | **Whispering Roots** |
| ![Molten metal pours into the foundry](media/gameplay/molting-works.png) | ![An amber coil and a bank of contacts on the overgrown workbench](media/gameplay/roots-workshop.png) |
| **Elara’s Lost Survey** | **The Echo Relay** |
| ![An ant charges past Elara’s telescope](media/gameplay/elara-observatory.png) | ![Tuning two waves on the transmitter](media/gameplay/echo-transmitter.png) |
| **The Signal Vault** | **The Last Spillway** |
| ![A pump valve between two measuring tanks](media/gameplay/vault-pumps.png) | ![The Flood Regent at the spillway](media/gameplay/flood-regent.png) |

The game contains stylized insect violence and gore.

<a name="desktop-installers"></a>

<h2><img src="media/readme/desktop-installers.svg" alt="Desktop installers" width="960"></h2>

| Platform | Getting started |
| --- | --- |
| **Windows** | Run `Aardvarkland-Anthill-Setup.exe` and choose an installation folder. Setup selects the right build for your PC. Supports Windows 7 SP1 and newer on `x86` and `x64`, and Windows 10 or newer on `ARM64`. |
| **Linux** | In your download folder, run `sh Aardvarkland-Anthill-Linux.sh`. It detects your CPU and installs a `.deb`, `.rpm` or per-user package. On x64 you can also open the [Debian/Ubuntu package](https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Anthill-Linux-x64.deb) or [Fedora/openSUSE package](https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Anthill-Linux-x64.rpm) directly. |
| **macOS** | Open `Aardvarkland-Anthill-Mac.dmg` and drag the game into `Applications`. One app supports Intel Macs running macOS 10.13+ and Apple Silicon running macOS 11+. |

**Linux requirements.** The game supports x86 with SSE2, x64, ARMv7 hard-float and ARM64 desktops with `glibc 2.31+`, X11 or XWayland, and ALSA. Portable installations need curl, OpenSSL, tar, gzip and system CA certificates for updates. Pass `--uninstall` to the installer to remove the game.

**Mac first launch.** The app is ad-hoc signed. Gatekeeper may ask you to approve it on first launch. [Apple’s guide](https://support.apple.com/en-us/102445)

<a name="controls"></a>

<h2><img src="media/readme/controls.svg" alt="Controls" width="960"></h2>

Start with `New Campaign`. Use `WASD` to move and the mouse to aim. Hold the left mouse button to keep firing and press `Space` to use doors, levers and workbenches. Switch between unlocked weapons with the mouse wheel or `1`–`4`. Press `Tab` to open the automap. While it is open, scroll up for a closer view around you or down for the whole level. Use the green, yellow, and red switches in order. At the marked `EXIT`, press `Space` to finish the map. Press `Space` on the results screen to continue. Customize the gameplay controls in `Keybinds`.

At a workshop, follow the work order and the controls on each instrument. Finish the Riveter and Repeater before you leave their maps. Supply rooms hold ammunition for them. For sharper distant edges, choose `Fine` scene detail in the options.

<a name="updates"></a>

<h2><img src="media/readme/updates.svg" alt="Updates" width="960"></h2>

- **Windows.** Launch the game from the desktop shortcut. The current launcher verifies signed updates and lets you choose `Update` or `Continue Without Update`.
- **Windows v0.1.6–v0.1.11.** These launchers can download the v0.1.19 game, but cannot replace themselves. To switch to the signed update channel, run the [current Windows installer](https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Aardvarkland-Anthill-Setup.exe) once and select your existing installation folder. This also refreshes the desktop shortcut.
- **Linux and macOS.** Starting with v0.2.1, Anthill checks for a signed update on launch. Choose `Update` to install it for your account or `Continue Without Update` to keep playing. You can also press `Esc` to skip the check. The game works offline.
- **Upgrading from v0.2.0 or earlier on Linux or Mac.** Run the current Linux installer once, or replace the Mac app in Applications from the latest disk image. The next update will appear in the game.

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
