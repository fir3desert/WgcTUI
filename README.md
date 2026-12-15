<p align="center"><img src="assets/logo.svg" alt="WGc logo" width="140"></p>

# WgcTUI

A terminal UI for managing WireGuard client tunnels on **Linux**.

`wgctui` shows your tunnels in a fast, keyboard-driven interface, lets you enable or disable
multiple tunnels at once, and displays live status, traffic, handshakes, and configuration details
without leaving the terminal.

Written in Rust with [ratatui](https://ratatui.rs).

> Looking for the Windows version? Use the [`Windows` branch](https://github.com/fir3desert/WgcTUI/tree/Windows), which adds support for WireGuard for Windows (tunnel services, UAC relaunch, installer, and encrypted config handling).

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

## Requirements

- Linux
- `wireguard-tools` (`wg`, `wg-quick`)
- Root privileges (or run as a normal user and let `wgctui` relaunch via `sudo`)
- A terminal with true-color support
- `curl` *(optional)* for the GitHub star counter
- Rust 1.78+ *(only for building from source)*

Tunnels are the `*.conf` files in `/etc/wireguard`. The filename (without `.conf`) is the
tunnel/interface name used by `wg-quick`.

## Installation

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

To try it without installing:

```sh
cargo run --release
```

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

Settings are saved automatically to `/etc/wgctui.conf`.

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

| Path | Purpose |
|---|---|
| `/etc/wireguard/*.conf` | Tunnel definitions (read-only; never modified) |
| `/etc/wgctui.conf` | Saved options |
| `/etc/wgctui-favorites.conf` | Favorite tunnels, one name per line (`#` starts a comment) |
| `/var/cache/wgctui/stars.txt` | Cached GitHub star count and last attempt timestamp |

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
| `src/wg.rs` | Tunnel discovery, status, enable/disable, sudo relaunch |
| `src/config.rs` | Config load/save |
| `src/favorites.rs` | Favorites persistence |
| `src/finder.rs` | Fuzzy tunnel search |
| `src/stars.rs` | GitHub star counter/cache |
| `src/theme.rs` | Colors and styling |

## License

[MIT](LICENSE) © 2026 fir3desert
