//! Find and replace in one editor. Follows VS Code 1.150.0's
//! `src/vs/editor/contrib/find/browser/findState.ts`, `findModel.ts`, `findDecorations.ts` and
//! the window-free part of `findController.ts`. The find widget is in the `ui` crate.

use std::cmp::Ordering;

use buffer::{AppliedEdit, Edit, Position, Range, Selection, TextBuffer};

use crate::cursor::Cursor;
use crate::edit::FindCursor;
use crate::options::{AutoFindInSelection, SeedSearchString};
use crate::search::{FindMatch, SearchParams, escape_regex, find_matches};
use crate::words::Words;
use crate::{Editor, ReplacePattern};

/// `MATCHES_LIMIT`: more matches than this are not highlighted or counted.
pub const MATCHES_LIMIT: usize = 19_999;
/// `_MODEL_SYNC_LIMIT` in VS Code's `textModel.ts`: in a text with more characters, a change of
/// the search waits [`RESEARCH_DELAY`] before it searches.
pub(crate) const LARGE_TEXT: usize = 50 * 1024 * 1024;
/// `RESEARCH_DELAY` in VS Code's `findModel.ts`.
pub const RESEARCH_DELAY: std::time::Duration = std::time::Duration::from_millis(240);

/// A selection this long or longer does not become the search string.
const SEARCH_STRING_MAX_LENGTH: usize = 524_288;

/// `FindReplaceState`: what the find widget shows. It outlives the widget: the next Ctrl+F
/// starts with the same search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindState {
    pub search_string: String,
    pub replace_string: String,
    /// The find widget is open.
    pub is_revealed: bool,
    /// The replace input is open.
    pub is_replace_revealed: bool,
    pub is_regex: bool,
    pub whole_word: bool,
    pub match_case: bool,
    pub preserve_case: bool,
    /// Find in Selection: the ranges to search, `None` for the whole text.
    pub search_scope: Option<Vec<Range>>,
    /// The current match, counted from 1. 0 when the cursor is before the first match.
    pub matches_position: usize,
    pub matches_count: usize,
    pub current_match: Option<Range>,
    /// `editor.find.loop`.
    pub loop_search: bool,
}

impl Default for FindState {
    fn default() -> Self {
        Self {
            search_string: String::new(),
            replace_string: String::new(),
            is_revealed: false,
            is_replace_revealed: false,
            is_regex: false,
            whole_word: false,
            match_case: false,
            preserve_case: false,
            search_scope: None,
            matches_position: 0,
            matches_count: 0,
            current_match: None,
            loop_search: true,
        }
    }
}

/// `INewFindReplaceState`: what to change. `None` leaves a value as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FindChange {
    pub search_string: Option<String>,
    pub replace_string: Option<String>,
    pub is_revealed: Option<bool>,
    pub is_replace_revealed: Option<bool>,
    pub is_regex: Option<bool>,
    pub whole_word: Option<bool>,
    pub match_case: Option<bool>,
    pub preserve_case: Option<bool>,
    /// `Some(None)` turns Find in Selection off.
    pub search_scope: Option<Option<Vec<Range>>>,
    pub loop_search: Option<bool>,
}

/// Which values a change changed.
#[derive(Debug, Clone, Copy, Default)]
struct Changed {
    search_string: bool,
    is_revealed: bool,
    is_replace_revealed: bool,
    is_regex: bool,
    whole_word: bool,
    match_case: bool,
    search_scope: bool,
}

impl FindState {
    /// Whether Find Previous can go on from the current match.
    pub fn can_navigate_back(&self) -> bool {
        self.can_navigate_in_loop() || self.matches_position != 1
    }

    /// Whether Find Next can go on from the current match.
    pub fn can_navigate_forward(&self) -> bool {
        self.can_navigate_in_loop() || self.matches_position < self.matches_count
    }

    fn can_navigate_in_loop(&self) -> bool {
        self.loop_search || self.matches_count >= MATCHES_LIMIT
    }

    fn change(&mut self, change: FindChange) -> Changed {
        let mut changed = Changed::default();
        fn set<T: PartialEq>(value: &mut T, new: Option<T>) -> bool {
            match new {
                Some(new) if *value != new => {
                    *value = new;
                    true
                }
                _ => false,
            }
        }
        changed.search_string = set(&mut self.search_string, change.search_string);
        set(&mut self.replace_string, change.replace_string);
        changed.is_revealed = set(&mut self.is_revealed, change.is_revealed);
        changed.is_replace_revealed =
            set(&mut self.is_replace_revealed, change.is_replace_revealed);
        changed.is_regex = set(&mut self.is_regex, change.is_regex);
        changed.whole_word = set(&mut self.whole_word, change.whole_word);
        changed.match_case = set(&mut self.match_case, change.match_case);
        set(&mut self.preserve_case, change.preserve_case);
        if let Some(scope) = change.search_scope {
            // As VS Code compares them: a scope that equals one of the old ones still counts as
            // a change when the old scopes hold another.
            let same = scope.as_ref().is_some_and(|new| {
                new.iter().all(|new| {
                    self.search_scope
                        .as_ref()
                        .is_some_and(|old| old.iter().any(|old| old != new))
                })
            });
            if !same {
                self.search_scope = scope;
                changed.search_scope = true;
            }
        }
        set(&mut self.loop_search, change.loop_search);
        changed
    }

