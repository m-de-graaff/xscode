//! A text with cursors. Follows VS Code 1.150.0's `src/vs/editor/common/cursor/cursor.ts` and
//! `src/vs/editor/contrib/cursorUndo/browser/cursorUndo.ts`. The other modules add the commands.

use buffer::{Position, Selection, TextBuffer, TextModel};
use syntax::Syntax;

use crate::EditorOptions;
use crate::bracket_pairs::BracketState;
use crate::column_select::ColumnSelect;
use crate::cursor::Cursor;
use crate::cursors::Cursors;
use crate::edit::EditKind;
use crate::find::{FindModel, FindState};
use crate::folding::Folding;
use crate::guess::guess_indentation;
use crate::multi_cursor::Occurrences;
use crate::options::{WordWrap, WrappingStrategy};
use crate::shared::{Link, ModelOp};
use crate::sticky::Sticky;
use crate::view_lines::{Affinity, ViewLines, ViewPosition, ViewRow};
use crate::wrap::{CharWidths, WrapOptions};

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
    /// The rows the lines are drawn in.
    pub(crate) view: ViewLines,
    /// Word wrap as Alt+Z set it for this editor, over `editor.wordWrap`.
    word_wrap_override: Option<WordWrap>,
    /// Over this many characters, a change of the search waits. Smaller in tests.
    pub(crate) large_text: usize,
    /// The syntax tree, for the colors.
    pub(crate) syntax: Option<Syntax>,
    /// The foldable ranges, and which are folded.
    pub(crate) folding: Folding,
    /// The bracket pairs, from the syntax tree.
    pub(crate) brackets: BracketState,
    /// The scopes whose first lines stick at the top.
    pub(crate) sticky: Sticky,
    /// The log of changes this editor shares with others on the same text.
    pub(crate) link: Option<Link>,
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
            view: ViewLines::default(),
            word_wrap_override: None,
            large_text: crate::find::LARGE_TEXT,
            syntax: None,
            folding: Folding::default(),
            brackets: BracketState::default(),
            sticky: Sticky::default(),
            link: None,
        }
        .with_folding()
    }

    /// A new editor with this text, its undo history, these options and these cursors, on its own.
    pub(crate) fn duplicate(&self) -> Editor {
        let mut copy = Editor::new(self.buffer().clone(), self.settings.clone());
        copy.model = self.model.clone();
        copy.options = self.options.clone();
        copy.word_wrap_override = self.word_wrap_override;
        copy.set_cursors_after_edit(&self.selections());
        copy
    }

    fn with_folding(mut self) -> Self {
        self.folding_options_changed();
        self.sticky_reset();
        self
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
        let tab_size = self.options.tab_size;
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
        let folding = |options: &EditorOptions| {
            (
                options.folding,
                options.folding_strategy,
                options.folding_maximum_regions,
            )
        };
        let refold = folding(&options) != folding(&self.settings);
        let sticky = |options: &EditorOptions| {
            let sticky = options.sticky_scroll;
            (
                sticky.enabled,
                sticky.default_model,
                options.folding_maximum_regions,
            )
        };
        let restick = sticky(&options) != sticky(&self.settings);
        if options.find.loop_search != self.settings.find.loop_search {
            // As the find widget follows `editor.find.loop`.
            self.find.loop_search = options.find.loop_search;
        }
        self.settings = options;
        if refold {
            self.folding_options_changed();
        }
        if restick {
            self.sticky_reset();
        }
        self.tab_size_changed(tab_size);
    }

    /// The settings as configured, before the text's own indentation.
    pub fn settings(&self) -> &EditorOptions {
        &self.settings
    }

    /// `model.updateOptions` of the indentation pickers: a tab size for this text, and with
    /// `insert_spaces` also whether to indent with spaces, one tab wide. It lasts until the
    /// settings for indentation change.
    pub fn set_indentation(&mut self, tab_size: usize, insert_spaces: Option<bool>) {
        let before = self.options.tab_size;
        self.options.tab_size = tab_size;
        if let Some(insert_spaces) = insert_spaces {
            self.options.indent_size = Some(tab_size);
            self.options.insert_spaces = insert_spaces;
        }
        self.tab_size_changed(before);
    }

    /// `editor.action.detectIndentation`: the indentation of the text, the settings where it
    /// tells nothing.
    pub fn detect_indentation(&mut self) {
        let before = self.options.tab_size;
        (self.options.tab_size, self.options.insert_spaces) = guess_indentation(
            self.buffer(),
            self.settings.tab_size,
            self.settings.insert_spaces,
        );
        self.options.indent_size = None;
        self.tab_size_changed(before);
    }

    fn tab_size_changed(&mut self, before: usize) {
        if self.options.tab_size != before {
            // The indentation's scopes are measured in tabs.
            self.sticky_tab_size_changed();
            // The guides measure indentation in tabs.
            self.brackets_indentation_changed();
        }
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
        self.undo_stop();
    }

    /// Ends the undo step, for the twins too.
    pub(crate) fn undo_stop(&mut self) {
        self.model.push_undo_stop();
        self.record(ModelOp::UndoStop);
    }

    /// At least 1. A visible column can not be divided into stops of 0.
    pub(crate) fn tab_size(&self) -> usize {
        self.options.tab_size.max(1)
    }

    /// The width of one step of indentation, at least 1.
    pub fn indent_size(&self) -> usize {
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
            self.reveal_folded_cursors();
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
        self.undo_stop();
        self.set_cursors(cursors);
    }

    /// `cursorUndo`: puts the cursors back where they were, as long as the text is the same.
    pub fn cursor_undo(&mut self) {
        if let Some(cursors) = self.cursor_history.pop() {
            self.cursors.set(cursors);
            self.column_select = None;
            // As after any move: a cursor in folded lines unfolds them.
            self.reveal_folded_cursors();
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
    /// `editor.wordWrap`, or what Alt+Z made of it.
    pub fn word_wrap(&self) -> WordWrap {
        self.word_wrap_override.unwrap_or(self.options.word_wrap)
    }

    /// `editor.action.toggleWordWrap`: wraps lines that did not, and the other way round. Again,
    /// it goes back to the setting. Follows VS Code's `toggleWordWrap.ts`.
    pub fn toggle_word_wrap(&mut self) {
        self.word_wrap_override = match self.word_wrap_override {
            Some(_) => None,
            None if self.options.word_wrap == WordWrap::Off => Some(WordWrap::On),
            None => Some(WordWrap::Off),
        };
    }

    /// The options to wrap at `column` with, in a font where full-width characters are this many
    /// times as wide as `n`. `widths` measures chars in the font, for `editor.wrappingStrategy`
    /// `advanced`; it is left out with `simple`.
    pub fn wrap_options(
        &self,
        column: usize,
        full_width_columns: f64,
        widths: Option<CharWidths>,
    ) -> WrapOptions {
        let options = &self.options;
        WrapOptions {
            tab_size: self.tab_size(),
            full_width_columns,
            indent: options.wrapping_indent,
            keep_all: options.word_break_keep_all,
            break_before: options.break_before.clone(),
            break_after: options.break_after.clone(),
            widths: widths.filter(|_| options.wrapping_strategy == WrappingStrategy::Advanced),
            ..WrapOptions::new(column)
        }
    }

    /// Wraps long lines with these options, or stops wrapping with `None`. Very large texts do not
    /// wrap, as in VS Code. Returns whether the rows changed.
    pub fn set_wrap(&mut self, options: Option<WrapOptions>) -> bool {
        self.view.set_options(self.model.buffer(), options)
    }

    /// Whether long lines wrap.
    pub fn wrapping(&self) -> bool {
        self.view.options().is_some()
    }

    /// Whether this text is small enough to wrap.
    pub fn can_wrap(&self) -> bool {
        crate::view_lines::can_wrap(self.buffer())
    }

    /// How many rows the lines take.
    pub fn view_row_count(&self) -> usize {
        self.view.row_count(self.buffer())
    }

    /// A row, from 1.
    pub fn view_row(&self, row: usize) -> ViewRow {
        self.view.row(self.buffer(), row)
    }

    /// The first row of a line.
    pub fn first_view_row(&self, line: usize) -> usize {
        self.view.first_row(line)
    }

    /// The text drawn in a row: its indentation as spaces, then at most `max_chars` of the line.
    pub fn view_row_text(&self, row: &ViewRow, max_chars: usize) -> String {
        self.view.row_text(self.buffer(), row, max_chars)
    }

    /// Where a place of the text is drawn. At a break, `affinity` picks the row.
    pub fn to_view(&self, at: Position, affinity: Affinity) -> ViewPosition {
        self.view.to_view(self.buffer(), at, affinity)
    }

    /// The place of the text at a place in the rows.
    pub fn to_model(&self, at: ViewPosition) -> Position {
        self.view.to_model(self.buffer(), at)
    }

    /// Where each cursor is drawn, the primary first.
    pub fn view_heads(&self) -> Vec<ViewPosition> {
        self.cursors
            .all()
            .iter()
            .map(|cursor| self.to_view(cursor.head, head_affinity(cursor)))
            .collect()
    }

    /// Shows cursors at `at` at the end of the row before, where a line breaks there: a click
    /// after the end of a row.
    pub fn keep_at_row_end(&mut self, at: Position) {
        let mut cursors = self.cursors.all().to_vec();
        for cursor in &mut cursors {
            if cursor.head == at {
                cursor.row_end = true;
            }
        }
        self.cursors.set(cursors);
    }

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

/// The row a cursor shows in, where its line breaks at the cursor.
pub(crate) fn head_affinity(cursor: &Cursor) -> Affinity {
    if cursor.row_end {
        Affinity::Left
    } else {
        Affinity::Right
    }
}
