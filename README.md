<p align="center"><img src="assets/logo.svg" alt="WGc logo" width="140"></p>

# WgcTUI

A terminal UI for managing WireGuard client tunnels on **Windows and Linux**.

`wgctui` shows your tunnels in a fast, keyboard-driven interface, lets you enable or disable
multiple tunnels at once, and displays live status, traffic, handshakes, and configuration details
without leaving the terminal.

Written in Rust with [ratatui](https://ratatui.rs).

## Features

- **Multiple tunnels at once.** Enable or disable any tunnel with `Enter`. Operations run on
  worker threads, so the interface stays responsive.
- **Live status.** See whether each tunnel is active, current download/upload rates, and a
  `waiting for handshake…` indicator until the first handshake completes.
- **Details panel.** Inspect status, address, listen port, public key, endpoint, traffic with
  sparklines, per-peer information, and the full tunnel configuration.
- **Keys stay hidden.** `PrivateKey` and `PresharedKey` values are replaced with `(hidden)` before
  they are shown.
- **Favorites.** Press `f` to pin/unpin tunnels. Favorites are shown at the top in their own
  section.
- **Fuzzy search.** Press `/` to search tunnel names as you type.
- **Configurable UI.** Update interval and animation/star settings are configurable from the
  built-in Options screen.
- **Optional GitHub star counter.** The only network access in the app, and it can be disabled.

## Platform support

| Platform | Tunnel source | Enable/disable | Privileges |
|---|---|---|---|
| Windows 10/11 | WireGuard for Windows app data (`Program Files\WireGuard\Data\Configurations`) | `wireguard.exe /installtunnelservice` and `/uninstalltunnelservice` | Administrator (UAC relaunch supported) |
| Linux | `/etc/wireguard/*.conf` | `wg-quick up/down` | root (`sudo` relaunch supported) |

## Windows

### Requirements

- Windows 10 or 11
- [WireGuard for Windows](https://www.wireguard.com/install/) installed
- Administrator privileges (to manage tunnel services)
- [Windows Terminal](https://aka.ms/terminal) recommended for best rendering
- `curl.exe` *(optional, included with Windows 10 1803+)* for the GitHub star counter

### Install

You can use a prebuilt `wgctui.exe` or build from source.

To install the `wgctui` command system-wide (adds it to the system `PATH`), run once from an
elevated context or allow the UAC prompt:

```bat
wgctui.exe install
```

You can also double-click `install.cmd`.

The installer copies the executable to:

```text
C:\Program Files\wgctui\wgctui.exe
```

Then open a **new** terminal and run:

```bat
wgctui
```

To remove it:

```bat
wgctui uninstall
```

`uninstall` removes the installed binary/PATH entry but keeps your settings in
`%ProgramData%\wgctui`.

### How Windows support works

- **Reads tunnels from the WireGuard app.** `wgctui` lists tunnels from the official WireGuard for
  Windows configuration store (`<name>.conf.dpapi`) and manages the same tunnel services the app
  uses. No manual export is required.
- **Mirrors the official app state.** Tunnels enabled/disabled from `wgctui` are reflected in the
  WireGuard app, and vice versa.
- **Reads encrypted inactive tunnel configs safely.** Inactive tunnel files are DPAPI-encrypted for
  SYSTEM. `wgctui` uses a short-lived SYSTEM helper (`wgctui sysdump ...`, scheduled task
  `wgctui-sysdump`, removed immediately after use) to decrypt and redact secrets, then stores only
  the redacted config in `%ProgramData%\wgctui\cache` (ACL restricted to Administrators/SYSTEM).
- **UAC relaunch.** If started without Administrator rights, `wgctui` relaunches itself with a UAC
  prompt (in a new console window). Start your terminal as Administrator to keep it in the same
  window.
- **Console glyph fallback.** Windows consoles/fonts may not render some Unicode symbols. On
  Windows, `wgctui` uses a safe glyph set by default. You can override with:
  - `WGCTUI_GLYPHS=unicode` (full Unicode/emoji look)
  - `WGCTUI_GLYPHS=noemoji` (only replace emoji star)
  - `WGCTUI_GLYPHS=safe` (maximum compatibility)

### Windows notes

- Tunnel names follow WireGuard for Windows rules: up to 32 characters from letters, digits, and
  `_ = + . -`.
- If the SYSTEM helper cannot read an inactive tunnel config, live status/details are still shown
  when the tunnel is active.

## Linux

### Requirements

- Linux
- `wireguard-tools` (`wg`, `wg-quick`)
- Root privileges (or run as a normal user and let `wgctui` relaunch via `sudo`)
- A terminal with true-color support
- Rust 1.78+ (only for building from source)

### Install (from source)

```sh
git clone https://github.com/fir3desert/WgcTUI.git
cd WgcTUI
cargo build --release
sudo install -m 755 target/release/wgctui /usr/local/bin/wgctui
```

Run:

```sh
wgctui
```

On Linux, tunnels are the `*.conf` files in `/etc/wireguard`. The filename (without `.conf`) is the
tunnel/interface name used by `wg-quick`.

## Usage

The screen is split into:

1. **Header**: app label, selected tunnel, active tunnel count, and optional GitHub star count.
2. **Tunnel list** (left): active/inactive state, rates, favorites section.
3. **Details panel** (right): status, traffic, peers, and configuration.
4. **Status bar** (bottom): current state and key hints.

Quitting `wgctui` does **not** change tunnel state.

### Key bindings

**Tunnel list**

| Key | Action |
|---|---|
| `↑` `↓` / `k` `j` | Move selection |
| `Tab` | Switch between Favorites and Others sections |
| `f` | Add/remove selected tunnel from favorites |
| `Enter` / `Space` | Enable/disable selected tunnel |
| `/` | Search tunnels by name |
| `g` / `Home` | Go to first tunnel in current section |
| `G` / `End` | Go to last tunnel in current section |
| `PgUp` / `PgDn` | Scroll details panel |
| `r` | Refresh now |
| `Esc` | Open menu |
| `q` / `Ctrl+C` | Quit |

**Search (`/`)**

| Key | Action |
|---|---|
| Type | Filter and jump to best match |
| `↓` / `Tab` / `Ctrl+N` | Next match |
| `↑` / `Shift+Tab` / `Ctrl+P` | Previous match |
| `Backspace` | Delete character |
| `Ctrl+U` / `Ctrl+W` | Clear query / delete last word |
| `Enter` | Keep selected tunnel |
| `Esc` | Cancel search |

**Menu / Options**

| Key | Action |
|---|---|
| `↑` `↓` / `k` `j` | Move |
| `←` `→` / `h` `l` / `Tab` | Switch tabs (Options) |
| `Enter` / `Space` | Activate / toggle |
| `+` / `-` | Adjust update interval |
| `Esc` / `q` | Back / close |

## Configuration

Settings are saved automatically when changed.

- **Linux:** `/etc/wgctui.conf`
- **Windows:** `%ProgramData%\wgctui\wgctui.conf`

Example:

```ini
# wgctui
update_ms = 1000
show_stars = on
header_animation = on
banner_animation = on
menu_animation = on
```

- `update_ms` is clamped to `100..20000`.
- Boolean values accept `on/off`, `true/false`, `yes/no`, `1/0`.
- Unknown/malformed lines are ignored.
- Legacy `animations = on|off` is still supported (sets all animation toggles).

## Files used

| Purpose | Linux | Windows |
|---|---|---|
| Tunnel definitions (read-only) | `/etc/wireguard/*.conf` | WireGuard app data (`Program Files\WireGuard\Data\Configurations`, `*.conf.dpapi`) |
| Settings | `/etc/wgctui.conf` | `%ProgramData%\wgctui\wgctui.conf` |
| Favorites | `/etc/wgctui-favorites.conf` | `%ProgramData%\wgctui\wgctui-favorites.conf` |
| Star cache | `/var/cache/wgctui/stars.txt` | `%ProgramData%\wgctui\cache\stars.txt` |
| Redacted config cache (Windows helper) | n/a | `%ProgramData%\wgctui\cache\*.conf` |

## GitHub stars

The header can show the repository star count (for example `★ 42`).

- Uses the public GitHub repository page first (not the REST API quota by default)
- Falls back to the API only if needed
- Caches successful results for 6 hours
- Backs off for 30 minutes after failures
- Runs in a background thread with a short timeout

Disable it in `Options -> General -> GitHub stars` or set `show_stars = off`.

## Development

```sh
cargo build --release
cargo test
```

Useful local check (renders screens to text):

```sh
cargo test dump_screens -- --ignored --nocapture
```

### Source layout

| File | Purpose |
|---|---|
| `src/main.rs` | App state, input handling, main loop |
| `src/ui.rs` | Main UI rendering |
| `src/menu.rs` | Menu / Options / Help screens |
| `src/wg.rs` | Tunnel discovery, status, enable/disable, privilege handling |
| `src/sysdump.rs` | Windows SYSTEM helper for decrypting/redacting WireGuard configs |
| `src/install.rs` | Windows install/uninstall (`PATH` + Program Files copy) |
| `src/glyphs.rs` | Windows glyph compatibility replacements |
| `src/config.rs` | Config load/save |
| `src/favorites.rs` | Favorites persistence |
| `src/finder.rs` | Fuzzy tunnel search |
| `src/stars.rs` | GitHub star counter/cache |
| `src/theme.rs` | Colors and styling |

## License

[MIT](LICENSE) © 2026 fir3desert
