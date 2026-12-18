//! Brackets in the view: the pairs are found again on a background thread after each parse, each
//! bracket takes the color of its level, the brackets at the cursors are boxed, and the guides of
//! the pairs are drawn. Follows VS Code 1.150.0's
//! `src/vs/editor/common/model/bracketPairsTextModelPart/colorizedBracketPairsDecorationProvider.ts`,
//! `src/vs/editor/contrib/bracketMatching/browser/bracketMatching.ts` and
//! `src/vs/editor/browser/viewParts/indentGuides/indentGuides.ts` (MIT, Copyright (c) Microsoft
//! Corporation).

use std::ops::Range;

use editor::{BracketGuide, GuideLine};
use gpui::{Bounds, Context, Pixels, point, prelude::*, px, size};

use crate::colors::Colors;
use crate::editor_view::EditorView;

/// The brackets of a line that are colored: their chars, from 0, and their color.
pub type ColoredBrackets = Vec<(Range<usize>, u32)>;

impl EditorView {
    /// Finds the pairs again on a background thread, when they need it and the syntax tree is up
    /// to date. VS Code finds them as the text changes, on its own thread.
    pub(crate) fn find_brackets(&mut self, cx: &mut Context<Self>) {
        if self.bracketing.is_some() {
            return;
        }
        // Drawing asks again when the tree is parsed.
        let Some(job) = self.editor.bracket_job() else {
            return;
        };
        self.bracketing = Some(cx.spawn(async move |view, cx| {
            let found = cx.background_spawn(async move { job.run() }).await;
            // Fails only when the editor is gone.
            let _ = view.update(cx, |view, cx| {
                view.editor.brackets_found(found);
                view.bracketing = None;
                cx.notify();
            });
        }));
    }

    /// The colored brackets of `lines` (from 1, the end not included), per line:
    /// `getDecorationsInRange` of the colorization. The level is that of all pairs, or of the
    /// pairs of the same brackets with `independentColorPoolPerBracketType`.
    pub(crate) fn bracket_colors(
        &self,
        lines: Range<usize>,
        colors: &Colors,
    ) -> Vec<ColoredBrackets> {
        let mut result = vec![Vec::new(); lines.len()];
        let options = self.editor.options();
        let pairs = self.editor.bracket_pairs();
        let Some(pairs) = pairs.filter(|_| options.bracket_pair_colorization) else {
            return result;
        };
        if lines.is_empty() {
            return result;
        }
        let last = lines.end - 1;
        let max = self.editor.buffer().line_max_column(last);
        let range = buffer::Range::new(lines.start, 1, last, max);
        for bracket in pairs.brackets_in(range, true) {
            let color = if bracket.invalid {
                Some(colors.bracket_unexpected)
            } else if options.independent_color_pool {
                colors.bracket(bracket.level_of_type)
            } else {
                colors.bracket(bracket.level.max(0) as usize)
            };
            let (start, end) = (bracket.range.start, bracket.range.end);
            let Some(color) = color.filter(|_| start.line == end.line) else {
                continue;
            };
            if let Some(line) = result.get_mut(start.line.wrapping_sub(lines.start)) {
                line.push((start.column - 1..end.column - 1, color));
            }
        }
        result
    }
}

/// Where a bracket pair guide is drawn on a row at `top`: `left` is where it starts, `end` where
/// its horizontal line ends. A vertical guide is the left pixel of a space, `.vertical`'s inset
/// shadow; a horizontal one the top or bottom pixel up to its end, the border of
/// `.horizontal-top` or `.horizontal-bottom`.
pub fn guide_bounds(
    guide: &BracketGuide,
    left: Pixels,
    end: Pixels,
    top: Pixels,
    line_height: Pixels,
) -> Option<Bounds<Pixels>> {
    let Some(horizontal) = guide.horizontal else {
        return Some(Bounds::new(point(left, top), size(px(1.0), line_height)));
    };
    let width = end - left;
    if width <= px(0.0) {
        return None;
    }
    let y = if horizontal.top {
        top
    } else {
        top + line_height - px(1.0)
    };
    Some(Bounds::new(point(left, y), size(width, px(1.0))))
}

/// Whether the indent guide at `visible_column` (from 1) is not drawn: a vertical bracket pair
/// guide is there, as `getGuidesByLine` has it.
pub fn under_bracket_guide(guides: &[BracketGuide], visible_column: usize) -> bool {
    let at = |guide: &BracketGuide| match guide.start {
        GuideLine::Visible(column) => column,
        GuideLine::Column(_) => 0,
    };
    guides
        .iter()
        .find(|guide| at(guide) >= visible_column)
        .is_some_and(|guide| at(guide) == visible_column && guide.horizontal.is_none())
}

