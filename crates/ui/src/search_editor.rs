//! The Search editor: a search in a tab, its inputs above an editor that holds what it found as
//! text. VS Code 1.150.0's `src/vs/workbench/contrib/searchEditor/browser/` (`searchEditor.ts`,
//! `searchEditorSerialization.ts`, `searchEditorActions.ts`) and the `search-result` extension's
//! go to a match (`extensions/search-result/src/extension.ts`). MIT, Copyright (c) Microsoft
//! Corporation.

use std::path::{MAIN_SEPARATOR_STR, Path, PathBuf};

use buffer::{Edit, Position, Range, Selection};
use gpui::{AppContext, Context, Entity, Subscription, Window};
use settings::SearchSortOrder;

use crate::editor_view::Reveal;
use crate::editors::part::DocId;
use crate::files::Loaded;
use crate::search_view::results::SearchResults;
use crate::search_view::{SearchInput, SearchToggle, SearchView, SearchViewEvent};
use crate::shell::Shell;

/// `lineDelimiter`: `\n` on every system, as `\r\n` puts a line between the results.
const LINE_DELIMITER: &str = "\n";
/// `getName`'s longest query in a tab.
const MAX_NAME_QUERY: usize = 12;
/// `⟪ 5 characters skipped ⟫`, where a long line's preview skips text.
const ELISION_START: &str = "\u{27ea} ";
const ELISION_END: &str = " characters skipped \u{27eb}";

/// A document that is a Search editor: the inputs above its text.
pub struct SearchEditor {
    pub view: Entity<SearchView>,
    /// The query of the last search, which names the tab.
    pub query: String,
    _events: Subscription,
}

/// `serializeSearchResultForEditor`: the text of a search's results, and where its matches
/// are in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Serialized {
    pub text: String,
    pub match_ranges: Vec<Range>,
}

/// `getName`: `Search: ` and the query, cut to 12 characters, or `Search` before a search.
pub fn editor_name(query: &str) -> String {
    let query = query.trim();
    if query.is_empty() {
        return "Search".to_owned();
    }
    let count = query.chars().count();
    let cut = if count < MAX_NAME_QUERY {
        query.to_owned()
    } else {
        let kept: String = query.chars().take(MAX_NAME_QUERY - 3).collect();
        format!("{kept}...")
    };
    format!("Search: {cut}")
}

/// `labelService.getUriLabel(uri, { relative: true })`: below the folder, with the separators
/// of this system; else the whole path.
pub fn file_label(path: &Path, folder: Option<&Path>) -> String {
    let relative = folder
        .and_then(|folder| path.strip_prefix(folder).ok())
        .filter(|relative| !relative.as_os_str().is_empty());
    let shown = relative.unwrap_or(path);
    let text = shown.to_string_lossy();
    if cfg!(windows) {
        text.replace('/', MAIN_SEPARATOR_STR)
    } else {
        text.into_owned()
    }
}

/// `serializeSearchResultForEditor`: how many results in how many files, the warning when the
/// limit cut the search, then each file's matches under its name, a line between files.
pub fn serialize_results(
    results: &SearchResults,
    order: SearchSortOrder,
    limit_hit: bool,
    folder: Option<&Path>,
) -> Serialized {
    let files = results.file_count();
    let count = results.match_count();
    let mut text: Vec<String> = Vec::new();
    if count > 0 {
        let file_count = if files > 1 {
            format!("{files} files")
        } else {
            "1 file".to_owned()
        };
        let result_count = if count > 1 {
            format!("{count} results")
        } else {
            "1 result".to_owned()
        };
        text.push(format!("{result_count} - {file_count}"));
    } else {
        text.push("No Results".to_owned());
    }
    if limit_hit {
        text.push(crate::search_view::message::MAX_RESULTS_WARNING.to_owned());
    }
    text.push(String::new());
    let mut match_ranges = Vec::new();
    for at in results.sorted(order) {
        let file = &results.files()[at];
        if file.matches.is_empty() {
            continue;
        }
        let start = text.len();
        let label = file_label(&file.path, folder);
        file_lines(file, &label, &mut text, &mut match_ranges, start);
        text.push(String::new());
    }
    Serialized {
        text: text.join(LINE_DELIMITER),
        match_ranges,
    }
}

