# WgcTUI

A terminal UI for managing WireGuard client tunnels. List every `.conf` in `/etc/wireguard`, turn
any number of them on and off with one key, and watch live status, traffic and handshakes without
leaving the terminal.

Written in Rust with [ratatui](https://ratatui.rs). The binary is called `wgctui`.

## Features

- **Multiple tunnels at once.** Enable or disable any tunnel with `Enter`. Operations run on
  worker threads, so you can start several at the same time and the interface never blocks.
- **Live status.** Each tunnel shows whether it is active, its current download/upload rate, and
  `waiting for handshake…` until the first handshake completes.
- **Details panel.** For the selected tunnel: status, address, listen port, public key, endpoint,
  per-direction traffic with sparkline graphs, one block per peer (key, endpoint, allowed IPs,
  last handshake, transferred bytes, keepalive) and the full configuration.
- **Keys stay hidden.** `PrivateKey` and `PresharedKey` are always replaced by `(hidden)` before
  the configuration reaches the screen.
- **Favorites.** `f` adds or removes the selected tunnel from your favorites (as many as you
  like). They are shown on top, marked with a `⭐` left of the name, three at a time (the section
  scrolls for more), separated from the other tunnels by a horizontal line.
- **Fuzzy tunnel finder.** `/` searches tunnel names as you type, highlights the matching letters
  and jumps to the best match.
- **Esc menu with OPTIONS, HELP and QUIT**, an animated banner, and a runetui-style options
  screen with tabs.
- **Animations you can turn off.** Header, banner and menu animations are independent switches.
- **Configurable refresh rate**, like btop's `update_ms` (100–20000 ms, default 1000 ms).
- **Optional GitHub star counter** in the header's upper-right corner. This is the program's only
  network access and can be disabled.

## Requirements

| Requirement | Why |
|-------------|-----|
| Linux | Tunnel state is read from `/sys/class/net` and `wg`. |
| `wireguard-tools` | Provides `wg` (status) and `wg-quick` (enable/disable). |
| Root privileges | Needed to read `/etc/wireguard` and run `wg-quick`. If you start `wgctui` as a normal user it relaunches itself through `sudo`, which asks for the password before the interface opens. |
| `curl` *(optional)* | Only used for the GitHub star counter. Without it the header shows `★ —`. |
| A terminal with true-color support | The theme uses RGB colors. |
| Rust 1.78 or newer | Only to build from source (the lockfile uses format version 4). |

Tunnels are the `*.conf` files in `/etc/wireguard`. The file name (without `.conf`) is the tunnel
name and the interface name used by `wg-quick`.

## Installation

```sh
git clone https://github.com/fir3desert/WgcTUI.git
cd WgcTUI
cargo build --release
sudo install -m 755 target/release/wgctui /usr/local/bin/wgctui
```

Then run:

```sh
wgctui
```

To try it without installing, run `cargo run --release` from the repository.

## Usage

The screen has four parts:

1. **Header** (one row). The animated `WGC TUI` label, the selected tunnel (`› name`), the number
   of active tunnels (`2/5 active`) and, at the far right, the GitHub star count.
2. **Tunnel list** (left column). `●` marks an active tunnel, `○` an inactive one. Active tunnels
   show their current `↓` / `↑` rates. With favorites, the list is split in two sections:
   favorites in the upper 20% and all other tunnels below, each scrolling on its own. Every row has
   the same height, and the number at the top is the count of tunnels in the section you are in.
   With no favorites, the whole list is used.
3. **Details panel** (right). Sections `STATUS`, `TRAFFIC`, `PEER n` and `CONFIGURATION` for the
   selected tunnel. Scroll it with `PgUp` / `PgDn`.
4. **Status bar** (bottom). A badge (`TUNNELS`, `WORKING`, `OK`, `ERROR` or `SEARCH`), the latest
   message and the key hints. Hints are dropped from right to left when the terminal is narrow.

The `Last handshake` value is green when it is under 3 minutes old, yellow when older and red
when the peer has never completed a handshake.

Quitting `wgctui` does **not** change tunnel state: whatever was up stays up.

### Keys

**Tunnel list**

| Key | Action |
|-----|--------|
| `↑` `↓` / `k` `j` | Move within the current section (wraps around) |
| `Tab` | Switch between favorites and the other tunnels (returns to the last tunnel used there) |
| `f` | Add or remove the selected tunnel from the favorites |
| `g` / `Home` | First tunnel of the current section |
| `G` / `End` | Last tunnel of the current section |
| `Enter` / `Space` | Enable or disable the selected tunnel |
| `/` | Search tunnels by name |
| `PgUp` / `PgDn` | Scroll the details panel |
| `r` | Refresh now |
| `Esc` | Open the menu |
| `q` / `Ctrl+C` | Quit |

**Search (`/`)**

| Key | Action |
|-----|--------|
| *type* | Filter and jump to the best match |
| `↓` / `Tab` / `Ctrl+N` | Next match |
| `↑` / `Shift+Tab` / `Ctrl+P` | Previous match |
| `Backspace` | Delete a character |
| `Ctrl+U` / `Ctrl+W` | Clear the query / delete the last word |
| `Enter` | Keep the selected tunnel |
| `Esc` | Cancel |

The search matches **tunnel names only**, not the contents of `.conf` files. It is fuzzy: the
typed letters must appear in order in the name, and matches score higher when letters are
consecutive or start a word (after `_`, `-`, `.` or a capital letter). The status bar shows the
match counter (`1/3`, or `no matches`).

**Menu (`Esc`)**

| Key | Action |
|-----|--------|
| `↑` `↓` / `k` `j` | Move between `OPTIONS`, `HELP` and `QUIT` (`OPTIONS` is selected first) |
| `Enter` / `Space` | Open the selected entry |
| `Esc` | Close the menu |
| `q` | Quit |

The large banner needs 26 terminal rows; smaller terminals get a compact menu.

**OPTIONS**

| Key | Action |
|-----|--------|
| `↑` `↓` / `k` `j` | Move between settings |
| `←` `→` / `h` `l` / `Tab` / `Shift+Tab` | Switch tabs |
| `Enter` / `Space` | Toggle the setting |
| `+` / `-` | Change the update interval |
| `Esc` / `q` | Back |

## Options

Options are saved to `/etc/wgctui.conf` as soon as you change them.

**General**

| Setting | Description |
|---------|-------------|
| `Update interval` | How often WireGuard status, traffic and graph data are read. Default **1000 ms**, range **100–20000 ms**. Press `+` / `-` (or `Enter` first, then `+` / `-`) to change it in steps of 100 ms up to 1000 ms and 500 ms above that. `Enter` or `Esc` finishes adjusting. |
| `GitHub stars` | Show or hide the star count in the header. When hidden, `wgctui` makes no network requests at all. |

**Animations** (three independent switches)

| Setting | What it animates | When OFF |
|---------|------------------|----------|
| `Header animation` | The upper-left label: one light sweep, then a wave that travels from the left to the right edge over the red gradient and starts again from the left, forever. | Static ` wgctui ` label on a red background. |
| `Banner animation` | The large banner in the Esc menu. | The finished banner, without animation. |
| `Menu animation` | The menu entrance (background dims and the menu fades in). | The menu appears immediately. |

The `WORKING` spinners are not controlled by these switches.

## Configuration

`/etc/wgctui.conf` is created on the first change. Defaults:

```ini
# wgctui
update_ms = 1000
show_stars = on
header_animation = on
banner_animation = on
menu_animation = on
```

- Boolean values accept `on` / `off`, `true` / `false`, `yes` / `no` and `1` / `0`.
- `update_ms` is clamped to 100–20000.
- The parser is tolerant: malformed lines, unknown keys and unrecognized values are ignored, and
  missing settings keep their defaults.
- The legacy key `animations = on|off` still works. It sets all three animations, and any
  animation key that comes after it overrides it.

### Files used

| Path | Purpose |
|------|---------|
| `/etc/wireguard/*.conf` | Tunnel definitions (read-only; never modified). |
| `/etc/wgctui.conf` | Saved options. |
| `/etc/wgctui-favorites.conf` | Favorite tunnels, one name per line (`#` starts a comment). Written when you press `f`. |
| `/var/cache/wgctui/stars.txt` | Cached star count and the time of the last attempt. |

## Favorites

Press `f` on a tunnel to mark it as a favorite, and again to remove it. You can have any number.
Favorites are saved immediately to `/etc/wgctui-favorites.conf`:

```
# wgctui favorites (one tunnel per line)
home
work
```

Names that no longer match a `.conf` are ignored (they stay in the file), duplicates are dropped, and blank lines and
`#` comments are skipped. The `⭐` marker is an emoji that takes two terminal cells, so it is a bit
bigger than the header's `★`. If your font does not have it, change `FAV_STAR` (and
`FAV_STAR_WIDTH` if the new symbol has a different width) in `src/theme.rs`, for example to `"✪"`.

