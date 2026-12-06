<div align="center">
  <img src="assets/ClipPulse.png" width="116" height="116" alt="ClipPulse logo">
  <h1>ClipPulse</h1>
</div>

ClipPulse is a native macOS menu bar app for troubleshooting **Universal Clipboard** and searching your local clipboard history. The core is written in Rust 2024, and the interface uses AppKit. ClipPulse targets macOS 13 or later.

## Install and run

Published installers appear under [GitHub Releases](https://github.com/alimwb/ClipPulse/releases). To build the installer from source, follow the instructions in [Build and test](#build-and-test).

1. Open the downloaded DMG or `dist/ClipPulse.dmg` in Finder and drag **ClipPulse** into **Applications**.
2. Open **ClipPulse** from Applications. Its icon appears in the menu bar.
3. Click the icon or press `⌘⇧V` to open history. To quit, right-click or Control-click the icon and select **Quit ClipPulse**. This stops clipboard capture and releases the global shortcut.

If you're upgrading from a copy running in your project folder, quit that copy before opening the installed app. If you enabled **Launch at Login** from the old copy, toggle it off and back on in the installed app so it registers the new path.

Capture starts with the next clipboard change. If macOS prompts for clipboard access, you can manage that permission in System Settings.

- **Check** inspects Wi-Fi, Bluetooth, Handoff preferences, related processes, the firewall, and the local pasteboard. It also flags IPv4 tunnel routes that might interfere with Universal Clipboard.
- **Fix Handoff** enables Handoff preferences and restarts the relevant user processes. The report shows what changed, including process IDs before and after the repair.
- **Verify** waits up to 15 seconds for macOS to report a remote clipboard item. Copy a harmless word on your iPhone during the test.
- The **…** menu lets you pause capture, launch at login, or enable automatic pasting. Without Accessibility permission, ClipPulse copies the selected item to the clipboard so you can paste it with `⌘V`.

History supports text, links, code, colors, images, and file references. Search and filters appear above the list. Right-click a history item to format JSON, trim whitespace, decode URLs or Base64, edit before pasting, set an alias, or save an image.

| Shortcut | Action |
| --- | --- |
| `⌘⇧V` | Toggle the history panel |
| `↑` / `↓` | Move the selection |
| `Enter` / `⇧Enter` | Paste / paste as plain text |
| `⌘1` through `⌘9` | Paste one of the first nine items |
| `⌘P` / `⌘⌫` | Toggle pin / delete the selected item |
| `Tab` / `⇧Tab` | Select the next / previous filter |
| `Esc` | Close the panel |

## Preview

The panel follows the macOS light or dark appearance. These screenshots use sample clipboard items.

<p align="center">
  <img src="docs/images/panel-light.png" width="350" alt="ClipPulse in light appearance">
  <img src="docs/images/panel-dark.png" width="350" alt="ClipPulse in dark appearance">
</p>

## Command line

For a copy installed in Applications, run:

```sh
CLI=/Applications/ClipPulse.app/Contents/MacOS/clippulse
"$CLI" check
"$CLI" fix --dry-run
"$CLI" verify
"$CLI" history search "snippet"
"$CLI" history config
```

Run `"$CLI" --help` for the full command list. Use `watch` to capture clipboard history from Terminal. `fix --deep` requires administrator privileges and may briefly interrupt Wi-Fi and Bluetooth.

## Build and test

Install stable Rust with Edition 2024 support and the Apple command-line tools. If `xcrun` cannot find the macOS SDK, run `xcode-select --install`.

```sh
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline
./scripts/package.sh
```

The packaging script builds `dist/ClipPulse.app` for your Mac's architecture and verifies its local code signature. To build an app for both Apple Silicon and Intel, install both targets and select the Universal option:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./scripts/package.sh universal
```

Run `./scripts/package-dmg.sh` to build `dist/ClipPulse.dmg`, or use `./scripts/package-dmg.sh universal` for both architectures. These packages use an ad hoc signature and are intended for local use.

Run `./scripts/make-icon.sh` to regenerate the logo and Finder icon from the Swift drawing source.

| Path | Contents |
| --- | --- |
| `src/` | CLI, Handoff diagnostics and repair, search, and SQLite storage |
| `native/` | AppKit interface, NSPasteboard integration, and macOS APIs |
| `assets/` | PNG logo and Finder icon |
| `scripts/` | Icon generation and app packaging |
| `.github/workflows/` | Apple Silicon and Intel checks and Universal packaging |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Development and review guide |
| [Roadmap](docs/ROADMAP.md) | Proposed features and priorities |

## Privacy and limitations

ClipPulse stores data in `~/Library/Application Support/ClipPulse`. The SQLite database and PNG files use `0600` permissions. The directories use `0700`. By default, ClipPulse keeps up to 500 items and expires unpinned items after 30 days. Run `history config retention-days 0` to turn off expiration or `history config max-items 250` to change the item limit.

ClipPulse checks clipboard privacy markers and the frontmost app's identifier before reading content. It may miss sensitive copies that carry no marker. Use **Pause** before copying sensitive content. When launching from Terminal, you can provide additional excluded bundle identifiers as a comma-separated list in `CLIPPULSE_EXCLUDE`.

VPN diagnostics look for IPv4 tunnel indicators. ClipPulse uses the remote clipboard marker reported by macOS, which can come from more than one type of Apple device. To confirm a transfer from your iPhone, paste the copied word on your Mac.
