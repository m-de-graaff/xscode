//! The Search view in the side bar: VS Code 1.150.0's `searchView.ts` and `searchWidget.ts`
//! (`src/vs/workbench/contrib/search/browser/`, MIT, Copyright (c) Microsoft Corporation), and
//! the commands that open it: `workbench.view.search`, `workbench.action.findInFiles`
//! (Ctrl+Shift+F) and `workbench.action.replaceInFiles` (Ctrl+Shift+H). Sizes from
//! `media/searchview.css`: the widget 2 px from the left and 12 px from the right with 6 px above
//! and below, the button that shows the replace input 16 px wide at the left, the inputs 18 px
//! in, the replace input 6 px below the search input. Its results are [`results::SearchResults`].

pub mod history;
#[cfg(test)]
mod large_search;
pub mod list;
pub mod message;
pub mod replace;
pub mod results;
pub(crate) mod run;

use gpui::{
    AnyElement, App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyContext, ParentElement, Render, Stateful,
    StatefulInteractiveElement, Styled, Window, div, prelude::*, px, rgba, svg,
};
use search::TextQuery;
use state::{SearchHistory, SearchState, SideBarView};

use crate::active_theme;
use crate::colors::Colors;
use crate::find_widget::{self, Icon};
use crate::icons;
use crate::keymap::RunCommand;
use crate::shell::Shell;
use crate::text_field::{self, FieldEvent, TextField};
use history::InputHistory;
use list::{OpenMatch, ResultsList};
use message::{Found, MessageLink, MessagePart, Scope};
use results::SearchResults;
use run::RunningSearch;

const TITLE_HEIGHT: f32 = 35.0;
const TITLE_PADDING: f32 = 20.0;
const SMALL_FONT: f32 = 11.0;
/// `.search-widgets-container`.
const WIDGET_LEFT: f32 = 2.0;
const WIDGET_RIGHT: f32 = 12.0;
const WIDGET_PADDING: f32 = 6.0;
/// `.toggle-replace-button`, and the inputs to its right.
const TOGGLE_REPLACE_WIDTH: f32 = 16.0;
const INPUT_LEFT: f32 = 18.0;
const INPUT_HEIGHT: f32 = 26.0;
const REPLACE_GAP: f32 = 6.0;
const ICON_SIZE: f32 = 16.0;
/// `.monaco-custom-toggle`, 2 px apart.
const TOGGLE_SIZE: f32 = 20.0;
const TOGGLE_GAP: f32 = 2.0;
/// The Replace All button, 4 px right of the replace input (`.replace-container .monaco-action-bar`).
const ACTION_GAP: f32 = 4.0;
const ACTION_HEIGHT: f32 = 25.0;
/// `.query-details`: at least a line high, the `...` button 25 by 16 px, 2 px past the right.
const DETAILS_MIN_HEIGHT: f32 = 13.0;
const MORE_WIDTH: f32 = 25.0;
const MORE_HEIGHT: f32 = 16.0;
const MORE_RIGHT: f32 = -2.0;
/// The files to include and exclude: 25 px inputs under 11 px labels with 4 px above.
const PATTERN_HEIGHT: f32 = 25.0;
const LABEL_PADDING: f32 = 4.0;
/// `.messages` 5 px up into the widget's padding, `.message` 22 px in with 8 px below.
const MESSAGES_TOP: f32 = -5.0;
const MESSAGE_PADDING_X: f32 = 22.0;
const MESSAGE_PADDING_BOTTOM: f32 = 8.0;
/// The progress bar at the top of the view while a search runs.
const PROGRESS_HEIGHT: f32 = 2.0;
/// The actions of the title, as the explorer's.
const TITLE_ACTION_PADDING: f32 = 2.0;
const TITLE_ACTION_GAP: f32 = 4.0;
const TITLE_ACTIONS_RIGHT: f32 = 8.0;
const TITLE_ACTION_RADIUS: f32 = 5.0;
const VIEW_GROUP: &str = "search-view";
/// `.search-editor .query-container`: 6 px above, 12 px right and below, 19 px left.
const EDITOR_WIDGET_TOP: f32 = 6.0;
const EDITOR_WIDGET_RIGHT: f32 = 12.0;
const EDITOR_WIDGET_BOTTOM: f32 = 12.0;
const EDITOR_WIDGET_LEFT: f32 = 19.0;
/// `.search-editor .search-widget .context-lines-input`: 5 px left, 2 px right, at most 50 px.
const CONTEXT_INPUT_LEFT: f32 = 5.0;
const CONTEXT_INPUT_RIGHT: f32 = 2.0;
const CONTEXT_INPUT_WIDTH: f32 = 50.0;
/// `.search-editor .message`: 7 px in.
const EDITOR_MESSAGE_LEFT: f32 = 7.0;

/// What the view tells the window: the query was typed in (search on type), the search is to
/// run now (Enter, a toggle), the replace text changed (the previews), Replace All or a link
/// under the inputs was clicked, or a match is to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchViewEvent {
    QueryChanged,
    Submit,
    ReplaceChanged,
    ReplaceAll,
    Link(MessageLink),
    Open(OpenMatch),
    /// A command of the title's actions or of a row's.
    Run(&'static str),
    /// Undo with the results focused.
    UndoReplace,
}

/// The toggles of the search and replace inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchToggle {
    MatchCase,
    WholeWord,
    Regex,
    PreserveCase,
    OnlyOpenEditors,
    UseExcludes,
    /// A Search editor's `Toggle Context Lines`.
    ContextLines,
}

/// Which input has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchInput {
    Query,
    Replace,
    Includes,
    Excludes,
}

/// The Search view.
pub struct SearchView {
    focus: FocusHandle,
    /// The search input, and the replace input below it.
    pub query: Entity<TextField>,
    pub replace: Entity<TextField>,
    /// `files to include` and `files to exclude`.
    pub includes: Entity<TextField>,
    pub excludes: Entity<TextField>,
    /// The replace input shows.
    pub replace_shown: bool,
    /// The files to include and exclude show (`...`).
    pub details_shown: bool,
    pub match_case: bool,
    pub whole_word: bool,
    /// The search input is a regular expression: text put in it from the editor is escaped.
    pub is_regex: bool,
    pub preserve_case: bool,
    /// `Search only in Open Editors` and `Use Exclude Settings and Ignore Files`.
    pub only_open_editors: bool,
    pub use_excludes: bool,
    /// There are results to replace: Replace All is enabled.
    pub has_results: bool,
    /// What was typed in each input before, for Up and Down.
    pub query_history: InputHistory,
    pub replace_history: InputHistory,
    pub include_history: InputHistory,
    pub exclude_history: InputHistory,
    /// What the last search found, and where it looked.
    pub results: SearchResults,
    pub found: Found,
    pub scope: Scope,
    /// The last search ended.
    pub done: bool,
    /// Why the query could not be searched: a regular expression that does not parse.
    pub query_error: Option<String>,
    /// The search that runs, and the one that waits for typing to stop.
    running: Option<RunningSearch>,
    debounce: Option<gpui::Task<()>>,
    /// The query and options of the last search.
    last_run: Option<String>,
    /// How the results show.
    pub list: ResultsList,
    /// The last replacement, for Undo in the results.
    pub last_replace: Option<replace::ReplaceUndo>,
    /// `Replaced 3 occurrences across 2 files with 'x'.`, until the next search.
    pub replace_message: Option<String>,
    /// The inputs of a Search editor (`SearchWidget` with `_hideReplaceToggle`): no title, no
    /// replace input and no results, which the editor below shows.
    pub in_editor: bool,
    /// A Search editor's lines around each match: the toggle, and how many.
    pub context_shown: bool,
    pub context_lines: Entity<TextField>,
}

