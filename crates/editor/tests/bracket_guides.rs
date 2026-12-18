//! Bracket pair guides, from the cases that `getLinesBracketGuides` in VS Code 1.150.0's
//! `src/vs/editor/common/model/guidesTextModelPart.ts` draws in its comment, and how they show on
//! wrapped rows (`getViewLinesBracketGuides` in `viewModelLines.ts`). VS Code has no tests of its
//! own for them.

mod common;

use buffer::Position;
use common::{cur, open_with};
use editor::{BracketGuide, BracketGuides, Editor, EditorOptions, GuideLine, WrapOptions};
use syntax::Language;

fn editor(lines: &[&str], guides: BracketGuides, horizontal: BracketGuides) -> Editor {
    let mut editor = open_with(
        lines,
        EditorOptions {
            bracket_pair_guides: guides,
            bracket_pair_guides_horizontal: horizontal,
            ..EditorOptions::default()
        },
    );
    editor.set_language(Some(Language::Rust));
    while let Some(job) = editor.parse_job() {
        let parsed = job.run();
        editor.parsed(parsed);
    }
    editor.refresh_brackets();
    editor
}

fn vertical(column: usize, level: usize, active: bool) -> BracketGuide {
    BracketGuide {
        start: GuideLine::Visible(column),
        horizontal: None,
        level,
        active,
        wrapped_after: None,
        wrapped_before_or_at: None,
    }
}

fn horizontal(start: GuideLine, top: bool, end: usize, level: usize, active: bool) -> BracketGuide {
    BracketGuide {
        start,
        horizontal: Some(editor::Horizontal {
            top,
            end_column: end,
        }),
        level,
        active,
        wrapped_after: None,
        wrapped_before_or_at: None,
    }
}

/// ```text
/// {
/// |
/// ----}
/// ```
/// and its pair on one line, which shows a horizontal guide only when active.
#[test]
fn block_with_the_cursor_inside() {
    let mut editor = editor(
        &["fn f() {", "    a();", "}"],
        BracketGuides::On,
        BracketGuides::Active,
    );
    editor.set_selections(&[cur(2, 5)]);
    let guides = editor.line_bracket_guides(1..4);
    assert_eq!(
        guides,
        [
            vec![
                BracketGuide {
                    wrapped_after: Some(8),
                    ..vertical(1, 0, true)
                },
                horizontal(GuideLine::Visible(1), false, 8, 0, true),
            ],
            vec![vertical(1, 0, true)],
            vec![],
        ]
    );
    // Inactive pairs show only with `editor.guides.bracketPairs` `true`.
    let mut only_active = self::editor(
        &["fn f() {", "    a();", "}"],
        BracketGuides::Active,
        BracketGuides::Active,
    );
    only_active.set_selections(&[cur(1, 1)]);
    assert_eq!(
        only_active.line_bracket_guides(1..4),
        [vec![], vec![], vec![]]
    );
    only_active.set_selections(&[cur(2, 7)]);
    // The pair of `a()` is the innermost around the cursor.
    assert_eq!(
        only_active.line_bracket_guides(1..4),
        [
            vec![],
            vec![horizontal(GuideLine::Column(7), false, 7, 1, true)],
            vec![],
        ]
    );
}

/// ```text
/// x {
///   y }
/// --
/// ```
/// Text before the closing bracket: the guide goes on to its line, and the horizontal guide is at
/// the bottom of it.
#[test]
fn text_before_the_closing_bracket() {
    let editor = editor(&["x {", "  y }"], BracketGuides::On, BracketGuides::On);
    assert_eq!(
        editor.line_bracket_guides(1..3),
        [
            vec![BracketGuide {
                wrapped_after: Some(3),
                ..vertical(3, 0, false)
            }],
            vec![
                BracketGuide {
                    wrapped_before_or_at: Some(5),
                    ..vertical(3, 0, false)
                },
                horizontal(GuideLine::Visible(3), false, 5, 0, false),
            ],
        ]
    );
}

/// The guide is at the least of the brackets' columns and the indentation of the lines between.
#[test]
fn guide_at_the_least_indentation() {
    let editor = editor(
        &["    let v = vec![", "  1,", "        2];"],
        BracketGuides::On,
        BracketGuides::Off,
    );
    let guides = editor.line_bracket_guides(1..4);
    assert_eq!(guides[1], [vertical(3, 0, false)]);
    // Off: none.
    let off = self::editor(&["fn f() {", "}"], BracketGuides::Off, BracketGuides::On);
    assert_eq!(off.line_bracket_guides(1..3), [vec![], vec![]]);
}

/// On the rows of a wrapped line, a guide that starts after a column shows only on the rows after
/// the one with it, and a horizontal guide only on the row of its end.
#[test]
fn guides_on_wrapped_rows() {
    let mut editor = editor(
        &["fn function_name(argument: u32) {", "    a();", "}"],
        BracketGuides::On,
        BracketGuides::On,
    );
    assert!(editor.set_wrap(Some(WrapOptions::new(20))));
    editor.set_selections(&[cur(2, 5)]);
    // The first line breaks before `(`: `fn function_name` and `(argument: u32) {`.
    assert_eq!(
        (editor.view_row(2).line, editor.view_row(2).start_column),
        (1, 17)
    );
    let guides = editor.row_bracket_guides(1..5);
    // Row 1: nothing. The vertical guide of `{ }` starts after `{`, on row 2, and is on no row
    // of the first line; the horizontal guides end on row 2.
    assert_eq!(guides[0], []);
    assert_eq!(
        guides[1],
        [
            horizontal(GuideLine::Column(18), false, 31, 0, false),
            horizontal(GuideLine::Visible(1), false, 33, 0, true),
        ]
    );
    assert_eq!(
        guides[2],
        [
            horizontal(GuideLine::Column(7), false, 7, 1, false),
            vertical(1, 0, true),
        ]
    );
    assert_eq!(guides[3], []);
    assert_eq!(editor.primary().head, Position::new(2, 5));
}
