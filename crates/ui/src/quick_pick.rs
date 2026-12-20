//! The quick pick: a box at the top of the window to type in, over a list to choose from. Follows
//! VS Code 1.150.0's `src/vs/platform/quickinput/browser` (MIT, Copyright (c) Microsoft
//! Corporation): `quickInputList.ts` filters the items with `matchesFuzzy` and sorts them by
//! `compareAnything`, `quickInputActions.ts` binds the keys, and `media/quickInput.css` lays it
//! out. Go to Line and the pickers of the status bar use it.

use std::cmp::Ordering;
use std::ops::Range;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, App, AppContext, BoxShadow, Context, Entity, EventEmitter,
    FocusHandle, Focusable, FontWeight, HighlightStyle, InteractiveElement, IntoElement,
    ParentElement, Render, ScrollEvent, SharedString, StatefulInteractiveElement, Styled,
    StyledText, Subscription, Window, div, point, prelude::FluentBuilder, px, rgba,
};

use crate::active_theme;
use crate::colors::Colors;
use crate::keymap::RunCommand;
use crate::layout::TITLE_BAR_HEIGHT;
use crate::text_field::{FieldEvent, TextField};

/// `quickInput.css`: the widest it gets, and its share of the window's width.
pub const MAX_WIDTH: f32 = 600.0;
pub const WIDTH_SHARE: f32 = 0.62;
/// Below the title bar.
pub const TOP: f32 = TITLE_BAR_HEIGHT + 6.0;
pub const ROW_HEIGHT: f32 = 22.0;
/// The most rows shown; more scroll.
pub const MAX_ROWS: usize = 20;
const INPUT_HEIGHT: f32 = 26.0;
const RADIUS: f32 = 8.0;
/// Opening: `cubic-bezier(0.22, 1, 0.36, 1)`, a quick start that settles; closing is faster.
pub const OPEN_DURATION: Duration = Duration::from_millis(250);
pub const CLOSE_DURATION: Duration = Duration::from_millis(150);

/// A row to choose. The description follows the label, dimmer. A separator starts a group
/// with this item: a line above it, and its label at the right.
#[derive(Clone, Debug, PartialEq)]
pub struct QuickItem {
    pub label: String,
    pub description: Option<String>,
    pub separator: Option<String>,
}

impl QuickItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            description: None,
            separator: None,
        }
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn with_separator(mut self, separator: impl Into<String>) -> Self {
        self.separator = Some(separator.into());
        self
    }
}

pub enum QuickEvent {
    /// The text in the box changed.
    Changed(String),
    /// Enter or a click, on this item of the list given; `None` when no row is shown.
    Accepted(Option<usize>),
    /// Escape, or the keyboard went elsewhere.
    Hidden,
}

