//! VS Code 1.150.0's `src/vs/editor/contrib/folding/test/browser/foldingModel.test.ts` and
//! `hiddenRangeModel.test.ts` (MIT, Copyright (c) Microsoft Corporation): folding and unfolding
//! ranges, and the lines that folding hides. The ranges come from the indentation; the region
//! markers are those of the language, `//#region` and `//#endregion` among them.

mod common;

use buffer::{Edit, Range};
use common::{cur, open_with};
use editor::{Editor, EditorOptions, FoldRange, FoldSource, FoldingStrategy, Motion};
use syntax::Language;

/// First line, last line, folded.
type Expected = (usize, usize, bool);

fn r(start: usize, end: usize) -> Expected {
    (start, end, false)
}

fn folded(start: usize, end: usize) -> Expected {
    (start, end, true)
}

/// Text with its ranges found by indentation, with the markers of a language.
fn open(lines: &[&str]) -> Editor {
    let options = EditorOptions {
        folding_strategy: FoldingStrategy::Indentation,
        ..EditorOptions::default()
    };
    let mut editor = open_with(lines, options);
    editor.set_language(Some(Language::Rust));
    editor.refresh_folds();
    editor
}

fn expected(ranges: &[FoldRange]) -> Vec<Expected> {
    ranges
        .iter()
        .map(|range| (range.start, range.end, range.collapsed))
        .collect()
}

#[track_caller]
fn assert_ranges(editor: &Editor, ranges: &[Expected]) {
    assert_eq!(expected(editor.fold_ranges()), ranges);
}

/// Only the folded ranges.
#[track_caller]
fn assert_folded(editor: &Editor, ranges: &[Expected], message: &str) {
    let actual: Vec<Expected> = expected(editor.fold_ranges())
        .into_iter()
        .filter(|range| range.2)
        .map(|(start, end, _)| r(start, end))
        .collect();
    assert_eq!(actual, ranges, "{message}");
}

const CLASS: &[&str] = &[
    "/**",
    " * Comment",
    " */",
    "class A {",
    "  void foo() {",
    "    // comment {",
    "  }",
    "}",
];

/// Thirteen lines with a region at the top, used by most tests.
const REGION_CLASS: &[&str] = &[
    "//#region",
    "//#endregion",
    "class A {",
    "  void foo() {",
    "    if (true) {",
    "        return;",
    "    }",
    "",
    "    if (true) {",
    "      return;",
    "    }",
    "  }",
    "}",
];

#[test]
fn get_region_at_line() {
    // getRegionAtLine
    let editor = open(CLASS);
    let (r1, r2, r3) = (r(1, 3), r(4, 7), r(5, 6));
    assert_ranges(&editor, &[r1, r2, r3]);
    let at = |line| {
        editor
            .fold_ranges_at_line(line)
            .first()
            .map(|range| (range.start, range.end, range.collapsed))
    };
    let expected = [
        Some(r1),
        Some(r1),
        Some(r1),
        Some(r2),
        Some(r3),
        Some(r3),
        Some(r2),
        None,
    ];
    for (line, expected) in (1..).zip(expected) {
        assert_eq!(at(line), expected, "{line}");
    }
}

#[test]
fn collapse() {
    // collapse
    let mut editor = open(CLASS);
    let (r2, r3) = (r(4, 7), r(5, 6));
    assert_ranges(&editor, &[r(1, 3), r2, r3]);

    editor.toggle_folds_at(&[1]);
    editor.refresh_folds();
    assert_ranges(&editor, &[folded(1, 3), r2, r3]);

    editor.toggle_folds_at(&[5]);
    editor.refresh_folds();
    assert_ranges(&editor, &[folded(1, 3), r2, folded(5, 6)]);

    editor.toggle_folds_at(&[7]);
    editor.refresh_folds();
    assert_ranges(&editor, &[folded(1, 3), folded(4, 7), folded(5, 6)]);
}

#[test]
fn update() {
    // update
    let mut editor = open(CLASS);
    assert_ranges(&editor, &[r(1, 3), r(4, 7), r(5, 6)]);
    editor.toggle_folds_at(&[2, 5]);

    editor.edit(&[Edit::new(Range::new(4, 1, 4, 1), "//hello\n")]);
    editor.refresh_folds();

    assert_ranges(&editor, &[folded(1, 3), r(5, 8), folded(6, 7)]);
}

