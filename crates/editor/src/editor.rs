//! A text with cursors. Follows VS Code 1.150.0's `src/vs/editor/common/cursor/cursor.ts` and
//! `src/vs/editor/contrib/cursorUndo/browser/cursorUndo.ts`. The other modules add the commands.

use buffer::{Position, Selection, TextBuffer, TextModel};

use crate::EditorOptions;
use crate::column_select::ColumnSelect;
use crate::cursor::Cursor;
use crate::cursors::Cursors;
use crate::edit::EditKind;
use crate::find::{FindModel, FindState};
use crate::guess::guess_indentation;
use crate::multi_cursor::Occurrences;

/// How many cursor positions [`Editor::cursor_undo`] remembers.
const CURSOR_UNDO_LIMIT: usize = 50;

/// A text, its cursors and its undo history, with VS Code's commands as methods.
#[derive(Debug)]
pub struct Editor {
    pub(crate) model: TextModel,
    pub(crate) cursors: Cursors,
    /// As the user set them.
    settings: EditorOptions,
    /// The same, with the indentation of the text.
    options: EditorOptions,
    /// Lines that Page Up and Page Down move.
    pub(crate) page_lines: usize,
    /// The rectangle being selected, until the cursors change in another way.
    pub(crate) column_select: Option<ColumnSelect>,
    /// Earlier cursors, the latest last. Empty after an edit.
    cursor_history: Vec<Vec<Cursor>>,
    pub(crate) last_edit: EditKind,
    /// Lines that got only whitespace from Enter or Tab. The next edit elsewhere removes it.
    pub(crate) auto_whitespace: Vec<usize>,
    pub(crate) occurrences: Option<Occurrences>,
    pub(crate) find: FindState,
    /// The matches, while the find widget is open.
    pub(crate) find_model: Option<FindModel>,
    /// Find is changing the text or the cursors itself.
    pub(crate) find_quiet: bool,
    /// Over this many characters, a change of the search waits. Smaller in tests.
    pub(crate) large_text: usize,
}

impl Editor {
    pub fn new(buffer: TextBuffer, options: EditorOptions) -> Self {
        Self {
            options: for_text(&options, &buffer),
            settings: options,
            model: TextModel::new(buffer),
            cursors: Cursors::new(),
            page_lines: 1,
            column_select: None,
            cursor_history: Vec::new(),
            last_edit: EditKind::Other,
            auto_whitespace: Vec::new(),
            occurrences: None,
            find: FindState::default(),
            find_model: None,
            find_quiet: false,
            large_text: crate::find::LARGE_TEXT,
        }
    }

    pub fn buffer(&self) -> &TextBuffer {
        self.model.buffer()
    }

    /// The settings in use. The indentation can be that of the text.
    pub fn options(&self) -> &EditorOptions {
        &self.options
    }

    /// Takes new settings. What was detected in the text stays, unless the user changed how to
    /// indent.
    pub fn set_options(&mut self, options: EditorOptions) {
        let indentation = |options: &EditorOptions| {
            (
                options.detect_indentation,
                options.tab_size,
                options.indent_size,
                options.insert_spaces,
            )
        };
        self.options = if indentation(&options) == indentation(&self.settings) {
            EditorOptions {
                tab_size: self.options.tab_size,
                indent_size: self.options.indent_size,
                insert_spaces: self.options.insert_spaces,
                ..options.clone()
            }
        } else {
            for_text(&options, self.buffer())
        };
        if options.find.loop_search != self.settings.find.loop_search {
            // As the find widget follows `editor.find.loop`.
            self.find.loop_search = options.find.loop_search;
        }
        self.settings = options;
    }

    /// Goes up with every change of the text.
    pub fn version(&self) -> u64 {
        self.model.version()
    }

    /// Like `version`, but undo and redo bring back the number the text had. The file has unsaved
    /// changes when this differs from its value at the last save.
    pub fn alternative_version(&self) -> u64 {
        self.model.alternative_version()
    }

    /// Undo stops here: edits before and after it are undone separately.
    pub fn push_undo_stop(&mut self) {
        self.model.push_undo_stop();
    }

    /// At least 1. A visible column can not be divided into stops of 0.
    pub(crate) fn tab_size(&self) -> usize {
        self.options.tab_size.max(1)
    }

    /// The width of one step of indentation, at least 1.
    pub(crate) fn indent_size(&self) -> usize {
        self.options.indent_size.unwrap_or(self.tab_size()).max(1)
    }