    /// `changeMatchInfo`. `current` is left as it is when `None`.
    fn change_match_info(&mut self, position: usize, count: usize, current: Option<Range>) {
        let position = if count == 0 { 0 } else { position.min(count) };
        self.matches_position = position;
        self.matches_count = count;
        if let Some(current) = current {
            self.current_match = Some(current);
        }
    }
}

/// `FindDecorations` and the search state of `FindModelBoundToEditorModel`. It exists while the
/// find widget is open.
#[derive(Debug, Clone)]
pub(crate) struct FindModel {
    /// The highlighted matches, at most `MATCHES_LIMIT`, in the order of the text.
    matches: Vec<Range>,
    /// Which of them is the current match.
    current: Option<usize>,
    /// Find in Selection, as whole lines when they span lines. They move with edits.
    scopes: Option<Vec<Range>>,
    /// Where typing in the find input searches from: the cursor, before the search moved it.
    start: Position,
    /// The text version the matches belong to.
    version: u64,
    /// A search that waits for [`RESEARCH_DELAY`], in a very large text.
    pending: Option<PendingSearch>,
}

/// The arguments of `research`, for later.
#[derive(Debug, Clone)]
struct PendingSearch {
    move_cursor: bool,
    scope: Option<Option<Vec<Range>>>,
}

/// What to draw for find, from [`Editor::find_highlights`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FindHighlights {
    pub matches: Vec<Range>,
    pub current: Option<Range>,
    /// Find in Selection. Drawn as whole lines.
    pub scopes: Vec<Range>,
    /// The lines of the current match. Drawn as whole lines.
    pub range_highlight: Option<Range>,
}

/// `seedSearchStringFromSelection` of `IFindStartOptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seed {
    None,
    /// A selection within one line, or the word at the cursor.
    Single,
    /// Any selection, as Find with Selection takes it.
    Multiple,
}

/// `IFindStartOptions`, without the focus and the animation, which are the widget's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindStart {
    pub force_reveal_replace: bool,
    pub seed: Seed,
    /// With a cursor and no selection, take no word.
    pub seed_from_non_empty_selection: bool,
    pub update_search_scope: bool,
    pub loop_search: bool,
}

/// Where the keyboard goes after a find command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindFocus {
    /// Leave it where it is.
    Keep,
    FindInput,
    ReplaceInput,
    /// Back to the text: the widget closed.
    Editor,
}

/// `IFindStartArguments` of `editor.actions.findWithArgs`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FindArgs {
    pub search_string: Option<String>,
    pub replace_string: Option<String>,
    pub is_regex: Option<bool>,
    pub match_whole_word: Option<bool>,
    pub is_case_sensitive: Option<bool>,
    pub preserve_case: Option<bool>,
    pub find_in_selection: Option<bool>,
}

/// An option of the find widget that a key turns on and off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindToggle {
    MatchCase,
    WholeWord,
    Regex,
    PreserveCase,
}

impl Editor {
    /// What the find widget shows.
    pub fn find_state(&self) -> &FindState {
        &self.find
    }

    /// `FindReplaceState.change`: changes the find state and searches again when that changes
    /// what is found. `move_cursor` selects the next match from where the search started, as
    /// typing in the find input does.
    pub fn change_find(&mut self, change: FindChange, move_cursor: bool) {
        let changed = self.find.change(change);
        if changed.is_revealed && !self.find.is_revealed {
            self.find_model = None;
        }
        if self.find_model.is_none() {
            return;
        }
        if changed.search_string
            || changed.is_replace_revealed
            || changed.is_regex
            || changed.whole_word
            || changed.match_case
            || changed.search_scope
        {
            let scope = changed.search_scope.then(|| self.find.search_scope.clone());
            if self.buffer().len_chars() > self.large_text {
                if let Some(model) = &mut self.find_model {
                    model.pending = Some(PendingSearch { move_cursor, scope });
                }
            } else {
                self.research(move_cursor, scope);
            }
        }
    }

    /// Whether a search waits: the view runs it with [`Editor::run_pending_find`] after
    /// [`RESEARCH_DELAY`] without another change.
    pub fn find_search_pending(&self) -> bool {
        self.find_model
            .as_ref()
            .is_some_and(|model| model.pending.is_some())
    }

    /// Runs the search that waits, if one does.
    pub fn run_pending_find(&mut self) {
        let pending = self
            .find_model
            .as_mut()
            .and_then(|model| model.pending.take());
        if let Some(PendingSearch { move_cursor, scope }) = pending {
            self.research(move_cursor, scope);
        }
    }

    /// Before a find command: the search that waits, and the matches of the current text.
    fn find_now(&mut self) {
        self.run_pending_find();
        self.refresh_find();
    }