#[test]
fn delete() {
    // delete
    let mut editor = open(&[
        "function foo() {",
        "  switch (x) {",
        "    case 1:",
        "      //hello1",
        "      break;",
        "    case 2:",
        "      //hello2",
        "      break;",
        "    case 3:",
        "      //hello3",
        "      break;",
        "  }",
        "}",
    ]);
    assert_ranges(&editor, &[r(1, 12), r(2, 11), r(3, 5), r(6, 8), r(9, 11)]);
    editor.toggle_folds_at(&[6]);

    editor.edit(&[Edit::new(Range::new(6, 11, 9, 1), "")]);
    editor.set_selections(&[cur(7, 1)]);
    editor.refresh_folds();

    assert_ranges(&editor, &[r(1, 9), r(2, 8), r(3, 5), r(6, 8)]);
}

#[test]
fn get_regions_inside() {
    // getRegionsInside
    let editor = open(CLASS);
    let (r1, r2, r3) = (r(1, 3), r(4, 7), r(5, 6));
    assert_ranges(&editor, &[r1, r2, r3]);
    let inside = |line| expected(&editor.fold_ranges_inside(line, |_, _| true));
    assert_eq!(inside(None), [r1, r2, r3], "1");
    assert_eq!(inside(Some(1)), [], "2");
    assert_eq!(inside(Some(4)), [r3], "3");
    assert_eq!(inside(Some(5)), [], "4");
}

#[test]
fn get_regions_inside_with_level() {
    // getRegionsInsideWithLevel
    let editor = open(&[
        "//#region",
        "//#endregion",
        "class A {",
        "  void foo() {",
        "    if (true) {",
        "        return;",
        "    }",
        "    if (true) {",
        "      return;",
        "    }",
        "  }",
        "}",
    ]);
    let (r1, r2, r3, r4, r5) = (r(1, 2), r(3, 11), r(4, 10), r(5, 6), r(8, 9));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5]);
    let at_level = |line, level| expected(&editor.fold_ranges_inside(line, |_, at| at == level));
    assert_eq!(at_level(None, 1), [r1, r2], "1");
    assert_eq!(at_level(None, 2), [r3], "2");
    assert_eq!(at_level(None, 3), [r4, r5], "3");
    assert_eq!(at_level(Some(3), 1), [r3], "4");
    assert_eq!(at_level(Some(3), 2), [r4, r5], "5");
    assert_eq!(at_level(Some(4), 1), [r4, r5], "6");
    let hiding_9 = expected(&editor.fold_ranges_inside(Some(3), |range, _| range.hides_line(9)));
    assert_eq!(hiding_9, [r3, r5], "7");
    assert_eq!(at_level(Some(1), 1), [], "8");
}

#[test]
fn get_region_at_line_2() {
    // getRegionAtLine2
    let editor = open(&[
        "//#region",
        "class A {",
        "  void foo() {",
        "    if (true) {",
        "      //hello",
        "    }",
        "",
        "  }",
        "}",
        "//#endregion",
        "",
    ]);
    let (r1, r2, r3, r4) = (r(1, 10), r(2, 8), r(3, 7), r(4, 5));
    assert_ranges(&editor, &[r1, r2, r3, r4]);
    let all_at = |line| expected(&editor.fold_ranges_at_line(line));
    assert_eq!(all_at(1), [r1], "1");
    assert_eq!(all_at(2), [r2, r1], "2");
    assert_eq!(all_at(3), [r3, r2, r1], "3");
    assert_eq!(all_at(4), [r4, r3, r2, r1], "4");
    assert_eq!(all_at(5), [r4, r3, r2, r1], "5");
    assert_eq!(all_at(6), [r3, r2, r1], "6");
    assert_eq!(all_at(7), [r3, r2, r1], "7");
    assert_eq!(all_at(8), [r2, r1], "8");
    assert_eq!(all_at(9), [r1], "9");
    assert_eq!(all_at(10), [r1], "10");
    assert_eq!(all_at(11), [], "11");
}

