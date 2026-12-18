//! A line as it is drawn. Follows the character loop in VS Code 1.150.0's
//! `src/vs/editor/common/viewLayout/viewLineRenderer.ts`.

use std::fmt::Write;

use crate::columns::{byte_at, grapheme_start, is_full_width, next_grapheme};

/// `editor.stopRenderingLineAfter`.
pub const MAX_LINE_CHARS: usize = 10_000;

/// The text to draw for a line: tabs as spaces, control characters visible, and cut with `…` when
/// it is very long. The result has no line breaks or control characters.
pub fn display_text(line: &str, tab_size: usize) -> String {
    display_text_from(line, tab_size, 0)
}

/// `display_text` for text that starts at visible column `start`, such as a wrapped row: its tabs
/// reach the tab stops of the whole line.
pub fn display_text_from(line: &str, tab_size: usize, start: usize) -> String {
    let mut text = String::with_capacity(line.len());
    let mut visible = start;
    for (index, c) in line.chars().enumerate() {
        if index == MAX_LINE_CHARS {
            text.push('…');
            break;
        }
        visible += push_char(&mut text, c, visible, tab_size.max(1));
    }
    text
}

/// Adds a character as it is drawn. Returns how many cells wide it is.
fn push_char(text: &mut String, c: char, visible: usize, tab_size: usize) -> usize {
    match c {
        '\t' => {
            let width = tab_size - visible % tab_size;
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
        '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}'..='\u{200f}' | '\u{61c}' => {
            // Writing to a String cannot fail.
            let _ = write!(text, "[U+{:04X}]", c as u32);
            8
        }
        _ => {
            text.push(c);
            // VS Code also counts characters that take two UTF-16 units there.
            if c.len_utf16() == 2 || is_full_width(c) {
                2
            } else {
                1
            }
        }
    }
}

/// Where a column starts in the display text, in bytes. Columns that are cut off start at the `…`.
pub fn display_offset(line: &str, tab_size: usize, column: usize) -> usize {
    display_offset_from(line, tab_size, 0, column)
}

/// `display_offset` for text that starts at visible column `start`.
pub fn display_offset_from(line: &str, tab_size: usize, start: usize, column: usize) -> usize {
    let column = column.min(MAX_LINE_CHARS + 1);
    display_text_from(&line[..byte_at(line, column)], tab_size, start).len()
}

/// [`display_offset_from`] of every column at once, in one pass: the offset of column `n` is at
/// index `n - 1`. Columns that are cut off are not in it; they start where the last one does.
pub fn display_offsets_from(line: &str, tab_size: usize, start: usize) -> Vec<usize> {
    let mut offsets = Vec::with_capacity(line.len().min(MAX_LINE_CHARS) + 1);
    let mut text = String::with_capacity(line.len());
    let mut visible = start;
    for c in line.chars().take(MAX_LINE_CHARS) {
        offsets.push(text.len());
        visible += push_char(&mut text, c, visible, tab_size.max(1));
    }
    offsets.push(text.len());
    offsets
}

/// The columns before and after the character that is drawn at a byte of the display text. Behind
/// the text both are the end of the line.
pub fn display_columns(line: &str, tab_size: usize, offset: usize) -> (usize, usize) {
    display_columns_from(line, tab_size, 0, offset)
}

/// `display_columns` for text that starts at visible column `start`.
pub fn display_columns_from(
    line: &str,
    tab_size: usize,
    start: usize,
    offset: usize,
) -> (usize, usize) {
    let mut text = String::new();
    let (mut visible, mut column) = (start, 1);
    for c in line.chars().take(MAX_LINE_CHARS) {
        visible += push_char(&mut text, c, visible, tab_size.max(1));
        if text.len() > offset {
            let start = grapheme_start(line, column);
            return (start, next_grapheme(line, start));
        }
        column += 1;
    }
    (column, column)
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
    fn tabs_of_a_wrapped_row_reach_the_tab_stops_of_its_line() {
        // A row that starts at visible column 6 of its line, after 2 columns of indentation.
        assert_eq!(
            display_text_from("  \tx", 4, 6),
            "  \u{20}\u{20}\u{20}\u{20}x"
        );
        assert_eq!(display_text_from("  a\tx", 4, 6), "  a   x");
        assert_eq!(display_offset_from("  a\tx", 4, 6, 5), 6);
        assert_eq!(display_columns_from("  a\tx", 4, 6, 5), (4, 5));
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

    #[test]
    fn columns_and_offsets_in_the_display_text() {
        let line = "a\t\u{202e}é\u{301}x";
        assert_eq!(display_text(line, 4), "a   [U+202E]é\u{301}x");
        let offsets: Vec<usize> = (1..=7).map(|c| display_offset(line, 4, c)).collect();
        assert_eq!(offsets, [0, 1, 4, 12, 14, 16, 17]);
        for (offset, columns) in [
            (0, (1, 2)),
            (1, (2, 3)),
            (3, (2, 3)),
            (11, (3, 4)),
            (12, (4, 6)),
            (14, (4, 6)),
            (16, (6, 7)),
            (17, (7, 7)),
        ] {
            assert_eq!(display_columns(line, 4, offset), columns, "{offset}");
        }
    }

    #[test]
    fn all_offsets_at_once_are_the_offsets_of_each_column() {
        let line = "a\t\u{202e}é\u{301}\u{1b}漢\tx";
        for start in [0, 3] {
            let all = display_offsets_from(line, 4, start);
            let each: Vec<usize> = (1..=line.chars().count() + 1)
                .map(|column| display_offset_from(line, 4, start, column))
                .collect();
            assert_eq!(all, each, "from {start}");
        }
        let long = "x".repeat(10_005);
        let all = display_offsets_from(&long, 4, 0);
        assert_eq!(all.len(), 10_001);
        assert_eq!(all[10_000], display_offset_from(&long, 4, 0, 10_004));
    }

    #[test]
    fn columns_behind_the_cut_of_a_long_line() {
        let line = "x".repeat(10_005);
        assert_eq!(display_offset(&line, 4, 10_004), 10_000);
        assert_eq!(display_columns(&line, 4, 10_000), (10_001, 10_001));
    }
}