    /// `CommonFindController.start`: opens the find widget, with the search string from the
    /// selection when `start` says so, and searches.
    pub fn start_find(&mut self, start: FindStart, change: FindChange) {
        let mut start = start;
        let selection = self.primary().range();
        start.update_search_scope |= match self.options().find.auto_find_in_selection {
            AutoFindInSelection::Always => true,
            AutoFindInSelection::Never => false,
            AutoFindInSelection::Multiline => selection.start.line != selection.end.line,
        };

        let mut change = FindChange {
            is_revealed: Some(true),
            ..change
        };
        match start.seed {
            Seed::Single => {
                if let Some(text) =
                    self.selection_search_string(Seed::Single, start.seed_from_non_empty_selection)
                {
                    change.search_string = Some(if self.find.is_regex {
                        escape_regex(&text)
                    } else {
                        text
                    });
                }
            }
            Seed::Multiple if !start.update_search_scope => {
                if let Some(text) = self.selection_search_string(Seed::Multiple, false) {
                    change.search_string = Some(text);
                }
            }
            _ => {}
        }
        if start.force_reveal_replace || change.is_replace_revealed == Some(true) {
            change.is_replace_revealed = Some(true);
        } else if !self.find.is_revealed {
            change.is_replace_revealed = Some(false);
        }
        if start.update_search_scope {
            let selections = self.selections();
            if selections
                .iter()
                .any(|selection| selection.anchor != selection.head)
            {
                change.search_scope = Some(Some(selections.iter().map(Selection::range).collect()));
            }
        }
        change.loop_search = Some(start.loop_search);
        self.change_find(change, false);

        // As VS Code, a widget that is already open keeps its model: the state change above
        // searched again if it had to, and Find in Selection keeps the scopes that moved with edits.
        if self.find_model.is_some() {
            return;
        }
        let start = self.primary().head;
        let scope = self.find.search_scope.clone();
        self.find_model = Some(FindModel {
            matches: Vec::new(),
            current: None,
            scopes: None,
            start,
            version: self.version(),
            pending: None,
        });
        self.research(false, Some(scope));
    }

    /// `getSelectionSearchString`: the selected text, or the word at the cursor.
    pub fn selection_search_string(&self, seed: Seed, non_empty_only: bool) -> Option<String> {
        let selection = self.primary();
        let range = selection.range();
        if seed == Seed::None || (seed == Seed::Single && range.start.line != range.end.line) {
            return None;
        }
        if range.is_empty() {
            if non_empty_only {
                return None;
            }
            let text = self.buffer().line(range.start.line);
            let (start, end) =
                Words::new(&text, &self.options().word_separators).touching(range.start.column)?;
            let line = range.start.line;
            return Some(
                self.buffer()
                    .text_in_range(Range::new(line, start, line, end)),
            );
        }
        let text = self.buffer().text_in_range(range);
        (text.chars().count() < SEARCH_STRING_MAX_LENGTH).then_some(text)
    }

    /// `closeFindWidget`
    pub fn close_find(&mut self) {
        self.change_find(
            FindChange {
                is_revealed: Some(false),
                search_scope: Some(None),
                ..FindChange::default()
            },
            false,
        );
    }

    /// `toggleCaseSensitive`, `toggleWholeWords`, `toggleRegex` and `togglePreserveCase`.
    pub fn toggle_find(&mut self, toggle: FindToggle) {
        let state = &self.find;
        let change = match toggle {
            FindToggle::MatchCase => FindChange {
                match_case: Some(!state.match_case),
                ..FindChange::default()
            },
            FindToggle::WholeWord => FindChange {
                whole_word: Some(!state.whole_word),
                ..FindChange::default()
            },
            FindToggle::Regex => FindChange {
                is_regex: Some(!state.is_regex),
                ..FindChange::default()
            },
            FindToggle::PreserveCase => FindChange {
                preserve_case: Some(!state.preserve_case),
                ..FindChange::default()
            },
        };
        self.change_find(change, false);
    }

    /// `toggleSearchScope`: Find in Selection on, with the selections, or off.
    pub fn toggle_find_in_selection(&mut self) {
        if self.find.search_scope.is_some() {
            let change = FindChange {
                search_scope: Some(None),
                ..FindChange::default()
            };
            return self.change_find(change, true);
        }
        let buffer = self.buffer();
        let scopes: Vec<Range> = self
            .selections()
            .iter()
            .map(|selection| {
                let mut range = selection.range();
                if range.end.column == 1 && range.end.line > range.start.line {
                    let line = range.end.line - 1;
                    range.end = Position::new(line, buffer.line_max_column(line));
                }
                range
            })
            .filter(|range| !range.is_empty())
            .collect();
        if !scopes.is_empty() {
            let change = FindChange {
                search_scope: Some(Some(scopes)),
                ..FindChange::default()
            };
            self.change_find(change, true);
        }
    }