#[test]
fn set_collapse_state_recursively() {
    // setCollapseStateRecursivly
    let mut editor = open(REGION_CLASS);
    let (r1, r2, r3, r4, r5) = (r(1, 2), r(3, 12), r(4, 11), r(5, 6), r(9, 10));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5]);

    editor.set_fold_levels_down(true, usize::MAX, Some(&[4]));
    assert_folded(&editor, &[r3, r4, r5], "1");

    editor.set_fold_levels_down(false, usize::MAX, Some(&[8]));
    assert_folded(&editor, &[], "2");

    editor.set_fold_levels_down(true, usize::MAX, Some(&[12]));
    assert_folded(&editor, &[r2, r3, r4, r5], "3");

    editor.set_fold_levels_down(false, usize::MAX, Some(&[7]));
    assert_folded(&editor, &[r2], "4");

    editor.set_fold_levels_down(false, usize::MAX, None);
    assert_folded(&editor, &[], "5");

    editor.set_fold_levels_down(true, usize::MAX, None);
    assert_folded(&editor, &[r1, r2, r3, r4, r5], "6");
}

#[test]
fn set_collapse_state_at_level() {
    // setCollapseStateAtLevel
    let mut editor = open(&[
        "//#region",
        "//#endregion",
        "class A {",
        "  void foo() {",
        "    if (true) {",
        "        return;",
        "    }",
        "",
        "    if (true) {",
        "      return;",
        "    }",
        "  }",
        "  //#region",
        "  const bar = 9;",
        "  //#endregion",
        "}",
    ]);
    let (r1, r2, r3, r4, r5, r6) = (r(1, 2), r(3, 15), r(4, 11), r(5, 6), r(9, 10), r(13, 15));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5, r6]);

    editor.set_fold_at_level(1, true, &[]);
    assert_folded(&editor, &[r1, r2], "1");

    editor.set_fold_at_level(1, false, &[5]);
    assert_folded(&editor, &[r2], "2");

    editor.set_fold_at_level(1, false, &[1]);
    assert_folded(&editor, &[], "3");

    editor.set_fold_at_level(2, true, &[]);
    assert_folded(&editor, &[r3, r6], "4");

    editor.set_fold_at_level(2, false, &[5, 6]);
    assert_folded(&editor, &[r3], "5");

    editor.set_fold_at_level(3, true, &[4, 9]);
    assert_folded(&editor, &[r3, r4], "6");

    editor.set_fold_at_level(3, false, &[4, 9]);
    assert_folded(&editor, &[r3], "7");
}

#[test]
fn set_collapse_state_levels_down() {
    // setCollapseStateLevelsDown
    let mut editor = open(REGION_CLASS);
    let (r1, r2, r3, r4, r5) = (r(1, 2), r(3, 12), r(4, 11), r(5, 6), r(9, 10));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5]);

    editor.set_fold_levels_down(true, 1, Some(&[4]));
    assert_folded(&editor, &[r3], "1");

    editor.set_fold_levels_down(true, 2, Some(&[4]));
    assert_folded(&editor, &[r3, r4, r5], "2");

    editor.set_fold_levels_down(false, 2, Some(&[3]));
    assert_folded(&editor, &[r4, r5], "3");

    editor.set_fold_levels_down(false, 2, Some(&[2]));
    assert_folded(&editor, &[r4, r5], "4");

    editor.set_fold_levels_down(true, 4, Some(&[2]));
    assert_folded(&editor, &[r1, r4, r5], "5");

    editor.set_fold_levels_down(false, 4, Some(&[2, 3]));
    assert_folded(&editor, &[], "6");
}

#[test]
fn set_collapse_state_levels_up() {
    // setCollapseStateLevelsUp
    let mut editor = open(REGION_CLASS);
    let (r1, r2, r3, r4, r5) = (r(1, 2), r(3, 12), r(4, 11), r(5, 6), r(9, 10));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5]);

    editor.set_fold_levels_up(true, 1, &[4]);
    assert_folded(&editor, &[r3], "1");

    editor.set_fold_levels_up(true, 2, &[4]);
    assert_folded(&editor, &[r2, r3], "2");

    editor.set_fold_levels_up(false, 4, &[1, 3, 4]);
    assert_folded(&editor, &[], "3");

    editor.set_fold_levels_up(true, 2, &[10]);
    assert_folded(&editor, &[r3, r5], "4");
}

