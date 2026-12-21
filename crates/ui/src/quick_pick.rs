//! The quick pick: a box at the top of the window to type in, over a list to choose from. Follows
//! VS Code 1.150.0's `src/vs/platform/quickinput/browser` (MIT, Copyright (c) Microsoft
//! Corporation): `quickInputList.ts` filters and sorts the items, here by the score of
//! `fuzzy::Scorer` (nucleo) where VS Code has `matchesFuzzy` and `compareAnything`, and draws each
//! row with its icon, label, description, keys, group and buttons; `quickInputActions.ts` binds the
//! keys, and `media/quickInput.css` lays it out. Quick access filters its own items and gives the
//! matches to highlight.

use std::ops::Range;
use std::path::PathBuf;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, App, AppContext, BoxShadow, Context, Entity, EventEmitter,
    FocusHandle, Focusable, FontWeight, HighlightStyle, InteractiveElement, IntoElement, Modifiers,
    MouseButton, ParentElement, Render, ScrollEvent, SharedString, StatefulInteractiveElement,
    Styled, StyledText, Subscription, Window, div, point, prelude::FluentBuilder, px, relative,
    rgba, svg,
};
use theme::ItemKind;

use crate::active_theme;
use crate::colors::Colors;
use crate::file_icons;
use crate::keymap::RunCommand;
use crate::layout::TITLE_BAR_HEIGHT;
use crate::text_field::{FieldEvent, TextField};

/// `quickInput.css`: the widest it gets, and its share of the window's width.
pub const MAX_WIDTH: f32 = 600.0;
pub const WIDTH_SHARE: f32 = 0.62;
/// Below the title bar.
pub const TOP: f32 = TITLE_BAR_HEIGHT + 6.0;
pub const ROW_HEIGHT: f32 = 22.0;
/// A row's icon: the icon theme's size.
const ICON_SIZE: f32 = 16.0;
/// The most rows shown; more scroll.
pub const MAX_ROWS: usize = 20;
const INPUT_HEIGHT: f32 = 26.0;
const RADIUS: f32 = 8.0;
/// Opening: `cubic-bezier(0.22, 1, 0.36, 1)`, a quick start that settles; closing is faster.
pub const OPEN_DURATION: Duration = Duration::from_millis(250);
pub const CLOSE_DURATION: Duration = Duration::from_millis(150);

/// The icon before a row's label: a file's from the icon theme.
#[derive(Clone, Debug, PartialEq)]
pub enum RowIcon {
    File(PathBuf),
    /// One of the workbench's icons, as a symbol's kind.
    Lucide(&'static str),
    /// A folder's icon, as Open Recent's.
    Folder(PathBuf),
}

/// A button at the right of a row, shown on the row with the keyboard and the one under the
/// mouse, such as "Remove from Recently Opened".
#[derive(Clone, Debug, PartialEq)]
pub struct QuickButton {
    pub icon: &'static str,
    pub tooltip: &'static str,
    /// Shown on every row, as an unsaved editor's close button.
    pub always_visible: bool,
}

/// A row to choose. The description follows the label, dimmer. A separator starts a group
/// with this item: a line above it, and its label at the right. `highlights` and
/// `description_highlights` are the chars to highlight when the picker filters its own items.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct QuickItem {
    pub label: String,
    pub description: Option<String>,
    pub separator: Option<String>,
    pub icon: Option<RowIcon>,
    pub highlights: Vec<Range<usize>>,
    pub description_highlights: Vec<Range<usize>>,
    pub buttons: Vec<QuickButton>,
    /// The keys of the row's command, as `Ctrl+K Ctrl+O`.
    pub keys: Option<String>,
    /// A separator with buttons, drawn as a row of its own that the keyboard passes over
    /// (`QuickPickSeparatorElement`): its label and description dim, a line above it.
    pub header: bool,
}

impl QuickItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..Default::default()
        }
    }

    pub fn with_icon(mut self, icon: RowIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn with_keys(mut self, keys: Option<String>) -> Self {
        self.keys = keys;
        self
    }

    pub fn with_button(mut self, button: QuickButton) -> Self {
        self.buttons.push(button);
        self
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn with_separator(mut self, separator: impl Into<String>) -> Self {
        self.separator = Some(separator.into());
        self
    }

    /// A row of its own over the items that follow, as a separator with buttons.
    pub fn with_header(mut self) -> Self {
        self.header = true;
        self
    }
}

/// How a row was accepted: in the background, by Right at the end of the box, keeps the pick
/// open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Accept {
    pub background: bool,
    /// Ctrl was held: quick open keeps the editor, or opens it to the side.
    pub ctrl: bool,
    /// Alt was held: quick open opens to the side.
    pub alt: bool,
}

impl Accept {
    fn with(modifiers: Modifiers) -> Self {
        Self {
            background: false,
            ctrl: modifiers.control,
            alt: modifiers.alt,
        }
    }
}

pub enum QuickEvent {
    /// The text in the box changed.
    Changed(String),
    /// Enter or a click, on this item of the list given; `None` when no row is shown.
    Accepted(Option<usize>, Accept),
    /// A row's button: the item, and which of its buttons.
    Button(usize, usize),
    /// The keyboard went to another row: its item.
    Active(Option<usize>),
    /// Escape, or the keyboard went elsewhere.
    Hidden,
}

/// A row that is shown: which item, and where its label and description match the text.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    index: usize,
    highlights: Vec<Range<usize>>,
    description_highlights: Vec<Range<usize>>,
}