    /// `_updateSearchScope` of the find widget, when its find or replace input gets the
    /// keyboard: with Find in Selection on, the selections become the scope and the next match
    /// in it is selected. VS Code means to skip empty selections and the current match here, but
    /// drops the filtered list, so all selections count.
    pub fn find_input_focused(&mut self) {
        if self.find.search_scope.is_none() {
            return;
        }
        let scopes = self.selections().iter().map(Selection::range).collect();
        let change = FindChange {
            search_scope: Some(Some(scopes)),
            ..FindChange::default()
        };
        self.change_find(change, true);
    }

    /// `setSearchString`: escaped when the search is a regular expression.
    pub fn set_find_search_string(&mut self, text: &str) {
        let text = if self.find.is_regex {
            escape_regex(text)
        } else {
            text.to_owned()
        };
        let change = FindChange {
            search_string: Some(text),
            ..FindChange::default()
        };
        self.change_find(change, false);
    }

    /// Searches again when the text changed since the last search. VS Code waits 100 ms after
    /// an edit; the view calls this before it draws.
    pub fn refresh_find(&mut self) {
        let version = self.version();
        let Some(model) = self
            .find_model
            .as_mut()
            .filter(|model| model.version != version)
        else {
            return;
        };
        if model.pending.is_some() {
            // The waiting search finds them again; until then the old matches may be past the
            // text.
            model.matches.clear();
            model.current = None;
            model.version = version;
        } else {
            self.research(false, None);
        }
    }

    /// The matches to highlight, while the find widget is open.
    pub fn find_highlights(&self) -> Option<FindHighlights> {
        let model = self.find_model.as_ref()?;
        let current = model.current.map(|index| model.matches[index]);
        let range_highlight = current.map(|range| {
            if range.start.line != range.end.line && range.end.column == 1 {
                let line = range.end.line - 1;
                let end = Position::new(line, self.buffer().line_max_column(line));
                Range::between(range.start, end)
            } else {
                range
            }
        });
        Some(FindHighlights {
            matches: model.matches.clone(),
            current,
            scopes: model.scopes.clone().unwrap_or_default(),
            range_highlight,
        })
    }

    /// `moveToNextMatch`: false when the find widget is not open.
    pub fn find_next(&mut self) -> bool {
        if self.find_model.is_none() {
            return false;
        }
        self.find_now();
        let after = self.primary().range().end;
        self.move_to_next_match(after);
        true
    }

    /// `moveToPrevMatch`: false when the find widget is not open.
    pub fn find_previous(&mut self) -> bool {
        if self.find_model.is_none() {
            return false;
        }
        self.find_now();
        let before = self.primary().range().start;
        self.move_to_prev_match(before);
        true
    }

    /// `goToMatch`: selects match `index`, counted from 0.
    pub fn find_go_to_match(&mut self, index: usize) -> bool {
        let Some(model) = &self.find_model else {
            return false;
        };
        if let Some(range) = model.matches.get(index).copied() {
            self.set_current_find_match(range);
        }
        true
    }

    /// `replace`: replaces the selected match and selects the next one, or selects the next
    /// match when none is selected.
    pub fn replace_one(&mut self) -> bool {
        if self.find_model.is_none() {
            return false;
        }
        self.find_now();
        if self.find.matches_count == 0 {
            return true;
        }
        let pattern = self.replace_pattern();
        let selection = self.primary().range();
        let Some(next) = self.next_match(selection.start, true, false, false) else {
            return true;
        };
        if selection == next.range {
            let text = pattern.build(next.matches.as_deref(), self.find.preserve_case);
            let length = text.chars().count();
            self.replace_for_find(vec![Edit::new(selection, text)], FindCursor::EndOfEdit);
            let start = Position::new(selection.start.line, selection.start.column + length);
            self.set_find_start(start);
            self.research(true, None);
        } else {
            let head = self.primary().head;
            self.set_find_start(head);
            self.set_current_find_match(next.range);
        }
        true
    }

    /// `replaceAll`: replaces every match, also past `MATCHES_LIMIT`.
    pub fn replace_all(&mut self) -> bool {
        let Some(model) = &self.find_model else {
            return false;
        };
        let scopes = model.scopes.clone();
        self.find_now();
        if self.find.matches_count == 0 {
            return true;
        }
        let pattern = self.replace_pattern();
        let preserve_case = self.find.preserve_case;
        let capture = pattern.has_replacement_patterns() || preserve_case;
        let matches = self.find_ranges(scopes.as_deref(), capture, usize::MAX);
        let mut edits: Vec<Edit> = Vec::new();
        for found in matches {
            let text = pattern.build(found.matches.as_deref(), preserve_case);
            match edits.last_mut() {
                // Replacements that touch become one, as `ReplaceAllCommand` merges them.
                Some(last) if last.range.end == found.range.start => {
                    last.range.end = found.range.end;
                    last.text.push_str(&text);
                }
                _ => edits.push(Edit::new(found.range, text)),
            }
        }
        self.replace_for_find(edits, FindCursor::Tracked);
        self.research(false, None);
        true
    }