## GitHub stars

The header can show the star count of [fir3desert/WgcTUI](https://github.com/fir3desert/WgcTUI),
for example `★ 42`. While loading it shows `★ …`, if it cannot be retrieved it shows `★ —`, and
counts above one thousand are abbreviated (`★ 1.2k`). In very narrow terminals the stars are the
first thing dropped from the header.

How it works, and why it will not exhaust your GitHub rate limit:

- The count is read **from the repository's public web page**, not from the REST API, so it does
  not use the API quota (unauthenticated clients get only 60 API requests per hour per IP address,
  shared with every other tool on that address). The API is used only as a last resort if the
  page cannot be read.
- A successful result is cached for **6 hours**. While the cache is fresh, no request is made.
- After a failed attempt, `wgctui` waits **30 minutes** before trying again, so opening the
  program repeatedly never turns into a retry loop. The last known value stays on screen.
- The request runs on a background thread using the system `curl`, with a 6-second timeout, and
  never blocks the interface.

This is the only network access in the program. Turn it off in `OPTIONS → General → GitHub stars`
or set `show_stars = off`.

## Performance

The render loop runs fast only while a visible animation is active: about 60 fps for the header's
initial sweep, the open banner and the menu entrance, and about 30 fps for the header's repeating
wave. The `WORKING` spinner uses about 12 fps. With all animations off, the loop falls back to
one frame every 100 ms.

WireGuard data is read on a worker thread at the configured `update_ms`. Reads never pile up: if
one is still running, the next is not requested until it finishes (or 5 seconds pass).

## Development

```sh
cargo build --release   # binary: target/release/wgctui
cargo test              # config, key handling, loop cadence, search and screens (TestBackend)

# Dump the rendered screens to text for inspection:
cargo test dump_screens -- --ignored --nocapture
```

Source layout:

| File | Contents |
|------|----------|
| `src/main.rs` | App state, key handling, main loop, refresh scheduling. |
| `src/wg.rs` | Reading `.conf` files and `wg show all dump`, `wg-quick up/down`, root re-launch. |
| `src/ui.rs` | Header, tunnel list, details panel and status bar. |
| `src/menu.rs` | Esc menu, banner, OPTIONS and HELP screens, animations. |
| `src/finder.rs` | Fuzzy tunnel search. |
| `src/favorites.rs` | Favorite tunnels and their file. |
| `src/config.rs` | Loading and saving `/etc/wgctui.conf`. |
| `src/stars.rs` | GitHub star counter, cache and backoff. |
| `src/theme.rs` | Color palette and styling helpers, including the favorite marker `FAV_STAR`. |

## License

[MIT](LICENSE) © 2026 fir3desert