#[test]
fn set_collapse_state_up() {
    // setCollapseStateUp
    let mut editor = open(REGION_CLASS);
    let (r1, r2, r3, r4, r5) = (r(1, 2), r(3, 12), r(4, 11), r(5, 6), r(9, 10));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5]);

    editor.set_fold_up(true, &[5]);
    assert_folded(&editor, &[r4], "1");

    editor.set_fold_up(true, &[5]);
    assert_folded(&editor, &[r3, r4], "2");

    editor.set_fold_up(true, &[4]);
    assert_folded(&editor, &[r2, r3, r4], "3");
}

#[test]
fn set_collapse_state_for_matching_lines() {
    // setCollapseStateForMatchingLines
    let mut editor = open(&[
        "/**",
        " * the class",
        " */",
        "class A {",
        "  /**",
        "   * the foo",
        "   */",
        "  void foo() {",
        "    /*",
        "     * the comment",
        "     */",
        "  }",
        "}",
    ]);
    let (r1, r2, r3, r4, r5) = (r(1, 3), r(4, 12), r(5, 7), r(8, 11), r(9, 11));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5]);

    editor.set_fold_for_matching_lines(true, |line| line.trim_start().starts_with("/*"));
    assert_folded(&editor, &[r1, r3, r5], "1");
}

#[test]
fn set_collapse_state_for_rest() {
    // setCollapseStateForRest
    let mut editor = open(REGION_CLASS);
    let (r1, r2, r3, r4, r5) = (r(1, 2), r(3, 12), r(4, 11), r(5, 6), r(9, 10));
    assert_ranges(&editor, &[r1, r2, r3, r4, r5]);

    editor.set_fold_for_rest(true, &[5]);
    assert_folded(&editor, &[r1, r5], "1");

    editor.set_fold_for_rest(false, &[5]);
    assert_folded(&editor, &[], "2");

    editor.set_fold_for_rest(true, &[1]);
    assert_folded(&editor, &[r2, r3, r4, r5], "3");

    editor.set_fold_for_rest(true, &[3]);
    assert_folded(&editor, &[r1, r2, r3, r4, r5], "4");
}

#[test]
fn folding_decoration() {
    // folding decoration: what the gutter shows of each line, as the hidden lines and the folded
    // ranges.
    let mut editor = open(&[
        "class A {",
        "  void foo() {",
        "    if (true) {",
        "      hoo();",
        "    }",
        "  }",
        "}",
    ]);
    let (r1, r3) = (r(1, 6), r(3, 4));
    assert_ranges(&editor, &[r1, r(2, 5), r3]);
    assert_eq!(editor.hidden_ranges(), []);

    editor.toggle_folds_at(&[2]);
    assert_ranges(&editor, &[r1, folded(2, 5), r3]);
    assert_eq!(editor.hidden_ranges(), [(3, 5)]);

    editor.refresh_folds();
    assert_ranges(&editor, &[r1, folded(2, 5), r3]);
    assert_eq!(editor.hidden_ranges(), [(3, 5)]);

    editor.toggle_folds_at(&[1]);
    assert_ranges(&editor, &[folded(1, 6), folded(2, 5), r3]);
    assert_eq!(editor.hidden_ranges(), [(2, 6)]);

    editor.refresh_folds();
    assert_ranges(&editor, &[folded(1, 6), folded(2, 5), r3]);

    editor.toggle_folds_at(&[1, 3]);
    assert_ranges(&editor, &[r1, folded(2, 5), folded(3, 4)]);
    assert_eq!(editor.hidden_ranges(), [(3, 5)]);

    editor.refresh_folds();
    assert_ranges(&editor, &[r1, folded(2, 5), folded(3, 4)]);
}