    /// `selectAllMatches`: a cursor on every match. The selected match stays the primary one.
    pub fn select_all_matches(&mut self) -> bool {
        let Some(model) = &self.find_model else {
            return false;
        };
        let scopes = model.scopes.clone();
        self.find_now();
        if self.find.matches_count == 0 {
            return true;
        }
        let matches = self.find_ranges(scopes.as_deref(), false, usize::MAX);
        let mut selections: Vec<Selection> = matches
            .iter()
            .map(|found| Selection::new(found.range.start, found.range.end))
            .collect();
        let primary = self.primary();
        if let Some(index) = selections
            .iter()
            .position(|selection| selection.range() == primary.range())
        {
            selections.remove(index);
            selections.insert(0, primary);
        }
        let cursors = selections.into_iter().map(Cursor::from_selection).collect();
        self.set_cursors_for_find(cursors);
        true
    }

    /// The search of the find state, as `SearchParams`.
    pub fn find_search_params(&self) -> SearchParams {
        let separators = self
            .find
            .whole_word
            .then_some(self.options().word_separators.as_str());
        SearchParams::new(
            self.find.search_string.as_str(),
            self.find.is_regex,
            self.find.match_case,
            separators,
        )
    }

    /// Called after every change of the text. Find in Selection moves with its text, and the
    /// next search starts at the cursor, unless find made the change.
    pub(crate) fn find_text_changed(&mut self, old: &TextBuffer, edits: &[AppliedEdit]) {
        let head = self.primary().head;
        let quiet = self.find_quiet;
        let Some(model) = &mut self.find_model else {
            return;
        };
        // No edits: only the line endings changed, which moves no line or column.
        if let Some(scopes) = model.scopes.as_mut().filter(|_| !edits.is_empty()) {
            let new = self.model.buffer();
            for scope in scopes {
                *scope = grow_with_edits(old, new, edits, *scope);
            }
        }
        if !quiet {
            model.start = head;
            model.current = None;
        }
    }

    /// Called when a command moved the cursors.
    pub(crate) fn find_cursors_moved(&mut self) {
        if !self.find_quiet {
            let head = self.primary().head;
            self.set_find_start(head);
        }
    }

    /// `setStartPosition`: also takes away the current match.
    fn set_find_start(&mut self, start: Position) {
        if let Some(model) = &mut self.find_model {
            model.start = start;
            model.current = None;
        }
    }

    /// Selects with cursors that find chose: the next search does not start from them.
    fn set_cursors_for_find(&mut self, cursors: Vec<Cursor>) {
        self.find_quiet = true;
        self.set_cursors(cursors);
        self.find_quiet = false;
    }

    fn replace_pattern(&self) -> ReplacePattern {
        if self.find.is_regex {
            ReplacePattern::parse(&self.find.replace_string)
        } else {
            ReplacePattern::from_static(&self.find.replace_string)
        }
    }

    /// `_findMatches`
    fn find_ranges(&self, scopes: Option<&[Range]>, capture: bool, limit: usize) -> Vec<FindMatch> {
        let params = self.find_search_params();
        find_matches(
            self.buffer(),
            &params,
            scopes.unwrap_or(&[]),
            capture,
            limit,
        )
    }

    /// `research`: finds the matches again. `scope` replaces Find in Selection when given.
    fn research(&mut self, move_cursor: bool, scope: Option<Option<Vec<Range>>>) {
        let Some(model) = &self.find_model else {
            return;
        };
        let scopes = scope.unwrap_or_else(|| model.scopes.clone());
        let buffer = self.buffer();
        let scopes = scopes.filter(|scopes| !scopes.is_empty()).map(|scopes| {
            scopes
                .into_iter()
                .map(|scope| whole_lines(buffer, scope))
                .collect::<Vec<_>>()
        });
        let matches: Vec<Range> = self
            .find_ranges(scopes.as_deref(), false, MATCHES_LIMIT)
            .into_iter()
            .map(|found| found.range)
            .collect();
        let selection = self.primary().range();
        let version = self.version();

        let touches = |range: &Range| range.start <= selection.end && range.end >= selection.start;
        let mut position = matches
            .iter()
            .position(touches)
            .map_or(0, |index| index + 1);
        if position == 0 && !matches.is_empty() {
            position = matches
                .partition_point(|range| compare_using_starts(range, &selection) == Ordering::Less);
        }
        let count = matches.len();
        let Some(model) = &mut self.find_model else {
            return;
        };
        model.matches = matches;
        model.current = None;
        model.scopes = scopes;
        model.version = version;
        let start = model.start;
        self.find.change_match_info(position, count, None);

        if move_cursor && self.options().find.cursor_move_on_type {
            self.move_to_next_match(start);
        }
    }

    /// `_setCurrentFindMatch`
    fn set_current_find_match(&mut self, range: Range) {
        let Some(model) = &mut self.find_model else {
            return;
        };
        model.current = model.matches.iter().position(|found| *found == range);
        let position = model.current.map_or(0, |index| index + 1);
        let count = model.matches.len();
        self.find.change_match_info(position, count, Some(range));
        self.set_cursors_for_find(vec![Cursor::from_selection(Selection::new(
            range.start,
            range.end,
        ))]);
    }