pub struct QuickPick {
    pub field: Entity<TextField>,
    items: Vec<QuickItem>,
    /// Whether the text filters and sorts the items. Go to Line shows its one row whatever is typed.
    filtering: bool,
    /// Whether the text also finds items by their description: `matchOnDescription`.
    match_description: bool,
    /// Whether text filtered the rows: groups then do not show.
    filtered: bool,
    shown: Vec<Shown>,
    /// The row with the keyboard, in `shown`.
    active: usize,
    /// The first row in view.
    scroll: usize,
    /// Pixels the wheel moved that do not make a whole row yet.
    wheel_rest: f32,
    /// Each opening animates anew.
    pub id: usize,
    /// Ctrl+Tab's editor picker: letting go of Ctrl accepts (`quickNavigate`).
    quick_navigate: bool,
    /// What the text starts with that does not filter: the prefix of quick access, as its
    /// `filterValue`.
    filter_prefix: &'static str,
    /// Keys the bindings of the pick look for, as `inFilesPicker`.
    context_keys: &'static [&'static str],
    /// Results are still coming: the progress bar runs.
    busy: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<QuickEvent> for QuickPick {}

impl QuickPick {
    pub fn new(
        placeholder: &str,
        items: Vec<QuickItem>,
        id: usize,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| TextField::new(placeholder, "quickInputFocus", cx));
        let changed = cx.subscribe(&field, |pick, field, event, cx| {
            if let FieldEvent::Changed = event {
                let text = field.read(cx).text();
                pick.filter(&text);
                cx.emit(QuickEvent::Changed(text));
                cx.notify();
            }
        });
        let mut pick = Self {
            field,
            items,
            filtering: true,
            match_description: false,
            filtered: false,
            shown: Vec::new(),
            active: 0,
            scroll: 0,
            wheel_rest: 0.0,
            id,
            quick_navigate: false,
            filter_prefix: "",
            context_keys: &[],
            busy: false,
            _subscriptions: vec![changed],
        };
        pick.filter("");
        pick
    }

    /// Puts the keyboard in the box, and hides the pick when it goes elsewhere.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.field.focus_handle(cx);
        window.focus(&focus, cx);
        let blur = cx.on_blur(&focus, window, |_, _, cx| cx.emit(QuickEvent::Hidden));
        self._subscriptions.push(blur);
    }

    pub fn text(&self, cx: &App) -> String {
        self.field.read(cx).text()
    }

    /// Puts this text in the box with the cursor after it. Unlike typing, it does not emit
    /// `Changed`: who sets it acts on it.
    pub fn set_value(&mut self, text: &str, cx: &mut Context<Self>) {
        let length = text.chars().count();
        self.field.update(cx, |field, cx| {
            field.set_text(text, cx);
            field.select_chars(length..length, cx);
        });
        self.filter(text);
        cx.notify();
    }

    pub fn set_placeholder(&mut self, placeholder: &str, cx: &mut Context<Self>) {
        self.field
            .update(cx, |field, cx| field.set_placeholder(placeholder, cx));
    }

    /// Keys for the bindings of this pick: `inQuickOpen`, `inFilesPicker` and the like.
    pub fn set_context_keys(&mut self, keys: &'static [&'static str], cx: &mut Context<Self>) {
        self.context_keys = keys;
        cx.notify();
    }

    /// Shows or hides the moving bar of results still coming.
    pub fn set_busy(&mut self, busy: bool, cx: &mut Context<Self>) {
        if self.busy != busy {
            self.busy = busy;
            cx.notify();
        }
    }

    /// The text filters without this prefix.
    pub fn set_filter_prefix(&mut self, prefix: &'static str, cx: &mut Context<Self>) {
        self.filter_prefix = prefix;
        let text = self.text(cx);
        self.filter(&text);
        cx.notify();
    }

    /// Keeps the items marked `true`, and the keyboard on the row it was on, or the last.
    pub fn keep_items(&mut self, keep: &[bool], cx: &mut Context<Self>) {
        let active = self.active;
        let items = std::mem::take(&mut self.items);
        self.items = items
            .into_iter()
            .zip(keep)
            .filter(|(_, keep)| **keep)
            .map(|(item, _)| item)
            .collect();
        let text = self.text(cx);
        self.filter(&text);
        self.active = active.min(self.shown.len().saturating_sub(1));
        self.scroll_to_active();
        cx.notify();
    }

    /// New items, filtered by the text.
    pub fn set_items(&mut self, items: Vec<QuickItem>, cx: &mut Context<Self>) {
        self.items = items;
        let text = self.text(cx);
        self.filter(&text);
        cx.notify();
    }

    pub fn set_filtering(&mut self, filtering: bool, cx: &mut Context<Self>) {
        self.filtering = filtering;
        let text = self.text(cx);
        self.filter(&text);
    }

    /// The labels shown, in order.
    #[cfg(test)]
    pub fn shown_labels(&self) -> Vec<&str> {
        self.shown
            .iter()
            .map(|shown| self.items[shown.index].label.as_str())
            .collect()
    }

    #[cfg(test)]
    pub fn items(&self) -> &[QuickItem] {
        &self.items
    }

    /// The separators shown, by row.
    #[cfg(test)]
    pub fn shown_separators(&self) -> Vec<(usize, &str)> {
        self.shown
            .iter()
            .enumerate()
            .filter_map(|(row, shown)| {
                let separator = self.items[shown.index].separator.as_deref()?;
                Some((row, separator))
            })
            .collect()
    }

    /// The chars highlighted in a row's label and description.
    #[cfg(test)]
    pub fn shown_highlights(&self, row: usize) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
        let shown = &self.shown[row];
        (
            shown.highlights.clone(),
            shown.description_highlights.clone(),
        )
    }

    pub fn set_match_description(&mut self, match_description: bool, cx: &mut Context<Self>) {
        self.match_description = match_description;
        let text = self.text(cx);
        self.filter(&text);
    }

    /// Puts the keyboard on this item, such as the one in use.
    /// Letting go of Ctrl accepts the row with the keyboard, and Ctrl+Tab moves through the rows
    /// (`inEditorsPicker`).
    pub fn set_quick_navigate(&mut self, quick_navigate: bool, cx: &mut Context<Self>) {
        self.quick_navigate = quick_navigate;
        cx.notify();
    }

    pub fn set_active_item(&mut self, index: usize) {
        if let Some(row) = self.shown.iter().position(|shown| shown.index == index) {
            self.active = row;
            self.scroll_to_active();
        }
    }

    /// The item with the keyboard, in the list given.
    pub fn active_item(&self) -> Option<usize> {
        self.shown
            .get(self.active)
            .filter(|shown| !self.items[shown.index].header)
            .map(|shown| shown.index)
    }

    /// `QuickInputList.filter`: the text, trimmed, matches labels, and descriptions with
    /// `matchOnDescription`; the rows that match are sorted by their score. A picker that filters
    /// its own items shows them as given. The first row gets the keyboard.
    fn filter(&mut self, text: &str) {
        let query = text.strip_prefix(self.filter_prefix).unwrap_or(text).trim();
        self.filtered = self.filtering && !query.is_empty();
        self.shown = if !self.filtered {
            self.items
                .iter()
                .enumerate()
                .map(|(index, item)| Shown {
                    index,
                    highlights: item.highlights.clone(),
                    description_highlights: item.description_highlights.clone(),
                })
                .collect()
        } else {
            let query = fuzzy::prepare_query(query);
            let mut scorer = fuzzy::Scorer::new();
            let match_description = self.match_description;
            let fuzzy_item = |item| scored_item(item, match_description);
            let mut scored: Vec<(usize, fuzzy::ItemScore)> = self
                .items
                .iter()
                .enumerate()
                .filter_map(|(index, item)| {
                    let score = scorer.score_item(&fuzzy_item(item), &query, true);
                    (score.score > 0).then_some((index, score))
                })
                .collect();
            scored.sort_by(|(a, score_a), (b, score_b)| {
                fuzzy::compare_item_scores(
                    &fuzzy_item(&self.items[*a]),
                    &fuzzy_item(&self.items[*b]),
                    score_a,
                    score_b,
                    &query,
                )
            });
            scored
                .into_iter()
                .map(|(index, score)| Shown {
                    index,
                    highlights: score.label_match,
                    description_highlights: score.description_match,
                })
                .collect()
        };
        self.active = 0;
        self.scroll = 0;
        self.wheel_rest = 0.0;
        self.settle(true);
    }

    /// Whether the keyboard can be on a row: not on a header.
    fn selectable(&self, row: usize) -> bool {
        self.shown
            .get(row)
            .is_some_and(|shown| !self.items[shown.index].header)
    }

    /// The keyboard off a header: on to the next row that is not one, or back to the one before.
    fn settle(&mut self, forward: bool) {
        if self.selectable(self.active) {
            return;
        }
        let count = self.shown.len();
        let found = if forward {
            (self.active..count)
                .chain(0..self.active)
                .find(|&row| self.selectable(row))
        } else {
            (0..=self.active.min(count.saturating_sub(1)))
                .rev()
                .chain((self.active..count).rev())
                .find(|&row| self.selectable(row))
        };
        if let Some(row) = found {
            self.active = row;
        }
    }

    /// Whether the rows are in the order given: nothing filters them.
    fn grouped(&self) -> bool {
        !self.filtered
    }

    fn rows_in_view(&self) -> usize {
        self.shown.len().min(MAX_ROWS)
    }

    fn scroll_to_active(&mut self) {
        let rows = self.rows_in_view().max(1);
        if self.active < self.scroll {
            self.scroll = self.active;
        } else if self.active >= self.scroll + rows {
            self.scroll = self.active + 1 - rows;
        }
    }

    /// The wheel scrolls the list by whole rows; the keyboard's row stays.
    fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let pixels = self.wheel_rest + event.delta.pixel_delta(px(ROW_HEIGHT)).y.as_f32();
        let rows = (pixels / ROW_HEIGHT).trunc();
        self.wheel_rest = pixels - rows * ROW_HEIGHT;
        let last = self.shown.len().saturating_sub(self.rows_in_view());
        // Up the wheel, toward the first row.
        let scroll = (self.scroll as f32 - rows).clamp(0.0, last as f32) as usize;
        if scroll != self.scroll {
            self.scroll = scroll;
            cx.notify();
        }
    }

    /// The row of the next group after the keyboard's, or of the group before: the start of
    /// the keyboard's own group when it is not on it (`QuickPickFocus.NextSeparator`,
    /// `PreviousSeparator`). Groups show only in the order given.
    fn separator_row(&self, next: bool) -> Option<usize> {
        if !self.grouped() {
            return None;
        }
        let starts: Vec<usize> = (0..self.shown.len())
            .filter(|&row| row == 0 || self.items[self.shown[row].index].separator.is_some())
            .collect();
        if next {
            starts.into_iter().find(|&row| row > self.active)
        } else {
            starts.into_iter().rev().find(|&row| row < self.active)
        }
    }

    /// `quickInput.*`: moves the keyboard in the list, accepts or hides. Returns false for other
    /// commands. Up from the first row goes to the last, as VS Code's list does. `modifiers` are
    /// those held: Ctrl+Enter accepts to the side in quick open.
    pub fn run(&mut self, id: &str, modifiers: Modifiers, cx: &mut Context<Self>) -> bool {
        if !QUICK_INPUT_COMMANDS.contains(&id) {
            return false;
        }
        // Ctrl+P again in quick open: the next row, and letting go of Ctrl opens it.
        if id.ends_with("InFilePicker") || id.ends_with("InRecentFilesPicker") {
            self.quick_navigate = true;
        }
        let count = self.shown.len();
        let page = MAX_ROWS.saturating_sub(1).max(1);
        let last = count.saturating_sub(1);
        let next_row = if self.active >= last {
            0
        } else {
            self.active + 1
        };
        let previous_row = if self.active == 0 {
            last
        } else {
            self.active - 1
        };
        self.active = match id {
            "quickInput.next"
            | "workbench.action.quickOpenNavigateNextInEditorPicker"
            | "workbench.action.quickOpenNavigateNextInFilePicker"
            | "workbench.action.quickOpenNavigateNextInRecentFilesPicker" => next_row,
            "quickInput.previous"
            | "workbench.action.quickOpenNavigatePreviousInEditorPicker"
            | "workbench.action.quickOpenNavigatePreviousInFilePicker"
            | "workbench.action.quickOpenNavigatePreviousInRecentFilesPicker" => previous_row,
            "quickInput.nextSeparatorWithQuickAccessFallback" if self.quick_navigate => next_row,
            "quickInput.previousSeparatorWithQuickAccessFallback" if self.quick_navigate => {
                previous_row
            }
            "quickInput.nextSeparator" | "quickInput.nextSeparatorWithQuickAccessFallback" => {
                self.separator_row(true).unwrap_or(self.active)
            }
            "quickInput.previousSeparator"
            | "quickInput.previousSeparatorWithQuickAccessFallback" => {
                self.separator_row(false).unwrap_or(self.active)
            }
            "quickInput.pageNext" => (self.active + page).min(last),
            "quickInput.pagePrevious" => self.active.saturating_sub(page),
            "quickInput.first" => 0,
            "quickInput.last" => last,
            "quickInput.accept" => {
                cx.emit(QuickEvent::Accepted(
                    self.active_item(),
                    Accept::with(modifiers),
                ));
                return true;
            }
            "quickInput.acceptInBackground" => {
                let accept = Accept {
                    background: true,
                    ..Accept::default()
                };
                cx.emit(QuickEvent::Accepted(self.active_item(), accept));
                return true;
            }
            "quickInput.hide" => {
                cx.emit(QuickEvent::Hidden);
                return true;
            }
            _ => return false,
        };
        // Off a header, the way the keyboard went.
        let back = id.contains("revious") || id == "quickInput.last";
        self.settle(!back);
        self.scroll_to_active();
        cx.emit(QuickEvent::Active(self.active_item()));
        cx.notify();
        true
    }

    /// Text with these chars bold in the highlight color.
    fn highlighted(
        text: &str,
        highlights: &[Range<usize>],
        active: bool,
        colors: &Colors,
    ) -> StyledText {
        let color = if active {
            colors.list_focus_highlight_fg
        } else {
            colors.list_highlight_fg
        };
        let style = HighlightStyle {
            color: Some(rgba(color).into()),
            font_weight: Some(FontWeight::BOLD),
            ..Default::default()
        };
        // Char ranges to byte ranges.
        let bytes = |at: usize| {
            text.char_indices()
                .nth(at)
                .map_or(text.len(), |(byte, _)| byte)
        };
        let highlights = highlights
            .iter()
            .filter(|range| range.start < range.end)
            .map(|range| (bytes(range.start)..bytes(range.end), style));
        StyledText::new(SharedString::from(text.to_owned())).with_highlights(highlights)
    }

    fn icon(icon: &RowIcon, row: usize, window: &Window, cx: &App) -> Option<AnyElement> {
        let element = match icon {
            RowIcon::File(path) => {
                let language = file_icons::language_id(path, None);
                let item = file_icons::describe(path, ItemKind::File, false, Some(language));
                file_icons::icon(&item, window, cx)?.into_any_element()
            }
            RowIcon::Folder(path) => {
                let item = file_icons::describe(path, ItemKind::Folder, false, None);
                file_icons::icon(&item, window, cx)?.into_any_element()
            }
            RowIcon::Lucide(icon) => svg()
                .data(icon.as_bytes())
                .size(px(ICON_SIZE))
                .text_color(rgba(active_theme::colors(cx).icon))
                .into_any_element(),
        };
        Some(
            div()
                .debug_selector(move || format!("quick-input-icon-{row}"))
                .flex_none()
                .size(px(ICON_SIZE))
                .flex()
                .items_center()
                .justify_center()
                .child(element)
                .into_any_element(),
        )
    }

    /// `KeybindingLabel`: each key of each chord in a box, `+` between them. The box has a
    /// lower border of its own color, as VS Code's inset shadow.
    fn keys(keys: &str, row: usize, colors: &Colors) -> impl IntoElement {
        let mut parts: Vec<AnyElement> = Vec::new();
        for (chord_index, chord) in keys.split(' ').enumerate() {
            if chord_index > 0 {
                parts.push(div().w(px(4.0)).into_any_element());
            }
            // `Ctrl++` is Ctrl and the plus key.
            let mut keys: Vec<&str> = chord.split('+').collect();
            if chord.ends_with("++") {
                keys.truncate(keys.len().saturating_sub(2));
                keys.push("+");
            }
            for (key_index, key) in keys.iter().filter(|key| !key.is_empty()).enumerate() {
                if key_index > 0 {
                    parts.push(div().px(px(2.0)).child("+").into_any_element());
                }
                parts.push(
                    div()
                        .rounded(px(3.0))
                        .pb(px(1.0))
                        .bg(rgba(colors.keybinding_label_bottom_border))
                        .child(
                            div()
                                .px(px(3.0))
                                .py(px(1.0))
                                .rounded(px(3.0))
                                .border_1()
                                .border_color(rgba(colors.keybinding_label_border))
                                .bg(rgba(colors.keybinding_label_bg))
                                .child(SharedString::from((*key).to_owned())),
                        )
                        .into_any_element(),
                );
            }
        }
        div()
            .debug_selector(move || format!("quick-input-keys-{row}"))
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .text_size(px(11.0))
            .text_color(rgba(colors.keybinding_label_fg))
            .children(parts)
    }

    /// A button at the right of a row, shown on the row with the keyboard and the one under the
    /// mouse.
    fn button(
        &self,
        row: usize,
        button: usize,
        action: &QuickButton,
        shown: bool,
        colors: &Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let index = self.shown[row].index;
        let hover_group: SharedString = format!("quick-input-row-{row}").into();
        div()
            .id(("quick-input-button", row * 16 + button))
            .debug_selector(move || format!("quick-input-button-{row}-{button}"))
            .flex_none()
            .p(px(2.0))
            .rounded(px(4.0))
            .when(!shown && !action.always_visible, |button| {
                button
                    .invisible()
                    .group_hover(hover_group, |style| style.visible())
            })
            .hover(|style| style.bg(rgba(colors.toolbar_hover)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.stop_propagation();
                cx.emit(QuickEvent::Button(index, button));
            }))
            .child(
                svg()
                    .data(action.icon.as_bytes())
                    .size(px(ICON_SIZE))
                    .text_color(rgba(colors.icon)),
            )
            .into_any_element()
    }

    /// `QuickPickSeparatorElementRenderer`: a header's label and description, dim, with a line
    /// above it but on the first row, and its buttons; the keyboard never rests on it.
    fn header_row(&self, row: usize, colors: &Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let item = &self.items[self.shown[row].index];
        let hover_group: SharedString = format!("quick-input-row-{row}").into();
        let buttons: Vec<_> = item
            .buttons
            .iter()
            .enumerate()
            .map(|(button, action)| self.button(row, button, action, false, colors, cx))
            .collect();
        div()
            .id(("quick-input-row", row))
            .debug_selector(move || format!("quick-input-header-{row}"))
            .group(hover_group)
            .h(px(ROW_HEIGHT))
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .px(px(6.0))
            .text_color(rgba(colors.description_fg))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(div().flex_none().child(item.label.clone()))
                    .children(item.description.clone().map(|description| {
                        div()
                            .opacity(0.7)
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(description)
                    })),
            )
            .child(div().flex_1())
            .children(buttons)
            .when_line(row > 0, colors.picker_group_border)
    }

    fn row(
        &self,
        row: usize,
        colors: &Colors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let shown = &self.shown[row];
        let index = shown.index;
        let item = &self.items[index];
        if item.header {
            return self.header_row(row, colors, cx).into_any_element();
        }
        let active = row == self.active;
        // The groups show only in the order given, as VS Code's do.
        let separator = if self.grouped() {
            item.separator.clone()
        } else {
            None
        };
        let line = separator.is_some() && row > 0;
        let (bg, fg) = if active {
            (colors.quick_input_focus_bg, colors.quick_input_focus_fg)
        } else {
            (0, colors.quick_input_fg)
        };
        let hover_group: SharedString = format!("quick-input-row-{row}").into();
        let buttons: Vec<_> = item
            .buttons
            .iter()
            .enumerate()
            .map(|(button, action)| self.button(row, button, action, active, colors, cx))
            .collect();
        div()
            .id(("quick-input-row", row))
            .debug_selector(move || format!("quick-input-row-{row}"))
            .group(hover_group.clone())
            .h(px(ROW_HEIGHT))
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .px(px(6.0))
            .rounded(px(4.0))
            .bg(rgba(bg))
            .text_color(rgba(fg))
            .when_hover_bg(!active, colors.list_hover_bg)
            .children(
                item.icon
                    .as_ref()
                    .and_then(|icon| Self::icon(icon, row, window, cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(div().flex_none().child(Self::highlighted(
                        &item.label,
                        &shown.highlights,
                        active,
                        colors,
                    )))
                    .children(item.description.as_ref().map(|description| {
                        div()
                            .debug_selector(move || format!("quick-input-description-{row}"))
                            .text_color(rgba(colors.description_fg))
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(Self::highlighted(
                                description,
                                &shown.description_highlights,
                                active,
                                colors,
                            ))
                    })),
            )
            .child(div().flex_1())
            .children(item.keys.as_ref().map(|keys| Self::keys(keys, row, colors)))
            .children(separator.map(|label| {
                div()
                    .flex_none()
                    .text_size(px(11.0))
                    .text_color(rgba(colors.picker_group_fg))
                    .child(label)
            }))
            .children(buttons)
            .when_line(line, colors.picker_group_border)
            .on_click(cx.listener(move |pick, event: &gpui::ClickEvent, _, cx| {
                pick.active = row;
                let accept = Accept::with(event.modifiers());
                cx.emit(QuickEvent::Accepted(pick.active_item(), accept));
            }))
            .into_any_element()
    }
}

/// What the scorer scores of an item: its label, and its description with `matchOnDescription`.
fn scored_item(item: &QuickItem, match_description: bool) -> fuzzy::Item<'_> {
    fuzzy::Item {
        label: &item.label,
        description: item.description.as_deref().filter(|_| match_description),
        path: None,
    }
}