#[test]
fn fold_jumping() {
    // fold jumping
    let editor = open(&[
        "class A {",
        "  void foo() {",
        "    if (1) {",
        "      a();",
        "    } else if (2) {",
        "      if (true) {",
        "        b();",
        "      }",
        "    } else {",
        "      c();",
        "    }",
        "  }",
        "}",
    ]);
    assert_ranges(
        &editor,
        &[r(1, 12), r(2, 11), r(3, 4), r(5, 8), r(6, 7), r(9, 10)],
    );

    // Test jump to parent.
    assert_eq!(editor.parent_fold_line(7), Some(6));
    assert_eq!(editor.parent_fold_line(6), Some(5));
    assert_eq!(editor.parent_fold_line(5), Some(2));
    assert_eq!(editor.parent_fold_line(2), Some(1));
    assert_eq!(editor.parent_fold_line(1), None);

    // Test jump to previous.
    assert_eq!(editor.previous_fold_line(10), Some(9));
    assert_eq!(editor.previous_fold_line(9), Some(5));
    assert_eq!(editor.previous_fold_line(5), Some(3));
    assert_eq!(editor.previous_fold_line(3), None);
    // Test when not on a folding region start line.
    assert_eq!(editor.previous_fold_line(4), Some(3));
    assert_eq!(editor.previous_fold_line(7), Some(6));
    assert_eq!(editor.previous_fold_line(8), Some(6));

    // Test jump to next.
    assert_eq!(editor.next_fold_line(3), Some(5));
    assert_eq!(editor.next_fold_line(5), Some(9));
    assert_eq!(editor.next_fold_line(9), None);
    // Test when not on a folding region start line.
    assert_eq!(editor.next_fold_line(4), Some(5));
    assert_eq!(editor.next_fold_line(7), Some(9));
    assert_eq!(editor.next_fold_line(8), Some(9));
}

#[test]
fn fold_jumping_issue_129503() {
    // fold jumping issue #129503
    let editor = open(&["", "if True:", "  print(1)", "if True:", "  print(1)", ""]);
    assert_ranges(&editor, &[r(2, 3), r(4, 6)]);

    let next: Vec<_> = (1..=6).map(|line| editor.next_fold_line(line)).collect();
    assert_eq!(next, [Some(2), Some(4), Some(4), None, None, None]);
    let previous: Vec<_> = (1..=6)
        .map(|line| editor.previous_fold_line(line))
        .collect();
    assert_eq!(previous, [None, None, Some(2), Some(2), Some(4), Some(4)]);
}

fn manual(start: usize, end: usize, source: FoldSource) -> FoldRange {
    FoldRange {
        source,
        ..FoldRange::new(start, end)
    }
}

const SEVEN: &[&str] = &[
    "class A {",
    "  void foo() {",
    "    if (true) {",
    "      return;",
    "    }",
    "  }",
    "}",
];

fn empty(line: usize, column: usize) -> Range {
    Range::new(line, column, line, column)
}

#[test]
fn remove_manual_ranges_innermost_only() {
    // removeManualRanges - cursor on manual range removes innermost only
    let mut editor = open(SEVEN);
    editor.set_fold_ranges(vec![
        manual(1, 6, FoldSource::Provider),
        manual(2, 5, FoldSource::UserDefined),
        manual(3, 4, FoldSource::UserDefined),
    ]);
    assert_ranges(&editor, &[r(1, 6), r(2, 5), r(3, 4)]);

    // Cursor on line 4 (inside innermost manual range 3-4): should remove only 3-4
    editor.remove_manual_folds_in(&[empty(4, 1)]);
    assert_ranges(&editor, &[r(1, 6), r(2, 5)]);

    // Cursor on line 3 (inside remaining manual range 2-5): should remove only 2-5
    editor.remove_manual_folds_in(&[empty(3, 1)]);
    assert_ranges(&editor, &[r(1, 6)]);
}

#[test]
fn remove_manual_ranges_skips_provider_ranges() {
    // removeManualRanges - cursor skips provider ranges to remove nearest manual range
    let mut editor = open(&["class A {", "  void foo() {", "    return;", "  }", "}"]);
    editor.set_fold_ranges(vec![
        manual(1, 5, FoldSource::UserDefined),
        manual(2, 4, FoldSource::Provider),
    ]);
    editor.remove_manual_folds_in(&[empty(3, 1)]);
    assert_ranges(&editor, &[r(2, 4)]);
}

#[test]
fn remove_manual_ranges_not_on_manual_range_removes_all() {
    // removeManualRanges - cursor not on manual range removes all manual ranges
    let mut editor = open(&[
        "// header",
        "class A {",
        "  void foo() {",
        "  }",
        "}",
        "// footer",
    ]);
    editor.set_fold_ranges(vec![
        manual(2, 4, FoldSource::Provider),
        manual(3, 4, FoldSource::UserDefined),
    ]);
    assert_ranges(&editor, &[r(2, 4), r(3, 4)]);

    // A single-line selection outside manual ranges should preserve them
    editor.remove_manual_folds_in(&[Range::new(6, 1, 6, 2)]);
    assert_ranges(&editor, &[r(2, 4), r(3, 4)]);

    // Cursor on line 6 (not inside any manual range): should remove all manual ranges
    editor.remove_manual_folds_in(&[empty(6, 1)]);
    assert_ranges(&editor, &[r(2, 4)]);
}

