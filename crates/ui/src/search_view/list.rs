//! The Search view's results, as VS Code 1.150.0 shows them: the renderers of folders, files and
//! matches of `searchResultsView.ts`, and the tree's commands of `searchView.ts` and
//! `searchActionsNav.ts` (`selectNextMatch`, `selectPreviousMatch`, `search.action.openResult`,
//! collapse and expand all, view as tree or list). Sizes from `media/searchview.css` and
//! `countBadge.css`: rows 22 px, indented 8 px a level after a 16 px twistie; a match's line
//! number 7 px in and 4 px before the text, at 0.9 of the font and 0.7 of the opacity; the count
//! badge at least 18 by 18 px, 5 px across, rounded 11 px, 12 px from the right.
//! MIT, Copyright (c) Microsoft Corporation.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use buffer::{Position, Selection};
use gpui::{
    AnyElement, Context, Div, FocusHandle, HighlightStyle, KeyContext, MouseButton, ScrollEvent,
    SharedString, StyledText, Window, canvas, div, prelude::*, px, rgba, svg,
};
use search::TextRange;
use settings::{CollapseResults, SearchOptions, SearchSortOrder, SearchViewMode};
use theme::ItemKind;

use super::results::{Row, RowKind};
use super::{SearchView, SearchViewEvent};
use crate::colors::Colors;
use crate::editors::part::DocId;
use crate::file_icons;
use crate::icons::{CHEVRON_DOWN, CHEVRON_RIGHT};
use crate::keymap::RunCommand;
use crate::shell::Shell;

/// `SearchDelegate.ITEM_HEIGHT`.
pub const ROW_HEIGHT: f32 = 22.0;
/// `workbench.tree.indent`.
const INDENT: f32 = 8.0;
const TWISTIE_WIDTH: f32 = 16.0;
const TWISTIE_GAP: f32 = 6.0;
const TWISTIE_SHIFT: f32 = 3.0;
const ICON_SIZE: f32 = 16.0;
const ICON_GAP: f32 = 6.0;
const FONT_SIZE: f32 = 13.0;
/// `.monaco-icon-label .label-description`: 0.5em in, at 0.9 of the font.
const DESCRIPTION_GAP: f32 = 6.0;
/// `.linematch .matchLineNum`.
const LINE_NUMBER_LEFT: f32 = 7.0;
const LINE_NUMBER_RIGHT: f32 = 4.0;
const SMALLER: f32 = 0.9;
const DIMMED: f32 = 0.7;
/// `.monaco-count-badge`, and `.search-view .monaco-count-badge`'s margin.
const BADGE_SIZE: f32 = 18.0;
const BADGE_PADDING: f32 = 5.0;
const BADGE_RADIUS: f32 = 11.0;
const BADGE_FONT: f32 = 11.0;
const BADGE_RIGHT: f32 = 12.0;
/// `.monaco-action-bar` of a row: 0.4em before, 0.8em after, 0.2em between, 2 px around each.
const ACTIONS_LEFT: f32 = 5.2;
const ACTIONS_RIGHT: f32 = 10.4;
const ACTION_GAP: f32 = 2.6;
const ACTION_PADDING: f32 = 2.0;
const ACTION_RADIUS: f32 = 5.0;
const ROW_GROUP: &str = "search-result-row";

/// A row, whichever place it has in the rows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RowKey {
    Folder(PathBuf),
    File(PathBuf),
    Match(PathBuf, u64),
}

impl RowKey {
    fn path(&self) -> &Path {
        match self {
            RowKey::Folder(path) | RowKey::File(path) | RowKey::Match(path, _) => path,
        }
    }
}

/// A match to open: VS Code's `searchView.open(element, preserveFocus, sideBySide, pinned)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenMatch {
    pub path: PathBuf,
    /// What to select; none for a file without matches.
    pub range: Option<TextRange>,
    /// The editor takes the keyboard (`!preserveFocus`).
    pub focus: bool,
    pub pinned: bool,
    pub side: bool,
}

/// The settings the results follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResultOptions {
    pub order: SearchSortOrder,
    pub collapse: CollapseResults,
    pub line_numbers: bool,
    pub default_mode: SearchViewMode,
    /// `search.smartCase`, for the replacements of the previews.
    pub smart_case: bool,
}

impl Default for ResultOptions {
    fn default() -> Self {
        Self::new(&SearchOptions::default())
    }
}

impl ResultOptions {
    pub fn new(search: &SearchOptions) -> Self {
        Self {
            order: search.sort_order,
            collapse: search.collapse_results,
            line_numbers: search.show_line_numbers,
            default_mode: search.default_view_mode,
            smart_case: search.smart_case,
        }
    }
}

/// The list of results: what is expanded, the row with the focus, and how far it scrolled.
pub struct ResultsList {
    pub focus: FocusHandle,
    pub options: ResultOptions,
    /// Tree or list: `search.defaultViewMode` until the user switches it.
    pub mode: SearchViewMode,
    /// What the user expanded (`true`) or collapsed (`false`).
    pub expanded: HashMap<PathBuf, bool>,
    pub focused: Option<RowKey>,
    scroll_top: f32,
    viewport: Rc<Cell<f32>>,
}

impl ResultsList {
    /// A new search: nothing is expanded by hand, nothing has the focus, nothing scrolled.
    pub fn reset(&mut self) {
        self.expanded.clear();
        self.focused = None;
        self.scroll_top = 0.0;
    }

    pub fn new(focus: FocusHandle) -> Self {
        let options = ResultOptions::default();
        Self {
            focus,
            options,
            mode: options.default_mode,
            expanded: HashMap::new(),
            focused: None,
            scroll_top: 0.0,
            viewport: Rc::default(),
        }
    }
}

