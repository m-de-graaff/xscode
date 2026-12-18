//! The syntax tree of the text, for its colors. The editor keeps the tree up to date with every
//! edit; parsing runs where the caller wants it, on a [`ParseJob`].

use std::ops::Range;

use buffer::AppliedEdit;
use syntax::{Language, ParseJob, Parsed, Span, Syntax};

use crate::Editor;

impl Editor {
    /// Colors the text as `language`, or not at all. Not for text too large to color, as in VS
    /// Code (`isTooLargeForTokenization`).
    pub fn set_language(&mut self, language: Option<Language>) {
        let colored = language.filter(|_| crate::view_lines::can_wrap(self.buffer()));
        self.syntax = colored.map(Syntax::new);
        // The ranges come from the tree now, or from the indentation.
        self.folding_options_changed();
    }

    /// The language the text is colored as.
    pub fn language(&self) -> Option<Language> {
        self.syntax.as_ref().map(Syntax::language)
    }

    /// A parse of the text as it is now, if the tree needs one and none is running. Hand the
    /// result to [`Editor::parsed`].
    pub fn parse_job(&mut self) -> Option<ParseJob> {
        let buffer = self.model.buffer();
        self.syntax.as_mut()?.parse_job(buffer)
    }

    /// Takes the tree of a finished parse.
    pub fn parsed(&mut self, parsed: Parsed) {
        if let Some(syntax) = &mut self.syntax {
            syntax.parsed(parsed);
        }
    }

    /// Whether the tree matches the text.
    pub fn is_parsed(&self) -> bool {
        self.syntax.as_ref().is_some_and(Syntax::is_parsed)
    }

    /// The colors of `lines` (from 1, the end not included), one list per line. Empty without a
    /// language, and before the first parse.
    pub fn syntax_highlights(&self, lines: Range<usize>) -> Vec<Vec<Span>> {
        match &self.syntax {
            Some(syntax) => syntax.highlights(self.buffer(), lines),
            None => vec![Vec::new(); lines.len()],
        }
    }

    /// The text changed by `edits`.
    pub(crate) fn syntax_edited(&mut self, edits: &[AppliedEdit]) {
        if let Some(syntax) = &mut self.syntax {
            let changes: Vec<_> = edits.iter().map(|edit| edit.change.clone()).collect();
            syntax.edited(self.model.buffer(), &changes);
        }
    }

    /// The text changed everywhere: its line endings.
    pub(crate) fn syntax_reset(&mut self) {
        if let Some(syntax) = &mut self.syntax {
            syntax.reset();
        }
    }
}