#[test]
fn remove_manual_ranges_single_line_selection() {
    // removeManualRanges - single-line selection removes all intersecting manual ranges
    let mut editor = open(SEVEN);
    editor.set_fold_ranges(vec![
        manual(1, 6, FoldSource::Provider),
        manual(2, 5, FoldSource::UserDefined),
        manual(3, 4, FoldSource::UserDefined),
    ]);
    editor.remove_manual_folds_in(&[Range::new(4, 1, 4, 2)]);
    assert_ranges(&editor, &[r(1, 6)]);
}

#[test]
fn remove_manual_ranges_selection_range() {
    // removeManualRanges - selection range removes intersecting manual ranges
    let mut editor = open(&[
        "class A {",
        "  void foo() {",
        "  }",
        "  void bar() {",
        "  }",
        "}",
    ]);
    editor.set_fold_ranges(vec![
        manual(1, 5, FoldSource::Provider),
        manual(2, 3, FoldSource::UserDefined),
        manual(4, 5, FoldSource::UserDefined),
    ]);
    assert_ranges(&editor, &[r(1, 5), r(2, 3), r(4, 5)]);

    // Selection spanning lines 2-3: removes only the first manual range
    editor.remove_manual_folds_in(&[Range::new(2, 1, 3, 1)]);
    assert_ranges(&editor, &[r(1, 5), r(4, 5)]);
}

#[test]
fn has_ranges() {
    // Hidden Range Model: hasRanges
    let mut editor = open(&[
        "/**",
        " * Comment",
        " */",
        "class A {",
        "  void foo() {",
        "    if (true) {",
        "      //hello",
        "    }",
        "  }",
        "}",
    ]);
    assert_eq!(editor.hidden_ranges(), []);

    editor.toggle_folds_at(&[1, 6]);
    assert_eq!(editor.hidden_ranges(), [(2, 3), (7, 7)]);
    let hidden: Vec<usize> = (1..=10).filter(|&line| editor.is_hidden(line)).collect();
    assert_eq!(hidden, [2, 3, 7]);

    editor.toggle_folds_at(&[4]);
    assert_eq!(editor.hidden_ranges(), [(2, 3), (5, 9)]);
    let hidden: Vec<usize> = (1..=10).filter(|&line| editor.is_hidden(line)).collect();
    assert_eq!(hidden, [2, 3, 5, 6, 7, 8, 9]);

    editor.toggle_folds_at(&[1, 6, 4]);
    assert_eq!(editor.hidden_ranges(), []);
    assert!((1..=10).all(|line| !editor.is_hidden(line)));
}

#[test]
fn folding_moves_cursors_out_of_hidden_lines() {
    // `adjustSelections`: a cursor in lines that get hidden goes to the end of the line above.
    let mut editor = open(SEVEN);
    editor.set_selections(&[cur(4, 3)]);
    editor.toggle_folds_at(&[2]);
    assert_eq!(editor.hidden_ranges(), [(3, 5)]);
    assert_eq!(editor.selections(), [cur(2, 15)]);
}

#[test]
fn moving_into_folded_lines_unfolds_them() {
    // `revealCursor`: a cursor that lands in hidden lines unfolds the ranges that hide them.
    let mut editor = open(SEVEN);
    editor.toggle_folds_at(&[3]);
    assert_eq!(editor.hidden_ranges(), [(4, 4)]);
    editor.set_selections(&[cur(4, 1)]);
    assert_eq!(editor.hidden_ranges(), []);
    assert_eq!(editor.selections(), [cur(4, 1)]);
}

#[test]
fn edits_move_folded_ranges() {
    let mut editor = open(SEVEN);
    editor.toggle_folds_at(&[3]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 1), "// one\n// two\n")]);
    // Until the ranges are found again, they move with the text.
    assert_eq!(editor.hidden_ranges(), [(6, 6)]);
    editor.refresh_folds();
    assert_eq!(editor.hidden_ranges(), [(6, 6)]);
    assert!(
        editor
            .fold_ranges()
            .iter()
            .any(|range| range.start == 5 && range.collapsed)
    );
}