impl EventEmitter<SearchViewEvent> for SearchView {}

impl SearchView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let field = |cx: &mut Context<Self>, placeholder: &str, context, event: SearchViewEvent| {
            let field = cx.new(|cx| TextField::new(placeholder, context, cx));
            cx.subscribe(&field, move |_, _, change: &FieldEvent, cx| {
                if matches!(change, FieldEvent::Changed) {
                    cx.emit(event.clone());
                }
            })
            .detach();
            field
        };
        let query = field(
            cx,
            "Search",
            "searchInputBoxFocus",
            SearchViewEvent::QueryChanged,
        );
        let replace = field(
            cx,
            "Replace",
            "replaceInputBoxFocus",
            SearchViewEvent::ReplaceChanged,
        );
        let includes = field(
            cx,
            "e.g. *.ts, src/**/include",
            "patternIncludesInputBoxFocus",
            SearchViewEvent::QueryChanged,
        );
        let excludes = field(
            cx,
            "e.g. *.ts, src/**/exclude",
            "patternExclusionsInputBoxFocus",
            SearchViewEvent::QueryChanged,
        );
        let context_lines = cx.new(|cx| TextField::new("", "contextLinesInputBoxFocus", cx));
        cx.subscribe(&context_lines, |view, field, change: &FieldEvent, cx| {
            if !matches!(change, FieldEvent::Changed) {
                return;
            }
            // `onDidChange`: a number shows the context, and a negative one is 0.
            let text = field.read(cx).text();
            if text.contains('-') {
                field.update(cx, |field, cx| field.set_text("0", cx));
            }
            if text != "0" {
                view.context_shown = true;
            }
            cx.emit(SearchViewEvent::Submit);
            cx.notify();
        })
        .detach();
        Self {
            focus: cx.focus_handle(),
            query,
            replace,
            includes,
            excludes,
            replace_shown: false,
            details_shown: false,
            match_case: false,
            whole_word: false,
            is_regex: false,
            preserve_case: false,
            only_open_editors: false,
            use_excludes: true,
            has_results: false,
            query_history: InputHistory::default(),
            replace_history: InputHistory::default(),
            include_history: InputHistory::default(),
            exclude_history: InputHistory::default(),
            results: SearchResults::default(),
            found: Found::default(),
            scope: Scope::default(),
            done: false,
            query_error: None,
            running: None,
            debounce: None,
            last_run: None,
            list: ResultsList::new(cx.focus_handle()),
            last_replace: None,
            replace_message: None,
            in_editor: false,
            context_shown: false,
            context_lines,
        }
    }

    /// The inputs at the top of a Search editor.
    pub fn for_editor(cx: &mut Context<Self>) -> Self {
        Self {
            in_editor: true,
            ..Self::new(cx)
        }
    }

    /// Files the search found.
    fn take_files(&mut self, files: Vec<search::FileResult>, cx: &mut Context<Self>) {
        if files.is_empty() {
            return;
        }
        for file in files {
            self.results.add(file);
        }
        self.found.files = self.results.file_count();
        self.found.matches = self.results.match_count();
        self.set_has_results(!self.results.is_empty(), cx);
    }

    /// No results, and no search running.
    pub fn clear_results(&mut self, cx: &mut Context<Self>) {
        self.running = None;
        self.debounce = None;
        self.last_run = None;
        self.results = SearchResults::default();
        self.list.reset();
        self.replace_message = None;
        self.found = Found::default();
        self.done = false;
        self.query_error = None;
        self.set_has_results(false, cx);
    }

    /// The view as it was kept for the folder.
    pub fn restore(&mut self, state: &SearchState, cx: &mut Context<Self>) {
        for (input, text) in [
            (SearchInput::Query, &state.query),
            (SearchInput::Replace, &state.replace),
            (SearchInput::Includes, &state.includes),
            (SearchInput::Excludes, &state.excludes),
        ] {
            let field = self.field(input).clone();
            field.update(cx, |field, cx| field.set_text(text, cx));
        }
        self.is_regex = state.regex;
        self.whole_word = state.whole_word;
        self.match_case = state.match_case;
        self.preserve_case = state.preserve_case;
        self.only_open_editors = state.only_open_editors;
        self.use_excludes = state.use_excludes;
        self.replace_shown = state.show_replace;
        self.details_shown = state.details_expanded;
        self.query_history = InputHistory::new(state.history.search.clone());
        self.replace_history = InputHistory::new(state.history.replace.clone());
        self.include_history = InputHistory::new(state.history.include.clone());
        self.exclude_history = InputHistory::new(state.history.exclude.clone());
        cx.notify();
    }

    /// The view, to keep for the folder.
    pub fn state(&self, cx: &App) -> SearchState {
        let text = |field: &Entity<TextField>| field.read(cx).text();
        SearchState {
            query: text(&self.query),
            replace: text(&self.replace),
            includes: text(&self.includes),
            excludes: text(&self.excludes),
            regex: self.is_regex,
            whole_word: self.whole_word,
            match_case: self.match_case,
            preserve_case: self.preserve_case,
            only_open_editors: self.only_open_editors,
            use_excludes: self.use_excludes,
            show_replace: self.replace_shown,
            details_expanded: self.details_shown,
            history: SearchHistory {
                search: self.query_history.items().to_vec(),
                replace: self.replace_history.items().to_vec(),
                include: self.include_history.items().to_vec(),
                exclude: self.exclude_history.items().to_vec(),
            },
        }
    }

    /// The query and the options that decide what a search finds.
    fn query_key(&self, cx: &App) -> String {
        let text = |field: &Entity<TextField>| field.read(cx).text();
        format!(
            "{}\0{}\0{}\0{}\0{:?}",
            text(&self.query),
            text(&self.includes),
            text(&self.excludes),
            self.context_line_count(cx),
            (
                self.match_case,
                self.whole_word,
                self.is_regex,
                self.only_open_editors,
                self.use_excludes,
            )
        )
    }

    /// `searchWidget.toggleReplace(show)`: shows or hides the replace input, or switches it.
    pub fn toggle_replace(&mut self, show: Option<bool>, cx: &mut Context<Self>) {
        self.replace_shown = show.unwrap_or(!self.replace_shown);
        cx.notify();
    }

    /// `setReplaceAllActionState`: Replace All is enabled while there are results.
    pub fn set_has_results(&mut self, has_results: bool, cx: &mut Context<Self>) {
        self.has_results = has_results;
        cx.notify();
    }

    /// `toggleQueryDetails`: shows or hides the files to include and exclude, or switches them.
    pub fn toggle_query_details(&mut self, show: Option<bool>, cx: &mut Context<Self>) {
        self.details_shown = show.unwrap_or(!self.details_shown);
        cx.notify();
    }

    /// Alt+C, Alt+W, Alt+R, Alt+P and the two toggles of the files: each searches again at once
    /// but Preserve Case, which changes the replacements.
    pub fn toggle(&mut self, toggle: SearchToggle, cx: &mut Context<Self>) {
        self.flip(toggle);
        cx.emit(if toggle == SearchToggle::PreserveCase {
            SearchViewEvent::ReplaceChanged
        } else {
            SearchViewEvent::Submit
        });
        cx.notify();
    }

    /// Sets a toggle without searching again.
    pub fn flip(&mut self, toggle: SearchToggle) {
        let flag = match toggle {
            SearchToggle::ContextLines => &mut self.context_shown,
            SearchToggle::MatchCase => &mut self.match_case,
            SearchToggle::WholeWord => &mut self.whole_word,
            SearchToggle::Regex => &mut self.is_regex,
            SearchToggle::PreserveCase => &mut self.preserve_case,
            SearchToggle::OnlyOpenEditors => &mut self.only_open_editors,
            SearchToggle::UseExcludes => &mut self.use_excludes,
        };
        *flag = !*flag;
    }

    /// `readConfigFromWidget`.
    pub fn config(&self, cx: &App) -> crate::search_editor::SearchConfig {
        crate::search_editor::SearchConfig {
            query: self.query.read(cx).text(),
            files_to_include: self.includes.read(cx).text(),
            files_to_exclude: self.excludes.read(cx).text(),
            is_regex: self.is_regex,
            is_case_sensitive: self.match_case,
            match_whole_word: self.whole_word,
            use_exclude_settings_and_ignore_files: self.use_excludes,
            context_lines: self.context_line_count(cx),
            only_open_editors: self.only_open_editors,
            show_includes_excludes: self.details_shown,
        }
    }

    /// `setSearchConfig`: the inputs and toggles say what the settings say; nothing is searched.
    pub fn apply_config(
        &mut self,
        config: &crate::search_editor::SearchConfig,
        cx: &mut Context<Self>,
    ) {
        self.match_case = config.is_case_sensitive;
        self.whole_word = config.match_whole_word;
        self.is_regex = config.is_regex;
        self.use_excludes = config.use_exclude_settings_and_ignore_files;
        self.only_open_editors = config.only_open_editors;
        for (field, text) in [
            (&self.query, &config.query),
            (&self.includes, &config.files_to_include),
            (&self.excludes, &config.files_to_exclude),
        ] {
            field.update(cx, |field, cx| field.set_text(text, cx));
        }
        self.set_context_lines(config.context_lines, cx);
        self.details_shown = config.show_includes_excludes;
        self.mark_run(cx);
        cx.notify();
    }

    /// `getContextLines`: how many lines around each match, 0 while the toggle is off.
    pub fn context_line_count(&self, cx: &App) -> usize {
        if !self.context_shown {
            return 0;
        }
        self.context_lines
            .read(cx)
            .text()
            .trim()
            .parse()
            .unwrap_or(0)
    }

    /// `setContextLines`: 0 turns the toggle off and keeps the number.
    pub fn set_context_lines(&mut self, lines: usize, cx: &mut Context<Self>) {
        self.context_shown = lines != 0;
        if lines != 0 {
            let text = lines.to_string();
            self.context_lines
                .update(cx, |field, cx| field.set_text(&text, cx));
        }
        cx.notify();
    }

    /// `modifyContextLines` (Alt+= and Alt+-): one more or one fewer; 0 turns the toggle off.
    pub fn modify_context_lines(&mut self, increase: bool, cx: &mut Context<Self>) {
        let current: i64 = self
            .context_lines
            .read(cx)
            .text()
            .trim()
            .parse()
            .unwrap_or(0);
        let modified = current + if increase { 1 } else { -1 };
        self.context_shown = modified != 0;
        let text = modified.to_string();
        self.context_lines
            .update(cx, |field, cx| field.set_text(&text, cx));
        cx.notify();
    }

    /// What the inputs hold is what was searched last: typing back to it searches nothing.
    pub fn mark_run(&mut self, cx: &mut Context<Self>) {
        self.last_run = Some(self.query_key(cx));
        self.debounce = None;
    }

    /// Puts text from the editor in the search input, escaped for a regular expression.
    pub fn set_query(&mut self, text: &str, cx: &mut Context<Self>) {
        let text = if self.is_regex {
            search::query::escape_regex(text)
        } else {
            text.to_owned()
        };
        self.set_input(SearchInput::Query, &text, cx);
    }

    /// The query of the search input and its toggles: `search.smartCase` makes a query in lower
    /// case match any case.
    pub fn text_query(&self, smart_case: bool, cx: &App) -> TextQuery {
        TextQuery::new(
            &self.query.read(cx).text(),
            self.is_regex,
            self.match_case,
            self.whole_word,
            smart_case,
        )
    }

    fn field(&self, input: SearchInput) -> &Entity<TextField> {
        match input {
            SearchInput::Query => &self.query,
            SearchInput::Replace => &self.replace,
            SearchInput::Includes => &self.includes,
            SearchInput::Excludes => &self.excludes,
        }
    }

    /// Text put in an input: what typing there would tell the window, with the cursor at its end.
    pub fn set_input(&mut self, input: SearchInput, text: &str, cx: &mut Context<Self>) {
        let field = self.field(input).clone();
        if field.read(cx).text() == text {
            return;
        }
        field.update(cx, |field, cx| {
            field.set_text(text, cx);
            let end = text.chars().count();
            field.select_chars(end..end, cx);
        });
        cx.emit(if input == SearchInput::Replace {
            SearchViewEvent::ReplaceChanged
        } else {
            SearchViewEvent::QueryChanged
        });
    }

    /// The input with the keyboard.
    pub fn focused_input(&self, window: &Window, cx: &App) -> Option<SearchInput> {
        [
            SearchInput::Query,
            SearchInput::Replace,
            SearchInput::Includes,
            SearchInput::Excludes,
        ]
        .into_iter()
        .find(|input| self.field(*input).read(cx).is_focused(window))
    }

    /// The inputs that show, in order.
    fn shown_inputs(&self) -> Vec<SearchInput> {
        let mut inputs = vec![SearchInput::Query];
        if self.replace_shown {
            inputs.push(SearchInput::Replace);
        }
        if self.details_shown {
            inputs.extend([SearchInput::Includes, SearchInput::Excludes]);
        }
        inputs
    }

    /// `search.focus.nextInputBox` and `previousInputBox` (Ctrl+Down, Ctrl+Up): the keyboard
    /// goes to the next input that shows, or the one before. Returns whether it moved.
    pub fn focus_next_input(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(input) = self.focused_input(window, cx) else {
            return false;
        };
        let inputs = self.shown_inputs();
        let Some(at) = inputs.iter().position(|shown| *shown == input) else {
            return false;
        };
        let next = if forward {
            inputs.get(at + 1)
        } else {
            at.checked_sub(1).and_then(|at| inputs.get(at))
        };
        let Some(next) = next else {
            // `selectTreeIfNotSelected`: after the last input come the results.
            return forward && self.focus_results(window, cx);
        };
        self.field(*next)
            .clone()
            .update(cx, |field, cx| field.focus_and_select(window, cx));
        true
    }

    /// `history.showPrevious` and `history.showNext` (Up and Down) in the input with the
    /// keyboard.
    pub fn show_history(&mut self, previous: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = self.focused_input(window, cx) else {
            return;
        };
        let value = self.field(input).read(cx).text();
        let history = match input {
            SearchInput::Query => &mut self.query_history,
            SearchInput::Replace => &mut self.replace_history,
            SearchInput::Includes => &mut self.include_history,
            SearchInput::Excludes => &mut self.exclude_history,
        };
        let shown = if previous {
            history.show_previous(&value)
        } else {
            Some(history.show_next(&value))
        };
        if let Some(text) = shown {
            self.set_input(input, &text, cx);
        }
    }

    /// `onSearchSubmit`: a search ran, and its inputs go in their histories.
    pub fn add_to_history(&mut self, cx: &App) {
        self.query_history.add(&self.query.read(cx).text(), false);
        self.include_history
            .add(&self.includes.read(cx).text(), false);
        self.exclude_history
            .add(&self.excludes.read(cx).text(), false);
    }

    /// `searchWidget.focus(select, focusReplace)`: the replace input takes the keyboard when it
    /// shows and `focus_replace`; the text is selected.
    pub fn focus_input(
        &mut self,
        focus_replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let field = if focus_replace && self.replace_shown {
            &self.replace
        } else {
            &self.query
        };
        field.update(cx, |field, cx| field.focus_and_select(window, cx));
    }

    /// `closeReplaceInFilesWidget` (Escape in the replace input): hides it, and the keyboard
    /// goes to the search input.
    pub fn close_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_replace(Some(false), cx);
        self.focus_input(false, window, cx);
    }

    fn key_context(&self) -> KeyContext {
        let mut context = KeyContext::default();
        // The Search editor's keys go by `inSearchEditor`, which its editor area gives.
        if self.in_editor {
            return context;
        }
        context.add("searchViewletFocus");
        context.add("searchViewletVisible");
        if self.has_results {
            context.add("hasSearchResult");
        }
        if self.replace_shown {
            context.add("replaceActive");
        }
        context
    }
}

