# rusty-mstsc

A lightweight Remote Desktop client written in Rust, with GUI support for Gateway Access Token authentication. It keeps a list of devices, saved credentials and RD gateways, and connects through the Windows RDP control (mstscax) or, for gateway access-token logon, the built-in `mstsc.exe`. This repository contains two versions:

- **Windows** (source in the repository root): wraps Microsoft's built-in RDP ActiveX control (`mstscax`), so it connects with the same protocol and features as the standard Remote Desktop Connection (`mstsc.exe`), in a single small executable with no installer.
- **macOS** (source in [`macos/`](macos/)): uses FreeRDP 3.16.0 with its SDL3 client, packaged as a `rusty-mstsc.app`.

rusty-mstsc is an independent project and is not affiliated with or endorsed by Microsoft.

## Features

- Device list with friendly names, favourites (heart icon), search, sorting by name, time or manual order
- Double-click to connect; multi-select connect; right-click menu
- Saved credentials and RD gateways, each with a last-modified time
- Per-device display, resource and experience settings (resolution, colour depth, multi-monitor, redirection, performance options)
- Credentials and gateway settings can be typed in for a single connection, or saved
- Session window with resize support and automatic reconnect option
- Optional update check against GitHub releases
- Updates: checks GitHub releases once at each launch and asks before installing. See [Windows updates](#windows-updates).

## Requirements

- Windows 10 or 11
- Rust toolchain (stable) with the MSVC target
- Remote Desktop client components (`mstsc.exe`, `mstscax.dll`) — included with Windows

## Downloads

Pre-built files are on the [Releases](https://github.com/pirate585/rusty-mstsc/releases) page:

- Windows: `rusty-mstsc.exe`
- macOS (Apple Silicon): `rusty-mstsc-<version>-macos-arm64.dmg` or `.zip`, each with a `.sha256` checksum file

## Build

```powershell
git clone https://github.com/pirate585/rusty-mstsc.git
cd rusty-mstsc
cargo build --release
```

The executable is written to `target\release\rusty-mstsc.exe`.

## Usage

Start the program and use the sidebar:

| Button | Shows |
|---|---|
| Favourites | Devices marked with the heart |
| Devices | All saved devices (the start page) |
| Credentials | Saved user names and passwords |
| Gateways | Saved RD gateway settings |

Click **New** to add a connection. Fill in the computer name and, if needed, a friendly name, credential and gateway. **Save** stores the device; **Connect** connects. Tick **Save this connection when connecting** to save the device at the same time as connecting. Press **Esc** to cancel editing.

### Command line

```
rusty-mstsc [file.rdp] [/v:host[:port]] [/f] [/admin]
```

| Argument | Meaning |
|---|---|
| `file.rdp` | Open the file and connect |
| `/v:host[:port]` | Connect to this host, using its saved settings if it is known |
| `/f` | Full screen |
| `/admin` | Connect to the administrative (console) session |

## Configuration

Settings are stored in `%APPDATA%\rusty-mstsc\config.txt`. Passwords and gateway access tokens are encrypted with Windows DPAPI for the current Windows user, so they cannot be read on another account or machine.

Optional keys:

| Key | Meaning |
|---|---|
| `update=owner/repo` | GitHub repository to check for updates (default: `pirate585/rusty-mstsc`). A full URL returning GitHub release JSON is also accepted. |
| `sign=<SHA-256 thumbprint>` | Certificate thumbprint used to sign temporary `.rdp` files with `rdpsign.exe`, so mstsc does not show the "unknown publisher" warning |

Do not edit the encrypted values by hand.

Logs are written to `%APPDATA%\rusty-mstsc\logs`, one file per day, and kept for 14 days. They include computer, user and gateway names, but never passwords or tokens.

## Updates

On start-up the app checks the configured repository for a newer release. If one is found, it shows the release notes and asks before downloading. The notes are the text of the GitHub release; if you skipped versions, their notes are shown too (up to 10 versions). Headings, lists and plain text are shown; pictures and tables are not. The release must contain an .exe asset and a .sha256 asset. Releases without them, such as macOS-only ones, are skipped, and so are their notes. If a release also has files for macOS, name the Windows checksum like the program: name.exe.sha256 or name.sha256. Downloads use HTTPS only. The file is checked against the SHA-256 value after the download and again before the app restarts.

**Limitation:** the checksum comes from the same release as the program, so it does not prove who published the build. Code signing is not yet verified.

## Security notes

- Passwords and gateway tokens are DPAPI-encrypted. Any program running as the same Windows user can still decrypt them.
- A gateway access token is passed to the RDP control encrypted with DPAPI.
- The default server-authentication setting is "Warn me".
- Drive redirection is off by default.
- A `.rdp` file cannot use a saved password unless its computer is already one of your devices with that credential, and it cannot turn off the server-authentication warning.
- A gateway user name and password are placed in Windows Credential Manager for the RDP control, and removed when you sign out of Windows.
- Windows DLLs are loaded from System32 only.
- Values written to `.rdp` and `config.txt` files have line breaks and separator characters removed.

## Known limitations

- The General tab layout (fixed rows, greyed-out unused fields) has not been tested on every Windows display scaling setting.
- Updates are not verified by code signature.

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

## Interface
- New design with dark and light mode (red accent). It follows the macOS setting until you pick a theme; your choice is then remembered. Settings > Appearance can set it back to "Same as macOS". The app draws its own top bar in place of the macOS title bar.
- Left panel: Quick Connect, Favorites, Devices, Credentials, Gateways, Settings.
- Quick Connect: start a session without saving it, or save it as a device. It keeps its own session settings.
- Device cards show name, address, credential, gateway, last connected, a live dot and a favorite star. Connect, Configure, Duplicate, Delete and "..." appear on hover.
- The device editor is a panel on the right. A new credential or gateway can be typed in it and is saved with the device.
- A dialog shows the progress of a new connection.
- Enter saves and Escape closes in every editor.
- Fonts: Inter and Lucide icons (licences in `assets/FONT-LICENSES.txt`).

## Devices
- Actions: Connect, Configure, Duplicate, Export, Favorite, Move up/down (Manual sort only), and Delete.
- Sorting by device name, last connected, or manual order, in ascending or descending order. The choice is saved.
- Multi-select: Cmd+A selects all, dragging draws a selection rectangle, a click adds or removes one device, Shift-click selects a range, and a click on empty space clears the selection.
- Selection bar with Connect Selected, Delete Selected, and Clear.
- Batch delete asks for confirmation. It removes device entries only; credentials and gateways are kept.
- Export of `.rdp` files. Exported files never include the password or gateway token.

## Sessions
- Live sessions window (the "N live" button in the top bar), showing each session's time open, with Disconnect per session and Disconnect all.
- Disconnect in a device's "•••" menu.
- When a connection fails or drops, a dialog says why in one sentence (name not found, no response, refused, wrong password, expired token, untrusted certificate, and so on) and whether the PC or the gateway is the cause. Buttons: Try again, Open log, Close. Sign-in errors have no Try again, so an account is not locked by repeated attempts.
- After a network failure the app checks the PC or gateway itself (name lookup and TCP port) to find the cause.
- Errors no longer appear in the bottom bar.
- Failed connections are reported at once instead of after a hidden 15 second wait (needs the new `build-app.sh`).
- Connect runs on Enter for the selection, or on the batch Connect button for several devices.
- Devices whose password is not saved are skipped in a batch connect and listed in the status message.

## Gateways
- "Bypass the gateway for local addresses" is off for new gateways unless you turn it on.
- New logon method "Saved credential", which uses an existing credential.

## Settings
- Settings (Cmd+,) holds the defaults for new devices: size, monitors, colour depth, audio, key combinations, redirected devices, auto-reconnect, and certificate policy. Existing devices are not changed.

## Logs
- Folder: `~/Library/Logs/rusty-mstsc`.
- One file per day, `rusty-mstsc-<date>.log`, for all PCs.
- Each session is one block between `SESSION <number>` and `END OF SESSION <number>`: app and macOS version, PC, user, gateway, options, FreeRDP's messages in time order, duration, exit code, network check, and the cause shown. Sessions that run at the same time do not mix.
- A session's block is added when it ends. Until then its messages are in the `active` folder.
- One-line events (start, connecting, ended, errors) carry the same session number.
- Logs older than 7 days are deleted when the app starts and at each connection.
- Passwords and tokens are not written.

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

## Storage and security
- Credentials and gateway passwords or tokens are stored in one macOS Keychain item.
- The config file (`config.txt`) and the logs are owner-only (0600). Neither holds passwords.
- Passwords are passed to FreeRDP through stdin, so they don't appear in the process list.
- Keychain migration from the older format. Saved credentials from the earlier version are kept. If the app can't read the Keychain, it won't overwrite the stored data.
- Updates are downloaded only from `github.com`. The version string is checked before it is used in a file name. Updates are verified with SHA-256 from the same release.
- Host names containing commas or spaces are rejected before connecting.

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
