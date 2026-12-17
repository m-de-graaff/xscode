//! Cut, copy and paste. Follows VS Code 1.150.0's `getPlainTextToCopy` in
//! `src/vs/editor/common/viewModel/viewModelImpl.ts`, `cut` in
//! `src/vs/editor/common/cursor/cursorDeleteOperations.ts` and `PasteOperation` in
//! `src/vs/editor/common/cursor/cursorTypeEditOperations.ts`.

use buffer::{Edit, Eol, Position, Range, Selection, normalize};

use crate::Editor;
use crate::edit::{After, Change, EditKind};

/// Copied text, and what is needed to paste it the way it was copied.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Clip {
    pub text: String,
    /// The text is the line of a single cursor without a selection. It is pasted above the line.
    pub whole_line: bool,
    /// What each cursor copied, if there were several.
    pub pieces: Vec<String>,
}

impl Clip {
    /// The part that does not fit in plain text, for the metadata of the system clipboard:
    /// `line`, or the length in bytes of each piece with LF, because the clipboard may change the
    /// line endings.
    pub fn metadata(&self) -> String {
        if self.whole_line {
            return "line".into();
        }
        let lengths: Vec<String> = self
            .pieces
            .iter()
            .map(|piece| piece.replace("\r\n", "\n").len().to_string())
            .collect();
        lengths.join(" ")
    }

    /// The reverse. Metadata that does not fit the text is ignored.
    pub fn from_clipboard(text: String, metadata: Option<&str>) -> Self {
        let metadata = metadata.unwrap_or_default();
        Self {
            whole_line: metadata == "line",
            pieces: pieces(&text, metadata).unwrap_or_default(),
            text,
        }
    }
}

fn pieces(text: &str, metadata: &str) -> Option<Vec<String>> {
    let text = text.replace("\r\n", "\n");
    let mut pieces = Vec::new();
    let mut rest = &*text;
    for length in metadata.split_whitespace() {
        if !pieces.is_empty() {
            rest = rest.strip_prefix('\n')?;
        }
        let length = length.parse().ok()?;
        pieces.push(rest.get(..length)?.to_owned());
        rest = &rest[length..];
    }
    rest.is_empty().then_some(pieces)
}

impl Editor {
    /// `editor.action.clipboardCopyAction`. `None` when there is nothing to copy.
    pub fn copy(&self) -> Option<Clip> {
        // Other Windows programs expect Windows line endings, whatever the file has.
        let eol = if cfg!(windows) {
            Eol::CrLf
        } else {
            self.buffer().eol()
        };
        let whole_lines = self.options().empty_selection_clipboard;
        let mut ranges: Vec<Range> = self.selections().iter().map(Selection::range).collect();
        ranges.sort_by_key(|range| (range.start, range.end));

        let mut pieces = Vec::new();
        let mut last_line = 0;
        for range in &ranges {
            let line = range.start.line;
            if !range.is_empty() {
                let text = self.buffer().text_in_range(*range);
                pieces.push(normalize(&text, eol).into_owned());
            } else if whole_lines && line != last_line {
                pieces.push(self.buffer().line(line).into_owned() + eol.as_str());
            }
            last_line = line;
        }
        if pieces.is_empty() {
            return None;
        }
        Some(Clip {
            text: pieces.join(eol.as_str()),
            whole_line: ranges.len() == 1 && ranges[0].is_empty(),
            pieces: if pieces.len() > 1 { pieces } else { Vec::new() },
        })
    }

    /// `editor.action.clipboardCutAction`
    pub fn cut(&mut self) -> Option<Clip> {
        let clip = self.copy()?;
        let selections = self.selections();
        let mut changes: Vec<Change> = selections.iter().map(|_| Change::none()).collect();
        let mut last_cut_line = None;
        for cursor in by_start(&selections) {
            let range = selections[cursor].range();
            let cut = if !range.is_empty() {
                range
            } else if self.options().empty_selection_clipboard {
                self.whole_line(range.start.line, last_cut_line)
            } else {
                continue;
            };
            last_cut_line = Some(cut.end.line);
            changes[cursor] = Change::replace(cut, "");
        }
        self.execute(EditKind::Other, (true, true), changes);
        Some(clip)
    }

