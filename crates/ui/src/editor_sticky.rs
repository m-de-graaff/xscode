//! Sticky scroll in the view: the first lines of the scopes the top of the view is in stay at the
//! top, with their numbers and folding controls. A click goes to the line, Shift shows where its
//! scope ends, the keys can go through them, and the scopes are found again on a background
//! thread a moment after the text changes. Follows VS Code 1.150.0's
//! `src/vs/editor/contrib/stickyScroll/browser/{stickyScrollController.ts,stickyScrollWidget.ts,
//! stickyScroll.css,stickyScrollActions.ts}` (MIT, Copyright (c) Microsoft Corporation).

use std::rc::Rc;
use std::time::Duration;

use buffer::{Position, Selection};
use editor::{Affinity, LineNumbers, ShowFoldingControls, StickyLines, display_offset_from};
use gpui::{
    App, AppContext, BorderStyle, Bounds, BoxShadow, ContentMask, Context, Corners, CursorStyle,
    Edges, FocusHandle, Hitbox, HitboxBehavior, Modifiers, Pixels, Point, ShapedLine, Task,
    TextAlign, Window, fill, point, px, quad, rgba, size,
};

use crate::active_theme::Theme;
use crate::colors::Colors;
use crate::editor_folding::{Chevron, paint_chevron, shows_expanded};
use crate::editor_view::{EditorView, Reveal, VERTICAL_SCROLLBAR_WIDTH, shape};

/// How long the text must stay the same before its scopes are found again: VS Code updates 50 ms
/// after a change, and its model provider waits 300 ms more.
pub const STICKY_DELAY: Duration = Duration::from_millis(350);

/// The commands of the sticky lines, which `EditorView::run_sticky` runs.
pub const STICKY_COMMANDS: [&str; 5] = [
    "editor.action.focusStickyScroll",
    "editor.action.selectNextStickyScrollLine",
    "editor.action.selectPreviousStickyScrollLine",
    "editor.action.goToFocusedStickyScrollLine",
    "editor.action.selectEditor",
];

/// What sticks, between frames.
pub struct StickyState {
    /// The lines that stick, as found last: while the scopes of an edited text are found again,
    /// these stay.
    pub shown: StickyLines,
    /// `showEndForLine`: the sticky line that shows the end of its scope, while Shift is down
    /// over it.
    pub show_end: Option<usize>,
    /// The scroll position of the last frame: when it moves, the ends show no more.
    top: f64,
    /// The part of a sticky line the mouse went down on.
    pub press: Option<StickyTarget>,
    /// Finding the scopes again, after a moment, in the background.
    pub task: Option<Task<()>>,
    /// The sticky lines as last drawn, for the keys.
    pub frame: Option<Rc<StickyFrame>>,
    /// Has the keyboard after `editor.action.focusStickyScroll`, until the focus goes elsewhere.
    pub focus: FocusHandle,
    /// Whether it has: `stickyScrollFocused`.
    pub focused: bool,
    /// The line that has, while there are sticky lines: `_focusedStickyElementIndex`.
    pub focused_index: Option<usize>,
}

impl StickyState {
    pub fn new(focus: FocusHandle) -> Self {
        Self {
            shown: StickyLines::default(),
            show_end: None,
            top: 0.0,
            press: None,
            task: None,
            frame: None,
            focus,
            focused: false,
            focused_index: None,
        }
    }

    /// The lines drawn: the end of a scope in place of the line Shift is over.
    fn drawn(&self) -> Vec<usize> {
        let mut lines = self.shown.starts.clone();
        if let Some(index) = self.show_end.filter(|&index| index < lines.len()) {
            lines[index] = self.shown.ends[index];
        }
        lines
    }

    /// `_renderStickyScroll` with the focus: the focused line stays focused while it sticks, or
    /// else the last one is.
    fn update(&mut self, lines: StickyLines) {
        let before = self.drawn();
        let focused_line = self
            .focused_index
            .and_then(|index| before.get(index).copied());
        self.shown = lines;
        if !self.focused {
            return;
        }
        let count = self.shown.starts.len();
        self.focused_index = if count == 0 {
            None
        } else if focused_line.is_some_and(|line| self.drawn().contains(&line)) {
            self.focused_index
        } else {
            Some(count - 1)
        };
    }
}