impl SearchView {
    /// Follows `search.*`: a new `search.defaultViewMode` shows at once.
    pub fn set_result_options(&mut self, options: ResultOptions, cx: &mut Context<Self>) {
        if options.default_mode != self.list.options.default_mode {
            self.list.mode = options.default_mode;
        }
        self.list.options = options;
        cx.notify();
    }

    /// The rows as they show.
    pub fn rows(&self) -> Vec<Row> {
        let options = &self.list.options;
        self.results.rows(
            self.list.mode,
            options.order,
            options.collapse,
            &self.list.expanded,
        )
    }

    pub fn row_key(&self, row: &Row) -> RowKey {
        let files = self.results.files();
        match &row.kind {
            RowKind::Folder { path, .. } => RowKey::Folder(path.clone()),
            RowKind::File { file } => RowKey::File(files[*file].path.clone()),
            RowKind::Match { file, index } => {
                let file = &files[*file];
                RowKey::Match(file.path.clone(), file.matches[*index].id)
            }
        }
    }

    fn focused_index(&self, rows: &[Row]) -> Option<usize> {
        let focused = self.list.focused.as_ref()?;
        rows.iter().position(|row| self.row_key(row) == *focused)
    }

    /// A row has rows below it.
    fn expandable(row: &Row) -> bool {
        !matches!(row.kind, RowKind::Match { .. })
    }

    /// Shows or hides what is below a folder or a file.
    fn set_expanded(&mut self, row: &Row, open: bool) {
        let key = self.row_key(row);
        if Self::expandable(row) {
            self.list.expanded.insert(key.path().to_owned(), open);
        }
    }

    /// The match a row shows, or the last match of a file (`getEditorSelectionFromMatch`).
    fn open_match(&self, key: &RowKey, focus: bool, pinned: bool, side: bool) -> Option<OpenMatch> {
        let (path, id) = match key {
            RowKey::Match(path, id) => (path, Some(*id)),
            RowKey::File(path) => (path, None),
            RowKey::Folder(_) => return None,
        };
        let file = self.results.file(path)?;
        let found = match id {
            Some(id) => file.matches.iter().find(|found| found.id == id),
            None => file.matches.last(),
        };
        Some(OpenMatch {
            path: path.clone(),
            range: found.map(|found| found.range),
            focus,
            pinned,
            side,
        })
    }

    /// The keyboard moves to the row at `index`, which shows.
    fn focus_row(&mut self, rows: &[Row], index: usize) {
        if let Some(row) = rows.get(index) {
            self.list.focused = Some(self.row_key(row));
            self.scroll_to(index, rows.len(), false);
        }
    }

    /// `selectTreeIfNotSelected`: the list takes the keyboard, on its first row if none has it.
    pub fn focus_results(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let rows = self.rows();
        if rows.is_empty() {
            return false;
        }
        if self.focused_index(&rows).is_none() {
            self.focus_row(&rows, 0);
        }
        window.focus(&self.list.focus, cx);
        cx.notify();
        true
    }