impl Focusable for SearchView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// An input with its toggles inside, at the right.
fn input_box(
    name: &'static str,
    field: &Entity<TextField>,
    height: f32,
    toggles: Vec<AnyElement>,
    focused: bool,
    colors: &Colors,
) -> Div {
    let border = if focused {
        colors.focus_border
    } else {
        colors.input_border
    };
    div()
        .debug_selector(move || name.into())
        .key_context("historyNavigationWidgetFocus")
        .flex_none()
        .flex()
        .items_center()
        .h(px(height))
        .pl(px(4.0))
        .pr(px(2.0))
        .rounded(px(2.0))
        .bg(rgba(colors.input_bg))
        .border_1()
        .border_color(rgba(border))
        .child(field.clone())
        .children(toggles)
}

/// A toggle in an input, drawn as the find widget's.
fn toggle_button(
    name: &'static str,
    checked: bool,
    shape: impl IntoElement,
    colors: &Colors,
) -> Stateful<Div> {
    div()
        .id(name)
        .debug_selector(move || name.into())
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(TOGGLE_SIZE))
        .ml(px(TOGGLE_GAP))
        .rounded(px(3.0))
        .border_1()
        .border_color(rgba(if checked {
            colors.option_active_border
        } else {
            0
        }))
        .when(checked, |toggle| toggle.bg(rgba(colors.option_active_bg)))
        .hover({
            let hover = colors.option_hover;
            move |style| style.bg(rgba(hover))
        })
        .child(shape)
}