/// A part of a sticky line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickyPart {
    Chevron,
    Number,
    Text,
}

/// A part of the sticky line at an index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StickyTarget {
    pub index: usize,
    pub part: StickyPart,
}

/// A sticky line as drawn.
pub struct StickyRow {
    pub line: usize,
    /// Its number and folding control.
    pub gutter: Bounds<Pixels>,
    /// Its text, from the edge of the gutter: hovered, it has another background.
    pub text: Hitbox,
    pub number: Option<(Point<Pixels>, ShapedLine)>,
    pub shaped: Option<(Point<Pixels>, ShapedLine)>,
    /// The chevron, and where clicks go to it.
    pub chevron: Option<(Chevron, Bounds<Pixels>)>,
    /// Where each token of the text starts, and its column: a click goes to the start of the
    /// token, as the `span` it is on in VS Code.
    pub tokens: Vec<(Pixels, usize)>,
    /// The right edge of the text.
    pub end: Pixels,
}

/// The sticky lines of one frame.
pub struct StickyFrame {
    pub bounds: Bounds<Pixels>,
    pub line_height: Pixels,
    pub numbers_width: Pixels,
    /// Blocks the mouse from the text below, but not the wheel.
    pub hitbox: Hitbox,
    /// The numbers and decorations: the chevrons show while the mouse is over them.
    pub gutter: Hitbox,
    pub controls: ShowFoldingControls,
    pub rows: Vec<StickyRow>,
    /// The line with the keyboard, outlined.
    pub focused: Option<usize>,
}

/// Where the gutter of the editor puts its parts.
pub struct Gutter {
    pub numbers_left: Pixels,
    pub numbers_width: Pixels,
    pub chevron_x: Pixels,
    pub chevron_size: Pixels,
    pub controls: ShowFoldingControls,
}

/// `RenderedStickyLine`: the number of a sticky line. Unlike the gutter's, the cursor's line and
/// the last line show no number of their own with `interval`.
fn sticky_number(numbers: LineNumbers, line: usize, cursor: usize) -> Option<usize> {
    match numbers {
        LineNumbers::On => Some(line),
        LineNumbers::Interval if line.is_multiple_of(10) => Some(line),
        LineNumbers::Relative => Some(line.abs_diff(cursor)),
        LineNumbers::Interval | LineNumbers::Off => None,
    }
}

impl StickyFrame {
    /// The part of a sticky line at a point: the lines drawn last lie on top.
    pub fn target_at(&self, pointer: Point<Pixels>, window: &Window) -> Option<StickyTarget> {
        if !self.hitbox.is_hovered(window) {
            return None;
        }
        self.rows.iter().enumerate().rev().find_map(|(index, row)| {
            let part = if row
                .chevron
                .is_some_and(|(_, bounds)| bounds.contains(&pointer))
            {
                StickyPart::Chevron
            } else if row.text.bounds.contains(&pointer) {
                StickyPart::Text
            } else if row.gutter.contains(&pointer) {
                StickyPart::Number
            } else {
                return None;
            };
            Some(StickyTarget { index, part })
        })
    }

    /// `getEditorPositionFromNode`: the column of the token at `x`, or 1 after the text.
    fn column_at(&self, index: usize, x: Pixels) -> usize {
        let row = &self.rows[index];
        if x >= row.end {
            return 1;
        }
        row.tokens
            .iter()
            .rev()
            .find(|(left, _)| *left <= x)
            .map_or(1, |&(_, column)| column)
    }
}