/// `matchesToSearchResultFormat`: a file's name and the lines of its matches, each line once,
/// `  12: ` before it with the numbers lined up. `first_row` is where the name goes, from 0.
fn file_lines(
    file: &crate::search_view::results::FileMatches,
    label: &str,
    text: &mut Vec<String>,
    ranges: &mut Vec<Range>,
    first_row: usize,
) {
    let Some(last) = file.matches.last() else {
        return;
    };
    let longest = (last.range.end_line + 1).to_string().len();
    text.push(format!("{label}:"));
    let mut rows_of_lines: Vec<(usize, usize)> = Vec::new();
    for found in &file.matches {
        let lines = found.full_preview_lines();
        let in_preview = found.range_in_preview();
        let single_line = in_preview.start_line == in_preview.end_line;
        for (i, source) in lines.iter().enumerate() {
            let line_number = found.range.start_line + 1 + i;
            let number = line_number.to_string();
            let padding = " ".repeat(longest.saturating_sub(number.len()));
            let prefix = format!("  {padding}{number}: ");
            let offset = prefix.chars().count();
            let length = source.chars().count();
            // Columns from 1, as VS Code's ranges.
            let (start, end) = if single_line {
                (in_preview.start_column + 1, in_preview.end_column + 1)
            } else if i == 0 {
                (in_preview.start_column + 1, length + 1)
            } else if i == lines.len() - 1 {
                (1, in_preview.end_column + 1)
            } else {
                (1, length + 1)
            };
            let row = match rows_of_lines.iter().find(|(line, _)| *line == line_number) {
                Some(&(_, row)) => row,
                None => {
                    let row = text.len();
                    rows_of_lines.push((line_number, row));
                    text.push(format!("{prefix}{source}"));
                    row
                }
            };
            debug_assert!(row >= first_row);
            ranges.push(Range::new(row + 1, start + offset, row + 1, end + offset));
        }
    }
}

/// Where a line of the results goes: a file, its line from 0 and its column from 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultLocation {
    pub label: String,
    pub line: usize,
    pub column: usize,
}

/// `FILE_LINE_REGEX`: `^(\S.*):$`.
fn file_line(line: &str) -> Option<&str> {
    let label = line.strip_suffix(':')?;
    let first = label.chars().next()?;
    (!first.is_whitespace()).then_some(label)
}

/// `RESULT_LINE_REGEX`: `^(\s+)(\d+)(: |  )(\s*)(.*)$`: the line number and where the text
/// starts, in characters.
fn result_line(line: &str) -> Option<(usize, usize)> {
    let chars: Vec<char> = line.chars().collect();
    let indent = chars.iter().take_while(|c| c.is_whitespace()).count();
    if indent == 0 {
        return None;
    }
    let digits = chars[indent..]
        .iter()
        .take_while(|c| c.is_ascii_digit())
        .count();
    if digits == 0 {
        return None;
    }
    let number: String = chars[indent..indent + digits].iter().collect();
    let rest = &chars[indent + digits..];
    let separator = rest.get(..2)?;
    if separator != [':', ' '] && separator != [' ', ' '] {
        return None;
    }
    Some((number.parse().ok()?, indent + digits + 2))
}

/// `provideDefinition`: where the character at `column` (from 0) of line `row` (from 0) of the
/// results goes. On a match's line it is the same character in the file, past what the preview
/// skipped; on its number, the line's start. `None` on a file's name and between files.
pub fn location_at(lines: &[&str], row: usize, column: usize) -> Option<ResultLocation> {
    let mut label = None;
    for line in lines.iter().take(row) {
        if let Some(name) = file_line(line) {
            label = Some(name);
        }
    }
    let label = label?.to_owned();
    let line = lines.get(row)?;
    let (number, text_start) = result_line(line)?;
    let line_index = number.checked_sub(1)?;
    if column + 1 < text_start {
        return Some(ResultLocation {
            label,
            line: line_index,
            column: 0,
        });
    }
    let chars: Vec<char> = line.chars().collect();
    // What lies before the column in the file: the preview's text, and what each elision skipped.
    let mut in_file = 0;
    let mut at = text_start;
    while at < column.min(chars.len()) {
        let rest: String = chars[at..].iter().collect();
        if let Some(skipped) = elision(&rest) {
            let (shown, length) = skipped;
            if column < at + shown {
                break;
            }
            in_file += length;
            at += shown;
            continue;
        }
        in_file += 1;
        at += 1;
    }
    Some(ResultLocation {
        label,
        line: line_index,
        column: in_file,
    })
}

/// An elision at the start of `text`: how many characters it shows and how many it stands for.
fn elision(text: &str) -> Option<(usize, usize)> {
    let rest = text.strip_prefix(ELISION_START)?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let after = rest[digits.len()..].strip_prefix(ELISION_END)?;
    let shown = text.chars().count() - after.chars().count();
    Some((shown, digits.parse().ok()?))
}

/// The file a label of the results names: below the folder, or the whole path.
fn resolve_label(label: &str, folder: Option<&Path>) -> PathBuf {
    let path = PathBuf::from(label);
    match folder {
        Some(folder) if path.is_relative() => folder.join(path),
        _ => path,
    }
}

