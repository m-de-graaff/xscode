//! Columns of a line. A column counts chars and starts at 1. A visible column is how many cells
//! lie before a place when tabs and wide characters are drawn, and starts at 0. Follows VS Code
//! 1.150.0's `src/vs/editor/common/core/cursorColumns.ts` and the grapheme functions of
//! `src/vs/base/common/strings.ts`.

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

/// The byte offset of a column. Past the end of the line it is the end.
pub(crate) fn byte_at(line: &str, column: usize) -> usize {
    let index = column.saturating_sub(1);
    if line.is_ascii() {
        return index.min(line.len());
    }
    line.char_indices()
        .nth(index)
        .map_or(line.len(), |(byte, _)| byte)
}

/// The column of a byte offset that lies between two chars.
pub(crate) fn column_at(line: &str, byte: usize) -> usize {
    line[..byte].chars().count() + 1
}

/// The column after the grapheme (what a reader sees as one character) at `column`.
pub(crate) fn next_grapheme(line: &str, column: usize) -> usize {
    let mut cursor = GraphemeCursor::new(byte_at(line, column), line.len(), true);
    // Only fails when the text comes in parts, and here the whole line is there.
    let byte = cursor.next_boundary(line, 0).ok().flatten();
    column_at(line, byte.unwrap_or(line.len()))
}

/// The column before the grapheme that ends at `column`.
pub(crate) fn previous_grapheme(line: &str, column: usize) -> usize {
    let mut cursor = GraphemeCursor::new(byte_at(line, column), line.len(), true);
    let byte = cursor.prev_boundary(line, 0).ok().flatten();
    column_at(line, byte.unwrap_or(0))
}

/// `column`, or the start of the grapheme it lies in.
pub(crate) fn grapheme_start(line: &str, column: usize) -> usize {
    let byte = byte_at(line, column);
    let mut cursor = GraphemeCursor::new(byte, line.len(), true);
    if cursor.is_boundary(line, 0).unwrap_or(true) {
        return column_at(line, byte);
    }
    previous_grapheme(line, column)
}

/// Where Backspace stops: one code point back, except in an emoji, which goes whole with its
/// skin tone, or one person at a time from a family.
pub(crate) fn after_delete_left(line: &str, column: usize) -> usize {
    let before: Vec<char> = line[..byte_at(line, column)].chars().collect();
    let mut at = before.len();
    while at > 0 && is_emoji_suffix(before[at - 1]) {
        at -= 1;
    }
    if at == 0 || !is_emoji(before[at - 1]) {
        return before.len().max(1);
    }
    at -= 1;
    if at > 0 && before[at - 1] == '\u{200d}' {
        at -= 1;
    }
    at + 1
}

/// Skin tones, and the two characters that turn the one before them into an emoji.
fn is_emoji_suffix(c: char) -> bool {
    matches!(c, '\u{1f3fb}'..='\u{1f3ff}' | '\u{fe0f}' | '\u{20e3}')
}

/// VS Code's `isEmojiImprecise`.
fn is_emoji(c: char) -> bool {
    matches!(c,
        '\u{1f1e6}'..='\u{1f1ff}'
        | '\u{231a}' | '\u{231b}' | '\u{23f0}' | '\u{23f3}'
        | '\u{2600}'..='\u{27bf}'
        | '\u{2b50}' | '\u{2b55}'
        | '\u{1f300}'..='\u{1f64f}'
        | '\u{1f680}'..='\u{1f6fc}'
        | '\u{1f7e0}'..='\u{1f7f0}'
        | '\u{1f900}'..='\u{1f9ff}'
        | '\u{1fa70}'..='\u{1faf6}')
}

/// VS Code's `isFullWidthCharacter`.
pub(crate) fn is_full_width(c: char) -> bool {
    matches!(
        c,
        '\u{2e80}'..='\u{d7af}'
            | '\u{f900}'..='\u{faff}'
            | '\u{ff01}'..='\u{ff5e}'
            | '\u{ffe0}'..='\u{ffe6}'
    )
}