impl EditorView {
    /// Finds the scopes again on a background thread, a moment after the last change, when they
    /// need it and the syntax tree is up to date.
    pub(crate) fn find_sticky(&mut self, cx: &mut Context<Self>) {
        if self.sticky.task.is_some() || !self.editor.sticky_stale() {
            return;
        }
        self.sticky.task = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(STICKY_DELAY).await;
            let Ok(Some(job)) = view.update(cx, |view, _| view.editor.sticky_job()) else {
                // The editor is gone, or the tree is not there yet: drawing asks again later.
                let _ = view.update(cx, |view, _| view.sticky.task = None);
                return;
            };
            let found = cx.background_spawn(async move { job.run() }).await;
            let _ = view.update(cx, |view, cx| {
                view.editor.sticky_found(found);
                view.sticky.task = None;
                // `onDidChangeStickyScroll`.
                view.sticky.show_end = None;
                cx.notify();
            });
        }));
    }

    /// The sticky lines to draw over the top of the text, if any stick. `bounds` is the editor,
    /// `content` its text.
    pub(crate) fn prepaint_sticky(
        &mut self,
        bounds: Bounds<Pixels>,
        content: Bounds<Pixels>,
        gutter: &Gutter,
        theme: &Theme,
        window: &mut Window,
    ) -> Option<StickyFrame> {
        let font = self.font.clone()?;
        let line_height = f64::from(font.line_height);
        if self.scroll.top() != self.sticky.top {
            self.sticky.top = self.scroll.top();
            self.sticky.show_end = None;
        }
        if let Some(lines) = self.editor.sticky_lines(&self.scroll, line_height) {
            self.sticky.update(lines);
        }
        let shown = &self.sticky.shown;
        let mut lines = self.sticky.drawn();
        // `_findRenderingData`: lines past the end of an edited text are not drawn.
        let line_count = self.editor.buffer().line_count();
        if let Some(past) = lines.iter().position(|&line| line > line_count) {
            lines.truncate(past);
        }
        let offset = if lines.len() == shown.starts.len() {
            shown.last_line_offset
        } else {
            0.0
        };
        let height = lines.len() as f64 * line_height + offset;
        if lines.is_empty() || height <= 0.0 {
            return None;
        }
        let colors = theme.colors;
        let options = self.editor.options();
        let right = content.right() - px(VERTICAL_SCROLLBAR_WIDTH as f32);
        let widget = Bounds::from_corners(
            bounds.origin,
            point(right, bounds.top() + px(height as f32)),
        );
        let hitbox = window.insert_hitbox(widget, HitboxBehavior::BlockMouseExceptScroll);
        let gutter_bounds =
            Bounds::from_corners(widget.origin, point(content.left(), widget.bottom()));
        let gutter_hitbox = window.insert_hitbox(gutter_bounds, HitboxBehavior::Normal);
        let text_left = if options.sticky_scroll.scroll_with_editor {
            content.left() - px(self.scroll.left() as f32)
        } else {
            content.left()
        };
        let (numbers, tab_size) = (options.line_numbers, options.tab_size);
        let cursor = self.editor.primary().head.line;
        let mut rows = Vec::new();
        for (index, &line) in lines.iter().enumerate() {
            let fold = self
                .editor
                .fold_range_at(line)
                .filter(|_| gutter.controls != ShowFoldingControls::Never);
            let mut top = index as f64 * line_height;
            if index == lines.len() - 1 {
                top += offset
                    + if fold.is_some_and(|fold| fold.collapsed) {
                        1.0
                    } else {
                        0.0
                    };
            }
            let y = bounds.top() + px(top as f32);
            let row_height = px(font.line_height);
            let gutter_row = Bounds::new(
                point(bounds.left(), y),
                size(content.left() - bounds.left(), row_height),
            );
            let text = window.insert_hitbox(
                Bounds::from_corners(point(content.left(), y), point(right, y + row_height)),
                HitboxBehavior::Normal,
            );
            let number = sticky_number(numbers, line, cursor).map(|number| {
                let shaped = shape(number.to_string(), &font, colors.line_number, window);
                (
                    window.pixel_snap_point(point(gutter.numbers_left, y)),
                    shaped,
                )
            });
            let chevron = fold.map(|fold| {
                let center = point(gutter.chevron_x, y + row_height / 2.0);
                let hit_width = gutter.chevron_size * 0.625;
                let hit = Bounds::new(
                    point(center.x - hit_width / 2.0, y),
                    size(hit_width, row_height),
                );
                let chevron = Chevron {
                    center,
                    size: gutter.chevron_size,
                    collapsed: fold.collapsed,
                };
                (chevron, hit)
            });
            // The first row of the line, as `getViewLineRenderingData` gives it.
            let view_row = self.editor.view_row(
                self.editor
                    .to_view(Position::new(line, 1), Affinity::Right)
                    .row,
            );
            let spans = self.editor.shown_syntax_highlights(line..line + 1);
            let brackets = self.bracket_colors(line..line + 1, &colors);
            let shaped = self.shape_row(&view_row, &spans[0], &brackets[0], Some(theme), window);
            let origin = window.pixel_snap_point(point(text_left, y));
            let mut tokens = Vec::new();
            let mut end = origin.x;
            if let Some((text, shaped)) = &shaped {
                let x = |column| {
                    origin.x
                        + shaped.x_for_index(display_offset_from(
                            text,
                            tab_size,
                            view_row.start_visible,
                            column,
                        ))
                };
                // Text without a scope is a token of its own.
                let mut starts = vec![1];
                for span in &spans[0] {
                    starts.extend([span.chars.start + 1, span.chars.end + 1]);
                }
                starts.sort_unstable();
                starts.dedup();
                starts.retain(|&column| column < view_row.end_column);
                tokens = starts
                    .into_iter()
                    .map(|column| (x(column), column))
                    .collect();
                end = origin.x + shaped.width();
            }
            rows.push(StickyRow {
                line,
                gutter: gutter_row,
                text,
                number,
                shaped: shaped.map(|(_, shaped)| (origin, shaped)),
                chevron,
                tokens,
                end,
            });
        }
        Some(StickyFrame {
            bounds: widget,
            line_height: px(font.line_height),
            numbers_width: gutter.numbers_width,
            hitbox,
            gutter: gutter_hitbox,
            controls: gutter.controls,
            rows,
            focused: self.sticky.focused_index.filter(|_| self.sticky.focused),
        })
    }

    /// The mouse went up on the part of a sticky line it went down on: Shift goes to the end of
    /// its scope, the chevron folds or unfolds it, and the text goes to the token clicked.
    pub(crate) fn click_sticky(
        &mut self,
        frame: &StickyFrame,
        target: StickyTarget,
        pointer: Point<Pixels>,
        modifiers: Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let index = target.index;
        if modifiers.shift {
            let Some(&end) = self.sticky.shown.ends.get(index) else {
                return;
            };
            return self.go_to(Position::new(end, 1), Reveal::LastInCenter, window, cx);
        }
        match target.part {
            StickyPart::Chevron => self.toggle_sticky_fold(index, frame.rows[index].line, cx),
            StickyPart::Text => {
                let column = frame.column_at(index, pointer.x);
                let at = Position::new(frame.rows[index].line, column);
                self.go_to(at, Reveal::All, window, cx);
            }
            StickyPart::Number => {}
        }
    }

    /// `_reveaInEditor`: puts the cursor there and gives the editor the focus.
    fn go_to(&mut self, at: Position, reveal: Reveal, window: &mut Window, cx: &mut Context<Self>) {
        self.sticky.focused = false;
        self.sticky.focused_index = None;
        self.editor.set_selections(&[Selection::cursor(at)]);
        self.changed(reveal, cx);
        let focus = self.focus.clone();
        window.focus(&focus, cx);
    }

    /// `_toggleFoldingRegionForLine`: folds or unfolds the range of a sticky line, and scrolls so
    /// that it stays where it is.
    fn toggle_sticky_fold(&mut self, index: usize, line: usize, cx: &mut Context<Self>) {
        let (Some(range), Some(font)) = (self.editor.fold_range_at(line), self.font.as_ref())
        else {
            return;
        };
        let line_height = f64::from(font.line_height);
        self.editor.toggle_folds_at(&[line]);
        let target = if range.collapsed {
            range.start
        } else {
            range.end
        };
        let row = self
            .editor
            .to_view(Position::new(target, 1), Affinity::Right)
            .row;
        let top = (row - 1) as f64 * line_height - line_height * index as f64 + 1.0;
        self.keep_top = Some(top);
        self.changed(Reveal::Nothing, cx);
    }

    /// The sticky lines can have the keyboard: `stickyScrollVisible`.
    pub(crate) fn sticky_visible(&self) -> bool {
        self.sticky.frame.is_some()
    }

    /// Runs a command of the sticky lines. Returns false when it is not one.
    pub(crate) fn run_sticky(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !STICKY_COMMANDS.contains(&id) {
            return false;
        }
        let focused = self.sticky.focused;
        match id {
            // `config.editor.stickyScroll.enabled && stickyScrollVisible`.
            "editor.action.focusStickyScroll" => {
                if self.editor.options().sticky_scroll.enabled && self.sticky_visible() {
                    self.focus_sticky(window, cx);
                }
            }
            "editor.action.selectNextStickyScrollLine" if focused => self.move_sticky_focus(1, cx),
            "editor.action.selectPreviousStickyScrollLine" if focused => {
                self.move_sticky_focus(-1, cx);
            }
            "editor.action.goToFocusedStickyScrollLine" if focused => {
                let lines = self.sticky.drawn();
                if let Some(&line) = self.sticky.focused_index.and_then(|index| lines.get(index)) {
                    self.go_to(Position::new(line, 1), Reveal::All, window, cx);
                }
            }
            "editor.action.selectEditor" if focused => {
                let focus = self.focus.clone();
                window.focus(&focus, cx);
            }
            _ => return false,
        }
        true
    }

    /// `focus`: the last sticky line has the keyboard.
    fn focus_sticky(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sticky.focused {
            return;
        }
        self.sticky.focused = true;
        self.sticky.focused_index = self.sticky.drawn().len().checked_sub(1);
        let focus = self.sticky.focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// `focusNext` and `focusPrevious`.
    fn move_sticky_focus(&mut self, by: isize, cx: &mut Context<Self>) {
        let count = self.sticky.drawn().len();
        if let Some(index) = self.sticky.focused_index
            && let Some(next) = index.checked_add_signed(by).filter(|&next| next < count)
        {
            self.sticky.focused_index = Some(next);
            cx.notify();
        }
    }

    /// The focus went elsewhere: `_disposeFocusStickyScrollStore`.
    pub(crate) fn check_sticky_focus(&mut self, window: &Window) {
        if self.sticky.focused && !self.sticky.focus.is_focused(window) {
            self.sticky.focused = false;
            self.sticky.focused_index = None;
        }
    }

    /// Shift went down or up: VS Code's `KEY_DOWN` and `KEY_UP` listeners.
    pub(crate) fn sticky_modifiers(
        &mut self,
        modifiers: Modifiers,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if !modifiers.shift {
            return self.show_sticky_end(None, cx);
        }
        let over = self
            .sticky
            .frame
            .as_ref()
            .and_then(|frame| frame.target_at(window.mouse_position(), window));
        if let Some(over) = over {
            self.show_sticky_end(Some(over.index), cx);
        }
    }

    /// `_onMouseMoveOrKeyDown`: with Shift down over a sticky line, it shows the end of its scope.
    /// Without, it shows its start again.
    pub(crate) fn show_sticky_end(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        if self.sticky.show_end != index {
            self.sticky.show_end = index;
            cx.notify();
        }
    }
}