fn shape(data: &'static str, color: u32) -> impl IntoElement {
    svg()
        .data(data.as_bytes())
        .size(px(ICON_SIZE))
        .flex_none()
        .text_color(rgba(color))
}

impl SearchView {
    fn toggle_element(
        &self,
        name: &'static str,
        toggle: SearchToggle,
        checked: bool,
        icon: impl IntoElement,
        colors: &Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        toggle_button(name, checked, icon, colors)
            .on_click(cx.listener(move |view, _, _, cx| view.toggle(toggle, cx)))
            .into_any_element()
    }

    fn option_color(checked: bool, colors: &Colors) -> u32 {
        if checked {
            colors.option_active_fg
        } else {
            colors.icon
        }
    }

    fn render_widget(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let colors = active_theme::colors(cx);
        let color = |checked| Self::option_color(checked, &colors);
        let find_toggles = vec![
            self.toggle_element(
                "search-match-case",
                SearchToggle::MatchCase,
                self.match_case,
                find_widget::icon(Icon::CaseSensitive, color(self.match_case)),
                &colors,
                cx,
            ),
            self.toggle_element(
                "search-whole-word",
                SearchToggle::WholeWord,
                self.whole_word,
                find_widget::icon(Icon::WholeWord, color(self.whole_word)),
                &colors,
                cx,
            ),
            self.toggle_element(
                "search-regex",
                SearchToggle::Regex,
                self.is_regex,
                find_widget::icon(Icon::Regex, color(self.is_regex)),
                &colors,
                cx,
            ),
        ];
        let in_editor = self.in_editor;
        let input_left = if in_editor { 0.0 } else { INPUT_LEFT };
        let focused = |field: &Entity<TextField>| field.read(&*cx).is_focused(window);
        let query_focused = focused(&self.query);
        let replace_focused = focused(&self.replace);
        let includes_focused = focused(&self.includes);
        let excludes_focused = focused(&self.excludes);
        let query = input_box(
            "search-input",
            &self.query,
            INPUT_HEIGHT,
            find_toggles,
            query_focused,
            &colors,
        )
        .ml(px(input_left))
        .when(self.query_error.is_some(), |input| {
            input.border_color(rgba(colors.input_error_border))
        });
        // A Search editor's search input has the number of context lines and its toggle after it.
        let query = if in_editor {
            let context_focused = focused(&self.context_lines);
            let toggle = self.toggle_element(
                "search-context-lines-toggle",
                SearchToggle::ContextLines,
                self.context_shown,
                shape(icons::LIST, color(self.context_shown)),
                &colors,
                cx,
            );
            div()
                .flex()
                .flex_row()
                .items_center()
                .child(query.flex_1().min_w(px(0.0)))
                .child(
                    input_box(
                        "search-context-lines",
                        &self.context_lines,
                        INPUT_HEIGHT,
                        Vec::new(),
                        context_focused,
                        &colors,
                    )
                    .flex_none()
                    .w(px(CONTEXT_INPUT_WIDTH))
                    .ml(px(CONTEXT_INPUT_LEFT))
                    .mr(px(CONTEXT_INPUT_RIGHT)),
                )
                .child(toggle)
        } else {
            query
        };
        let chevron = if self.replace_shown {
            icons::CHEVRON_DOWN
        } else {
            icons::CHEVRON_RIGHT
        };
        let toggle_replace = (!in_editor).then(|| {
            div()
                .id("search-toggle-replace")
                .debug_selector(|| "search-toggle-replace".into())
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(px(TOGGLE_REPLACE_WIDTH))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(3.0))
                .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
                .on_click(cx.listener(|view, _, _, cx| view.toggle_replace(None, cx)))
                .child(shape(chevron, colors.icon))
        });
        let replace_row = (self.replace_shown && !in_editor).then(|| {
            let preserve_case = vec![self.toggle_element(
                "search-preserve-case",
                SearchToggle::PreserveCase,
                self.preserve_case,
                find_widget::icon(Icon::CaseUpper, color(self.preserve_case)),
                &colors,
                cx,
            )];
            let enabled = self.has_results;
            let replace_all = div()
                .id("search-replace-all")
                .debug_selector(|| "search-replace-all".into())
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .ml(px(ACTION_GAP))
                .size(px(TOGGLE_SIZE))
                .rounded(px(5.0))
                .when(enabled, |button| {
                    button
                        .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(SearchViewEvent::ReplaceAll)))
                })
                .child(find_widget::icon(
                    Icon::ReplaceAll,
                    if enabled {
                        colors.icon
                    } else {
                        colors.icon_disabled
                    },
                ));
            div()
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .ml(px(INPUT_LEFT))
                .child(
                    input_box(
                        "search-replace-input",
                        &self.replace,
                        INPUT_HEIGHT,
                        preserve_case,
                        replace_focused,
                        &colors,
                    )
                    .flex_1()
                    .min_w(px(0.0)),
                )
                .child(
                    div()
                        .h(px(ACTION_HEIGHT))
                        .flex()
                        .items_center()
                        .child(replace_all),
                )
        });
        let search_widget = div()
            .relative()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(REPLACE_GAP))
            .children(toggle_replace)
            .child(query)
            .children(replace_row);
        let more = div()
            .id("search-toggle-details")
            .debug_selector(|| "search-toggle-details".into())
            .absolute()
            .top_0()
            .right(px(MORE_RIGHT))
            .w(px(MORE_WIDTH))
            .h(px(MORE_HEIGHT))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|view, _, _, cx| view.toggle_query_details(None, cx)))
            .child(shape(icons::ELLIPSIS, colors.icon));
        let label = |text: &'static str| {
            div()
                .pt(px(LABEL_PADDING))
                .text_size(px(SMALL_FONT))
                .text_color(rgba(colors.side_bar_fg))
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(text)
        };
        let files = self.details_shown.then(|| {
            let open_editors = vec![self.toggle_element(
                "search-only-open-editors",
                SearchToggle::OnlyOpenEditors,
                self.only_open_editors,
                shape(icons::BOOK_OPEN, color(self.only_open_editors)),
                &colors,
                cx,
            )];
            let use_excludes = vec![self.toggle_element(
                "search-use-excludes",
                SearchToggle::UseExcludes,
                self.use_excludes,
                shape(icons::FUNNEL_X, color(self.use_excludes)),
                &colors,
                cx,
            )];
            div()
                .flex()
                .flex_col()
                .pb(px(LABEL_PADDING))
                .child(label("files to include"))
                .child(input_box(
                    "search-includes",
                    &self.includes,
                    PATTERN_HEIGHT,
                    open_editors,
                    includes_focused,
                    &colors,
                ))
                .child(label("files to exclude"))
                .child(input_box(
                    "search-excludes",
                    &self.excludes,
                    PATTERN_HEIGHT,
                    use_excludes,
                    excludes_focused,
                    &colors,
                ))
        });
        let details = div()
            .debug_selector(|| "search-details".into())
            .relative()
            .flex_none()
            .min_h(px(DETAILS_MIN_HEIGHT))
            .ml(px(input_left))
            .child(more)
            .children(files);
        let widget = div()
            .flex_none()
            .flex()
            .flex_col()
            .child(search_widget)
            .child(details);
        if in_editor {
            widget
                .ml(px(EDITOR_WIDGET_LEFT))
                .mr(px(EDITOR_WIDGET_RIGHT))
                .pt(px(EDITOR_WIDGET_TOP))
                .pb(px(EDITOR_WIDGET_BOTTOM))
        } else {
            widget
                .ml(px(WIDGET_LEFT))
                .mr(px(WIDGET_RIGHT))
                .py(px(WIDGET_PADDING))
        }
    }
}