#[test]
fn up_and_down_skip_folded_lines() {
    let mut editor = open(SEVEN);
    editor.toggle_folds_at(&[2]);
    editor.set_selections(&[cur(2, 3)]);
    editor.move_cursors(Motion::Down, false);
    assert_eq!(editor.selections(), [cur(6, 3)]);
    editor.move_cursors(Motion::Up, false);
    assert_eq!(editor.selections(), [cur(2, 3)]);
    assert_eq!(editor.hidden_ranges(), [(3, 5)]);
}

#[test]
fn left_and_right_skip_folded_lines() {
    let mut editor = open(SEVEN);
    editor.toggle_folds_at(&[2]);
    editor.set_selections(&[cur(2, 15)]);
    editor.move_cursors(Motion::Right, false);
    assert_eq!(editor.selections(), [cur(6, 1)]);
    editor.move_cursors(Motion::Left, false);
    assert_eq!(editor.selections(), [cur(2, 15)]);
    assert_eq!(editor.hidden_ranges(), [(3, 5)]);
}

/// Rust text with ranges from its syntax tree.
fn open_rust(lines: &[&str]) -> Editor {
    let mut editor = open_with(lines, EditorOptions::default());
    editor.set_language(Some(Language::Rust));
    // No ranges before the tree is there.
    assert!(editor.fold_job().is_none());
    while let Some(job) = editor.parse_job() {
        editor.parsed(job.run());
    }
    editor.refresh_folds();
    editor
}

const REGIONS: &[&str] = &[
    "// #region imports",
    "use a::b;",
    "use c::d;",
    "// #endregion",
    "/* a",
    "   comment */",
    "fn f() {",
    "    g();",
    "}",
];

#[test]
fn ranges_come_from_the_syntax_tree_with_kinds() {
    let editor = open_rust(REGIONS);
    let ranges: Vec<_> = editor
        .fold_ranges()
        .iter()
        .map(|range| (range.start, range.end, range.kind.map(|kind| kind.0)))
        .collect();
    assert_eq!(
        ranges,
        [
            (1, 4, Some("region")),
            (2, 3, Some("imports")),
            (5, 6, Some("comment")),
            (7, 8, None),
        ]
    );
}

#[test]
fn fold_all_by_kind() {
    let mut editor = open_rust(REGIONS);
    editor.fold_all_block_comments();
    assert_folded(&editor, &[r(5, 6)], "comments");
    editor.fold_all_marker_regions(true);
    assert_folded(&editor, &[r(1, 4), r(5, 6)], "regions");
    editor.fold_all_marker_regions(false);
    editor.toggle_import_fold();
    assert_folded(&editor, &[r(2, 3), r(5, 6)], "imports");
}

#[test]
fn indentation_strategy_ignores_the_tree() {
    let mut editor = open_rust(REGIONS);
    let mut options = editor.options().clone();
    options.folding_strategy = FoldingStrategy::Indentation;
    editor.set_options(options);
    editor.refresh_folds();
    assert_ranges(&editor, &[r(1, 4), r(5, 6), r(7, 8)]);
}

#[test]
fn folding_off_has_no_ranges() {
    let mut editor = open_rust(REGIONS);
    let mut options = editor.options().clone();
    options.folding = false;
    editor.set_options(options);
    editor.refresh_folds();
    assert_ranges(&editor, &[]);
}

#[test]
fn create_and_remove_a_range_from_a_selection() {
    let mut editor = open(SEVEN);
    editor.set_selections(&[common::sel(2, 3, 4, 2)]);
    editor.create_fold_from_selection();
    assert_eq!(editor.selections(), [cur(2, 1)]);
    let manual = editor.fold_range_at(2).unwrap();
    assert_eq!(
        (manual.end, manual.collapsed, manual.source),
        (4, true, FoldSource::UserDefined)
    );
    assert_eq!(editor.hidden_ranges(), [(3, 4)]);
    // A user-defined range stays when the ranges are found again.
    editor.refresh_folds();
    assert_eq!(editor.fold_range_at(2).unwrap().end, 4);
    editor.remove_manual_folds();
    assert_eq!(editor.fold_range_at(2), None);
    editor.refresh_folds();
    assert_eq!(editor.fold_range_at(2).unwrap().end, 5);
}