/// Draws the sticky lines over the text.
pub(crate) fn paint_sticky(
    frame: &StickyFrame,
    colors: &Colors,
    window: &mut Window,
    cx: &mut App,
) {
    if colors.sticky_shadow & 0xff != 0 {
        // `box-shadow: 0 4px 2px -2px`.
        let shadow = BoxShadow {
            color: rgba(colors.sticky_shadow).into(),
            offset: point(px(0.0), px(4.0)),
            blur_radius: px(2.0),
            spread_radius: px(-2.0),
            inset: false,
        };
        window.paint_drop_shadows(frame.bounds, Corners::default(), &[shadow]);
    }
    let hovered = frame
        .target_at(window.mouse_position(), window)
        .filter(|target| target.part == StickyPart::Text)
        .map(|target| target.index);
    let expanded = shows_expanded(
        frame.controls,
        window.is_window_hovered() && frame.gutter.is_hovered(window),
    );
    window.with_content_mask(
        Some(ContentMask {
            bounds: frame.bounds,
        }),
        |window| {
            for (index, row) in frame.rows.iter().enumerate() {
                window.paint_quad(fill(row.gutter, rgba(colors.sticky_gutter_bg)));
                let background = if hovered == Some(index) {
                    colors.sticky_hover
                } else {
                    colors.sticky_bg
                };
                window.paint_quad(fill(row.text.bounds, rgba(background)));
                if let Some((origin, number)) = &row.number {
                    let width = Some(frame.numbers_width);
                    let _ = number.paint(
                        *origin,
                        frame.line_height,
                        TextAlign::Right,
                        width,
                        window,
                        cx,
                    );
                }
                if let Some((chevron, _)) = &row.chevron
                    && (chevron.collapsed || expanded)
                {
                    paint_chevron(chevron, colors.folding_control, window);
                }
                if let Some((origin, shaped)) = &row.shaped {
                    let mask = ContentMask {
                        bounds: row.text.bounds,
                    };
                    window.with_content_mask(Some(mask), |window| {
                        let _ = shaped.paint(
                            *origin,
                            frame.line_height,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    });
                }
                // The outline of a focused element in the workbench: 1 px, inside.
                if frame.focused == Some(index) {
                    let outline = quad(
                        row.text.bounds,
                        Corners::default(),
                        rgba(0),
                        Edges::all(px(1.0)),
                        rgba(colors.focus_border),
                        BorderStyle::Solid,
                    );
                    window.paint_quad(outline);
                }
            }
        },
    );
    if colors.sticky_border != 0 {
        let border = Bounds::new(
            point(frame.bounds.left(), frame.bounds.bottom()),
            size(frame.bounds.size.width, px(1.0)),
        );
        window.paint_quad(fill(border, rgba(colors.sticky_border)));
    }
    window.set_cursor_style(CursorStyle::Arrow, &frame.hitbox);
    for row in &frame.rows {
        window.set_cursor_style(CursorStyle::PointingHand, &row.text);
    }
}

#[cfg(test)]
mod tests {
    use editor::EditorOptions;
    use gpui::{Entity, MouseButton, MouseDownEvent, TestAppContext, VisualTestContext};

    use super::*;
    use crate::editor_folding::FOLD_DELAY;
    use crate::editor_view::tests::open;

    /// A block of 100 lines inside another, then a line after both: the indentation gives the
    /// scopes.
    fn blocks() -> String {
        let mut lines = vec!["outer {".to_string(), "    inner {".to_string()];
        lines.extend((3..=102).map(|n| format!("        line {n}")));
        lines.extend(["    }".to_string(), "}".to_string(), "after".to_string()]);
        lines.join("\n")
    }

    /// The scopes and the ranges are found a moment after the text is opened or changed.
    fn settle(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.executor().advance_clock(STICKY_DELAY.max(FOLD_DELAY));
        cx.run_until_parked();
    }

    fn shown(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<usize> {
        cx.update(|_, cx| view.read(cx).sticky.shown.starts.clone())
    }

    fn top(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> f64 {
        cx.update(|_, cx| view.read(cx).scroll.top())
    }

    fn scroll_to_line(view: &Entity<EditorView>, line: usize, cx: &mut VisualTestContext) {
        view.update(cx, |view, cx| {
            let left = view.scroll.left();
            view.scroll.scroll_to(left, (line - 1) as f64 * 19.0);
            cx.notify();
        });
        cx.run_until_parked();
    }

    fn click(cx: &mut VisualTestContext, at: Point<Pixels>, modifiers: Modifiers) {
        cx.simulate_mouse_move(at, None, modifiers);
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers,
            click_count: 1,
            first_mouse: false,
        });
        cx.simulate_mouse_up(at, MouseButton::Left, modifiers);
    }

    /// The middle of sticky line `index` from 0, `x` px from the left of the editor. The text
    /// starts at 70 px.
    fn sticky(index: usize, x: f32) -> Point<Pixels> {
        point(px(x), px(index as f32 * 19.0 + 9.0))
    }

    fn cursor(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> (usize, usize) {
        let head = cx.update(|_, cx| view.read(cx).editor.primary().head);
        (head.line, head.column)
    }

    #[gpui::test]
    fn the_first_lines_of_the_scopes_stick_at_the_top(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        assert_eq!(shown(&view, cx), [] as [usize; 0]);
        scroll_to_line(&view, 50, cx);
        assert_eq!(shown(&view, cx), [1, 2]);
        // Turned off, nothing sticks.
        view.update(cx, |view, cx| {
            let mut options = view.editor.options().clone();
            options.sticky_scroll.enabled = false;
            view.set_options(options, cx);
        });
        cx.run_until_parked();
        assert_eq!(shown(&view, cx), [] as [usize; 0]);
    }

    #[gpui::test]
    fn what_sticks_stays_until_the_edited_text_has_its_scopes(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        scroll_to_line(&view, 50, cx);
        view.update(cx, |view, cx| {
            view.editor
                .set_selections(&[Selection::cursor(Position::new(1, 1))]);
            view.editor.type_text("x");
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.update(|_, cx| view.read(cx).editor.sticky_stale()));
        assert_eq!(shown(&view, cx), [1, 2]);
        settle(cx);
        assert!(!cx.update(|_, cx| view.read(cx).editor.sticky_stale()));
        assert_eq!(shown(&view, cx), [1, 2]);
    }

    #[gpui::test]
    fn a_click_on_a_sticky_line_goes_to_it(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        scroll_to_line(&view, 50, cx);
        // "    inner {": the word starts at column 5, 70 + 4 x 8.4 px.
        click(cx, sticky(1, 70.0 + 6.0 * 8.4), Modifiers::none());
        assert_eq!(cursor(&view, cx), (2, 1));
        // Line 2 comes into view with 5 lines above it, for the sticky lines: the top.
        assert_eq!(top(&view, cx), 0.0);
        assert_eq!(shown(&view, cx), [] as [usize; 0]);
    }

    #[gpui::test]
    fn shift_click_goes_to_the_end_of_the_scope(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        scroll_to_line(&view, 20, cx);
        click(cx, sticky(1, 100.0), Modifiers::shift());
        assert_eq!(cursor(&view, cx), (103, 1));
        // In the middle of the view.
        let middle = (102.0 * 19.0 + 103.0 * 19.0) / 2.0 - 477.0 / 2.0;
        assert_eq!(top(&view, cx), middle);
    }

    #[gpui::test]
    fn shift_over_a_sticky_line_shows_the_end_of_its_scope(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        scroll_to_line(&view, 50, cx);
        cx.simulate_mouse_move(sticky(0, 100.0), None, Modifiers::shift());
        assert_eq!(cx.update(|_, cx| view.read(cx).sticky.show_end), Some(0));
        cx.simulate_modifiers_change(Modifiers::none());
        assert_eq!(cx.update(|_, cx| view.read(cx).sticky.show_end), None);
    }

    #[gpui::test]
    fn the_chevron_of_a_sticky_line_folds_its_range(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        scroll_to_line(&view, 50, cx);
        // The chevron, in the decorations left of the text.
        click(cx, sticky(1, 58.0), Modifiers::none());
        let hidden = cx.update(|_, cx| view.read(cx).editor.hidden_ranges());
        // By indentation, the range ends before the line as indented as its first.
        assert_eq!(hidden, [(3, 102)]);
        // Line 2 stays second from the top: its top, one line up, and a pixel.
        assert_eq!(top(&view, cx), 1.0 * 19.0 - 19.0 + 1.0);
    }

    #[gpui::test]
    fn the_cursor_stays_clear_of_the_sticky_lines(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        scroll_to_line(&view, 50, cx);
        view.update(cx, |view, cx| {
            view.editor
                .set_selections(&[Selection::cursor(Position::new(60, 1))]);
            view.changed(Reveal::All, cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("up up up up up up up up up up up");
        // Line 49 with the 5 lines above it in view.
        assert_eq!(top(&view, cx), 43.0 * 19.0);
        // Without sticky scroll, only the line itself.
        view.update(cx, |view, cx| {
            let options = EditorOptions {
                sticky_scroll: editor::StickyScrollOptions {
                    enabled: false,
                    ..Default::default()
                },
                ..view.editor.options().clone()
            };
            view.set_options(options, cx);
        });
        cx.simulate_keystrokes("up up up up up up");
        assert_eq!(top(&view, cx), 42.0 * 19.0);
    }

    fn run(view: &Entity<EditorView>, id: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.run(id, &settings::Value::Null, window, cx)
            });
        });
        cx.run_until_parked();
    }

    fn focused_index(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<usize> {
        cx.update(|_, cx| {
            let sticky = &view.read(cx).sticky;
            sticky.focused_index.filter(|_| sticky.focused)
        })
    }

    #[gpui::test]
    fn the_keys_go_through_the_sticky_lines(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        // Nothing sticks: nothing takes the keyboard.
        run(&view, "editor.action.focusStickyScroll", cx);
        assert_eq!(focused_index(&view, cx), None);
        scroll_to_line(&view, 50, cx);
        run(&view, "editor.action.focusStickyScroll", cx);
        assert_eq!(focused_index(&view, cx), Some(1));
        // Up and Down go through them, and typing does nothing.
        cx.simulate_keystrokes("down up up up x");
        assert_eq!(focused_index(&view, cx), Some(0));
        assert!(!cx.update(|_, cx| view.read(cx).editor.buffer().text().starts_with('x')));
        cx.simulate_keystrokes("down enter");
        assert_eq!(cursor(&view, cx), (2, 1));
        assert_eq!(focused_index(&view, cx), None);
        assert!(cx.update(|_, cx| view.read(cx).focused()));
        // Escape gives the keyboard back to the text, where it was.
        scroll_to_line(&view, 50, cx);
        run(&view, "editor.action.focusStickyScroll", cx);
        cx.simulate_keystrokes("escape");
        assert_eq!(focused_index(&view, cx), None);
        assert!(cx.update(|_, cx| view.read(cx).focused()));
        assert_eq!(cursor(&view, cx), (2, 1));
    }

    #[gpui::test]
    fn the_focused_line_stays_while_it_sticks(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        scroll_to_line(&view, 50, cx);
        run(&view, "editor.action.focusStickyScroll", cx);
        cx.simulate_keystrokes("up");
        scroll_to_line(&view, 60, cx);
        assert_eq!(focused_index(&view, cx), Some(0));
        // Past both scopes nothing sticks, and back the last line has the keyboard.
        scroll_to_line(&view, 105, cx);
        assert_eq!(focused_index(&view, cx), None);
        scroll_to_line(&view, 50, cx);
        assert_eq!(focused_index(&view, cx), Some(1));
    }

    #[test]
    fn sticky_numbers_count_from_the_cursor_when_relative() {
        assert_eq!(sticky_number(LineNumbers::On, 12, 40), Some(12));
        assert_eq!(sticky_number(LineNumbers::Relative, 12, 40), Some(28));
        assert_eq!(sticky_number(LineNumbers::Interval, 20, 20), Some(20));
        assert_eq!(sticky_number(LineNumbers::Interval, 12, 12), None);
        assert_eq!(sticky_number(LineNumbers::Off, 12, 40), None);
    }
}
