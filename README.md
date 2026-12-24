# rusty-mstsc

A lightweight Remote Desktop client written in Rust, with GUI support for Gateway Access Token authentication. This repository contains two versions:

- **Windows** (source in the repository root): wraps Microsoft's built-in RDP ActiveX control (`mstscax`), so it connects with the same protocol and features as the standard Remote Desktop Connection (`mstsc.exe`), in a single small executable with no installer.
- **macOS** (source in [`macos/`](macos/)): uses FreeRDP 3.16.0 with its SDL3 client, packaged as a `rusty-mstsc.app`.

rusty-mstsc is an independent project and is not affiliated with or endorsed by Microsoft.

## Downloads

Pre-built files are on the [Releases](https://github.com/pirate585/rusty-mstsc/releases) page:

- Windows: `rusty-mstsc.exe`
- macOS (Apple Silicon): `rusty-mstsc-<version>-macos-arm64.dmg` or `.zip`, each with a `.sha256` checksum file

---

## Windows

### Features

- **Connection:** enter a computer name, user name and password, or pick from the last 15 servers.
- **Display:** choose a resolution from 640×480 up to 1920×1080, or full screen. Multi-monitor support and color depth (15, 16, 24 or 32 bit) are available.
- **Local resources:** audio playback location, Windows key handling, and redirection of printers, clipboard, drives and smart cards.
- **Performance:** connection-speed presets and individual toggles for desktop background, font smoothing, composition, window dragging, animations and visual styles. Persistent bitmap caching and automatic reconnect are included.
- **RD Gateway:** automatic detection, manual gateway settings, or no gateway. Gateway Access Token logons are supported.
- **Credentials:** optionally save credentials to Windows Credential Manager, in the same `TERMSRV/<host>` entry mstsc uses.
- **RDP files:** open and save `.rdp` files.
- **Updates:** checks GitHub releases once at each launch and asks before installing. See [Windows updates](#windows-updates).

### Requirements

- Windows 10 or later
- Rust toolchain with the MSVC target (`x86_64-pc-windows-msvc`)
- Visual Studio Build Tools (or Visual Studio) with the C++ workload, which provides the MSVC linker

### Build

```powershell
git clone https://github.com/pirate585/rusty-mstsc.git
cd rusty-mstsc
cargo build --release
```

The executable is written to `target\release\rusty-mstsc.exe`. The build embeds `app.manifest` so the interface uses Common Controls v6 visual styles.

### Usage

1. Run `rusty-mstsc.exe`.
2. Enter the computer name and, optionally, a user name and password on the **General** tab.
3. Adjust display, local resource, experience and advanced options on the other tabs. Use **Advanced → Settings…** to configure an RD Gateway.
4. Click **Connect**. The remote session opens in its own window. Closing it returns you to the main window.

Use **Save**, **Save As…** and **Open…** on the **General** tab to store or load settings as `.rdp` files.

If the RD Gateway uses an access token, the session is started by `mstsc.exe` instead, because `mstscax` does not support tokens. The token is not written to saved `.rdp` files and must be entered again each time.

### Configuration

Settings are stored in `%APPDATA%\rusty-mstsc\config.txt`. It is created automatically, and the file is updated when you connect or change gateway settings.

| Key | Purpose |
| --- | --- |
| `hist=server\|user\|gateway` | Recent connections, up to 15. |
| `gw=mode\|host\|logon\|bypass\|share\|token` | Last RD Gateway settings. The token is encrypted with DPAPI for the current Windows user. |
| `update=owner/repo` | GitHub repository to check for updates. Set to `off` to disable checks. A full URL that returns GitHub release JSON also works. |
| `sign=<SHA-256 thumbprint>` | Certificate used by `rdpsign.exe` to sign temporary `.rdp` files for token-mode launches. |

Saved passwords are encrypted with DPAPI and can only be read by the same Windows user on the same machine.

### Windows updates

On each launch, rusty-mstsc queries the latest release in `pirate585/rusty-mstsc` (or the repository set by `update=`). If the release is newer than the running version, it asks whether to download and install it. Nothing is downloaded without your confirmation.

A release is picked up when it:

- is not a draft or pre-release,
- has a tag such as `v0.2.0`,
- includes an `.exe` asset, and
- optionally includes a `.sha256` asset containing the SHA-256 hash of the `.exe`. If present, the download is verified against it before installation.

Installation replaces the running executable and restarts the app.

---

## macOS

The macOS version runs on Apple Silicon Macs. It uses the FreeRDP SDL3 client, so the remote desktop can fill the screen and change resolution with the window.

### Install

1. Download `rusty-mstsc-<version>-macos-arm64.dmg` from the Releases page.
2. Open the `.dmg` and drag `rusty-mstsc.app` into **Applications**.
3. The app is not yet notarized by Apple, so macOS blocks the first launch. Do one of the following:
   - Open **System Settings → Privacy & Security**, scroll to the message about `rusty-mstsc`, and click **Open Anyway**; or
   - Run this in Terminal:
     ```bash
     xattr -dr com.apple.quarantine /Applications/rusty-mstsc.app
     ```

**Minimum macOS version:** the app needs the macOS version shown in its `Info.plist` (`LSMinimumSystemVersion`) or newer. That value is set when the app is built, from the libraries it bundles. It is not 12.0 in general, so check the release notes for the version before installing on an older Mac.

To check the download, put the `.dmg` and its `.sha256` file in the same folder and run:

```bash
shasum -a 256 -c rusty-mstsc-<version>-macos-arm64.dmg.sha256
```

### Build from source

Requirements:

- Apple Silicon Mac
- The oldest macOS you want to support. Build on that version or an older one: the bundled libraries come from Homebrew, which builds them for the macOS version of the build machine, so the app will need that version or newer. The build prints the minimum it measured, and writes it to `LSMinimumSystemVersion`.
- Xcode Command Line Tools (`xcode-select --install`), which also provides `vtool`
- Rust toolchain (install from [rustup.rs](https://rustup.rs))
- `cmake`, `ninja` and `dylibbundler` (for example, `brew install cmake ninja dylibbundler`)
- Internet access, because the build downloads FreeRDP 3.16.0 from GitHub

```bash
cd macos
./build-app.sh
```

The first build compiles FreeRDP and takes a while; later builds are faster. The script writes the `.app`, a `.zip` and a `.dmg` with checksums to `macos/dist/`.

### Differences from the Windows version

- **Full screen:** the remote desktop fills the window and adjusts its resolution to match.
- **Passwords:** all saved passwords (for RDP hosts and the RD Gateway) are stored in one macOS Keychain item named `rusty-mstsc`, so you are asked for Keychain access once, not once per host. Older per-host items are moved into this item on first launch and then deleted.
- **Certificate prompts:** the prompt for an untrusted (for example, self-signed) server certificate is brought to the front of the app.
- **Files:**

  | File | Purpose |
  | --- | --- |
  | `~/Library/Application Support/rusty-mstsc/config.txt` | Settings. The app rewrites this file on connect, so close the app before editing it. |
  | `~/Library/Logs/rusty-mstsc/freerdp.log` | FreeRDP log. Overwritten on each connection. |

### macOS updates

On launch, the app reads the recent releases in `pirate585/rusty-mstsc` (up to 30). It skips drafts and pre-releases and picks the newest one that includes a macOS `.dmg` or `.zip`. It offers that release only if it is newer than the running version. Windows-only releases are ignored, so a newer Windows-only release does not hide an older macOS release.

Builds installed before this change check only the latest release. Those builds are not offered a macOS release while the newest release is Windows-only, so install the new build once to get the fuller check.

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| Cmd+N | New device (or credential or gateway on those tabs) |
| Cmd+F | Focus search |
| Cmd+, | Defaults for new devices |
| Cmd+A | Select all devices in the list |
| Delete / Backspace | Delete the selection (asks first) |
| Enter | Connect the selection |
| Escape | Clear the selection |
| Cmd-click / Shift-click | Toggle one / select a range |

### Known limitations

- Apple Silicon only.
- Older macOS versions than the build machine's are not supported, because of the bundled Homebrew libraries.
- Not notarized, so the first launch needs the steps in [Install](#install).
- The app is signed ad hoc. macOS may ask for Keychain access again after an update.
- The certificate prompt may need a click before it accepts keyboard input.

---

## Repository layout

```
rusty-mstsc/
├── README.md        this file
├── (Windows source) Cargo.toml, src/, app.manifest
└── macos/           macOS port: Cargo.toml, src/, build-app.sh
```

## Contributing

Issues and pull requests are welcome. Please keep changes focused, and test connection, update and build behavior on the platform you change (Windows or macOS) before submitting.

## License

GNU AFFERO GENERAL PUBLIC LICENSE
