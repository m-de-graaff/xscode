//! Folding in the view: the ranges are found again on a background thread a moment after the text
//! changes, the gutter shows a chevron at each range, and a click on it, or on the "⋯" after a
//! folded line, folds or unfolds. Follows VS Code 1.150.0's
//! `src/vs/editor/contrib/folding/browser/{folding.ts,folding.css}` (MIT, Copyright (c) Microsoft
//! Corporation).

use std::time::Duration;

use editor::ShowFoldingControls;
use gpui::{
    Bounds, Context, Modifiers, MouseButton, PathBuilder, Pixels, Point, Window, point, prelude::*,
    px, rgba,
};

use crate::editor_view::{EditorView, Reveal};

/// How long the text must stay the same before its ranges are found again: the least of VS Code's
/// `updateDebounceInfo`.
pub const FOLD_DELAY: Duration = Duration::from_millis(200);

/// A folding control in the gutter, or the "⋯" after a folded line: what a click there folds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoldTarget {
    /// Where clicks go to it.
    pub bounds: Bounds<Pixels>,
    pub line: usize,
    /// A chevron in the gutter, not the "⋯".
    pub icon: bool,
}

/// A chevron to draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chevron {
    pub center: Point<Pixels>,
    /// The size of the icon: 140 % of the font, as `folding.css` has it for the codicon.
    pub size: Pixels,
    pub collapsed: bool,
}

impl EditorView {
    /// Finds the ranges again on a background thread, a moment after the last change, when they
    /// need it and the syntax tree is up to date.
    pub(crate) fn find_folds(&mut self, cx: &mut Context<Self>) {
        if self.folding.is_some() || !self.editor.folds_stale() {
            return;
        }
        self.folding = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(FOLD_DELAY).await;
            let Ok(Some(job)) = view.update(cx, |view, _| view.editor.fold_job()) else {
                // The editor is gone, or the tree is not there yet: drawing asks again later.
                let _ = view.update(cx, |view, _| view.folding = None);
                return;
            };
            let found = cx.background_spawn(async move { job.run() }).await;
            let _ = view.update(cx, |view, cx| {
                view.editor.folds_found(found);
                view.folding = None;
                cx.notify();
            });
        }));
    }

    /// The mouse went down at `pointer` on one of `targets`: remembered until it goes up there.
    pub(crate) fn press_fold(&mut self, targets: &[FoldTarget], pointer: Point<Pixels>) -> bool {
        self.fold_press = hit(targets, pointer);
        self.fold_press.is_some_and(|target| target.icon)
    }

    /// `onEditorMouseUp`: on the same target as it went down, folds or unfolds its range. Shift or
    /// the middle button does the ranges inside it too, Alt those outside it.
    pub(crate) fn release_fold(
        &mut self,
        targets: &[FoldTarget],
        pointer: Point<Pixels>,
        button: MouseButton,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        let Some(pressed) = self.fold_press.take() else {
            return;
        };
        let released = hit(targets, pointer);
        if released.is_none_or(|target| (target.line, target.icon) != (pressed.line, pressed.icon))
        {
            return;
        }
        let recursive = button == MouseButton::Middle || modifiers.shift;
        if self
            .editor
            .click_fold(pressed.line, pressed.icon, recursive, modifiers.alt)
        {
            self.changed(Reveal::Nothing, cx);
        }
    }
}

fn hit(targets: &[FoldTarget], pointer: Point<Pixels>) -> Option<FoldTarget> {
    targets
        .iter()
        .find(|target| target.bounds.contains(&pointer))
        .copied()
}

/// Whether the chevron of a range that is not folded shows: always, or while the mouse is over the
/// gutter. Those of folded ranges always show.
pub fn shows_expanded(controls: ShowFoldingControls, mouse_over_gutter: bool) -> bool {
    match controls {
        ShowFoldingControls::Always => true,
        ShowFoldingControls::Mouseover => mouse_over_gutter,
        ShowFoldingControls::Never => false,
    }
}