/// Lighter rows under the mouse, not for the row with the keyboard.
trait HoverBg: Styled + Sized {
    fn when_hover_bg(self, hover: bool, color: u32) -> Self;
}

impl<E: Styled + StatefulInteractiveElement> HoverBg for E {
    fn when_hover_bg(self, hover: bool, color: u32) -> Self {
        if hover {
            self.hover(|style| style.bg(rgba(color)))
        } else {
            self
        }
    }
}

/// The commands of `quickInputActions.ts` that the pick runs itself.
pub const QUICK_INPUT_COMMANDS: &[&str] = &[
    "workbench.action.quickOpenNavigateNextInEditorPicker",
    "workbench.action.quickOpenNavigatePreviousInEditorPicker",
    "workbench.action.quickOpenNavigateNextInFilePicker",
    "workbench.action.quickOpenNavigatePreviousInFilePicker",
    "workbench.action.quickOpenNavigateNextInRecentFilesPicker",
    "workbench.action.quickOpenNavigatePreviousInRecentFilesPicker",
    "quickInput.next",
    "quickInput.previous",
    "quickInput.pageNext",
    "quickInput.pagePrevious",
    "quickInput.first",
    "quickInput.last",
    "quickInput.nextSeparator",
    "quickInput.previousSeparator",
    "quickInput.nextSeparatorWithQuickAccessFallback",
    "quickInput.previousSeparatorWithQuickAccessFallback",
    "quickInput.accept",
    "quickInput.acceptInBackground",
    "quickInput.hide",
];