    /// Sets how many lines fit in the view. Page Up and Page Down move two fewer.
    pub fn set_view_lines(&mut self, lines: usize) {
        self.page_lines = lines.saturating_sub(2).max(1);
    }

    /// How many lines Page Up and Page Down move.
    pub fn page_lines(&self) -> usize {
        self.page_lines
    }

    /// What is selected, per cursor. The first is the primary cursor.
    pub fn selections(&self) -> Vec<Selection> {
        self.cursors.selections()
    }

    pub fn primary(&self) -> Selection {
        self.cursors.primary().selection()
    }

    /// Replaces all cursors. The first becomes the primary one.
    pub fn set_selections(&mut self, selections: &[Selection]) {
        let buffer = self.model.buffer();
        let cursors = selections
            .iter()
            .map(|selection| {
                Cursor::from_selection(Selection::new(
                    buffer.clamp_position(selection.anchor),
                    buffer.clamp_position(selection.head),
                ))
            })
            .collect();
        self.set_cursors(cursors);
    }

    /// Replaces the cursors without changing the text.
    pub(crate) fn set_cursors(&mut self, cursors: Vec<Cursor>) {
        let before = self.cursors.all().to_vec();
        self.cursors.set(cursors);
        self.column_select = None;
        self.last_edit = EditKind::Other;
        if self.cursors.all() != before {
            if self.cursor_history.len() == CURSOR_UNDO_LIMIT {
                self.cursor_history.remove(0);
            }
            self.cursor_history.push(before);
            self.find_cursors_moved();
        }
    }

    /// Replaces the cursors after an edit. The earlier ones belong to the old text.
    pub(crate) fn set_cursors_after_edit(&mut self, selections: &[Selection]) {
        self.cursors.set(
            selections
                .iter()
                .copied()
                .map(Cursor::from_selection)
                .collect(),
        );
        self.column_select = None;
        self.cursor_history.clear();
    }

    /// Replaces the cursors for a command: edits before and after it are undone separately.
    pub(crate) fn move_cursors_to(&mut self, cursors: Vec<Cursor>) {
        self.model.push_undo_stop();
        self.set_cursors(cursors);
    }

    /// `cursorUndo`: puts the cursors back where they were, as long as the text is the same.
    pub fn cursor_undo(&mut self) {
        if let Some(cursors) = self.cursor_history.pop() {
            self.cursors.set(cursors);
            self.column_select = None;
        }
    }

    /// `removeSecondaryCursors`
    pub fn remove_secondary_cursors(&mut self) {
        self.move_cursors_to(vec![self.cursors.primary()]);
    }

    /// `cancelSelection`
    pub fn cancel_selection(&mut self) {
        let head = self.cursors.primary().head;
        self.move_cursors_to(vec![Cursor::at(head)]);
    }

    /// `editor.action.selectAll`.
    pub fn select_all(&mut self) {
        let buffer = self.model.buffer();
        let last = buffer.line_count();
        let end = Position::new(last, buffer.line_max_column(last));
        let all = Selection::new(Position::new(1, 1), end);
        self.move_cursors_to(vec![Cursor::from_selection(all)]);
    }

    /// `expandLineSelection`: selects whole lines, and one more line every time.
    pub fn expand_line_selection(&mut self) {
        let buffer = self.model.buffer();
        let cursors = self
            .cursors
            .all()
            .iter()
            .map(|cursor| {
                let range = cursor.selection().range();
                let start = Position::new(range.start.line, 1);
                let end = line_end_or_next(buffer, range.end.line);
                Cursor::from_selection(Selection::new(start, end))
            })
            .collect();
        self.move_cursors_to(cursors);
    }
}

/// The settings for a text, with its own indentation where that can be told.
fn for_text(settings: &EditorOptions, buffer: &TextBuffer) -> EditorOptions {
    let mut options = settings.clone();
    if options.detect_indentation {
        (options.tab_size, options.insert_spaces) =
            guess_indentation(buffer, options.tab_size, options.insert_spaces);
        // As in VS Code, also when nothing was found.
        options.indent_size = None;
    }
    options
}

/// The start of the next line, or the end of the last line.
pub(crate) fn line_end_or_next(buffer: &TextBuffer, line: usize) -> Position {
    if line < buffer.line_count() {
        Position::new(line + 1, 1)
    } else {
        Position::new(line, buffer.line_max_column(line))
    }
}