impl SearchView {
    /// The line under the inputs, and the warning when `search.maxResults` cut the search.
    fn render_messages(&self, colors: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let mut lines: Vec<Vec<MessagePart>> = Vec::new();
        if let Some(error) = &self.query_error {
            lines.push(vec![MessagePart::Text(error.clone())]);
        } else if self.in_editor {
            // The editor's text says what was found.
        } else if let Some(replaced) = &self.replace_message {
            lines.push(vec![MessagePart::Text(replaced.clone())]);
        } else {
            let line = message::message(&self.found, self.done, &self.scope);
            if !line.is_empty() {
                lines.push(line);
            }
            if self.done && self.found.limit_hit {
                lines.push(vec![MessagePart::Text(
                    message::MAX_RESULTS_WARNING.to_owned(),
                )]);
            }
        }
        if lines.is_empty() {
            return None;
        }
        let link_fg = colors.text_link_fg;
        let messages = lines.into_iter().enumerate().map(|(row, parts)| {
            let pieces = parts.into_iter().enumerate().map(|(at, part)| match part {
                MessagePart::Text(text) => div().child(text).into_any_element(),
                MessagePart::Link(label, link) => div()
                    .id(("search-message-link", row * 100 + at))
                    .debug_selector(move || format!("search-link-{label}"))
                    .text_color(rgba(link_fg))
                    .cursor_pointer()
                    .hover(|style| style.underline())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(SearchViewEvent::Link(link));
                    }))
                    .child(label)
                    .into_any_element(),
            });
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .pl(px(if self.in_editor {
                    EDITOR_MESSAGE_LEFT
                } else {
                    MESSAGE_PADDING_X
                }))
                .pr(px(MESSAGE_PADDING_X))
                .pb(px(MESSAGE_PADDING_BOTTOM))
                .children(pieces)
        });
        Some(
            div()
                .debug_selector(|| "search-messages".into())
                .flex_none()
                .mt(px(MESSAGES_TOP))
                .text_color(rgba(colors.search_results_info_fg))
                .children(messages),
        )
    }
}

impl SearchView {
    /// The actions of the title (`searchActionsTopBar.ts`, in their `order`): Refresh, Clear
    /// Search Results, View as Tree or List, and Collapse All or Expand All. They show while the
    /// pointer is over the view or the view has the keyboard.
    fn render_title_actions(
        &self,
        colors: &Colors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let has_pattern = !self.query.read(cx).text().is_empty();
        let has_input = has_pattern
            || [&self.replace, &self.includes, &self.excludes]
                .iter()
                .any(|field| !field.read(cx).text().is_empty());
        let has_results = !self.results.is_empty();
        let tree = self.list.mode == settings::SearchViewMode::Tree;
        let collapse = !has_results || self.has_some_collapsible();
        let colors = *colors;
        let action =
            |name: &'static str, shape: &'static str, command: &'static str, enabled: bool| {
                let color = if enabled {
                    colors.side_bar_section_fg
                } else {
                    colors.icon_disabled
                };
                div()
                    .id(name)
                    .debug_selector(move || name.into())
                    .flex_none()
                    .ml(px(TITLE_ACTION_GAP))
                    .p(px(TITLE_ACTION_PADDING))
                    .rounded(px(TITLE_ACTION_RADIUS))
                    .when(enabled, |action| {
                        action
                            .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(SearchViewEvent::Run(command));
                            }))
                    })
                    .child(
                        svg()
                            .data(shape.as_bytes())
                            .size(px(ICON_SIZE))
                            .text_color(rgba(color)),
                    )
            };
        let (tree_name, tree_icon, tree_command) = if tree {
            (
                "search-view-as-list",
                icons::LIST,
                "search.action.viewAsList",
            )
        } else {
            (
                "search-view-as-tree",
                icons::LIST_TREE,
                "search.action.viewAsTree",
            )
        };
        let (fold_name, fold_icon, fold_command) = if collapse {
            (
                "search-collapse-all",
                icons::COLLAPSE_ALL,
                "search.action.collapseSearchResults",
            )
        } else {
            (
                "search-expand-all",
                icons::EXPAND_ALL,
                "search.action.expandSearchResults",
            )
        };
        let focused = self.focus.contains_focused(window, cx);
        div()
            .ml_auto()
            .mr(px(TITLE_ACTIONS_RIGHT))
            .flex()
            .items_center()
            .invisible()
            .group_hover(VIEW_GROUP, |style| style.visible())
            .when(focused, |actions| actions.visible())
            .child(action(
                "search-refresh",
                icons::REFRESH,
                "search.action.refreshSearchResults",
                has_pattern,
            ))
            .child(action(
                "search-clear",
                icons::LIST_X,
                "search.action.clearSearchResults",
                has_results || has_input,
            ))
            .child(action(tree_name, tree_icon, tree_command, has_results))
            .child(action(fold_name, fold_icon, fold_command, has_results))
    }
}