    /// Whether `^` or `$` makes a search stop at every line.
    fn uses_line_stops(&self) -> bool {
        self.find.is_regex
            && (self.find.search_string.contains('^') || self.find.search_string.contains('$'))
    }

    /// `_prevSearchPosition`
    fn prev_search_position(&self, before: Position) -> Position {
        let buffer = self.buffer();
        let Position {
            mut line,
            mut column,
        } = before;
        if self.uses_line_stops() || column == 1 {
            line = if line == 1 {
                buffer.line_count()
            } else {
                line - 1
            };
            column = buffer.line_max_column(line);
        } else {
            column -= 1;
        }
        Position::new(line, column)
    }

    /// `_nextSearchPosition`
    fn next_search_position(&self, after: Position) -> Position {
        let buffer = self.buffer();
        let Position {
            mut line,
            mut column,
        } = after;
        if self.uses_line_stops() || column == buffer.line_max_column(line) {
            line = if line == buffer.line_count() {
                1
            } else {
                line + 1
            };
            column = 1;
        } else {
            column += 1;
        }
        Position::new(line, column)
    }

    /// `_moveToPrevMatch`
    fn move_to_prev_match(&mut self, before: Position) {
        self.move_to_prev_match_from(before, false);
    }

    fn move_to_prev_match_from(&mut self, mut before: Position, recursed: bool) {
        let Some(model) = &self.find_model else {
            return;
        };
        if !self.find.can_navigate_back() {
            // Past the first match: select the first one again.
            if let Some(range) = model.match_after(before) {
                self.set_current_find_match(range);
            }
            return;
        }
        if model.matches.len() < MATCHES_LIMIT {
            let mut previous = model.match_before(before);
            if previous.is_some_and(|range| range.is_empty() && range.start == before) {
                before = self.prev_search_position(before);
                previous = self
                    .find_model
                    .as_ref()
                    .and_then(|m| m.match_before(before));
            }
            if let Some(range) = previous {
                self.set_current_find_match(range);
            }
            return;
        }
        if self.find.matches_count == 0 {
            return;
        }
        let search_range = self.search_range();
        if search_range.end < before || before < search_range.start {
            before = search_range.end;
        }
        let params = self.find_search_params();
        let mut position = before;
        let mut previous =
            crate::search::find_previous_match(self.buffer(), &params, position, false);
        if previous
            .as_ref()
            .is_some_and(|found| found.range.is_empty() && found.range.start == position)
        {
            position = self.prev_search_position(position);
            previous = crate::search::find_previous_match(self.buffer(), &params, position, false);
        }
        let Some(previous) = previous else {
            return;
        };
        if !recursed && !contains_range(&search_range, &previous.range) {
            return self.move_to_prev_match_from(previous.range.start, true);
        }
        self.set_current_find_match(previous.range);
    }

    /// `_moveToNextMatch`
    fn move_to_next_match(&mut self, mut after: Position) {
        let Some(model) = &self.find_model else {
            return;
        };
        if !self.find.can_navigate_forward() {
            // Past the last match: select the last one again.
            if let Some(range) = model.match_before(after) {
                self.set_current_find_match(range);
            }
            return;
        }
        if model.matches.len() < MATCHES_LIMIT {
            let mut next = model.match_after(after);
            if next.is_some_and(|range| range.is_empty() && range.start == after) {
                after = self.next_search_position(after);
                next = self.find_model.as_ref().and_then(|m| m.match_after(after));
            }
            if let Some(range) = next {
                self.set_current_find_match(range);
            }
            return;
        }
        if let Some(next) = self.next_match(after, false, true, false) {
            self.set_current_find_match(next.range);
        }
    }

    /// `_getNextMatch`: the next match within Find in Selection, by searching the text.
    fn next_match(
        &self,
        mut after: Position,
        capture: bool,
        force_move: bool,
        recursed: bool,
    ) -> Option<FindMatch> {
        if self.find.matches_count == 0 {
            return None;
        }
        let search_range = self.search_range();
        if search_range.end < after || after < search_range.start {
            after = search_range.start;
        }
        let params = self.find_search_params();
        let mut position = after;
        let mut next = crate::search::find_next_match(self.buffer(), &params, position, capture);
        if force_move
            && next
                .as_ref()
                .is_some_and(|found| found.range.is_empty() && found.range.start == position)
        {
            position = self.next_search_position(position);
            next = crate::search::find_next_match(self.buffer(), &params, position, capture);
        }
        let next = next?;
        if !recursed && !contains_range(&search_range, &next.range) {
            return self.next_match(next.range.end, capture, force_move, true);
        }
        Some(next)
    }