impl Shell {
    /// The Search editor whose inputs these are.
    fn search_editor_of(&self, view: &Entity<SearchView>) -> Option<DocId> {
        self.documents
            .iter()
            .find(|doc| {
                doc.search
                    .as_ref()
                    .is_some_and(|search| &search.view == view)
            })
            .map(|doc| doc.id)
    }

    /// The active editor, when it is a Search editor.
    pub(crate) fn active_search_editor(&self) -> Option<DocId> {
        let doc = self.active_doc()?;
        doc.search.as_ref().map(|_| doc.id)
    }

    /// A new Search editor in the active group, pinned, the keyboard in its search input.
    fn open_search_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> DocId {
        // `\n` between its lines on every system.
        let id = self.new_document(None, Loaded::new("", buffer::Eol::Lf), window, cx);
        let view = cx.new(SearchView::for_editor);
        let events = cx.subscribe_in(&view, window, |shell, view, event, window, cx| {
            shell.search_editor_event(view, event.clone(), window, cx);
        });
        if let Some(doc) = self.doc_mut(id) {
            // Not an `Untitled-N`: that name stays free.
            doc.untitled = String::new();
            doc.language_id = "search-result";
            doc.search = Some(SearchEditor {
                view: view.clone(),
                query: String::new(),
                _events: events,
            });
        }
        self.open_pinned = Some(true);
        self.add_editor(id, false, window, cx);
        view.update(cx, |view, cx| view.focus_input(false, window, cx));
        id
    }

