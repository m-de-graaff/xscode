//! A line as it is drawn. Follows the character loop in VS Code 1.150.0's
//! `src/vs/editor/common/viewLayout/viewLineRenderer.ts`.

use std::fmt::Write;

/// `editor.stopRenderingLineAfter`.
pub const MAX_LINE_CHARS: usize = 10_000;

/// The text to draw for a line: tabs as spaces, control characters visible, and cut with `…` when
/// it is very long. The result has no line breaks or control characters.
pub fn display_text(line: &str, tab_size: usize) -> String {
    let tab_size = tab_size.max(1);
    let mut text = String::with_capacity(line.len());
    let mut column = 0;
    for (index, c) in line.chars().enumerate() {
        if index == MAX_LINE_CHARS {
            text.push('…');
            break;
        }
        column += match c {
            '\t' => {
                let width = tab_size - column % tab_size;
                text.extend(std::iter::repeat_n(' ', width));
                width
            }
            '\0'..='\u{1f}' => {
                // Unicode has a picture for each of these, in the same order.
                text.push(char::from_u32(0x2400 + c as u32).unwrap_or('\u{fffd}'));
                1
            }
            '\u{7f}' => {
                text.push('\u{2421}');
                1
            }
            '\u{85}' | '\u{2028}' | '\u{2029}' | '\u{feff}' => {
                text.push('\u{fffd}');
                1
            }
            '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
            | '\u{200e}'..='\u{200f}'
            | '\u{61c}' => {
                // Writing to a String cannot fail.
                let _ = write!(text, "[U+{:04X}]", c as u32);
                8
            }
            _ => {
                text.push(c);
                if is_wide(c) { 2 } else { 1 }
            }
        };
    }
    text
}

/// VS Code's `isFullWidthCharacter`, plus characters that take two UTF-16 units there.
fn is_wide(c: char) -> bool {
    c.len_utf16() == 2
        || matches!(
            c,
            '\u{2e80}'..='\u{d7af}'
                | '\u{f900}'..='\u{faff}'
                | '\u{ff01}'..='\u{ff5e}'
                | '\u{ffe0}'..='\u{ffe6}'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_reach_the_next_tab_stop() {
        assert_eq!(display_text("\tx", 4), "    x");
        assert_eq!(display_text("ab\tx", 4), "ab  x");
        assert_eq!(display_text("abcd\tx", 4), "abcd    x");
        assert_eq!(display_text("a\tx", 2), "a x");
    }

    #[test]
    fn wide_characters_count_as_two_columns_before_a_tab() {
        assert_eq!(display_text("漢\tx", 4), "漢  x");
        assert_eq!(display_text("📚\tx", 4), "📚  x");
    }

    #[test]
    fn control_characters_are_visible() {
        assert_eq!(
            display_text("a\0b\u{1b}\u{7f}", 4),
            "a\u{2400}b\u{241b}\u{2421}"
        );
        assert_eq!(display_text("a\u{2028}b\u{feff}", 4), "a\u{fffd}b\u{fffd}");
        // Text that hides what the code does by reversing its direction.
        assert_eq!(display_text("a\u{202e}b", 4), "a[U+202E]b");
    }

    #[test]
    fn a_very_long_line_is_cut() {
        assert_eq!(display_text(&"x".repeat(10_000), 4).chars().count(), 10_000);
        let cut = display_text(&"x".repeat(10_001), 4);
        assert_eq!(cut.chars().count(), 10_001);
        assert!(cut.ends_with("x…"));
    }
}