    /// The first Find in Selection range, or the whole text.
    fn search_range(&self) -> Range {
        let scope = self
            .find_model
            .as_ref()
            .and_then(|model| model.scopes.as_ref())
            .and_then(|scopes| scopes.first().copied());
        scope.unwrap_or_else(|| {
            let buffer = self.buffer();
            let last = buffer.line_count();
            Range::new(1, 1, last, buffer.line_max_column(last))
        })
    }
}

/// The actions of `findController.ts`. Each returns where the keyboard goes.
impl Editor {
    /// The start options most actions use, from the `editor.find.*` settings.
    fn start_options(&self, seed: bool) -> FindStart {
        let options = &self.options().find;
        let seeds = options.seed_search_string_from_selection != SeedSearchString::Never;
        FindStart {
            force_reveal_replace: false,
            seed: if seed && seeds {
                Seed::Single
            } else {
                Seed::None
            },
            seed_from_non_empty_selection: options.seed_search_string_from_selection
                == SeedSearchString::Selection,
            update_search_scope: false,
            loop_search: options.loop_search,
        }
    }

    /// `actions.find` (Ctrl+F).
    pub fn start_find_action(&mut self) -> FindFocus {
        let start = self.start_options(true);
        self.start_find(start, FindChange::default());
        FindFocus::FindInput
    }

    /// `editor.action.startFindReplaceAction` (Ctrl+H). The selection becomes the search string
    /// only when it is within one line and the find input does not have the keyboard.
    pub fn start_find_replace_action(&mut self, find_input_focused: bool) -> FindFocus {
        let selection = self.primary().range();
        let seed = !selection.is_empty()
            && selection.start.line == selection.end.line
            && self.options().find.seed_search_string_from_selection != SeedSearchString::Never
            && !find_input_focused;
        let start = FindStart {
            force_reveal_replace: true,
            ..self.start_options(seed)
        };
        self.start_find(start, FindChange::default());
        if find_input_focused || seed {
            FindFocus::ReplaceInput
        } else {
            FindFocus::FindInput
        }
    }

    /// `editor.actions.findWithArgs`
    pub fn start_find_with_args(&mut self, args: FindArgs) -> FindFocus {
        let seed = args.search_string.is_none() && self.find.search_string.is_empty();
        let start = FindStart {
            update_search_scope: args.find_in_selection.unwrap_or(false),
            ..self.start_options(seed)
        };
        let change = FindChange {
            is_replace_revealed: Some(args.replace_string.is_some()),
            search_string: args.search_string,
            replace_string: args.replace_string,
            is_regex: args.is_regex,
            whole_word: args.match_whole_word,
            match_case: args.is_case_sensitive,
            preserve_case: args.preserve_case,
            ..FindChange::default()
        };
        self.start_find(start, change);
        FindFocus::FindInput
    }

    /// `actions.findWithSelection`: any selection becomes the search string.
    pub fn start_find_with_selection(&mut self) -> FindFocus {
        let start = FindStart {
            seed: Seed::Multiple,
            seed_from_non_empty_selection: false,
            ..self.start_options(false)
        };
        self.start_find(start, FindChange::default());
        FindFocus::Keep
    }

    /// `editor.action.nextMatchFindAction` (F3, Enter) and `previousMatchFindAction`. Opens the
    /// find widget when it is not open.
    pub fn find_match_action(&mut self, next: bool, find_input_focused: bool) -> FindFocus {
        let close_on_result = self.options().find.close_on_result;
        let was_revealed = self.find.is_revealed;
        let run = |editor: &mut Editor| {
            let before = editor.primary();
            let moved = if next {
                editor.find_next()
            } else {
                editor.find_previous()
            };
            if moved && editor.primary() != before {
                editor.push_undo_stop();
                if close_on_result && was_revealed && find_input_focused {
                    editor.close_find();
                    return Some(FindFocus::Editor);
                }
                return Some(FindFocus::Keep);
            }
            None
        };
        if let Some(focus) = run(self) {
            return focus;
        }
        let start = self.start_options(self.find.search_string.is_empty());
        self.start_find(start, FindChange::default());
        run(self).unwrap_or(FindFocus::Keep)
    }

    /// `editor.action.nextSelectionMatchFindAction` (Ctrl+F3) and the previous one: searches for
    /// the selection or the word at the cursor.
    pub fn selection_match_find_action(&mut self, next: bool) -> FindFocus {
        if let Some(text) = self.selection_search_string(Seed::Single, false) {
            self.set_find_search_string(&text);
        }
        let run = |editor: &mut Editor| {
            if next {
                editor.find_next()
            } else {
                editor.find_previous()
            }
        };
        if !run(self) {
            let start = self.start_options(false);
            self.start_find(start, FindChange::default());
            run(self);
        }
        FindFocus::Keep
    }
}

impl FindModel {
    /// `matchBeforePosition`: the last match that ends at or before `position`, or the last
    /// match.
    fn match_before(&self, position: Position) -> Option<Range> {
        let found = self
            .matches
            .iter()
            .rev()
            .find(|range| range.end <= position);
        found.or(self.matches.last()).copied()
    }