    /// What a Search editor's inputs told the window.
    fn search_editor_event(
        &mut self,
        view: &Entity<SearchView>,
        event: SearchViewEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SearchViewEvent::QueryChanged => self.search_on_type_in(view, cx),
            SearchViewEvent::Submit => self.run_search_in(view, cx),
            SearchViewEvent::Run(id) => {
                self.run(id, window, cx);
            }
            _ => {}
        }
    }

    /// `onSearchComplete`: the text of the editor becomes what the search found, the cursor at
    /// its start. An untitled Search editor is not unsaved by it.
    pub(crate) fn search_editor_done(&mut self, view: &Entity<SearchView>, cx: &mut Context<Self>) {
        let Some(id) = self.search_editor_of(view) else {
            return;
        };
        let folder = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.folder.clone());
        let order = self.settings.search.sort_order;
        let (serialized, query) = {
            let inputs = view.read(cx);
            (
                serialize_results(
                    &inputs.results,
                    order,
                    inputs.found.limit_hit,
                    folder.as_deref(),
                ),
                inputs.query.read(cx).text(),
            )
        };
        self.show_search_results(id, &serialized, cx);
        if let Some(search) = self.doc_mut(id).and_then(|doc| doc.search.as_mut()) {
            search.query = query;
        }
        cx.notify();
    }

    /// Puts the results in the Search editor's text, as one edit, and marks the matches.
    fn show_search_results(&mut self, id: DocId, serialized: &Serialized, cx: &mut Context<Self>) {
        let Some(doc) = self.doc(id) else {
            return;
        };
        let view = doc.view.clone();
        let untitled = doc.path.is_none();
        view.update(cx, |view, cx| {
            let buffer = view.editor.buffer();
            let last = buffer.line_count();
            let all = Range::new(1, 1, last, buffer.line_len(last) + 1);
            view.editor.push_undo_stop();
            view.editor.edit(&[Edit::new(all, serialized.text.clone())]);
            view.editor.push_undo_stop();
            let start = Position::new(1, 1);
            view.editor.set_selections(&[Selection::new(start, start)]);
            view.set_search_matches(serialized.match_ranges.clone());
            view.changed(Reveal::Nothing, cx);
        });
        if untitled && let Some(doc) = self.doc_mut(id) {
            doc.mark_saved(cx);
        }
    }

    /// `search.action.openNewEditor`: a new Search editor with the text selected in the editor in
    /// its search input, searched at once with `search.searchOnType`.
    pub fn new_search_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let seed = self.search_seed(true, window, cx);
        let id = self.open_search_editor(window, cx);
        let Some(view) = self
            .doc(id)
            .and_then(|doc| doc.search.as_ref())
            .map(|s| s.view.clone())
        else {
            return;
        };
        if let Some(seed) = seed.filter(|seed| !seed.is_empty()) {
            view.update(cx, |view, cx| {
                view.set_query(&seed, cx);
                view.focus_input(false, window, cx);
            });
            if self.settings.search.search_on_type {
                self.run_search_in(&view, cx);
            }
        }
    }

    /// `search.action.openInEditor` (Alt+Enter in the Search view): its results in a new
    /// Search editor, with its query, toggles and files.
    pub fn open_search_in_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.search_view.read(cx).has_results {
            return;
        }
        let folder = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.folder.clone());
        let order = self.settings.search.sort_order;
        let source = self.search_view.read(cx);
        let serialized = serialize_results(
            &source.results,
            order,
            source.found.limit_hit,
            folder.as_deref(),
        );
        let query = source.query.read(cx).text();
        let includes = source.includes.read(cx).text();
        let excludes = source.excludes.read(cx).text();
        let toggles = [
            (SearchToggle::MatchCase, source.match_case),
            (SearchToggle::WholeWord, source.whole_word),
            (SearchToggle::Regex, source.is_regex),
            (SearchToggle::OnlyOpenEditors, source.only_open_editors),
            (SearchToggle::UseExcludes, !source.use_excludes),
        ];
        let show_details = !includes.is_empty() || !excludes.is_empty() || !source.use_excludes;
        let id = self.open_search_editor(window, cx);
        let Some(view) = self
            .doc(id)
            .and_then(|doc| doc.search.as_ref())
            .map(|s| s.view.clone())
        else {
            return;
        };
        view.update(cx, |view, cx| {
            for (toggle, on) in toggles {
                if on {
                    view.flip(toggle);
                }
            }
            view.set_input(SearchInput::Query, &query, cx);
            view.set_input(SearchInput::Includes, &includes, cx);
            view.set_input(SearchInput::Excludes, &excludes, cx);
            view.toggle_query_details(Some(show_details), cx);
            // Its text is the search that was run: typing it in searched nothing again.
            view.mark_run(cx);
            view.focus_input(false, window, cx);
        });
        self.show_search_results(id, &serialized, cx);
        if let Some(search) = self.doc_mut(id).and_then(|doc| doc.search.as_mut()) {
            search.query = query;
        }
        cx.notify();
    }

    /// `rerunSearchEditorSearch` (Ctrl+Shift+R): the active Search editor searches again.
    pub fn rerun_search_editor_search(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.active_search_inputs() {
            self.run_search_in(&view, cx);
        }
    }

    /// The inputs of the active Search editor.
    fn active_search_inputs(&self) -> Option<Entity<SearchView>> {
        let id = self.active_search_editor()?;
        Some(self.doc(id)?.search.as_ref()?.view.clone())
    }

    /// `search.action.focusQueryEditorWidget` (Escape in a Search editor).
    pub fn focus_query_editor_widget(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.active_search_inputs() {
            view.update(cx, |view, cx| view.focus_input(false, window, cx));
        }
    }

    /// `toggleSearchEditorCaseSensitive`, `toggleSearchEditorWholeWord` and
    /// `toggleSearchEditorRegex` (Alt+C, Alt+W, Alt+R in its search input).
    pub fn toggle_search_editor_case_sensitive(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_search_editor(SearchToggle::MatchCase, cx);
    }

    pub fn toggle_search_editor_whole_word(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_search_editor(SearchToggle::WholeWord, cx);
    }

    pub fn toggle_search_editor_regex(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_search_editor(SearchToggle::Regex, cx);
    }

    fn toggle_search_editor(&mut self, toggle: SearchToggle, cx: &mut Context<Self>) {
        if let Some(view) = self.active_search_inputs() {
            view.update(cx, |view, cx| view.toggle(toggle, cx));
        }
    }

    /// A double click in a Search editor's text: the cursor goes where it was, and from there
    /// to the match.
    pub(crate) fn search_result_double_clicked(
        &mut self,
        pointer: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.active_view() else {
            return;
        };
        let Some(place) = view.read(cx).place_at(pointer, window) else {
            return;
        };
        view.update(cx, |view, _| {
            view.editor
                .set_selections(&[Selection::new(place.at, place.at)]);
        });
        self.go_to_search_result(window, cx);
    }

    /// `editor.action.revealDefinition` (F12) and a double click in a Search editor's text
    /// (`search.searchEditor.doubleClickBehaviour` `goToLocation`): the match under the cursor
    /// opens in its file, the cursor on the same character.
    pub fn go_to_search_result(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_search_editor().is_none() {
            return;
        }
        let Some(view) = self.active_view() else {
            return;
        };
        let (text, cursor) = {
            let editor = &view.read(cx).editor;
            (editor.buffer().text(), editor.primary().range().start)
        };
        let lines: Vec<&str> = text
            .split('\n')
            .map(|line| line.strip_suffix('\r').unwrap_or(line))
            .collect();
        let Some(location) = location_at(&lines, cursor.line - 1, cursor.column - 1) else {
            return;
        };
        let folder = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.folder.clone());
        let path = resolve_label(&location.label, folder.as_deref());
        let at = Position::new(location.line + 1, location.column + 1);
        let selection = Selection::new(at, at);
        self.open_file_selecting(path, Some(selection), true, false, true, window, cx);
    }
}

#[cfg(test)]
mod tests;
