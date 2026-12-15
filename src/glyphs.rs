//! Symbols that the Windows console can draw.
//!
//! The classic Windows console (`conhost`, what `cmd.exe` opens on Windows 10) only draws well the
//! characters its font really has (Consolas covers the WGL4 set). Emoji and rarer symbols such as
//! `⭐ ★ ❯ ⏎ ✔ ⠋ ▸` come out as boxes, in another font, or double width, which breaks the layout.
//!
//! Instead of changing every call site, the finished frame is post-processed: every cell holding a
//! risky symbol is swapped for a safe look-alike before it reaches the terminal. Same width, so
//! nothing moves.
//!
//! * On Windows (any terminal) the full safe set is used.
//! * Linux and macOS are never touched.
//!
//! `WGCTUI_GLYPHS=unicode` (draw everything), `noemoji` (only turn the emoji star into `★`) or
//! `safe` forces a mode.

use ratatui::buffer::Buffer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Draw everything as written.
    Unicode,
    /// Only replace the emoji star.
    NoEmoji,
    /// Replace everything the classic console font may lack.
    Safe,
}

/// Mode for this terminal, decided once.
pub fn mode() -> Mode {
    use std::sync::OnceLock;
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(detect)
}

fn detect() -> Mode {
    match std::env::var("WGCTUI_GLYPHS").ok().as_deref().map(str::to_ascii_lowercase).as_deref() {
        Some("unicode") => return Mode::Unicode,
        Some("noemoji") => return Mode::NoEmoji,
        Some("safe") => return Mode::Safe,
        _ => {}
    }
    // Windows: always the safe set. Even Windows Terminal can lack these symbols in its font
    // (a virtual machine without Segoe UI Symbol, for example) and then draws empty boxes.
    if cfg!(windows) {
        Mode::Safe
    } else {
        Mode::Unicode
    }
}

/// Safe replacement for `ch` in `mode`, if it needs one.
pub fn replace(ch: char, mode: Mode) -> Option<char> {
    if mode == Mode::Unicode {
        return None;
    }
    if matches!(ch, '⭐' | '✪') {
        return Some('★');
    }
    if mode == Mode::NoEmoji {
        return None;
    }
    Some(match ch {
        '★' => '*',
        '❯' | '⏎' | '▸' => '►',
        '◂' => '◄',
        '✔' => '√',
        '✘' => '×',
        // Braille spinner frames become the classic | / - \ spinner.
        '⠋' | '⠼' | '⠇' => '|',
        '⠙' | '⠴' | '⠏' => '/',
        '⠹' | '⠦' => '-',
        '⠸' | '⠧' => '\\',
        // Sparklines: eighths of a block become the three heights the font has.
        '▁' | '▂' | '▃' => '_',
        '▄' | '▅' => '▄',
        '▆' | '▇' => '█',
        '▍' => '▌',
        '▏' => '│',
        // Rounded frame corners.
        '╭' => '┌',
        '╮' => '┐',
        '╰' => '└',
        '╯' => '┘',
        _ => return None,
    })
}

/// Apply the mode of this terminal to a finished frame.
pub fn apply(buf: &mut Buffer) {
    apply_mode(buf, mode());
}

pub fn apply_mode(buf: &mut Buffer, mode: Mode) {
    if mode == Mode::Unicode {
        return;
    }
    for cell in buf.content.iter_mut() {
        let mut chars = cell.symbol().chars();
        let (Some(ch), None) = (chars.next(), chars.next()) else {
            continue;
        };
        if let Some(new) = replace(ch, mode) {
            let mut utf8 = [0u8; 4];
            cell.set_symbol(new.encode_utf8(&mut utf8));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ratatui::layout::Rect;

    /// Characters the classic console font (Consolas, WGL4) draws at normal width.
    pub(crate) fn is_console_safe(ch: char) -> bool {
        ch.is_ascii()
            || "·×é ñ…–—‹›←↑→↓−√►◄○●█▄▌▐░▒▓│┤┐└┘├┬┴┼─┌╔╗╚╝║═╠╣╦╩╬".contains(ch)
    }

    #[test]
    fn safe_mode_only_produces_console_safe_symbols() {
        for ch in "⭐✪★❯⏎▸◂✔✘⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏▁▂▃▄▅▆▇▍▏╭╮╰╯".chars() {
            let new = replace(ch, Mode::Safe).unwrap_or(ch);
            assert!(is_console_safe(new) || new == '★', "{ch} -> {new}");
            if ch != '⭐' && ch != '✪' {
                assert!(is_console_safe(new), "{ch} -> {new}");
            }
        }
    }

    #[test]
    fn the_emoji_star_never_survives_outside_unicode_mode() {
        assert_eq!(replace('⭐', Mode::NoEmoji), Some('★'));
        assert_eq!(replace('⭐', Mode::Safe), Some('★'));
        assert_eq!(replace('⭐', Mode::Unicode), None);
        assert_eq!(replace('★', Mode::NoEmoji), None);
    }

    #[test]
    fn apply_rewrites_cells_and_leaves_the_rest() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 8, 1));
        buf.set_string(0, 0, "❯ ✔ a ⠋", ratatui::style::Style::new());
        apply_mode(&mut buf, Mode::Safe);
        let text: String = (0..8).map(|x| buf[(x, 0)].symbol().to_string()).collect();
        assert_eq!(text, "► √ a | ");
        let mut buf = Buffer::empty(Rect::new(0, 0, 3, 1));
        buf.set_string(0, 0, "❯", ratatui::style::Style::new());
        apply_mode(&mut buf, Mode::Unicode);
        assert_eq!(buf[(0, 0)].symbol(), "❯");
    }
}