/// `cubic-bezier(x1, y1, x2, y2)` of CSS: the y where the curve has this x.
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> impl Fn(f32) -> f32 {
    let at = |t: f32, p1: f32, p2: f32| {
        let u = 1.0 - t;
        3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t
    };
    move |x: f32| {
        if x <= 0.0 || x >= 1.0 {
            return x.clamp(0.0, 1.0);
        }
        // Bisection: x grows with t.
        let (mut low, mut high) = (0.0f32, 1.0f32);
        for _ in 0..24 {
            let middle = (low + high) / 2.0;
            if at(middle, x1, x2) < x {
                low = middle;
            } else {
                high = middle;
            }
        }
        at((low + high) / 2.0, y1, y2)
    }
}

/// The box and its list, where they go in a window this wide.
pub fn bounds(window_width: f32) -> (f32, f32) {
    let width = (window_width * WIDTH_SHARE).min(MAX_WIDTH).floor();
    ((window_width - width) / 2.0, width)
}

impl Focusable for QuickPick {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl Render for QuickPick {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = active_theme::colors(cx);
        let (left, width) = bounds(window.viewport_size().width.as_f32());
        let border = if self.field.read(cx).is_focused(window) {
            colors.focus_border
        } else {
            colors.input_border
        };
        let rows: Vec<_> = (self.scroll..self.scroll + self.rows_in_view())
            .map(|row| self.row(row, &colors, window, cx))
            .collect();
        let list = (!rows.is_empty()).then(|| {
            div()
                .debug_selector(|| "quick-input-list".into())
                .on_scroll(cx.listener(|pick, event: &ScrollEvent, _, cx| {
                    pick.wheel(event, cx);
                    cx.stop_propagation();
                }))
                .flex()
                .flex_col()
                .px(px(6.0))
                .children(rows)
        });
        let shadow = BoxShadow {
            color: rgba(colors.widget_shadow).into(),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(8.0),
            spread_radius: px(0.0),
            inset: false,
        };
        // `widget.border` is none but in high contrast.
        let progress = self
            .busy
            .then(|| progress_bar(colors.progress_bar_bg, self.id));
        let widget_border =
            (colors.widget_border_outer & 0xff != 0).then_some(colors.widget_border_outer);
        let mut context = gpui::KeyContext::default();
        context.add("inQuickInput");
        context.set("quickInputType", "quickPick");
        for key in self.context_keys {
            context.add(*key);
        }
        let quick_navigate = self.quick_navigate;
        div()
            .key_context(context)
            .when(quick_navigate, |pick| {
                pick.on_modifiers_changed(cx.listener(
                    |pick, event: &gpui::ModifiersChangedEvent, _, cx| {
                        if !event.modifiers.control {
                            cx.emit(QuickEvent::Accepted(pick.active_item(), Accept::default()));
                        }
                    },
                ))
            })
            .on_action(cx.listener(|pick, command: &RunCommand, window, cx| {
                if !pick.run(&command.id, window.modifiers(), cx) {
                    cx.propagate();
                }
            }))
            .debug_selector(|| "quick-input".into())
            .absolute()
            .top(px(TOP))
            .left(px(left))
            .w(px(width))
            .flex()
            .flex_col()
            .pb(px(6.0))
            .rounded(px(RADIUS))
            .bg(rgba(colors.quick_input_bg))
            .text_color(rgba(colors.quick_input_fg))
            .text_size(px(13.0))
            .shadow(vec![shadow])
            .when_some_border(widget_border)
            .child(
                div().pt(px(6.0)).px(px(6.0)).pb(px(4.0)).child(
                    div()
                        .debug_selector(|| "quick-input-box".into())
                        .h(px(INPUT_HEIGHT))
                        .flex()
                        .items_center()
                        .px(px(6.0))
                        .rounded(px(6.0))
                        .bg(rgba(colors.input_bg))
                        .border_1()
                        .border_color(rgba(border))
                        .child(self.field.clone()),
                ),
            )
            .child(
                div()
                    .relative()
                    .h(px(2.0))
                    .w_full()
                    .overflow_hidden()
                    .children(progress),
            )
            .children(list)
    }
}