/// The next tab stop after a visible column.
pub(crate) fn next_stop(visible: usize, size: usize) -> usize {
    visible + size - visible % size
}

/// The last tab stop before a visible column.
pub(crate) fn previous_stop(visible: usize, size: usize) -> usize {
    let before = visible.saturating_sub(1);
    before - before % size
}

fn after_grapheme(grapheme: &str, visible: usize, tab_size: usize) -> usize {
    match grapheme.chars().next() {
        Some('\t') => next_stop(visible, tab_size),
        Some(c) if is_full_width(c) || is_emoji(c) => visible + 2,
        _ => visible + 1,
    }
}

/// The visible column of a column.
pub(crate) fn visible_column(line: &str, column: usize, tab_size: usize) -> usize {
    line[..byte_at(line, column)]
        .graphemes(true)
        .fold(0, |visible, grapheme| {
            after_grapheme(grapheme, visible, tab_size)
        })
}

/// The column nearest to a visible column.
pub(crate) fn column_at_visible(line: &str, visible: usize, tab_size: usize) -> usize {
    if visible == 0 {
        return 1;
    }
    let (mut before_visible, mut before) = (0, 1);
    for grapheme in line.graphemes(true) {
        let after_visible = after_grapheme(grapheme, before_visible, tab_size);
        let after = before + grapheme.chars().count();
        if after_visible >= visible {
            let nearer_after = after_visible - visible < visible - before_visible;
            return if nearer_after { after } else { before };
        }
        (before_visible, before) = (after_visible, after);
    }
    before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grapheme_is_one_step() {
        // A letter with a combining tilde, an emoji family, and a plain letter.
        let line = "a\u{303}👨\u{200d}👩x";
        assert_eq!(next_grapheme(line, 1), 3);
        assert_eq!(next_grapheme(line, 3), 6);
        assert_eq!(next_grapheme(line, 6), 7);
        assert_eq!(next_grapheme(line, 7), 7, "the end of the line");
        assert_eq!(previous_grapheme(line, 7), 6);
        assert_eq!(previous_grapheme(line, 6), 3);
        assert_eq!(previous_grapheme(line, 3), 1);
        assert_eq!(previous_grapheme(line, 1), 1);
    }

    #[test]
    fn visible_columns_count_tabs_and_wide_characters() {
        // The table in cursorColumns.ts, with a wide character behind it.
        let line = "\tx\ty漢z";
        let visible: Vec<usize> = (1..=7).map(|c| visible_column(line, c, 4)).collect();
        assert_eq!(visible, [0, 4, 5, 8, 9, 11, 12]);
        assert_eq!(visible_column(line, 99, 4), 12);
        for (visible, column) in [
            (0, 1),
            (2, 1),
            (3, 2),
            (4, 2),
            (6, 3),
            (7, 4),
            (10, 5),
            (99, 7),
        ] {
            assert_eq!(column_at_visible(line, visible, 4), column, "{visible}");
        }
    }

    #[test]
    fn tab_stops() {
        assert_eq!(
            [next_stop(0, 4), next_stop(3, 4), next_stop(4, 4)],
            [4, 4, 8]
        );
    }
    #[test]
    fn the_tab_stop_before() {
        let previous = [0, 1, 4, 5].map(|visible| previous_stop(visible, 4));
        assert_eq!(previous, [0, 0, 0, 4]);
    }

    #[test]
    fn backspace_takes_a_code_point_or_an_emoji() {
        assert_eq!(after_delete_left("a\u{303}", 3), 2, "only the tilde");
        assert_eq!(after_delete_left("a👶🏾", 4), 2, "with its skin tone");
        assert_eq!(after_delete_left("👨\u{200d}👩", 4), 2, "one person");
        assert_eq!(after_delete_left("x", 1), 1);
    }
}