    /// The commands of VS Code's lists, for the results. Returns false for others, and for those
    /// that do not apply here.
    pub fn run_list(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Undo takes the last replacement back; neither goes to the editor from here.
        match id {
            "undo" => {
                cx.emit(SearchViewEvent::UndoReplace);
                return true;
            }
            "redo" => return true,
            _ => {}
        }
        let rows = self.rows();
        if rows.is_empty() {
            return false;
        }
        let last = rows.len() - 1;
        let at = self.focused_index(&rows);
        let page = ((self.list.viewport.get() / ROW_HEIGHT).floor() as usize).max(1);
        let current = at.unwrap_or(0);
        match id {
            "list.focusDown" | "list.focusAnyDown" => {
                let next = at.map_or(0, |at| (at + 1).min(last));
                self.focus_row(&rows, next);
            }
            "list.focusUp" | "list.focusAnyUp" => {
                let next = at.map_or(0, |at| at.saturating_sub(1));
                self.focus_row(&rows, next);
            }
            "list.focusPageDown" => self.focus_row(&rows, (current + page).min(last)),
            "list.focusPageUp" => self.focus_row(&rows, current.saturating_sub(page)),
            "list.focusFirst" | "list.focusAnyFirst" => self.focus_row(&rows, 0),
            "list.focusLast" | "list.focusAnyLast" => self.focus_row(&rows, last),
            "list.collapse" => {
                let row = &rows[current];
                if Self::expandable(row) && !row.collapsed {
                    self.set_expanded(row, false);
                } else if let Some(parent) = rows[..current]
                    .iter()
                    .rposition(|above| above.depth < row.depth)
                {
                    self.focus_row(&rows, parent);
                }
            }
            "list.expand" => {
                let row = &rows[current];
                if Self::expandable(row) && row.collapsed {
                    self.set_expanded(row, true);
                } else if Self::expandable(row) && current < last {
                    self.focus_row(&rows, current + 1);
                }
            }
            "list.toggleExpand" => {
                let row = rows[current].clone();
                self.set_expanded(&row, row.collapsed);
            }
            "list.collapseAll" => self.collapse_all(cx),
            "list.select" | "search.action.openResult" | "search.action.openResultToSide" => {
                let row = rows[current].clone();
                if let RowKind::Folder { .. } = row.kind {
                    self.set_expanded(&row, row.collapsed);
                } else {
                    let key = self.row_key(&row);
                    let side = id == "search.action.openResultToSide";
                    if let Some(open) = self.open_match(&key, true, true, side) {
                        cx.emit(SearchViewEvent::Open(open));
                    }
                }
            }
            "search.action.focusSearchFromResults" => {
                return self.focus_previous_from_results(window, cx);
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    /// `moveFocusFromResults`: the keyboard goes to the last input that shows.
    fn focus_previous_from_results(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(input) = self.shown_inputs().last().copied() else {
            return false;
        };
        let field = self.field(input).clone();
        field.update(cx, |field, cx| field.focus_and_select(window, cx));
        true
    }

    /// `search.action.collapseSearchResults`: files and folders are collapsed.
    pub fn collapse_all(&mut self, cx: &mut Context<Self>) {
        self.set_all_expanded(false, cx);
    }

    /// `search.action.expandSearchResults`.
    pub fn expand_all(&mut self, cx: &mut Context<Self>) {
        self.set_all_expanded(true, cx);
    }

    fn set_all_expanded(&mut self, open: bool, cx: &mut Context<Self>) {
        // Every folder and file, those below collapsed ones too: the tree of all of them.
        let all = HashMap::from_iter(
            self.results
                .rows(
                    self.list.mode,
                    self.list.options.order,
                    CollapseResults::AlwaysExpand,
                    &HashMap::new(),
                )
                .iter()
                .filter(|row| Self::expandable(row))
                .map(|row| (self.row_key(row).path().to_owned(), open)),
        );
        self.list.expanded = all;
        // A match that hid takes the focus to its file.
        if let Some(RowKey::Match(path, _)) = &self.list.focused
            && !open
        {
            self.list.focused = Some(RowKey::File(path.clone()));
        }
        cx.notify();
    }

    /// Some file or folder can collapse: the title shows Collapse All, else Expand All.
    pub fn has_some_collapsible(&self) -> bool {
        self.rows()
            .iter()
            .any(|row| Self::expandable(row) && !row.collapsed)
    }

    /// `search.action.viewAsTree` and `viewAsList`.
    pub fn set_view_mode(&mut self, mode: SearchViewMode, cx: &mut Context<Self>) {
        self.list.mode = mode;
        cx.notify();
    }

    /// `selectNextMatch` and `selectPreviousMatch` (F4, Shift+F4): the next match, or the one
    /// before, round from the end; what hides it is expanded.
    pub fn select_next_match(
        &mut self,
        forward: bool,
        cx: &mut Context<Self>,
    ) -> Option<OpenMatch> {
        // The order of all matches, as if all were expanded.
        let all = self.results.rows(
            self.list.mode,
            self.list.options.order,
            CollapseResults::AlwaysExpand,
            &HashMap::new(),
        );
        let keys: Vec<RowKey> = all.iter().map(|row| self.row_key(row)).collect();
        let matches: Vec<usize> = keys
            .iter()
            .enumerate()
            .filter(|(_, key)| matches!(key, RowKey::Match(..)))
            .map(|(at, _)| at)
            .collect();
        if matches.is_empty() {
            return None;
        }
        let at = self
            .list
            .focused
            .as_ref()
            .and_then(|focused| keys.iter().position(|key| key == focused));
        let next = match (at, forward) {
            (None, true) => matches[0],
            (None, false) => matches[matches.len() - 1],
            (Some(at), true) => matches
                .iter()
                .copied()
                .find(|&found| found > at)
                .unwrap_or(matches[0]),
            (Some(at), false) => matches
                .iter()
                .copied()
                .rev()
                .find(|&found| found < at)
                .unwrap_or(matches[matches.len() - 1]),
        };
        let key = keys[next].clone();
        // Its file, and the folders above it, are expanded.
        let path = key.path().to_owned();
        self.list.expanded.insert(path.clone(), true);
        for folder in path.ancestors().skip(1) {
            if self.list.expanded.get(folder) == Some(&false) {
                self.list.expanded.insert(folder.to_owned(), true);
            }
        }
        self.list.focused = Some(key.clone());
        let rows = self.rows();
        if let Some(index) = self.focused_index(&rows) {
            self.scroll_to(index, rows.len(), true);
        }
        cx.notify();
        self.open_match(&key, true, false, false)
    }

    /// The furthest the rows can scroll.
    fn max_scroll(&self, rows: usize) -> f32 {
        (rows as f32 * ROW_HEIGHT - self.list.viewport.get()).max(0.0)
    }

    /// Scrolls so that the row shows: to the middle (`reveal(item, 0.5)`), or just enough.
    fn scroll_to(&mut self, index: usize, rows: usize, middle: bool) {
        let top = index as f32 * ROW_HEIGHT;
        let view = self.list.viewport.get();
        let scroll = self.list.scroll_top.min(self.max_scroll(rows));
        if top >= scroll && top + ROW_HEIGHT <= scroll + view {
            return;
        }
        let wanted = if middle {
            top - (view - ROW_HEIGHT) / 2.0
        } else if top < scroll {
            top
        } else {
            top + ROW_HEIGHT - view
        };
        self.list.scroll_top = wanted.clamp(0.0, self.max_scroll(rows));
    }

    fn scroll_wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(ROW_HEIGHT)).y.as_f32();
        let rows = self.rows().len();
        let top = self.list.scroll_top.min(self.max_scroll(rows)) - delta;
        self.list.scroll_top = top.clamp(0.0, self.max_scroll(rows));
        cx.stop_propagation();
        cx.notify();
    }

    /// What is true of the results for key bindings' `when`.
    fn list_key_context(&self, rows: &[Row]) -> KeyContext {
        let mut context = KeyContext::default();
        context.add("listFocus");
        let Some(at) = self.focused_index(rows) else {
            return context;
        };
        let row = &rows[at];
        context.add("fileMatchOrMatchFocus");
        match row.kind {
            RowKind::Folder { .. } => {
                context.add("folderMatchFocus");
                context.add("fileMatchOrFolderMatchFocus");
            }
            RowKind::File { .. } => {
                context.add("fileMatchFocus");
                context.add("fileMatchOrFolderMatchFocus");
            }
            RowKind::Match { .. } => context.add("matchFocus"),
        }
        context.add("isEditableItem");
        if at == 0 {
            context.add("firstMatchFocus");
        }
        if Self::expandable(row) && !row.collapsed {
            context.add("treeElementCanCollapse");
        }
        if Self::expandable(row) && row.collapsed {
            context.add("treeElementCanExpand");
        }
        if row.depth > 0 {
            context.add("treeElementHasParent");
        }
        if Self::expandable(row) {
            context.add("treeElementHasChild");
        }
        context
    }

    /// A click on a row: a folder or a file shows or hides what is below it; a match opens,
    /// the keyboard staying here, and for good with a double click.
    fn click_row(
        &mut self,
        row: &Row,
        event: &gpui::ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = self.row_key(row);
        self.list.focused = Some(key.clone());
        window.focus(&self.list.focus, cx);
        if Self::expandable(row) {
            if event.click_count() == 1 {
                self.set_expanded(row, row.collapsed);
            }
        } else {
            let twice = event.click_count() > 1;
            let side = event.modifiers().control || event.modifiers().alt;
            if let Some(open) = self.open_match(&key, twice, twice, side) {
                cx.emit(SearchViewEvent::Open(open));
            }
        }
        cx.notify();
    }

    /// The results, those that show of them.
    pub(super) fn render_results(
        &mut self,
        colors: &Colors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        // The list is there when it is empty too, as VS Code's tree: it keeps the keyboard.
        let all = self.rows();
        let count = all.len();
        let view = self.list.viewport.get();
        let shown = if view > 0.0 {
            view
        } else {
            window.viewport_size().height.as_f32()
        };
        let top = self.list.scroll_top.min(self.max_scroll(count)).max(0.0);
        let first = (top / ROW_HEIGHT).floor() as usize;
        let last = (((top + shown) / ROW_HEIGHT).ceil() as usize).min(count);
        let list_focused = self.list.focus.is_focused(window);
        let focused_at = self.focused_index(&all);
        let key_context = self.list_key_context(&all);
        let (selected_bg, selected_fg) = if list_focused {
            (
                colors.list_active_selection_bg,
                colors.list_active_selection_fg,
            )
        } else {
            (
                colors.list_inactive_selection_bg,
                colors.list_inactive_selection_fg,
            )
        };
        let line_numbers = self.list.options.line_numbers;
        let tree = self.list.mode == SearchViewMode::Tree;
        // `isReplaceActive() && !!replaceString`: the matches show what they become.
        let replace_text = self.replace.read(cx).text();
        let preview = (self.replace_shown && !replace_text.is_empty())
            .then(|| self.replace_pattern(self.list.options.smart_case, cx))
            .flatten();
        let rows: Vec<AnyElement> = all[first..last]
            .iter()
            .enumerate()
            .map(|(offset, row)| {
                let at = first + offset;
                let selected = focused_at == Some(at);
                let shown = Shown {
                    tree,
                    line_numbers,
                    replace: preview.as_ref(),
                };
                let content = self.render_row(row, &shown, colors, window, cx);
                let actions = self.render_row_actions(row, selected, colors, cx);
                let clicked = row.clone();
                let indent = INDENT * row.depth as f32;
                let chevron = Self::expandable(row).then(|| {
                    let shape = if row.collapsed {
                        CHEVRON_RIGHT
                    } else {
                        CHEVRON_DOWN
                    };
                    svg()
                        .relative()
                        .left(px(TWISTIE_SHIFT))
                        .data(shape.as_bytes())
                        .size(px(ICON_SIZE))
                        .text_color(rgba(colors.side_bar_fg))
                });
                let outline = (selected && list_focused).then(|| {
                    div()
                        .absolute()
                        .inset_0()
                        .border_1()
                        .border_color(rgba(colors.list_focus_outline))
                });
                div()
                    .id(("search-result-row", at))
                    .group(ROW_GROUP)
                    .relative()
                    .flex_none()
                    .h(px(ROW_HEIGHT))
                    .pl(px(indent))
                    .flex()
                    .flex_row()
                    .items_center()
                    .overflow_hidden()
                    .when(selected, |line| {
                        line.bg(rgba(selected_bg))
                            .when(selected_fg & 0xff != 0, |line| {
                                line.text_color(rgba(selected_fg))
                            })
                    })
                    .when(!selected, |line| {
                        line.hover(move |style| style.bg(rgba(colors.list_hover_bg)))
                    })
                    .child(
                        div()
                            .flex_none()
                            .w(px(TWISTIE_WIDTH))
                            .mr(px(TWISTIE_GAP))
                            .flex()
                            .items_center()
                            .justify_center()
                            .children(chevron),
                    )
                    .child(content)
                    .child(actions)
                    .children(outline)
                    .on_click(
                        cx.listener(move |view, event: &gpui::ClickEvent, window, cx| {
                            view.click_row(&clicked, event, window, cx);
                        }),
                    )
                    .into_any_element()
            })
            .collect();
        let viewport = self.list.viewport.clone();
        Some(
            div()
                .debug_selector(|| "search-results".into())
                .key_context(key_context)
                .track_focus(&self.list.focus)
                .relative()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .text_size(px(FONT_SIZE))
                .on_action(cx.listener(|view, command: &RunCommand, window, cx| {
                    if !view.run_list(&command.id, window, cx) {
                        cx.propagate();
                    }
                }))
                .on_scroll(cx.listener(|view, event: &ScrollEvent, _, cx| {
                    view.scroll_wheel(event, cx);
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|view, _, window, cx| {
                        window.focus(&view.list.focus, cx);
                        cx.notify();
                    }),
                )
                .child(
                    canvas(
                        move |bounds, _, _| viewport.set(bounds.size.height.as_f32()),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(first as f32 * ROW_HEIGHT - top))
                        .flex()
                        .flex_col()
                        .children(rows),
                ),
        )
    }

    /// `MenuId.SearchActionMenu`'s inline actions: Replace or Replace All while the replace
    /// input shows, and Dismiss. They show while the pointer is over the row or it has the focus.
    fn render_row_actions(
        &self,
        row: &Row,
        selected: bool,
        colors: &Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        use crate::find_widget::{Icon, icon};
        let key = self.row_key(row);
        let is_match = matches!(row.kind, RowKind::Match { .. });
        let color = colors.icon;
        let hover = colors.toolbar_hover;
        let action = |name: String, shape: Icon, target: RowKey, replace: bool| {
            let id = SharedString::from(name.clone());
            div()
                .id(gpui::ElementId::Name(id))
                .debug_selector(move || name)
                .flex_none()
                .ml(px(ACTION_GAP))
                .p(px(ACTION_PADDING))
                .rounded(px(ACTION_RADIUS))
                .hover(move |style| style.bg(rgba(hover)))
                .child(icon(shape, color))
                .on_click(cx.listener(move |view, _, window, cx| {
                    cx.stop_propagation();
                    view.list.focused = Some(target.clone());
                    window.focus(&view.list.focus, cx);
                    if replace {
                        cx.emit(SearchViewEvent::Run("search.action.replace"));
                    } else {
                        view.dismiss(&target, cx);
                    }
                }))
        };
        let label = match &key {
            RowKey::Folder(path) | RowKey::File(path) => path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            RowKey::Match(..) => match row.kind {
                RowKind::Match { file, index } => {
                    format!("{}-{index}", self.results.files()[file].name())
                }
                _ => String::new(),
            },
        };
        let replace = self.replace_shown.then(|| {
            let shape = if is_match {
                Icon::Replace
            } else {
                Icon::ReplaceAll
            };
            action(format!("search-replace-{label}"), shape, key.clone(), true)
        });
        // Over the badge, at the right: shown or hidden without moving the text.
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .right_0()
            .pl(px(ACTIONS_LEFT))
            .pr(px(ACTIONS_RIGHT))
            .flex()
            .items_center()
            .when(!selected, |actions| {
                actions
                    .invisible()
                    .group_hover(ROW_GROUP, |style| style.visible())
            })
            .children(replace)
            .child(action(
                format!("search-dismiss-{label}"),
                Icon::X,
                key,
                false,
            ))
    }

    /// What a row shows after its twistie.
    fn render_row(
        &self,
        row: &Row,
        shown: &Shown,
        colors: &Colors,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let Shown {
            tree,
            line_numbers,
            replace,
        } = *shown;
        let files = self.results.files();
        match &row.kind {
            RowKind::Folder { path, label, count } => {
                let item = file_icons::describe(path, ItemKind::Folder, !row.collapsed, None);
                let icon = file_icons::icon(&item, window, cx);
                let name = label.clone();
                div()
                    .debug_selector(move || format!("search-folder-{name}"))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .children(icon.map(|icon| div().flex_none().mr(px(ICON_GAP)).child(icon)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(SharedString::from(label.clone())),
                    )
                    .child(badge(*count, row_selected(self, row), colors))
            }
            RowKind::File { file } => {
                let file = &files[*file];
                let language = file_icons::language_id(&file.path, None);
                let item = file_icons::describe(&file.path, ItemKind::File, false, Some(language));
                let icon = file_icons::icon(&item, window, cx);
                let name = file.name();
                // `hidePath` in the tree: the folders above say where it is.
                let description = (!tree)
                    .then(|| self.results.description(file))
                    .flatten()
                    .filter(|description| !description.is_empty());
                let selector = format!("search-file-{name}");
                div()
                    .debug_selector(move || selector)
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .children(icon.map(|icon| div().flex_none().mr(px(ICON_GAP)).child(icon)))
                    .child(div().flex_none().child(SharedString::from(name)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .ml(px(DESCRIPTION_GAP))
                            .text_size(px(FONT_SIZE * SMALLER))
                            .opacity(DIMMED)
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .children(description.map(SharedString::from)),
                    )
                    .child(badge(file.count(), row_selected(self, row), colors))
            }
            RowKind::Match { file, index } => {
                let file = &files[*file];
                let found = &file.matches[*index];
                let preview = found.preview();
                let lines = found.range.end_line - found.range.start_line;
                let number = line_numbers.then(|| format!("{}:", found.range.start_line + 1));
                let more = (lines > 0).then(|| format!("+{lines}"));
                let label: Option<String> = match (number, more) {
                    (None, None) => None,
                    (number, more) => Some(format!(
                        "{}{}",
                        number.unwrap_or_default(),
                        more.unwrap_or_default()
                    )),
                };
                let start = preview.before.len();
                let end = start + preview.inside.len();
                let with = replace.map(|pattern| found.replace_string(pattern, self.preserve_case));
                let text = format!(
                    "{}{}{}{}",
                    preview.before,
                    preview.inside,
                    with.as_deref().unwrap_or(""),
                    preview.after
                );
                let highlights = match &with {
                    // `.replace.findInFileMatch` and `.replaceMatch`.
                    Some(with) => vec![
                        (
                            start..end,
                            HighlightStyle {
                                background_color: Some(rgba(colors.diff_removed_text_bg).into()),
                                strikethrough: Some(gpui::StrikethroughStyle {
                                    thickness: px(1.0),
                                    color: None,
                                }),
                                ..HighlightStyle::default()
                            },
                        ),
                        (
                            end..end + with.len(),
                            HighlightStyle {
                                background_color: Some(rgba(colors.diff_inserted_text_bg).into()),
                                ..HighlightStyle::default()
                            },
                        ),
                    ],
                    None => vec![(
                        start..end,
                        HighlightStyle {
                            background_color: Some(rgba(colors.find_match_highlight).into()),
                            ..HighlightStyle::default()
                        },
                    )],
                };
                let styled = StyledText::new(text).with_highlights(highlights);
                let selector = format!("search-match-{}-{}", file.name(), index);
                div()
                    .debug_selector(move || selector)
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .children(label.map(|label| {
                        let selector = format!("search-line-number-{}-{}", file.name(), index);
                        div()
                            .debug_selector(move || selector)
                            .flex_none()
                            .ml(px(LINE_NUMBER_LEFT))
                            .mr(px(LINE_NUMBER_RIGHT))
                            .opacity(DIMMED)
                            .text_size(px(FONT_SIZE * SMALLER))
                            .child(SharedString::from(label))
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(styled),
                    )
            }
        }
    }
}

/// How the rows show: as a tree, with line numbers, with what the matches become.
#[derive(Clone, Copy)]
struct Shown<'a> {
    tree: bool,
    line_numbers: bool,
    replace: Option<&'a search::ReplacePattern>,
}

/// The row has the focus of the results.
fn row_selected(view: &SearchView, row: &Row) -> bool {
    view.list.focused.as_ref() == Some(&view.row_key(row))
}

/// `CountBadge`; hidden while the row's actions show, as in a narrow view.
fn badge(count: usize, selected: bool, colors: &Colors) -> Div {
    div()
        .flex_none()
        .when(selected, |badge| badge.invisible())
        .group_hover(ROW_GROUP, |style| style.invisible())
        .mr(px(BADGE_RIGHT))
        .min_w(px(BADGE_SIZE))
        .h(px(BADGE_SIZE))
        .px(px(BADGE_PADDING))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(BADGE_RADIUS))
        .bg(rgba(colors.badge_bg))
        .text_color(rgba(colors.badge_fg))
        .text_size(px(BADGE_FONT))
        .font_weight(gpui::FontWeight::NORMAL)
        .child(SharedString::from(count.to_string()))
}

/// The Search view's results open in the editor.
impl Shell {
    /// `searchView.open`: the file opens at the match, which is selected. A match in an untitled
    /// file shows that editor.
    pub(crate) fn open_search_match(
        &mut self,
        open: OpenMatch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let selection = open.range.map(|range| {
            Selection::new(
                Position::new(range.start_line + 1, range.start_column + 1),
                Position::new(range.end_line + 1, range.end_column + 1),
            )
        });
        self.open_result_selecting(
            open.path,
            selection,
            open.pinned,
            open.side,
            open.focus,
            window,
            cx,
        );
    }

    /// The untitled editor a result's path names: a path that is not absolute.
    pub(crate) fn untitled_result(&self, path: &Path) -> Option<DocId> {
        if path.is_absolute() {
            return None;
        }
        let name = path.to_string_lossy();
        self.documents
            .iter()
            .find(|doc| doc.path.is_none() && doc.untitled == name)
            .map(|doc| doc.id)
    }

    /// A result's file opens with `selection`, or its untitled editor shows with it selected:
    /// the Search view, a Search editor and `%` all search untitled editors.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open_result_selecting(
        &mut self,
        path: PathBuf,
        selection: Option<Selection>,
        pinned: bool,
        side: bool,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.untitled_result(&path) else {
            self.open_file_selecting(path, selection, pinned, side, focus, window, cx);
            return;
        };
        self.activate_editor(id, focus, window, cx);
        if let (Some(selection), Some(view)) = (selection, self.active_view()) {
            view.update(cx, |view, cx| {
                crate::go_to_file::select_in(view, selection, cx);
            });
        }
    }

    /// `search.action.focusNextSearchResult` (F4) and `focusPreviousSearchResult` (Shift+F4).
    pub fn focus_next_search_result(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = self
            .search_view
            .update(cx, |view, cx| view.select_next_match(forward, cx));
        if let Some(open) = open {
            self.open_search_match(open, window, cx);
        }
    }

    /// F4 as a command of its own.
    pub fn focus_next_search_result_command(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_next_search_result(true, window, cx);
    }

    /// Shift+F4.
    pub fn focus_previous_search_result(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_next_search_result(false, window, cx);
    }

    /// `search.action.openResult` (Enter on a result), and the two below: the commands of the
    /// results, when they have the keyboard.
    pub fn open_search_result(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_search_list("search.action.openResult", window, cx);
    }

    /// `search.action.openResultToSide` (Ctrl+Enter on a result).
    pub fn open_search_result_to_side(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_search_list("search.action.openResultToSide", window, cx);
    }

    /// `search.action.focusSearchFromResults` (Ctrl+Up on the first result).
    pub fn focus_search_from_results(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_search_list("search.action.focusSearchFromResults", window, cx);
    }

    fn run_search_list(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.search_view.clone();
        if view.read(cx).list.focus.is_focused(window) {
            view.update(cx, |view, cx| view.run_list(id, window, cx));
        }
    }

    /// `search.action.collapseSearchResults`.
    pub fn collapse_search_results(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.search_view
            .update(cx, |view, cx| view.collapse_all(cx));
    }

    /// `search.action.expandSearchResults`.
    pub fn expand_search_results(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.search_view.update(cx, |view, cx| view.expand_all(cx));
    }

    /// `search.action.viewAsTree`.
    pub fn view_search_as_tree(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.search_view
            .update(cx, |view, cx| view.set_view_mode(SearchViewMode::Tree, cx));
    }

    /// `search.action.viewAsList`.
    pub fn view_search_as_list(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.search_view
            .update(cx, |view, cx| view.set_view_mode(SearchViewMode::List, cx));
    }

    /// `search.action.focusSearchList`: the results take the keyboard.
    pub fn focus_search_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_view
            .update(cx, |view, cx| view.focus_results(window, cx));
    }

    /// `search.action.refreshSearchResults`: the search runs again.
    pub fn refresh_search_results(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.run_search(cx);
    }

    /// `search.action.clearSearchResults`: the results go, the search and replace inputs are
    /// emptied, and the files to include and exclude too when those were empty already.
    pub fn clear_search_results(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.search_view.update(cx, |view, cx| {
            let empty = |input| view.field(input).read(cx).text().is_empty();
            let all_clear = empty(super::SearchInput::Query) && empty(super::SearchInput::Replace);
            let mut inputs = vec![super::SearchInput::Query, super::SearchInput::Replace];
            if all_clear {
                inputs.extend([super::SearchInput::Includes, super::SearchInput::Excludes]);
            }
            for input in inputs {
                let field = view.field(input).clone();
                field.update(cx, |field, cx| field.set_text("", cx));
            }
            view.clear_results(cx);
        });
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};

    use super::*;
    use crate::search_view::run::tests::{found, setup, start, view};

    /// Searches for `hello` in the folder of [`setup`], and waits for the results.
    fn search_hello(cx: &mut VisualTestContext) {
        cx.simulate_input("hello");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
    }

    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
        cx.run_until_parked();
    }

    /// The file and the selection of the active editor, lines and columns from 1.
    fn active(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (String, Selection) {
        cx.update(|_, cx| {
            let shell = shell.read(cx);
            let doc = shell.active_doc().unwrap();
            let name = doc.path.as_ref().map_or_else(
                || doc.untitled.clone(),
                |path| path.file_name().unwrap().to_string_lossy().into_owned(),
            );
            let view = shell.active_view().unwrap();
            (name, view.read(cx).editor.selections()[0])
        })
    }

    fn selection(from: (usize, usize), to: (usize, usize)) -> Selection {
        Selection::new(Position::new(from.0, from.1), Position::new(to.0, to.1))
    }

    fn list_focused(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
        cx.update(|window, cx| {
            shell
                .read(cx)
                .search_view
                .read(cx)
                .list
                .focus
                .is_focused(window)
        })
    }

    #[gpui::test]
    fn the_list_shows_each_file_with_its_count_and_its_matches(cx: &mut TestAppContext) {
        let setup = setup();
        let (_, cx) = start(cx, &setup);
        search_hello(cx);
        let a = cx.debug_bounds("search-file-a.txt").unwrap();
        let first = cx.debug_bounds("search-match-a.txt-0").unwrap();
        let second = cx.debug_bounds("search-match-a.txt-1").unwrap();
        assert_eq!(first.origin.y - a.origin.y, px(ROW_HEIGHT));
        assert_eq!(second.origin.y - first.origin.y, px(ROW_HEIGHT));
        // The matches are one level in.
        assert_eq!(first.origin.x - a.origin.x, px(INDENT));
        assert!(cx.debug_bounds("search-file-b.rs").is_some());
        assert!(cx.debug_bounds("search-match-notes.md-0").is_some());
        // No line numbers without `search.showLineNumbers`.
        assert!(cx.debug_bounds("search-line-number-a.txt-0").is_none());
    }

    #[gpui::test]
    fn line_numbers_show_with_the_setting(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                let mut search = shell.settings.search.clone();
                search.show_line_numbers = true;
                shell.search_view.update(cx, |view, cx| {
                    view.set_result_options(ResultOptions::new(&search), cx)
                });
            })
        });
        search_hello(cx);
        let number = cx.debug_bounds("search-line-number-a.txt-1").unwrap();
        let text = cx.debug_bounds("search-match-a.txt-1").unwrap();
        assert_eq!(number.origin.x - text.origin.x, px(LINE_NUMBER_LEFT));
    }

    #[gpui::test]
    fn a_click_on_a_match_opens_its_file_with_the_match_selected(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search_hello(cx);
        let second = cx.debug_bounds("search-match-a.txt-1").unwrap();
        cx.simulate_click(second.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            active(&shell, cx),
            ("a.txt".to_owned(), selection((2, 1), (2, 6)))
        );
        // One click leaves the keyboard in the results; the editor is a preview.
        assert!(list_focused(&shell, cx));
        let preview = cx.update(|_, cx| shell.read(cx).editors.active().model.preview().is_some());
        assert!(preview);
        // Enter opens it for good, and the editor takes the keyboard.
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(!list_focused(&shell, cx));
        let preview = cx.update(|_, cx| shell.read(cx).editors.active().model.preview().is_some());
        assert!(!preview);
    }

    #[gpui::test]
    fn a_click_on_a_file_hides_its_matches_and_shows_them_again(cx: &mut TestAppContext) {
        let setup = setup();
        let (_, cx) = start(cx, &setup);
        search_hello(cx);
        let a = cx.debug_bounds("search-file-a.txt").unwrap();
        cx.simulate_click(a.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("search-match-a.txt-0").is_none());
        let a = cx.debug_bounds("search-file-a.txt").unwrap();
        cx.simulate_click(a.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("search-match-a.txt-0").is_some());
    }

    #[gpui::test]
    fn the_title_switches_to_a_tree_and_collapses_and_expands_all(cx: &mut TestAppContext) {
        let setup = setup();
        let (_, cx) = start(cx, &setup);
        search_hello(cx);
        assert!(cx.debug_bounds("search-folder-src").is_none());
        let tree = cx.debug_bounds("search-view-as-tree").unwrap();
        cx.simulate_click(tree.center(), Modifiers::none());
        cx.run_until_parked();
        let folder = cx.debug_bounds("search-folder-src").unwrap();
        let file = cx.debug_bounds("search-file-b.rs").unwrap();
        assert_eq!(file.origin.x - folder.origin.x, px(INDENT));
        assert!(cx.debug_bounds("search-view-as-list").is_some());
        let collapse = cx.debug_bounds("search-collapse-all").unwrap();
        cx.simulate_click(collapse.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("search-file-b.rs").is_none());
        assert!(cx.debug_bounds("search-match-a.txt-0").is_none());
        let expand = cx.debug_bounds("search-expand-all").unwrap();
        cx.simulate_click(expand.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("search-match-b.rs-0").is_some());
        assert!(cx.debug_bounds("search-collapse-all").is_some());
    }

    #[gpui::test]
    fn the_keyboard_goes_from_the_inputs_to_the_results_and_back(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search_hello(cx);
        cx.simulate_keystrokes("ctrl-down");
        cx.run_until_parked();
        assert!(list_focused(&shell, cx));
        let focused = view(&shell, cx, |view, _| view.list.focused.clone());
        assert!(matches!(focused, Some(RowKey::File(path)) if path.ends_with("a.txt")));
        // Left hides the file's matches; Right shows them and then goes to the first.
        cx.simulate_keystrokes("left");
        assert!(cx.debug_bounds("search-match-a.txt-0").is_none());
        cx.simulate_keystrokes("right right");
        let focused = view(&shell, cx, |view, _| view.list.focused.clone());
        assert!(matches!(focused, Some(RowKey::Match(..))));
        cx.simulate_keystrokes("down enter");
        cx.run_until_parked();
        assert_eq!(
            active(&shell, cx),
            ("a.txt".to_owned(), selection((2, 1), (2, 6)))
        );
        // Ctrl+Up from the first row goes back to the search input.
        run(&shell, "search.action.focusSearchList", cx);
        cx.simulate_keystrokes("home ctrl-up");
        let query = cx.update(|window, cx| {
            shell
                .read(cx)
                .search_view
                .read(cx)
                .query
                .read(cx)
                .is_focused(window)
        });
        assert!(query);
    }

    #[gpui::test]
    fn f4_goes_to_each_match_in_turn_and_round(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search_hello(cx);
        cx.simulate_keystrokes("f4");
        cx.run_until_parked();
        assert_eq!(
            active(&shell, cx),
            ("a.txt".to_owned(), selection((1, 1), (1, 6)))
        );
        // The editor has the keyboard, and F4 still goes on.
        assert!(!list_focused(&shell, cx));
        cx.simulate_keystrokes("f4");
        cx.run_until_parked();
        assert_eq!(
            active(&shell, cx),
            ("a.txt".to_owned(), selection((2, 1), (2, 6)))
        );
        cx.simulate_keystrokes("shift-f4 shift-f4");
        cx.run_until_parked();
        // Round from the first to the last: `notes.md`, then `src/b.rs`, in VS Code's order.
        let (name, _) = active(&shell, cx);
        assert_eq!(name, "b.rs");
    }

    #[gpui::test]
    fn f4_expands_the_file_of_the_next_match(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search_hello(cx);
        run(&shell, "search.action.collapseSearchResults", cx);
        assert!(cx.debug_bounds("search-match-a.txt-0").is_none());
        run(&shell, "search.action.focusNextSearchResult", cx);
        assert!(cx.debug_bounds("search-match-a.txt-0").is_some());
        assert!(cx.debug_bounds("search-match-b.rs-0").is_none());
    }

    #[gpui::test]
    fn clear_empties_the_search_and_then_the_files(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        cx.simulate_keystrokes("ctrl-shift-j ctrl-down");
        cx.simulate_input("src");
        cx.simulate_keystrokes("ctrl-up");
        search_hello(cx);
        assert_eq!(found(&shell, cx), (1, 1));
        let clear = cx.debug_bounds("search-clear").unwrap();
        cx.simulate_click(clear.center(), Modifiers::none());
        cx.run_until_parked();
        let texts = view(&shell, cx, |view, cx| {
            (view.query.read(cx).text(), view.includes.read(cx).text())
        });
        assert_eq!(texts, (String::new(), "src".to_owned()));
        assert!(cx.debug_bounds("search-file-b.rs").is_none());
        run(&shell, "search.action.clearSearchResults", cx);
        let includes = view(&shell, cx, |view, cx| view.includes.read(cx).text());
        assert_eq!(includes, "");
    }

    #[gpui::test]
    fn a_match_in_an_untitled_file_shows_its_editor(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        run(&shell, "workbench.action.files.newUntitledFile", cx);
        cx.simulate_input("say hello");
        run(&shell, "workbench.action.files.newUntitledFile", cx);
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_search(window, cx)));
        search_hello(cx);
        let row = cx.debug_bounds("search-match-Untitled-1-0").unwrap();
        cx.simulate_click(row.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            active(&shell, cx),
            ("Untitled-1".to_owned(), selection((1, 5), (1, 10)))
        );
    }
}