/// `ProgressBar.infinite()`: a piece of bar that runs from left to right again and again.
fn progress_bar(color: u32, id: usize) -> impl IntoElement {
    div()
        .debug_selector(|| "quick-input-progress".into())
        .absolute()
        .top_0()
        .h(px(2.0))
        .w(relative(0.02))
        .bg(rgba(color))
        .with_animation(
            ("quick-input-progress", id),
            Animation::new(Duration::from_secs(4)).repeat(),
            |bar, delta| bar.left(relative(delta * 1.2 - 0.1)).w(relative(0.1)),
        )
}

/// The line above a group that is not the first.
trait LineWhen: Styled + Sized {
    fn when_line(self, line: bool, color: u32) -> Self;
}

impl<E: Styled> LineWhen for E {
    fn when_line(self, line: bool, color: u32) -> Self {
        if line {
            self.border_t_1().border_color(rgba(color))
        } else {
            self
        }
    }
}

trait BorderWhen: Styled + Sized {
    fn when_some_border(self, color: Option<u32>) -> Self;
}

impl<E: Styled> BorderWhen for E {
    fn when_some_border(self, color: Option<u32>) -> Self {
        match color {
            Some(color) => self.border_1().border_color(rgba(color)),
            None => self,
        }
    }
}

/// The pick as it opens: it fades in and comes down a little. `closing` fades it out.
pub fn animated(pick: Entity<QuickPick>, id: usize, closing: bool) -> impl IntoElement {
    let ease = cubic_bezier(0.22, 1.0, 0.36, 1.0);
    let (name, duration) = if closing {
        ("quick-input-close", CLOSE_DURATION)
    } else {
        ("quick-input-open", OPEN_DURATION)
    };
    div().absolute().size_full().child(pick).with_animation(
        (name, id),
        Animation::new(duration).with_easing(ease),
        move |element, delta| {
            let shown = if closing { 1.0 - delta } else { delta };
            element.opacity(shown).top(px((shown - 1.0) * 4.0))
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    use gpui::{TestAppContext, VisualTestContext};

    use crate::keymap;

    fn pick<'a>(
        labels: &[&str],
        cx: &'a mut TestAppContext,
    ) -> (Entity<QuickPick>, &'a mut VisualTestContext) {
        cx.update(keymap::install);
        let items: Vec<QuickItem> = labels.iter().map(|label| QuickItem::new(*label)).collect();
        let (pick, cx) = cx.add_window_view(|_, cx| QuickPick::new("Pick", items, 1, cx));
        cx.update(|window, cx| pick.update(cx, |pick, cx| pick.focus(window, cx)));
        cx.run_until_parked();
        (pick, cx)
    }

    fn shown(pick: &Entity<QuickPick>, cx: &mut VisualTestContext) -> Vec<String> {
        pick.read_with(cx, |pick, _| {
            pick.shown_labels().iter().map(|s| s.to_string()).collect()
        })
    }

    #[gpui::test]
    fn typing_filters_and_sorts_the_rows(cx: &mut TestAppContext) {
        let (pick, cx) = pick(&["JavaScript", "TypeScript", "Java", "JSON"], cx);
        assert_eq!(
            shown(&pick, cx),
            ["JavaScript", "TypeScript", "Java", "JSON"]
        );
        cx.simulate_input("ja");
        cx.run_until_parked();
        assert_eq!(shown(&pick, cx), ["Java", "JavaScript"]);
        // Camel case: the starts of words.
        cx.simulate_keystrokes("backspace backspace");
        cx.simulate_input("ts");
        cx.run_until_parked();
        assert_eq!(shown(&pick, cx), ["TypeScript"]);
        assert!(cx.debug_bounds("quick-input-row-0").is_some());
        assert!(cx.debug_bounds("quick-input-row-1").is_none());
    }

    fn spans(ranges: &[Range<usize>]) -> Vec<(usize, usize)> {
        ranges
            .iter()
            .map(|range| (range.start, range.end))
            .collect()
    }

    #[gpui::test]
    fn the_best_match_comes_first(cx: &mut TestAppContext) {
        let (pick, cx) = pick(&["calibrate.rs", "liberty.rs", "lib.rs"], cx);
        cx.simulate_input("lib");
        cx.run_until_parked();
        // A match at the start before one inside, the shorter name first.
        assert_eq!(shown(&pick, cx), ["lib.rs", "liberty.rs", "calibrate.rs"]);
        let highlights = |row, cx: &mut VisualTestContext| {
            pick.read_with(cx, |pick, _| pick.shown_highlights(row).0)
        };
        assert_eq!(spans(&highlights(0, cx)), [(0, 3)]);
        assert_eq!(spans(&highlights(2, cx)), [(2, 5)]);
    }

    #[gpui::test]
    fn descriptions_match_and_are_highlighted(cx: &mut TestAppContext) {
        cx.update(keymap::install);
        let items = vec![
            QuickItem::new("main.rs").with_description("src"),
            QuickItem::new("main.rs").with_description("tests"),
        ];
        let (pick, cx) = cx.add_window_view(|_, cx| QuickPick::new("Pick", items, 1, cx));
        cx.update(|window, cx| {
            pick.update(cx, |pick, cx| {
                pick.focus(window, cx);
                pick.set_match_description(true, cx);
            })
        });
        cx.simulate_input("tmain");
        cx.run_until_parked();
        let (label, description) = pick.read_with(cx, |pick, _| pick.shown_highlights(0));
        assert_eq!(pick.read_with(cx, |pick, _| pick.active_item()), Some(1));
        assert_eq!(spans(&label), [(0, 4)]);
        assert_eq!(spans(&description), [(0, 1)]);
    }

    /// The events a pick sends.
    fn events(
        pick: &Entity<QuickPick>,
        cx: &mut VisualTestContext,
    ) -> std::rc::Rc<std::cell::RefCell<Vec<String>>> {
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let kept = seen.clone();
        cx.update(|_, cx| {
            cx.subscribe(pick, move |_, event: &QuickEvent, _| {
                let text = match event {
                    QuickEvent::Changed(text) => format!("changed {text}"),
                    QuickEvent::Accepted(item, accept) => {
                        format!("accepted {item:?} background {}", accept.background)
                    }
                    QuickEvent::Button(item, _) => format!("button {item}"),
                    QuickEvent::Active(item) => format!("active {item:?}"),
                    QuickEvent::Hidden => "hidden".into(),
                };
                kept.borrow_mut().push(text);
            })
            .detach();
        });
        seen
    }

    #[gpui::test]
    fn a_rows_button_reports_its_row(cx: &mut TestAppContext) {
        cx.update(keymap::install);
        let close = QuickButton {
            icon: crate::icons::CLOSE,
            tooltip: "Close",
            always_visible: false,
        };
        let items = vec![
            QuickItem::new("one").with_button(close.clone()),
            QuickItem::new("two").with_button(close),
        ];
        let (pick, cx) = cx.add_window_view(|_, cx| QuickPick::new("Pick", items, 1, cx));
        cx.update(|window, cx| pick.update(cx, |pick, cx| pick.focus(window, cx)));
        cx.run_until_parked();
        let seen = events(&pick, cx);
        let button = cx.debug_bounds("quick-input-button-0-0").unwrap();
        cx.simulate_click(button.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        assert_eq!(*seen.borrow(), ["button 0"]);
    }

    #[gpui::test]
    fn right_at_the_end_of_the_box_accepts_in_the_background(cx: &mut TestAppContext) {
        let (pick, cx) = pick(&["one", "two"], cx);
        let seen = events(&pick, cx);
        cx.simulate_keystrokes("right");
        cx.run_until_parked();
        assert_eq!(*seen.borrow(), ["accepted Some(0) background true"]);
        // Not with the cursor before the end: it moves.
        cx.simulate_input("o");
        cx.simulate_keystrokes("left right");
        cx.run_until_parked();
        assert_eq!(seen.borrow().len(), 2, "{:?}", seen.borrow());
        cx.simulate_keystrokes("ctrl-enter");
        cx.run_until_parked();
        assert_eq!(seen.borrow()[2], "accepted Some(0) background false");
    }

    #[gpui::test]
    fn alt_up_and_down_go_from_group_to_group(cx: &mut TestAppContext) {
        cx.update(keymap::install);
        let items = vec![
            QuickItem::new("a").with_separator("recently opened"),
            QuickItem::new("b"),
            QuickItem::new("c").with_separator("file results"),
            QuickItem::new("d"),
            QuickItem::new("e").with_separator("other"),
        ];
        let (pick, cx) = cx.add_window_view(|_, cx| QuickPick::new("Pick", items, 1, cx));
        cx.update(|window, cx| pick.update(cx, |pick, cx| pick.focus(window, cx)));
        cx.run_until_parked();
        let active = |cx: &mut VisualTestContext| pick.read_with(cx, |pick, _| pick.active_item());
        cx.simulate_keystrokes("alt-down");
        assert_eq!(active(cx), Some(2));
        cx.simulate_keystrokes("alt-down");
        assert_eq!(active(cx), Some(4));
        cx.simulate_keystrokes("alt-down");
        assert_eq!(active(cx), Some(4));
        cx.simulate_keystrokes("up alt-up");
        assert_eq!(active(cx), Some(2));
        cx.simulate_keystrokes("ctrl-alt-up");
        assert_eq!(active(cx), Some(0));
    }

    #[gpui::test]
    fn arrows_move_through_the_rows_and_wrap(cx: &mut TestAppContext) {
        let (pick, cx) = pick(&["one", "two", "three"], cx);
        let active = |cx: &mut VisualTestContext| pick.read_with(cx, |pick, _| pick.active_item());
        assert_eq!(active(cx), Some(0));
        cx.simulate_keystrokes("down down");
        assert_eq!(active(cx), Some(2));
        cx.simulate_keystrokes("down");
        assert_eq!(active(cx), Some(0));
        cx.simulate_keystrokes("up");
        assert_eq!(active(cx), Some(2));
        cx.simulate_keystrokes("ctrl-home");
        assert_eq!(active(cx), Some(0));
        cx.simulate_keystrokes("ctrl-end");
        assert_eq!(active(cx), Some(2));
    }

    #[gpui::test]
    fn the_wheel_scrolls_the_rows(cx: &mut TestAppContext) {
        let labels: Vec<String> = (1..=30).map(|n| format!("row {n}")).collect();
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let (pick, cx) = pick(&labels, cx);
        cx.simulate_resize(gpui::size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        let list = cx.debug_bounds("quick-input-list").unwrap();
        let wheel = |lines: f32, cx: &mut VisualTestContext| {
            cx.simulate_event(gpui::ScrollEvent {
                position: list.center(),
                delta: gpui::ScrollDelta::Lines(point(0.0, lines)),
                ..Default::default()
            });
            cx.run_until_parked();
        };
        let first = |cx: &mut VisualTestContext| pick.read_with(cx, |pick, _| pick.scroll);
        wheel(-3.0, cx);
        assert_eq!(first(cx), 3);
        // No further than the last row at the bottom.
        wheel(-30.0, cx);
        assert_eq!(first(cx), 10);
        wheel(5.0, cx);
        assert_eq!(first(cx), 5);
        wheel(30.0, cx);
        assert_eq!(first(cx), 0);
        // The keyboard's row stays where it was.
        assert_eq!(pick.read_with(cx, |pick, _| pick.active_item()), Some(0));
    }

    #[gpui::test]
    fn the_box_sits_below_the_title_bar_in_the_middle(cx: &mut TestAppContext) {
        let (_pick, cx) = pick(&["one", "two"], cx);
        cx.simulate_resize(gpui::size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        let bounds = cx.debug_bounds("quick-input").unwrap();
        assert_eq!(
            (
                bounds.origin.x.as_f32(),
                bounds.origin.y.as_f32(),
                bounds.size.width.as_f32()
            ),
            (300.0, 41.0, 600.0)
        );
        let row = cx.debug_bounds("quick-input-row-1").unwrap();
        assert_eq!(row.size.height.as_f32(), ROW_HEIGHT);
        // Inside the 1 px border and the list's 6 px.
        assert_eq!(row.origin.x.as_f32(), 307.0);
    }

    #[test]
    fn the_curve_starts_fast_and_settles() {
        let ease = cubic_bezier(0.22, 1.0, 0.36, 1.0);
        assert_eq!(ease(0.0), 0.0);
        assert!((ease(1.0) - 1.0).abs() < 1e-4);
        assert!(ease(0.25) > 0.7, "{}", ease(0.25));
        let linear = cubic_bezier(0.0, 0.0, 1.0, 1.0);
        assert!((linear(0.5) - 0.5).abs() < 1e-3);
    }

    #[test]
    fn the_box_is_centered_and_at_most_600_wide() {
        assert_eq!(bounds(1200.0), (300.0, 600.0));
        assert_eq!(bounds(800.0), (152.0, 496.0));
    }
}