/// A row that is shown: which item, and where its label matches the text.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    index: usize,
    highlights: Vec<Range<usize>>,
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
        self.shown.get(self.active).map(|shown| shown.index)
    }

    /// `QuickInputList.filter`: the text, trimmed, matches labels; those that match come first,
    /// sorted by `compareAnything`. The first row gets the keyboard.
    fn filter(&mut self, text: &str) {
        let query = text.trim();
        self.filtered = self.filtering && !query.is_empty();
        self.shown = if !self.filtered {
            (0..self.items.len())
                .map(|index| Shown {
                    index,
                    highlights: Vec::new(),
                })
                .collect()
        } else {
            let mut shown: Vec<Shown> = self
                .items
                .iter()
                .enumerate()
                .filter_map(|(index, item)| {
                    let label = fuzzy::matches_fuzzy(query, &item.label);
                    let description = || {
                        let description = item
                            .description
                            .as_deref()
                            .filter(|_| self.match_description)?;
                        fuzzy::matches_fuzzy(query, description).map(|_| Vec::new())
                    };
                    label
                        .or_else(description)
                        .map(|highlights| Shown { index, highlights })
                })
                .collect();
            let look_for = query.to_lowercase();
            // `compareEntries`: rows whose label matches first.
            shown.sort_by(
                |a, b| match (a.highlights.is_empty(), b.highlights.is_empty()) {
                    (false, true) => Ordering::Less,
                    (true, false) => Ordering::Greater,
                    (true, true) => Ordering::Equal,
                    (false, false) => fuzzy::compare_anything(
                        &self.items[a.index].label,
                        &self.items[b.index].label,
                        &look_for,
                    ),
                },
            );
            shown
        };
        self.active = 0;
        self.scroll = 0;
        self.wheel_rest = 0.0;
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

    /// `quickInput.*`: moves the keyboard in the list, accepts or hides. Returns false for other
    /// commands. Up from the first row goes to the last, as VS Code's list does.
    pub fn run(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        if !QUICK_INPUT_COMMANDS.contains(&id) {
            return false;
        }
        let count = self.shown.len();
        let page = MAX_ROWS.saturating_sub(1).max(1);
        let last = count.saturating_sub(1);
        self.active = match id {
            "quickInput.next" | "workbench.action.quickOpenNavigateNextInEditorPicker"
                if self.active >= last =>
            {
                0
            }
            "quickInput.next" | "workbench.action.quickOpenNavigateNextInEditorPicker" => {
                self.active + 1
            }
            "quickInput.previous" | "workbench.action.quickOpenNavigatePreviousInEditorPicker"
                if self.active == 0 =>
            {
                last
            }
            "quickInput.previous" | "workbench.action.quickOpenNavigatePreviousInEditorPicker" => {
                self.active - 1
            }
            "quickInput.pageNext" => (self.active + page).min(last),
            "quickInput.pagePrevious" => self.active.saturating_sub(page),
            "quickInput.first" => 0,
            "quickInput.last" => last,
            "quickInput.accept" => {
                cx.emit(QuickEvent::Accepted(self.active_item()));
                return true;
            }
            "quickInput.hide" => {
                cx.emit(QuickEvent::Hidden);
                return true;
            }
            _ => return false,
        };
        self.scroll_to_active();
        cx.notify();
        true
    }

    fn label(
        &self,
        item: &QuickItem,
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
            item.label
                .char_indices()
                .nth(at)
                .map_or(item.label.len(), |(byte, _)| byte)
        };
        let highlights = highlights
            .iter()
            .map(|range| (bytes(range.start)..bytes(range.end), style));
        StyledText::new(SharedString::from(item.label.clone())).with_highlights(highlights)
    }

    fn row(&self, row: usize, colors: &Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = &self.shown[row];
        let item = &self.items[shown.index];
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
        div()
            .id(("quick-input-row", row))
            .debug_selector(move || format!("quick-input-row-{row}"))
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
            .child(self.label(item, &shown.highlights, active, colors))
            .children(item.description.clone().map(|description| {
                div()
                    .text_color(rgba(colors.description_fg))
                    .child(description)
            }))
            .children(separator.map(|label| {
                div()
                    .ml_auto()
                    .text_size(px(11.0))
                    .text_color(rgba(colors.picker_group_fg))
                    .child(label)
            }))
            .when_line(line, colors.picker_group_border)
            .on_click(cx.listener(move |pick, _, _, cx| {
                pick.active = row;
                cx.emit(QuickEvent::Accepted(pick.active_item()));
            }))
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
    "quickInput.next",
    "quickInput.previous",
    "quickInput.pageNext",
    "quickInput.pagePrevious",
    "quickInput.first",
    "quickInput.last",
    "quickInput.accept",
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
            .map(|row| self.row(row, &colors, cx).into_any_element())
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
        let widget_border =
            (colors.widget_border_outer & 0xff != 0).then_some(colors.widget_border_outer);
        let mut context = gpui::KeyContext::default();
        context.add("inQuickInput");
        if self.quick_navigate {
            context.add("inQuickOpen");
            context.add("inEditorsPicker");
        }
        let quick_navigate = self.quick_navigate;
        div()
            .key_context(context)
            .when(quick_navigate, |pick| {
                pick.on_modifiers_changed(cx.listener(
                    |pick, event: &gpui::ModifiersChangedEvent, _, cx| {
                        if !event.modifiers.control {
                            cx.emit(QuickEvent::Accepted(pick.active_item()));
                        }
                    },
                ))
            })
            .on_action(cx.listener(|pick, command: &RunCommand, _, cx| {
                if !pick.run(&command.id, cx) {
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
            .children(list)
    }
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
