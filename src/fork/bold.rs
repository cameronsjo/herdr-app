//! FORK(bold-color): bold text that has no color of its own is drawn in the
//! theme's `terminal_bold` color, as Ghostty's `bold-color` does. Set it in a
//! theme file's `colors` or in settings.json's `colors`
//! (`{"terminal_bold": "#dbbb6f"}`). Unset, bold keeps the terminal foreground.
//!
//! The color is kept here, not on `vt::Theme` (an upstream struct the fork
//! doesn't widen): `vt::theme()` refreshes it, and `Vt::read_cell` asks for it
//! only when a cell is bold and has no color of its own. Both run on the thread
//! that owns the settings, so a thread-local holds it.

use crate::vt::Rgb;
use std::cell::Cell;

/// The theme color key.
pub const KEY: &str = "terminal_bold";

thread_local! {
    static BOLD: Cell<Option<Rgb>> = const { Cell::new(None) };
}

/// Reads `terminal_bold` from the resolved theme. A missing or malformed value
/// leaves bold in the terminal foreground.
pub fn refresh(theme: &crate::settings::Theme) {
    BOLD.with(|b| b.set(theme.get(KEY).and_then(|v| parse(v))));
}

/// The color for a cell with no color of its own: the bold color when the cell
/// is bold and one is set, else the terminal foreground.
pub fn fg(bold: bool, default: Rgb) -> Rgb {
    if !bold {
        return default;
    }
    BOLD.with(|b| b.get()).unwrap_or(default)
}

/// `#rrggbb`, or `#rrggbbaa` with the alpha ignored (a terminal cell is opaque).
fn parse(v: &str) -> Option<Rgb> {
    let h = v.trim().strip_prefix('#')?;
    if !(h.len() == 6 || h.len() == 8) || !h.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some(Rgb(byte(0)?, byte(2)?, byte(4)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vt::Vt;

    fn theme_with(v: Option<&str>) -> crate::settings::Theme {
        v.map(|v| [(KEY.to_owned(), v.to_owned())].into_iter().collect()).unwrap_or_default()
    }

    #[test]
    fn parses_only_hex_colors() {
        assert_eq!(parse("#dbbb6f"), Some(Rgb(0xdb, 0xbb, 0x6f)));
        assert_eq!(parse(" #DBBB6Fcc "), Some(Rgb(0xdb, 0xbb, 0x6f)));
        for bad in ["dbbb6f", "#dbb", "#dbbb6", "#zzzzzz", "#dbbb6f0", "", "#ébbb6f"] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn only_bold_cells_take_the_color_and_unset_keeps_the_foreground() {
        let fg_default = Rgb(1, 2, 3);
        refresh(&theme_with(Some("#dbbb6f")));
        assert_eq!(fg(true, fg_default), Rgb(0xdb, 0xbb, 0x6f));
        assert_eq!(fg(false, fg_default), fg_default);
        refresh(&theme_with(None));
        assert_eq!(fg(true, fg_default), fg_default);
        refresh(&theme_with(Some("gold")));
        assert_eq!(fg(true, fg_default), fg_default);
    }

    #[test]
    fn a_frame_draws_uncolored_bold_in_the_bold_color() {
        let mut vt = Vt::new(8, 3);
        let gold = Rgb(0xdb, 0xbb, 0x6f);
        refresh(&theme_with(Some("#dbbb6f")));
        // Bold with no color, bold with its own color, and plain text.
        vt.write(b"\x1b[1mB\x1b[0m\r\n\x1b[1;38;2;10;20;30mC\x1b[0m\r\nP");
        let frame = vt.frame();
        assert_eq!(frame.rows[0][0].fg, gold);
        assert_eq!(frame.rows[1][0].fg, Rgb(10, 20, 30));
        assert_ne!(frame.rows[2][0].fg, gold);
        refresh(&theme_with(None));
    }
}