    /// A line with one of the line breaks around it. `last_cut_line` is where the cut above it
    /// ends: that one may have taken the line break already.
    fn whole_line(&self, line: usize, last_cut_line: Option<usize>) -> Range {
        let buffer = self.buffer();
        let end = Position::new(line, buffer.line_max_column(line));
        if line < buffer.line_count() {
            Range::new(line, 1, line + 1, 1)
        } else if line > 1 && last_cut_line != Some(line) {
            let above = Position::new(line - 1, buffer.line_max_column(line - 1));
            Range::between(above, end)
        } else {
            Range::between(Position::new(line, 1), end)
        }
    }

    /// `editor.action.clipboardPasteAction`
    pub fn paste(&mut self, clip: &Clip) {
        let selections = self.selections();
        let changes = if let Some(pieces) = self.spread(clip, selections.len()) {
            let mut changes: Vec<Change> = selections.iter().map(|_| Change::none()).collect();
            for (cursor, piece) in by_start(&selections).into_iter().zip(pieces) {
                changes[cursor] = Change::replace(selections[cursor].range(), piece);
            }
            changes
        } else {
            let one_line = clip.text.find('\n') == clip.text.len().checked_sub(1);
            let mut above = clip.whole_line && one_line;
            let change = |selection: &Selection| {
                let range = selection.range();
                // From the first selection with text on, the line goes into the text.
                above &= range.is_empty();
                if !above {
                    return Change::replace(range, &*clip.text);
                }
                let start = Position::new(range.start.line, 1);
                Change {
                    edits: vec![Edit::new(Range::between(start, start), &*clip.text)],
                    after: After::KeepBehind,
                    auto_whitespace: false,
                }
            };
            selections.iter().map(change).collect()
        };
        self.execute(EditKind::Other, (true, true), changes);
    }

    /// The text for each cursor, from the top down, when there is a piece or a line for each.
    fn spread(&self, clip: &Clip, cursors: usize) -> Option<Vec<String>> {
        if cursors == 1 {
            return None;
        }
        if clip.pieces.len() == cursors {
            return Some(clip.pieces.clone());
        }
        if clip.whole_line || !self.options().spread_paste {
            return None;
        }
        let text = clip.text.replace("\r\n", "\n").replace('\r', "\n");
        let lines = text.strip_suffix('\n').unwrap_or(&text).split('\n');
        let lines: Vec<String> = lines.map(str::to_owned).collect();
        (lines.len() == cursors).then_some(lines)
    }
}

/// The places of the selections in the list, from the top of the text down.
fn by_start(selections: &[Selection]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..selections.len()).collect();
    order.sort_by_key(|index| selections[*index].range().start);
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_brings_the_pieces_back() {
        for (text, whole_line, pieces) in [
            ("line\r\n", true, vec![]),
            ("one", false, vec![]),
            ("a\nb\r\né", false, vec!["a\nb", "é"]),
        ] {
            let clip = Clip {
                text: text.into(),
                whole_line,
                pieces: pieces.into_iter().map(String::from).collect(),
            };
            let metadata = clip.metadata();
            assert_eq!(Clip::from_clipboard(text.into(), Some(&metadata)), clip);
        }
        for metadata in [None, Some(""), Some("1 1"), Some("9"), Some("text")] {
            let clip = Clip::from_clipboard("a\nbc".into(), metadata);
            assert!(!clip.whole_line && clip.pieces.is_empty(), "{metadata:?}");
        }
    }

    /// GPUI gives back text from the Windows clipboard with LF.
    #[test]
    fn pieces_survive_other_line_endings() {
        let clip = Clip {
            text: "one\r\n\r\ntwo\r\n".into(),
            whole_line: false,
            pieces: vec!["one\r\n".into(), "two\r\n".into()],
        };
        let read = Clip::from_clipboard("one\n\ntwo\n".into(), Some(&clip.metadata()));
        assert_eq!(read.pieces, ["one\n", "two\n"]);
    }
}
