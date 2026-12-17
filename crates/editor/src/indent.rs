//! Enter, Tab and Shift+Tab. Follows VS Code 1.150.0's
//! `src/vs/editor/common/cursor/cursorTypeEditOperations.ts` and
//! `src/vs/editor/common/commands/shiftCommand.ts`. Indenting by language comes with P17.

use buffer::{Edit, Range, Selection};

use crate::Editor;
use crate::columns::{next_stop, previous_stop, visible_column};
use crate::edit::{After, Change, EditKind};

impl Editor {
    /// Enter: a new line with the indentation of the current one.
    pub(crate) fn new_line(&mut self) {
        let change = |selection: Selection| {
            let range = selection.range();
            let line = self.buffer().line(range.start.line);
            let indentation: String = line
                .chars()
                .take(range.start.column - 1)
                .take_while(|c| is_blank(*c))
                .collect();
            Change {
                auto_whitespace: true,
                ..Change::replace(range, format!("\n{}", self.normalized(&indentation)))
            }
        };
        let changes = self.selections().into_iter().map(change).collect();
        self.execute(EditKind::Typing, (true, false), changes);
    }

    /// `tab`
    pub fn tab(&mut self) {
        let changes = self
            .selections()
            .into_iter()
            .map(|s| self.tab_at(s))
            .collect();
        self.execute(EditKind::Other, (true, true), changes);
    }

    /// `editor.action.indentLines`
    pub fn indent_lines(&mut self) {
        self.shift_all(true);
    }

    /// `outdent` and `editor.action.outdentLines`
    pub fn outdent(&mut self) {
        self.shift_all(false);
    }

    fn shift_all(&mut self, more: bool) {
        let changes = self
            .selections()
            .into_iter()
            .map(|s| self.shift(s, more))
            .collect();
        self.execute(EditKind::Other, (true, true), changes);
    }

    fn tab_at(&self, selection: Selection) -> Change {
        let range = selection.range();
        let line = self.buffer().line(range.start.line);
        let whole_line = Range::new(
            range.start.line,
            1,
            range.start.line,
            line.chars().count() + 1,
        );
        if range.is_empty() && line.chars().all(is_blank) {
            let indentation = self.indentation(1);
            if !line.starts_with(&indentation) {
                return Change {
                    auto_whitespace: true,
                    ..Change::replace(whole_line, indentation)
                };
            }
        }
        if range.start.line != range.end.line || (range == whole_line && !range.is_empty()) {
            return self.shift(selection, true);
        }
        // Up to the next tab stop.
        let text = if self.options().insert_spaces {
            let visible = visible_column(&line, range.start.column, self.tab_size());
            " ".repeat(next_stop(visible, self.indent_size()) - visible)
        } else {
            "\t".into()
        };
        Change {
            auto_whitespace: range.is_empty(),
            ..Change::replace(range, text)
        }
    }

    /// Indents the selected lines one step more, or less without `more`.
    fn shift(&self, selection: Selection, more: bool) -> Change {
        let range = selection.range();
        let first = range.start.line;
        // A line of which only the start is selected stays as it is.
        let last = if range.end.column == 1 && range.end.line > first {
            range.end.line - 1
        } else {
            range.end.line
        };
        let stops = self.options().use_tab_stops;
        let blank_line = self.buffer().first_non_whitespace_column(first).is_none();
        let empty_line = self.buffer().line_len(first) == 0;

        let mut change = Change::none();
        if range.is_empty()
            && (if stops {
                blank_line
            } else {
                more && empty_line
            })
        {
            change.after = After::End;
        }
        for line in first..=last {
            let text = self.buffer().line(line);
            let indentation = text.chars().take_while(|c| is_blank(*c)).count();
            let skip = if more {
                text.is_empty() && first != last
            } else {
                indentation == 0
            };
            if skip {
                continue;
            }
            let (end, new_text) = if stops {
                let visible = visible_column(&text, indentation + 1, self.tab_size());
                let stop = if more {
                    next_stop(visible, self.step())
                } else {
                    previous_stop(visible, self.step())
                };
                (indentation + 1, self.indentation(stop / self.step()))
            } else if more {
                (1, self.indentation(1))
            } else {
                // One tab, or as many spaces as a step is wide.
                let spaces = text
                    .chars()
                    .take(self.indent_size())
                    .take_while(|c| *c == ' ')
                    .count();
                let tab = text.chars().nth(spaces) == Some('\t') && spaces < self.indent_size();
                (spaces + usize::from(tab) + 1, String::new())
            };
            change
                .edits
                .push(Edit::new(Range::new(line, 1, line, end), new_text));
            let start_stays = (stops || more) && range.start.column <= end;
            if line == first && !range.is_empty() && start_stays {
                change.after = After::KeepStart;
            }
        }
        change
    }

    /// How wide the indentation of one step is drawn.
    fn step(&self) -> usize {
        if self.options().insert_spaces {
            self.indent_size()
        } else {
            self.tab_size()
        }
    }

    /// Indentation of this many steps, in tabs or spaces.
    fn indentation(&self, steps: usize) -> String {
        if self.options().insert_spaces {
            " ".repeat(steps * self.indent_size())
        } else {
            "\t".repeat(steps)
        }
    }

    /// Indentation of the same width in the tabs or spaces of the settings. As in VS Code, a tab
    /// counts as one step here.
    fn normalized(&self, indentation: &str) -> String {
        let visible = visible_column(indentation, usize::MAX, self.indent_size());
        if self.options().insert_spaces {
            return " ".repeat(visible);
        }
        let spaces = " ".repeat(visible % self.indent_size());
        self.indentation(visible / self.indent_size()) + &spaces
    }
}

pub(crate) fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\t')
}