#[test]
fn ranges_found_before_the_strategy_changed_are_dropped() {
    let mut editor = open_rust(REGIONS);
    editor.edit(&[Edit::new(Range::new(9, 2, 9, 2), "\n")]);
    while let Some(job) = editor.parse_job() {
        editor.parsed(job.run());
    }
    let job = editor.fold_job().expect("a job for the edit");
    let mut options = editor.options().clone();
    options.folding_strategy = FoldingStrategy::Indentation;
    editor.set_options(options);
    editor.folds_found(job.run());
    // The ranges by syntax are not taken, and those by indentation are found.
    assert!(editor.folds_stale());
    editor.refresh_folds();
    assert_ranges(&editor, &[r(1, 4), r(5, 6), r(7, 8)]);
}

#[test]
fn ranges_that_get_folded_when_found_move_the_cursors_out() {
    // `onHiddenRangesChanges` adjusts the selections whatever hid the lines.
    let options = EditorOptions {
        folding_imports_by_default: true,
        ..EditorOptions::default()
    };
    let mut editor = open_with(
        &["use a::b;", "use c::d;", "use e::f;", "fn g() {}"],
        options,
    );
    editor.set_language(Some(Language::Rust));
    editor.set_selections(&[cur(3, 2)]);
    while let Some(job) = editor.parse_job() {
        editor.parsed(job.run());
    }
    editor.refresh_folds();
    assert_eq!(editor.hidden_ranges(), [(2, 3)]);
    assert_eq!(editor.selections(), [cur(1, 10)]);
}

#[test]
fn cursor_undo_into_folded_lines_unfolds_them() {
    let mut editor = open(SEVEN);
    editor.set_selections(&[cur(4, 3)]);
    editor.move_cursors(Motion::Up, false);
    editor.move_cursors(Motion::Up, false);
    editor.toggle_folds_at(&[2]);
    assert_eq!(editor.hidden_ranges(), [(3, 5)]);
    editor.cursor_undo();
    assert_eq!(editor.selections(), [cur(3, 3)]);
    assert_eq!(editor.hidden_ranges(), []);
}

#[test]
fn a_selection_that_starts_in_a_folded_range_opens_it_when_found_again() {
    // `toSelectedLines` takes the first line of each selection, whichever way it was made.
    let mut editor = open(SEVEN);
    editor.toggle_folds_at(&[2]);
    editor.set_selections(&[common::sel(7, 2, 3, 1)]);
    assert_eq!(editor.hidden_ranges(), [(3, 5)]);
    editor.edit(&[Edit::new(Range::new(7, 2, 7, 2), " ")]);
    editor.refresh_folds();
    assert_eq!(editor.hidden_ranges(), []);
}

#[test]
fn down_from_the_last_row_stays_out_of_a_fold_at_the_end() {
    let mut editor = open(&["a", "b", "  c", "  d"]);
    editor.toggle_folds_at(&[2]);
    assert_eq!(editor.hidden_ranges(), [(3, 4)]);
    editor.set_selections(&[cur(2, 1)]);
    editor.move_cursors(Motion::Down, false);
    assert_eq!(editor.selections(), [cur(2, 2)]);
    assert_eq!(editor.hidden_ranges(), [(3, 4)]);
}

#[test]
fn edits_keep_where_a_range_came_from() {
    let mut editor = open(SEVEN);
    editor.toggle_folds_at(&[3]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 1), "// one\n")]);
    assert_eq!(
        editor.fold_range_at(4).unwrap().source,
        FoldSource::Provider
    );
    // So it is no manual range to remove.
    editor.remove_manual_folds_in(&[empty(4, 1)]);
    assert_eq!(editor.hidden_ranges(), [(5, 5)]);
}

#[test]
fn hidden_lines_are_not_highlighted() {
    let mut editor = open_rust(&["fn f() {", "    let a = 1;", "    let b = 2;", "}"]);
    editor.toggle_folds_at(&[1]);
    let colors = editor.shown_syntax_highlights(1..5);
    assert_eq!(colors.len(), 4);
    assert!(!colors[0].is_empty());
    assert!(colors[1].is_empty() && colors[2].is_empty());
}