/// Draws Lucide's `chevron-down`, or `chevron-right` when folded (`icons/LICENSE-LUCIDE`), as the
/// find widget's icons are: `m6 9 6 6 6-6` and `m9 18 6-6-6-6` in a box of 24 units, stroked 2
/// units wide.
pub fn paint_chevron(chevron: &Chevron, color: u32, window: &mut Window) {
    let unit = chevron.size / 24.0;
    let at = |x: f32, y: f32| {
        point(
            chevron.center.x + unit * (x - 12.0),
            chevron.center.y + unit * (y - 12.0),
        )
    };
    let points = if chevron.collapsed {
        [at(9.0, 6.0), at(15.0, 12.0), at(9.0, 18.0)]
    } else {
        [at(6.0, 9.0), at(12.0, 15.0), at(18.0, 9.0)]
    };
    let mut path = PathBuilder::stroke((unit * 2.0).max(px(1.0)));
    path.move_to(points[0]);
    path.line_to(points[1]);
    path.line_to(points[2]);
    if let Ok(path) = path.build() {
        window.paint_path(path, rgba(color));
    }
}

#[cfg(test)]
mod tests {
    use editor::{EditorOptions, ShowFoldingControls};
    use gpui::{Entity, MouseDownEvent, TestAppContext, VisualTestContext};

    use super::*;
    use crate::editor_view::tests::open;

    const TEXT: &str = "a {\n    b\n    c\n}\nd";

    /// The ranges are found a moment after the text is opened or changed.
    fn settle(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.executor().advance_clock(FOLD_DELAY);
        cx.run_until_parked();
    }

    fn hidden(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<(usize, usize)> {
        cx.update(|_, cx| view.read(cx).editor.hidden_ranges())
    }

    fn click(cx: &mut VisualTestContext, at: Point<Pixels>, button: MouseButton) {
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_event(MouseDownEvent {
            button,
            position: at,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        });
        cx.simulate_mouse_up(at, button, Modifiers::none());
    }

    /// The chevron of a line: the decorations are 26 px left of the text at 70 px.
    fn chevron(line: usize) -> Point<Pixels> {
        point(px(58.0), px((line - 1) as f32 * 19.0 + 9.0))
    }

    #[gpui::test]
    fn the_ranges_are_found_a_moment_after_a_change(cx: &mut TestAppContext) {
        let (view, cx) = open(TEXT, cx);
        let ranges = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| view.read(cx).editor.fold_ranges().len())
        };
        assert_eq!(ranges(cx), 0);
        settle(cx);
        assert_eq!(ranges(cx), 1);
        cx.simulate_keystrokes("ctrl-end enter space space x");
        cx.run_until_parked();
        // Moved with the text, not found again yet.
        assert_eq!(ranges(cx), 1);
        settle(cx);
        assert_eq!(ranges(cx), 2);
    }

    #[gpui::test]
    fn keys_fold_and_unfold(cx: &mut TestAppContext) {
        let (view, cx) = open(TEXT, cx);
        settle(cx);
        cx.simulate_keystrokes("ctrl-shift-[");
        assert_eq!(hidden(&view, cx), [(2, 3)]);
        cx.simulate_keystrokes("ctrl-shift-]");
        assert_eq!(hidden(&view, cx), []);
        cx.simulate_keystrokes("ctrl-k ctrl-0");
        assert_eq!(hidden(&view, cx), [(2, 3)]);
        cx.simulate_keystrokes("ctrl-k ctrl-j");
        assert_eq!(hidden(&view, cx), []);
    }

    #[gpui::test]
    fn the_chevron_and_the_dots_fold_and_unfold(cx: &mut TestAppContext) {
        let (view, cx) = open(TEXT, cx);
        settle(cx);
        click(cx, chevron(1), MouseButton::Left);
        assert_eq!(hidden(&view, cx), [(2, 3)]);
        // Line 4 is drawn second now, with no chevron.
        click(cx, chevron(2), MouseButton::Left);
        assert_eq!(hidden(&view, cx), [(2, 3)]);
        // "⋯" after "a {": 70 + 3 x 8.4 px, then 0.2 em.
        click(cx, point(px(102.0), px(9.0)), MouseButton::Left);
        assert_eq!(hidden(&view, cx), []);
        let cursor = cx.update(|_, cx| view.read(cx).editor.primary().head);
        assert_eq!((cursor.line, cursor.column), (1, 4));
    }

    #[gpui::test]
    fn the_gutter_is_narrower_without_controls(cx: &mut TestAppContext) {
        let (view, cx) = open(TEXT, cx);
        let left =
            |cx: &mut VisualTestContext| cx.update(|_, cx| view.read(cx).text_area.unwrap().left());
        assert_eq!(left(cx), px(70.0));
        view.update(cx, |view, cx| {
            let options = EditorOptions {
                show_folding_controls: ShowFoldingControls::Never,
                ..EditorOptions::default()
            };
            view.set_options(options, cx);
        });
        cx.run_until_parked();
        assert_eq!(left(cx), px(54.0));
    }
}
