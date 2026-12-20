# rusty-mstsc

A lightweight Windows Remote Desktop client written in Rust with additional GUI support for Gateway Access Token authentication. It wraps Microsoft's built-in RDP ActiveX control (`mstscax`), so it connects with the same protocol and features as the standard Remote Desktop Connection (`mstsc.exe`), in a single small executable with no installer.

rusty-mstsc is an independent project and is not affiliated with or endorsed by Microsoft.

## Features

- **Connection:** enter a computer name, user name and password, or pick from the last 15 servers.
- **Display:** choose a resolution from 640×480 up to 1920×1080, or full screen. Multi-monitor support and color depth (15, 16, 24 or 32 bit) are available.
- **Local resources:** audio playback location, Windows key handling, and redirection of printers, clipboard, drives and smart cards.
- **Performance:** connection-speed presets and individual toggles for desktop background, font smoothing, composition, window dragging, animations and visual styles. Persistent bitmap caching and automatic reconnect are included.
- **RD Gateway:** automatic detection, manual gateway settings, or no gateway. Gateway Access Token logons are supported.
- **Credentials:** optionally save credentials to Windows Credential Manager, in the same `TERMSRV/<host>` entry mstsc uses.
- **RDP files:** open and save `.rdp` files.
- **Updates:** checks GitHub releases once at each launch and asks before installing. See [Updates](#updates).

## Requirements

- Windows 10 or later
- Rust toolchain with the MSVC target (`x86_64-pc-windows-msvc`)
- Visual Studio Build Tools (or Visual Studio) with the C++ workload, which provides the MSVC linker

## Build

```powershell
git clone https://github.com/pirate585/rusty-mstsc.git
cd rusty-mstsc
cargo build --release
```

The executable is written to `target\release\rusty-mstsc.exe`. The build embeds `app.manifest` so the interface uses Common Controls v6 visual styles.

## Usage

1. Run `rusty-mstsc.exe`.
2. Enter the computer name and, optionally, a user name and password on the **General** tab.
3. Adjust display, local resource, experience and advanced options on the other tabs. Use **Advanced → Settings…** to configure an RD Gateway.
4. Click **Connect**. The remote session opens in its own window. Closing it returns you to the main window.

Use **Save**, **Save As…** and **Open…** on the **General** tab to store or load settings as `.rdp` files.

If the RD Gateway uses an access token, the session is started by `mstsc.exe` instead, because `mstscax` does not support tokens. The token is not written to saved `.rdp` files and must be entered again each time.

## Configuration

Settings are stored in `%APPDATA%\rusty-mstsc\config.txt`. It is created automatically, and the file is updated when you connect or change gateway settings.

| Key | Purpose |
| --- | --- |
| `hist=server\|user\|gateway` | Recent connections, up to 15. |
| `gw=mode\|host\|logon\|bypass\|share\|token` | Last RD Gateway settings. The token is encrypted with DPAPI for the current Windows user. |
| `update=owner/repo` | GitHub repository to check for updates. Set to `off` to disable checks. A full URL that returns GitHub release JSON also works. |
| `sign=<SHA-256 thumbprint>` | Certificate used by `rdpsign.exe` to sign temporary `.rdp` files for token-mode launches. |

Saved passwords are encrypted with DPAPI and can only be read by the same Windows user on the same machine.

## Updates

On each launch, rusty-mstsc queries the latest release in `pirate585/rusty-mstsc` (or the repository set by `update=`). If the release is newer than the running version, it asks whether to download and install it. Nothing is downloaded without your confirmation.

A release is picked up when it:

- is not a draft or pre-release,
- has a tag such as `v0.2.0`,
- includes an `.exe` asset, and
- optionally includes a `.sha256` asset containing the SHA-256 hash of the `.exe`. If present, the download is verified against it before installation.

Installation replaces the running executable and restarts the app.

## Contributing

Issues and pull requests are welcome. Please keep changes focused, and test connection, update and build behavior on Windows before submitting.

## License

<!-- Add the project's license here. -->