impl SearchView {
    /// A Search editor's inputs, and the bar at their top while its search runs.
    fn render_in_editor(
        &mut self,
        colors: &Colors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let widget = self.render_widget(window, cx).capture_action(cx.listener(
            |_, command: &RunCommand, _, cx| {
                if text_field::is_line_break(command) {
                    cx.emit(SearchViewEvent::Submit);
                    cx.stop_propagation();
                }
            },
        ));
        let progress = self.running.is_some().then(|| {
            div()
                .debug_selector(|| "search-progress".into())
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(PROGRESS_HEIGHT))
                .bg(rgba(colors.progress_bar_bg))
        });
        let messages = self.render_messages(colors, cx);
        div()
            .debug_selector(|| "search-editor-widget".into())
            .key_context(self.key_context())
            .track_focus(&self.focus)
            .relative()
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .child(widget)
            .children(messages)
            .children(progress)
    }
}

impl Render for SearchView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = active_theme::colors(cx);
        if self.in_editor {
            return self.render_in_editor(&colors, window, cx);
        }
        let title_actions = self.render_title_actions(&colors, window, cx);
        let title = div()
            .flex_none()
            .h(px(TITLE_HEIGHT))
            .pl(px(TITLE_PADDING))
            .flex()
            .items_center()
            .text_size(px(SMALL_FONT))
            .text_color(rgba(colors.side_bar_title_fg))
            .child("SEARCH")
            .child(title_actions);
        // Enter in an input searches: it comes as the command that types a line break.
        let widget = self.render_widget(window, cx).capture_action(cx.listener(
            |_, command: &RunCommand, _, cx| {
                if text_field::is_line_break(command) {
                    cx.emit(SearchViewEvent::Submit);
                    cx.stop_propagation();
                }
            },
        ));
        let progress = self.running.is_some().then(|| {
            div()
                .debug_selector(|| "search-progress".into())
                .absolute()
                .top(px(TITLE_HEIGHT))
                .left_0()
                .right_0()
                .h(px(PROGRESS_HEIGHT))
                .bg(rgba(colors.progress_bar_bg))
        });
        let messages = self.render_messages(&colors, cx);
        let results = self.render_results(&colors, window, cx);
        div()
            .debug_selector(|| "search-view".into())
            .key_context(self.key_context())
            .track_focus(&self.focus)
            .group(VIEW_GROUP)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(title)
            .child(widget)
            .children(messages)
            .children(results)
            .children(progress)
    }
}

