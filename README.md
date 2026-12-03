# Aardvarkland: Anthill Demo

[**Download for your device**](https://maxmilianbaron.github.io/Aardvarkland-Anthill-Demo/)

<a href="https://github.com/MaxmilianBaron/Aardvarkland-Anthill-Demo/releases/latest/download/Aardvarkland-Anthill-Setup.exe"><img src="media/install-windows.svg" alt="Windows installer" height="38"></a> <a href="https://github.com/MaxmilianBaron/Aardvarkland-Anthill-Demo/releases/latest/download/Aardvarkland-Anthill-Linux.sh"><img src="media/install-linux.svg" alt="Linux installer" height="38"></a> <a href="https://github.com/MaxmilianBaron/Aardvarkland-Anthill-Demo/releases/latest/download/Aardvarkland-Anthill-Mac.dmg"><img src="media/install-mac.svg" alt="macOS installer" height="38"></a>

**You're an aardvark with a cigar, a long tongue, and an anthill full of trouble.**

A single-player retro FPS set in the tunnels beneath Aardvarkland. Play four campaign maps, hunt for secrets, and carry your gear between levels.

| Platform | Installation |
| --- | --- |
| **Windows 7 SP1, 8, 8.1, 10 and 11** | Run Windows setup. It detects your system and downloads the matching x86, x64 or ARM64 build. Choose the installation folder and launch from the desktop shortcut. ARM64 requires Windows 10 or newer. |
| **Linux** | From your download folder run `sh Aardvarkland-Anthill-Linux.sh`. It checks your CPU and selects a DEB, RPM or per-user archive. DEB and RPM installations use your package manager to resolve dependencies. |
| **macOS** | Open the DMG and drag **Aardvarkland Anthill** to **Applications**. The same app runs natively on Intel Macs (macOS 10.13+) and Apple Silicon (macOS 11+). |

On Windows the launcher verifies signed updates and offers **Update** or **Continue Without Update**. Uninstall from Installed apps, Control Panel or setup. If a legacy PC cannot reach GitHub over TLS, transfer the matching offline setup from the [release downloads](https://github.com/MaxmilianBaron/Aardvarkland-Anthill-Demo/releases/latest).

On a typical 64-bit Intel or AMD Linux PC you can also open the [Ubuntu/Debian package](https://github.com/MaxmilianBaron/Aardvarkland-Anthill-Demo/releases/latest/download/Anthill-Linux-x64.deb) or the [Fedora/openSUSE package](https://github.com/MaxmilianBaron/Aardvarkland-Anthill-Demo/releases/latest/download/Anthill-Linux-x64.rpm) directly.

Linux packages support x86 (SSE2), x64, ARMv7 hard-float and ARM64 desktops with glibc 2.31+, X11 or XWayland, and ALSA. Run the latest installer again to update, or use `--uninstall` to remove the game. On Mac, replace the app to update or move it to Trash to uninstall. Campaign saves live outside the installed game on all three systems. The Mac build is ad-hoc signed. Gatekeeper may ask for approval on first launch. [Apple’s guide to opening downloaded apps](https://support.apple.com/en-us/102445)

<a name="gameplay"></a>

<h2><img src="media/gameplay-heading.png" alt="Gameplay" width="224"></h2>

https://github.com/user-attachments/assets/51ef11a4-1ea4-4944-9e24-aa74e226b37c

This demo contains stylized insect violence and gore.

| <img src="media/label-worker.png" alt="Resonator against a worker" width="437"> | <img src="media/label-warden.png" alt="Riveter against a Warden" width="404"> |
| --- | --- |
| ![Resonator aimed at a worker ant](media/v0.1.17-resonator-worker.jpg) | ![Riveter cycling beside an armored Warden](media/v0.1.17-riveter-warden.jpg) |
| <img src="media/label-guard.png" alt="Riveter against a guard" width="388"> | <img src="media/label-spitter.png" alt="Acid spitter in profile" width="388"> |
| ![Riveter cycling as a guard closes in](media/v0.1.17-riveter-guard.jpg) | ![An acid spitter launching a projectile](media/v0.1.17-acid-spitter.jpg) |

## Feedback

[Report a bug or share feedback](https://github.com/MaxmilianBaron/Aardvarkland-Anthill-Demo/issues/new/choose). You can also open the form from the main menu.

## Build from source

See [desktop build instructions](BUILDING.md) to compile the Rust game and launcher from this repository.

## License

The current demo, code, game assets and font are distributed under the
[proprietary Aardvarkland license](LICENSE.txt). Prior licenses remain
applicable to copies received under their respective terms.