    /// `matchAfterPosition`: the first match that starts at or after `position`, or the first
    /// match.
    fn match_after(&self, position: Position) -> Option<Range> {
        let found = self.matches.iter().find(|range| range.start >= position);
        found.or(self.matches.first()).copied()
    }
}

/// `Range.compareRangesUsingStarts`
fn compare_using_starts(a: &Range, b: &Range) -> Ordering {
    (a.start, a.end).cmp(&(b.start, b.end))
}

/// `Range.containsRange`
fn contains_range(outer: &Range, inner: &Range) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

/// A scope over several lines covers them whole. An end at the start of a line ends the line
/// before.
fn whole_lines(buffer: &TextBuffer, scope: Range) -> Range {
    if scope.start.line == scope.end.line {
        return scope;
    }
    let mut end = scope.end.line;
    if scope.end.column == 1 {
        end -= 1;
    }
    Range::new(scope.start.line, 1, end, buffer.line_max_column(end))
}

/// Moves a range with the edits, which are in the order of the text. Text inserted at its edges
/// becomes part of it, as `AlwaysGrowsWhenTypingAtEdges`.
fn grow_with_edits(
    old: &TextBuffer,
    new: &TextBuffer,
    edits: &[AppliedEdit],
    range: Range,
) -> Range {
    let start = old.offset_at(old.clamp_position(range.start));
    let end = old.offset_at(old.clamp_position(range.end));
    let start = offset_after_edits(start, edits, false);
    let end = offset_after_edits(end, edits, true).max(start);
    Range::between(new.position_at(start), new.position_at(end))
}

/// Where a char offset of the old text is in the new text. With `after_insert`, text inserted
/// at it goes before it.
fn offset_after_edits(offset: usize, edits: &[AppliedEdit], after_insert: bool) -> usize {
    let mut changes: Vec<_> = edits.iter().map(|edit| &edit.change).collect();
    changes.sort_by_key(|change| change.old_position);
    let mut delta: isize = 0;
    for change in changes {
        let (start, end) = (change.old_position, change.old_end());
        let new_end = change.new_position + change.new_text.chars().count();
        if offset < start || (offset == start && !(after_insert && start == end)) {
            break;
        }
        if offset >= end {
            delta = new_end as isize - end as isize;
            continue;
        }
        return if after_insert {
            new_end
        } else {
            change.new_position
        };
    }
    offset.saturating_add_signed(delta)
}

#[cfg(test)]
mod tests {
    use buffer::{Edit, Eol, Selection, TextBuffer};

    use super::*;
    use crate::EditorOptions;

    fn editor(text: &str, large_text: usize) -> Editor {
        let buffer = TextBuffer::new(text, Eol::Lf);
        let mut editor = Editor::new(buffer, EditorOptions::default());
        editor.large_text = large_text;
        editor.start_find_action();
        editor
    }

    fn search_for(editor: &mut Editor, search: &str) {
        let change = FindChange {
            search_string: Some(search.into()),
            ..FindChange::default()
        };
        editor.change_find(change, false);
    }

    fn matches(editor: &mut Editor) -> Vec<Range> {
        editor.refresh_find();
        editor
            .find_highlights()
            .map(|h| h.matches)
            .unwrap_or_default()
    }

    #[test]
    fn in_a_very_large_text_a_new_search_waits_until_asked_for() {
        // 8 characters, over a limit of 7. No word at the cursor to search for.
        let mut editor = editor(" xxx\nab\n", 7);
        search_for(&mut editor, "a");
        assert!(editor.find_search_pending());
        assert!(matches(&mut editor).is_empty());
        editor.run_pending_find();
        assert!(!editor.find_search_pending());
        assert_eq!(matches(&mut editor), [Range::new(2, 1, 2, 2)]);
        // A find command searches first.
        search_for(&mut editor, "b");
        assert!(editor.find_search_pending());
        assert!(editor.find_next());
        assert!(!editor.find_search_pending());
        let found = Selection::new(Position::new(2, 2), Position::new(2, 3));
        assert_eq!(editor.primary(), found);
    }

    #[test]
    fn an_edit_while_a_search_waits_does_not_search_at_once() {
        let mut editor = editor(" xxx\nab\nab\nb\n", 7);
        search_for(&mut editor, "a");
        editor.run_pending_find();
        assert_eq!(matches(&mut editor).len(), 2);
        search_for(&mut editor, "b");
        editor.edit(&[Edit::new(Range::new(2, 1, 4, 1), "")]);
        // The old matches were on lines that are gone, and "b" is not searched for yet.
        assert!(matches(&mut editor).is_empty());
        assert!(editor.find_search_pending());
        editor.run_pending_find();
        assert_eq!(matches(&mut editor), [Range::new(2, 1, 2, 2)]);
    }

    #[test]
    fn in_a_smaller_text_a_new_search_is_at_once() {
        let mut editor = editor(" xxx\nab\n", 8);
        search_for(&mut editor, "a");
        assert!(!editor.find_search_pending());
        assert_eq!(matches(&mut editor), [Range::new(2, 1, 2, 2)]);
    }
}