#[cfg(test)]
mod tests {
    use editor::{EditorOptions, Horizontal};
    use gpui::{TestAppContext, VisualTestContext};
    use syntax::Language;

    use super::*;
    use crate::colors::{EDITOR_BRACKET_UNEXPECTED, EDITOR_BRACKETS};
    use crate::editor_view::tests::open;

    fn guide(start: GuideLine, horizontal: Option<Horizontal>) -> BracketGuide {
        BracketGuide {
            start,
            horizontal,
            level: 0,
            active: false,
            wrapped_after: None,
            wrapped_before_or_at: None,
        }
    }

    fn rust<'a>(
        text: &str,
        cx: &'a mut TestAppContext,
    ) -> (gpui::Entity<EditorView>, &'a mut VisualTestContext) {
        let (view, cx) = open(text, cx);
        view.update(cx, |view, cx| view.set_language(Some(Language::Rust), cx));
        cx.run_until_parked();
        (view, cx)
    }

    #[gpui::test]
    fn brackets_take_the_colors_of_their_levels(cx: &mut TestAppContext) {
        let (view, cx) = rust("fn f() {\n    a([(1)]);\n}\n)", cx);
        let colors = Colors::palette();
        let colored = cx.update(|_, cx| view.read(cx).bracket_colors(1..5, &colors));
        let [first, second, third] = EDITOR_BRACKETS.map(|rgb| rgb << 8 | 0xff);
        assert_eq!(
            colored,
            [
                vec![(4..5, first), (5..6, first), (7..8, first)],
                // The fourth level has the first color again.
                vec![
                    (5..6, second),
                    (6..7, third),
                    (7..8, first),
                    (9..10, first),
                    (10..11, third),
                    (11..12, second),
                ],
                vec![(0..1, first)],
                // A closing bracket that closes nothing.
                vec![(0..1, EDITOR_BRACKET_UNEXPECTED)],
            ]
        );
        // Off: none.
        view.update(cx, |view, cx| {
            let options = EditorOptions {
                bracket_pair_colorization: false,
                ..EditorOptions::default()
            };
            view.set_options(options, cx);
        });
        let colored = cx.update(|_, cx| view.read(cx).bracket_colors(1..5, &colors));
        assert!(colored.iter().all(Vec::is_empty));
    }

    #[gpui::test]
    fn the_pairs_are_found_again_after_a_change(cx: &mut TestAppContext) {
        let (view, cx) = rust("fn f() {}", cx);
        let pairs = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                let pairs = view.read(cx).editor.bracket_pairs();
                pairs.map(|pairs| pairs.pairs_in(buffer::Range::new(1, 1, 2, 1)).len())
            })
        };
        assert_eq!(pairs(cx), Some(2));
        cx.simulate_keystrokes("ctrl-end enter [ ]");
        cx.run_until_parked();
        assert_eq!(pairs(cx), Some(3));
    }

    #[gpui::test]
    fn keys_jump_to_and_remove_brackets(cx: &mut TestAppContext) {
        let (view, cx) = rust("fn f() {\n    a(1);\n}", cx);
        let head = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                let head = view.read(cx).editor.primary().head;
                (head.line, head.column)
            })
        };
        cx.simulate_keystrokes("ctrl-shift-\\");
        // From the start of the text to the first bracket after it: `(` of `f()`, then to its
        // match.
        assert_eq!(head(cx), (1, 5));
        cx.simulate_keystrokes("ctrl-shift-\\");
        assert_eq!(head(cx), (1, 6));
        cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.run(
                    "editor.action.selectToBracket",
                    &settings::Value::Null,
                    window,
                    cx,
                )
            })
        });
        cx.simulate_keystrokes("down ctrl-alt-backspace");
        let text = cx.update(|_, cx| view.read(cx).editor.buffer().text());
        assert_eq!(text, "fn f() {\n    a1;\n}");
    }

    #[gpui::test]
    fn brackets_at_the_cursor_are_boxed_only_with_the_focus(cx: &mut TestAppContext) {
        let (view, cx) = rust("a(b)", cx);
        cx.simulate_keystrokes("right");
        let boxes =
            |cx: &mut VisualTestContext| cx.update(|_, cx| view.read(cx).bracket_boxes().len());
        assert_eq!(boxes(cx), 2);
        cx.deactivate_window();
        assert_eq!(boxes(cx), 0);
    }

    /// A bracket on a line hidden by a fold gets no box, as VS Code draws no decoration there; its
    /// match keeps one.
    #[gpui::test]
    fn brackets_on_hidden_lines_are_not_boxed(cx: &mut TestAppContext) {
        let (view, cx) = rust("fn f() { g(\n    1)\n    ;\n}", cx);
        view.update(cx, |view, cx| {
            let at = buffer::Position::new(1, 11);
            view.editor
                .set_selections(&[buffer::Selection::new(at, at)]);
            view.editor.refresh_folds();
            view.editor.toggle_folds_at(&[1]);
            cx.notify();
        });
        cx.run_until_parked();
        let (hidden, boxes) = cx.update(|_, cx| {
            let view = view.read(cx);
            (view.editor.hidden_ranges(), view.bracket_boxes())
        });
        // The `)` of `g(` is on the hidden line 2.
        assert_eq!(hidden, [(2, 3)]);
        assert_eq!(boxes, [buffer::Range::new(1, 11, 1, 12)]);
    }

    /// Each language of the comparison with VS Code, with the palette: no panic, brackets colored
    /// in each, and none unexpected in text that is valid.
    #[gpui::test]
    fn every_language_colors_its_brackets(cx: &mut TestAppContext) {
        let samples = [
            (
                Language::Rust,
                include_str!("../../editor/src/bracket_pairs.rs"),
            ),
            (
                Language::TypeScript,
                "export function f<T>(a: T[]): Map<string, T> {\n    return new Map([[`${a}`, a[0]]]);\n}\n",
            ),
            (
                Language::Tsx,
                "const e = <div title=\"(x)\">{items.map((i) => <b key={i}>{i}</b>)}</div>;\n",
            ),
            (
                Language::JavaScript,
                "const { a } = require('./b');\nconst t = `${[1, 2]}`; // }\n",
            ),
            (Language::Json, "{\"a\": [1, {\"b\": \"]\"}], \"c\": {}}\n"),
        ];
        let colors = Colors::palette();
        for (language, text) in samples {
            let (view, cx) = open(text, cx);
            view.update(cx, |view, cx| view.set_language(Some(language), cx));
            cx.run_until_parked();
            let lines = text.lines().count();
            let colored = cx.update(|_, cx| view.read(cx).bracket_colors(1..lines + 1, &colors));
            let all: Vec<u32> = colored.iter().flatten().map(|(_, color)| *color).collect();
            assert!(!all.is_empty(), "{language:?}: no brackets colored");
            assert!(
                !all.contains(&EDITOR_BRACKET_UNEXPECTED),
                "{language:?}: an unexpected bracket"
            );
        }
    }

    #[test]
    fn vertical_and_horizontal_guides() {
        let (left, end, top, height) = (px(10.0), px(40.0), px(19.0), px(19.0));
        let vertical = guide(GuideLine::Visible(1), None);
        assert_eq!(
            guide_bounds(&vertical, left, end, top, height),
            Some(Bounds::new(point(left, top), size(px(1.0), height)))
        );
        let line = |top| Some(Horizontal { top, end_column: 5 });
        assert_eq!(
            guide_bounds(
                &guide(GuideLine::Column(2), line(true)),
                left,
                end,
                top,
                height
            ),
            Some(Bounds::new(point(left, top), size(px(30.0), px(1.0))))
        );
        assert_eq!(
            guide_bounds(
                &guide(GuideLine::Column(2), line(false)),
                left,
                end,
                top,
                height
            ),
            Some(Bounds::new(point(left, px(37.0)), size(px(30.0), px(1.0))))
        );
        assert_eq!(
            guide_bounds(
                &guide(GuideLine::Column(2), line(false)),
                end,
                left,
                top,
                height
            ),
            None
        );
    }

    #[test]
    fn indent_guides_give_way_to_vertical_bracket_guides() {
        let guides = [
            guide(GuideLine::Column(3), None),
            guide(
                GuideLine::Visible(5),
                Some(Horizontal {
                    top: false,
                    end_column: 9,
                }),
            ),
            guide(GuideLine::Visible(9), None),
        ];
        assert!(!under_bracket_guide(&guides, 1));
        assert!(!under_bracket_guide(&guides, 5));
        assert!(under_bracket_guide(&guides, 9));
        assert!(!under_bracket_guide(&guides, 13));
    }
}
