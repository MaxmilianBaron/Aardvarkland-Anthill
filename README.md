<h1><img src="media/anthill-readme-header.svg" alt="Aardvarkland: Anthill" width="960"></h1>

**You're an aardvark with a cigar, a long tongue, and an anthill full of trouble.**

[**Download for your device**](https://maxmilianbaron.github.io/Aardvarkland-Anthill/)

<a href="https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Aardvarkland-Anthill-Setup.exe"><img src="media/install-windows-amber.svg" alt="Windows installer" height="38"></a> <a href="https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Aardvarkland-Anthill-Linux.sh"><img src="media/installer-linux-amber.svg" alt="Linux installer" height="38"></a> <a href="https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Aardvarkland-Anthill-Mac.dmg"><img src="media/installer-mac-amber.svg" alt="macOS installer" height="38"></a>


A single-player retro first-person shooter set beneath Aardvarkland. Fight through four campaign maps with your tongue, the Resonator and the pump-action Riveter. Hunt for hidden chambers and carry your gear into the next map.

## Desktop installers

| Platform | Getting started |
| --- | --- |
| **Windows** | Run `Aardvarkland-Anthill-Setup.exe` and choose an installation folder. Setup selects the right build for your PC. Supports Windows 7 SP1 and newer on `x86` and `x64`, and Windows 10 or newer on `ARM64`. |
| **Linux** | In your download folder, run `sh Aardvarkland-Anthill-Linux.sh`. It detects your CPU and installs a `.deb`, `.rpm` or per-user package. On x64 you can also open the [Debian/Ubuntu package](https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Anthill-Linux-x64.deb) or [Fedora/openSUSE package](https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Anthill-Linux-x64.rpm) directly. |
| **macOS** | Open `Aardvarkland-Anthill-Mac.dmg` and drag the game into `Applications`. One app supports Intel Macs running macOS 10.13+ and Apple Silicon running macOS 11+. |

Start with `New Campaign`. Use `WASD` to move, the mouse to aim, the left mouse button to fire, `Space` to open doors and `Tab` for the automap. You can change the controls in `Keybinds`.

**Linux requirements.** The game supports x86 with SSE2, x64, ARMv7 hard-float and ARM64 desktops with `glibc 2.31+`, X11 or XWayland, and ALSA. Pass `--uninstall` to the installer to remove the game.

**Mac first launch.** The app is ad-hoc signed. Gatekeeper may ask you to approve it on first launch. [Apple’s guide](https://support.apple.com/en-us/102445)

## Updates

- **Windows.** Launch the game from the desktop shortcut. The current launcher verifies signed updates and lets you choose `Update` or `Continue Without Update`.
- **Windows v0.1.6–v0.1.11.** These launchers can download the v0.1.19 game, but cannot replace themselves. To switch to the signed update channel, run the [current Windows installer](https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest/download/Aardvarkland-Anthill-Setup.exe) once and select your existing installation folder. This also refreshes the desktop shortcut.
- **Linux.** Run the latest installer again. **macOS.** Replace the app in `Applications` with the one from the latest disk image.

Your campaign, controls, and sound settings are stored separately from the game files. [All downloads](https://github.com/MaxmilianBaron/Aardvarkland-Anthill/releases/latest)

<a name="gameplay"></a>

<h2><img src="media/gameplay-heading.png" alt="Gameplay" width="224"></h2>

https://github.com/user-attachments/assets/51ef11a4-1ea4-4944-9e24-aa74e226b37c

The game contains stylized insect violence and gore.

| <img src="media/label-worker.png" alt="Resonator against a worker" width="437"> | <img src="media/label-warden.png" alt="Riveter against a Warden" width="404"> |
| --- | --- |
| ![Resonator aimed at a worker ant](media/v0.1.17-resonator-worker.jpg) | ![Riveter cycling beside an armored Warden](media/v0.1.17-riveter-warden.jpg) |
| <img src="media/label-guard.png" alt="Riveter against a guard" width="388"> | <img src="media/label-spitter.png" alt="Acid spitter in profile" width="388"> |
| ![Riveter cycling as a guard closes in](media/v0.1.17-riveter-guard.jpg) | ![An acid spitter launching a projectile](media/v0.1.17-acid-spitter.jpg) |

## Feedback

[Report a bug or share feedback](https://github.com/MaxmilianBaron/Aardvarkland-Anthill/issues/new/choose). You can also choose `Feedback` from the main menu.

## Build from source

See [desktop build instructions](BUILDING.md) to compile the Rust game and launcher from this repository.

## License

The game, code, game assets and font are distributed under the
[proprietary Aardvarkland license](LICENSE.txt). Prior licenses remain
applicable to copies received under their respective terms.