/// The commands of the Search view.
impl Shell {
    /// `workbench.view.search`: shows the Search view and puts the keyboard in its search input.
    pub fn show_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_side_bar_view(SideBarView::Search, cx);
        self.search_view
            .update(cx, |view, cx| view.focus_input(false, window, cx));
    }

    /// `workbench.action.findInFiles` (Ctrl+Shift+F).
    /// With `search.mode` `newEditor` or `reuseEditor` it searches in a Search editor instead.
    pub fn find_in_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.settings.search.mode {
            settings::SearchMode::View => {}
            settings::SearchMode::NewEditor => {
                return self.open_new_search_editor(false, window, cx);
            }
            settings::SearchMode::ReuseEditor => {
                return self.open_new_search_editor(true, window, cx);
            }
        }
        self.find_or_replace_in_files(false, window, cx);
    }

    /// `workbench.action.replaceInFiles` (Ctrl+Shift+H).
    pub fn replace_in_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_or_replace_in_files(true, window, cx);
    }

    /// `findOrReplaceInFiles`: shows the Search view with the replace input shown or hidden, and
    /// the text selected in the editor in its search input; the word at the cursor too when
    /// finding and `search.seedWithNearestWord` is on. With text put there, Replace in Files puts
    /// the keyboard in the replace input.
    fn find_or_replace_in_files(
        &mut self,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let seed = self.search_seed(!replace, window, cx);
        self.show_side_bar_view(SideBarView::Search, cx);
        self.search_view.update(cx, |view, cx| {
            view.toggle_replace(Some(replace), cx);
            if let Some(text) = &seed {
                view.set_query(text, cx);
            }
            view.focus_input(seed.is_some(), window, cx);
        });
    }

    /// `getSearchTextFromEditor`: nothing while the keyboard is in the Search view.
    pub(crate) fn search_seed(
        &self,
        allow_word: bool,
        window: &Window,
        cx: &App,
    ) -> Option<String> {
        if self
            .search_view
            .focus_handle(cx)
            .contains_focused(window, cx)
        {
            return None;
        }
        let allow_word = allow_word && self.settings.search.seed_with_nearest_word;
        self.active_view()?.read(cx).editor.search_seed(allow_word)
    }

    /// `toggleSearchCaseSensitive` (Alt+C), `toggleSearchWholeWord` (Alt+W),
    /// `toggleSearchRegex` (Alt+R) and `toggleSearchPreserveCase` (Alt+P).
    pub fn toggle_search_case_sensitive(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_search(SearchToggle::MatchCase, cx);
    }

    pub fn toggle_search_whole_word(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_search(SearchToggle::WholeWord, cx);
    }

    pub fn toggle_search_regex(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_search(SearchToggle::Regex, cx);
    }

    pub fn toggle_search_preserve_case(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_search(SearchToggle::PreserveCase, cx);
    }

    fn toggle_search(&mut self, toggle: SearchToggle, cx: &mut Context<Self>) {
        self.search_view
            .update(cx, |view, cx| view.toggle(toggle, cx));
    }

    /// `workbench.action.search.toggleQueryDetails` (Ctrl+Shift+J).
    pub fn toggle_query_details(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.search_view
            .update(cx, |view, cx| view.toggle_query_details(None, cx));
    }

    /// `closeReplaceInFilesWidget` (Escape in the replace input).
    pub fn close_replace_in_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_view
            .update(cx, |view, cx| view.close_replace(window, cx));
    }

    /// `search.focus.nextInputBox` (Ctrl+Down).
    pub fn focus_next_search_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_view.update(cx, |view, cx| {
            view.focus_next_input(true, window, cx);
        });
    }

    /// `search.focus.previousInputBox` (Ctrl+Up).
    pub fn focus_previous_search_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_view.update(cx, |view, cx| {
            view.focus_next_input(false, window, cx);
        });
    }

    /// `history.showPrevious` (Up) in the Search view's inputs.
    pub fn show_previous_in_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_view
            .update(cx, |view, cx| view.show_history(true, window, cx));
    }

    /// `history.showNext` (Down).
    pub fn show_next_in_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_view
            .update(cx, |view, cx| view.show_history(false, window, cx));
    }

    /// A click on the Search item: hides the side bar while it shows the Search view.
    pub fn click_search_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.layout.side_bar_hidden && self.layout.side_bar_view == SideBarView::Search {
            self.toggle_side_bar(window, cx);
        } else {
            self.show_search(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
    use state::StateStore;

    use super::*;
    use crate::keymap;

    fn start(
        cx: &mut TestAppContext,
        store: Option<Rc<StateStore>>,
    ) -> (Entity<Shell>, &mut VisualTestContext) {
        cx.update(keymap::install);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            Shell::new(Arc::new(backend::LocalBackend), store, window, cx)
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        (shell, cx)
    }

    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
        cx.run_until_parked();
    }

    fn click(name: &'static str, cx: &mut VisualTestContext) {
        let bounds = cx
            .debug_bounds(name)
            .unwrap_or_else(|| panic!("no element {name}"));
        cx.simulate_click(bounds.center(), Modifiers::none());
        cx.run_until_parked();
    }

    fn shown(name: &'static str, cx: &mut VisualTestContext) -> bool {
        cx.debug_bounds(name).is_some()
    }

    /// The search input's text, and whether the search input and the replace input have the
    /// keyboard.
    fn inputs(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (String, bool, bool) {
        cx.update(|window, cx| {
            let view = shell.read(cx).search_view.read(cx);
            (
                view.query.read(cx).text(),
                view.query.read(cx).is_focused(window),
                view.replace.read(cx).is_focused(window),
            )
        })
    }

    /// A new file with `text` typed in it.
    fn type_file(shell: &Entity<Shell>, text: &str, cx: &mut VisualTestContext) {
        run(shell, "workbench.action.files.newUntitledFile", cx);
        cx.simulate_input(text);
        cx.run_until_parked();
    }

    #[gpui::test]
    fn the_search_item_is_below_the_explorer_item(cx: &mut TestAppContext) {
        let (_shell, cx) = start(cx, None);
        let search = cx.debug_bounds("activity-search").unwrap();
        assert_eq!(search.origin.y, px(35.0 + 48.0));
        assert_eq!(search.size, size(px(48.0), px(48.0)));
        assert!(!shown("activity-search-indicator", cx));
    }

    #[gpui::test]
    fn the_search_item_shows_the_search_view_and_hides_it(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        click("activity-search", cx);
        assert!(shown("search-view", cx));
        assert!(shown("activity-search-indicator", cx));
        assert!(!shown("activity-explorer-indicator", cx));
        assert!(inputs(&shell, cx).1);
        click("activity-search", cx);
        assert!(!shown("side-bar", cx));
        click("activity-search", cx);
        assert!(shown("search-view", cx));
        // The Explorer item switches back without hiding the side bar.
        click("activity-explorer", cx);
        assert!(shown("side-bar", cx));
        assert!(!shown("search-view", cx));
        assert!(shown("activity-explorer-indicator", cx));
    }

    #[gpui::test]
    fn ctrl_shift_f_puts_the_selected_text_in_the_search_input(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        type_file(&shell, "let pizza = 1;", cx);
        cx.simulate_keystrokes("shift-home");
        cx.simulate_keystrokes("ctrl-shift-f");
        cx.run_until_parked();
        assert!(shown("search-view", cx));
        assert!(!shown("search-replace-input", cx));
        assert_eq!(inputs(&shell, cx), ("let pizza = 1;".into(), true, false));
        // Again from the Search view, it keeps what is there.
        cx.simulate_keystrokes("ctrl-shift-f");
        cx.run_until_parked();
        assert_eq!(inputs(&shell, cx).0, "let pizza = 1;");
    }

    #[gpui::test]
    fn the_word_at_the_cursor_only_with_seed_with_nearest_word(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        type_file(&shell, "let pizza", cx);
        run(&shell, "workbench.action.findInFiles", cx);
        assert_eq!(inputs(&shell, cx).0, "");
        cx.update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.settings.search.seed_with_nearest_word = true
            })
        });
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_editor(window, cx)));
        run(&shell, "workbench.action.findInFiles", cx);
        assert_eq!(inputs(&shell, cx).0, "pizza");
        // Replace in Files takes only a selection.
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_editor(window, cx)));
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell
                    .search_view
                    .update(cx, |view, cx| view.set_query("", cx))
            })
        });
        run(&shell, "workbench.action.replaceInFiles", cx);
        assert_eq!(inputs(&shell, cx), (String::new(), true, false));
    }

    #[gpui::test]
    fn ctrl_shift_h_shows_the_replace_input(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        type_file(&shell, "foo bar", cx);
        cx.simulate_keystrokes("ctrl-shift-h");
        cx.run_until_parked();
        assert!(shown("search-replace-input", cx));
        assert_eq!(inputs(&shell, cx), (String::new(), true, false));
        // With text from the editor, the replace input takes the keyboard.
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_editor(window, cx)));
        cx.simulate_keystrokes("shift-home");
        cx.simulate_keystrokes("ctrl-shift-h");
        cx.run_until_parked();
        assert_eq!(inputs(&shell, cx), ("foo bar".into(), false, true));
        // Find in Files hides it again.
        cx.simulate_keystrokes("ctrl-shift-f");
        cx.run_until_parked();
        assert!(!shown("search-replace-input", cx));
    }

    #[gpui::test]
    fn a_regular_expression_gets_the_text_escaped(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        type_file(&shell, "a.b(c)", cx);
        cx.simulate_keystrokes("shift-home");
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.search_view.update(cx, |view, _| view.is_regex = true)
            })
        });
        run(&shell, "workbench.action.findInFiles", cx);
        assert_eq!(inputs(&shell, cx).0, r"a\.b\(c\)");
    }

    #[gpui::test]
    fn the_button_at_the_left_shows_and_hides_the_replace_input(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.view.search", cx);
        let button = cx.debug_bounds("search-toggle-replace").unwrap();
        let input = cx.debug_bounds("search-input").unwrap();
        assert_eq!(button.size.width, px(16.0));
        assert_eq!(input.origin.x - button.origin.x, px(18.0));
        click("search-toggle-replace", cx);
        let replace = cx.debug_bounds("search-replace-input").unwrap();
        assert_eq!(replace.origin.y, input.origin.y + px(26.0 + 6.0));
        click("search-toggle-replace", cx);
        assert!(!shown("search-replace-input", cx));
    }

    #[gpui::test]
    fn ctrl_b_and_ctrl_0_bring_back_the_search_view(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.view.search", cx);
        cx.simulate_keystrokes("ctrl-b");
        cx.run_until_parked();
        assert!(!shown("side-bar", cx));
        cx.simulate_keystrokes("ctrl-b");
        cx.run_until_parked();
        assert!(shown("search-view", cx));
        assert!(inputs(&shell, cx).1);
        run(&shell, "workbench.action.toggleSidebarVisibility", cx);
        cx.simulate_keystrokes("ctrl-0");
        cx.run_until_parked();
        assert!(shown("search-view", cx));
        cx.simulate_keystrokes("ctrl-shift-e");
        cx.run_until_parked();
        assert!(!shown("search-view", cx));
    }

    #[gpui::test]
    fn the_search_view_shows_again_after_a_restart(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let store = Rc::new(StateStore::open(dir.path()).unwrap());
        let (shell, window) = start(cx, Some(store.clone()));
        run(&shell, "workbench.view.search", window);
        assert_eq!(
            store.load_layout().unwrap().side_bar_view,
            SideBarView::Search
        );
        let (_shell, window) = start(cx, Some(store));
        assert!(shown("search-view", window));
    }

    /// The view, its events counted.
    fn events(
        shell: &Entity<Shell>,
        cx: &mut VisualTestContext,
    ) -> Rc<std::cell::RefCell<Vec<SearchViewEvent>>> {
        let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
        let record = seen.clone();
        cx.update(|_, cx| {
            let view = shell.read(cx).search_view.clone();
            cx.subscribe(&view, move |_, event: &SearchViewEvent, _| {
                record.borrow_mut().push(event.clone());
            })
            .detach();
        });
        seen
    }

    fn view<R>(
        shell: &Entity<Shell>,
        cx: &mut VisualTestContext,
        read: impl FnOnce(&SearchView, &Window, &App) -> R,
    ) -> R {
        cx.update(|window, cx| read(shell.read(cx).search_view.read(cx), window, cx))
    }

    #[gpui::test]
    fn alt_keys_and_the_toggles_change_the_query(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.view.search", cx);
        let seen = events(&shell, cx);
        cx.simulate_input("Foo");
        cx.run_until_parked();
        assert_eq!(seen.borrow().len(), 3);
        let alt = Modifiers {
            alt: true,
            ..Modifiers::none()
        };
        cx.simulate_modifiers_change(alt);
        cx.simulate_keystrokes("alt-c alt-w alt-r");
        cx.simulate_modifiers_change(Modifiers::none());
        cx.run_until_parked();
        let query = view(&shell, cx, |view, _, cx| view.text_query(true, cx));
        assert!(query.is_case_sensitive && query.is_word_match && query.is_regex);
        assert!(shown("search-match-case", cx));
        click("search-match-case", cx);
        // Smart case: a query with capitals matches case.
        let query = view(&shell, cx, |view, _, cx| view.text_query(true, cx));
        assert!(query.is_case_sensitive);
        let query = view(&shell, cx, |view, _, cx| view.text_query(false, cx));
        assert!(!query.is_case_sensitive);
        // Preserve Case changes only the replacements.
        cx.simulate_modifiers_change(alt);
        cx.simulate_keystrokes("alt-p");
        cx.simulate_modifiers_change(Modifiers::none());
        cx.run_until_parked();
        assert!(view(&shell, cx, |view, _, _| view.preserve_case));
        // The toggles search again at once.
        use SearchViewEvent::{ReplaceChanged, Submit};
        assert_eq!(
            seen.borrow()[3..],
            [Submit, Submit, Submit, Submit, ReplaceChanged]
        );
    }

    #[gpui::test]
    fn ctrl_shift_j_shows_the_files_to_include_and_exclude(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.view.search", cx);
        assert!(!shown("search-includes", cx));
        let details = cx.debug_bounds("search-details").unwrap();
        assert_eq!(details.size.height, px(13.0));
        let more = cx.debug_bounds("search-toggle-details").unwrap();
        assert_eq!(more.size, size(px(25.0), px(16.0)));
        assert_eq!(
            more.origin.x + more.size.width,
            details.origin.x + details.size.width + px(2.0)
        );
        cx.simulate_keystrokes("ctrl-shift-j");
        cx.run_until_parked();
        let includes = cx.debug_bounds("search-includes").unwrap();
        let excludes = cx.debug_bounds("search-excludes").unwrap();
        assert_eq!(includes.size.height, px(25.0));
        assert_eq!(includes.origin.x, details.origin.x);
        assert!(excludes.origin.y > includes.origin.y + px(25.0));
        assert!(view(&shell, cx, |view, _, _| view.use_excludes));
        click("search-use-excludes", cx);
        click("search-only-open-editors", cx);
        assert!(view(&shell, cx, |view, _, _| !view.use_excludes
            && view.only_open_editors));
        click("search-toggle-details", cx);
        assert!(!shown("search-includes", cx));
    }

    #[gpui::test]
    fn ctrl_down_and_ctrl_up_go_through_the_inputs_that_show(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.action.replaceInFiles", cx);
        run(&shell, "workbench.action.search.toggleQueryDetails", cx);
        let focused = |cx: &mut VisualTestContext| {
            view(&shell, cx, |view, window, cx| {
                view.focused_input(window, cx)
            })
        };
        assert_eq!(focused(cx), Some(SearchInput::Query));
        for expected in [
            SearchInput::Replace,
            SearchInput::Includes,
            SearchInput::Excludes,
            SearchInput::Excludes,
        ] {
            cx.simulate_keystrokes("ctrl-down");
            cx.run_until_parked();
            assert_eq!(focused(cx), Some(expected));
        }
        cx.simulate_keystrokes("ctrl-up ctrl-up");
        cx.run_until_parked();
        assert_eq!(focused(cx), Some(SearchInput::Replace));
        // Escape in the replace input hides it.
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!shown("search-replace-input", cx));
        assert_eq!(focused(cx), Some(SearchInput::Query));
    }

    #[gpui::test]
    fn up_and_down_go_through_what_was_searched(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.view.search", cx);
        for text in ["one", "two"] {
            cx.update(|_, cx| {
                shell.update(cx, |shell, cx| {
                    shell.search_view.update(cx, |view, cx| {
                        view.set_input(SearchInput::Query, text, cx);
                        view.add_to_history(cx);
                    })
                })
            });
        }
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.search_view.update(cx, |view, cx| {
                    view.set_input(SearchInput::Query, "", cx);
                })
            })
        });
        cx.simulate_input("thr");
        cx.simulate_keystrokes("up");
        cx.run_until_parked();
        assert_eq!(inputs(&shell, cx).0, "two");
        cx.simulate_keystrokes("up up");
        cx.run_until_parked();
        assert_eq!(inputs(&shell, cx).0, "one");
        cx.simulate_keystrokes("down down");
        cx.run_until_parked();
        assert_eq!(inputs(&shell, cx).0, "thr");
        // Typing goes on at the end.
        cx.simulate_input("ee");
        cx.run_until_parked();
        assert_eq!(inputs(&shell, cx).0, "three");
    }

    #[gpui::test]
    fn replace_all_is_enabled_only_with_results(cx: &mut TestAppContext) {
        let (shell, cx) = start(cx, None);
        run(&shell, "workbench.action.replaceInFiles", cx);
        let seen = events(&shell, cx);
        let input = cx.debug_bounds("search-replace-input").unwrap();
        let button = cx.debug_bounds("search-replace-all").unwrap();
        assert_eq!(button.origin.x, input.origin.x + input.size.width + px(4.0));
        click("search-replace-all", cx);
        assert!(seen.borrow().is_empty());
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell
                    .search_view
                    .update(cx, |view, cx| view.set_has_results(true, cx))
            })
        });
        click("search-replace-all", cx);
        assert_eq!(*seen.borrow(), [SearchViewEvent::ReplaceAll]);
    }
}
