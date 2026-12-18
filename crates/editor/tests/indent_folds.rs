//! VS Code 1.150.0's `src/vs/editor/contrib/folding/test/browser/indentRangeProvider.test.ts`
//! (MIT, Copyright (c) Microsoft Corporation): folding by indentation and region markers.

use buffer::{Eol, TextBuffer};
use editor::{FoldMarkers, FoldRegions, indent_ranges};
use regress::Regex;

/// First line, last line and the index of the parent range, -1 for none.
type Expected = (usize, usize, isize);

fn r(start: usize, end: usize, parent: isize) -> Expected {
    (start, end, parent)
}

/// `#region` and `#endregion`, as the tests use.
fn markers() -> FoldMarkers {
    FoldMarkers {
        start: Regex::new(r"^\s*#region\b").unwrap(),
        end: Regex::new(r"^\s*#endregion\b").unwrap(),
    }
}

#[track_caller]
fn assert_ranges(
    lines: &[&str],
    expected: &[Expected],
    off_side: bool,
    markers: Option<&FoldMarkers>,
) {
    let buffer = TextBuffer::new(&lines.join("\n"), Eol::Lf);
    let regions = FoldRegions::new(indent_ranges(&buffer, 4, off_side, markers, 5000));
    let actual: Vec<Expected> = (0..regions.len())
        .map(|index| {
            let range = regions.get(index);
            let parent = regions.parent(index).map_or(-1, |parent| parent as isize);
            (range.start, range.end, parent)
        })
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn fold_one_level() {
    // Fold one level
    assert_ranges(&["A", "  A", "  A", "  A"], &[r(1, 4, -1)], true, None);
    assert_ranges(&["A", "  A", "  A", "  A"], &[r(1, 4, -1)], false, None);
}

#[test]
fn fold_two_levels() {
    // Fold two levels
    assert_ranges(
        &["A", "  A", "  A", "    A", "    A"],
        &[r(1, 5, -1), r(3, 5, 0)],
        true,
        None,
    );
    assert_ranges(
        &["A", "  A", "  A", "    A", "    A"],
        &[r(1, 5, -1), r(3, 5, 0)],
        false,
        None,
    );
}

#[test]
fn fold_three_levels() {
    // Fold three levels
    assert_ranges(
        &["A", "  A", "    A", "      A", "A"],
        &[r(1, 4, -1), r(2, 4, 0), r(3, 4, 1)],
        true,
        None,
    );
    assert_ranges(
        &["A", "  A", "    A", "      A", "A"],
        &[r(1, 4, -1), r(2, 4, 0), r(3, 4, 1)],
        false,
        None,
    );
}

#[test]
fn fold_decreasing_indent() {
    // Fold decreasing indent
    assert_ranges(&["    A", "  A", "A"], &[], true, None);
    assert_ranges(&["    A", "  A", "A"], &[], false, None);
}

#[test]
fn fold_java() {
    // Fold Java
    assert_ranges(
        &[
            "class A {",
            "  void foo() {",
            "    console.log();",
            "    console.log();",
            "  }",
            "",
            "  void bar() {",
            "    console.log();",
            "  }",
            "}",
            "interface B {",
            "  void bar();",
            "}",
        ],
        &[r(1, 9, -1), r(2, 4, 0), r(7, 8, 0), r(11, 12, -1)],
        false,
        None,
    );
}

#[test]
fn fold_javadoc() {
    // Fold Javadoc
    assert_ranges(
        &[
            "/**",
            " * Comment",
            " */",
            "class A {",
            "  void foo() {",
            "  }",
            "}",
        ],
        &[r(1, 3, -1), r(4, 6, -1)],
        false,
        None,
    );
}

#[test]
fn fold_whitespace_java() {
    // Fold Whitespace Java
    assert_ranges(
        &[
            "class A {",
            "",
            "  void foo() {",
            "     ",
            "     return 0;",
            "  }",
            "      ",
            "}",
        ],
        &[r(1, 7, -1), r(3, 5, 0)],
        false,
        None,
    );
}

#[test]
fn fold_whitespace_python() {
    // Fold Whitespace Python
    assert_ranges(
        &[
            "def a:",
            "  pass",
            "   ",
            "  def b:",
            "    pass",
            "  ",
            "      ",
            "def c: # since there was a deintent here",
        ],
        &[r(1, 5, -1), r(4, 5, 0)],
        true,
        None,
    );
}

#[test]
fn fold_tabs() {
    // Fold Tabs
    assert_ranges(
        &[
            "class A {",
            "\t\t",
            "\tvoid foo() {",
            "\t \t//hello",
            "\t    return 0;",
            "  \t}",
            "      ",
            "}",
        ],
        &[r(1, 7, -1), r(3, 5, 0)],
        false,
        None,
    );
}

#[test]
fn inside_region_indented() {
    // Inside region, indented
    assert_ranges(
        &[
            "class A {",
            "  #region",
            "  void foo() {",
            "     ",
            "     return 0;",
            "  }",
            "  #endregion",
            "}",
        ],
        &[r(1, 7, -1), r(2, 7, 0), r(3, 5, 1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn inside_region_not_indented() {
    // Inside region, not indented
    assert_ranges(
        &[
            "var x;",
            "#region",
            "void foo() {",
            "     ",
            "     return 0;",
            "  }",
            "#endregion",
            "",
        ],
        &[r(2, 7, -1), r(3, 6, 0)],
        false,
        Some(&markers()),
    );
}

#[test]
fn empty_regions() {
    // Empty Regions
    assert_ranges(
        &[
            "var x;",
            "#region",
            "#endregion",
            "#region",
            "",
            "#endregion",
            "var y;",
        ],
        &[r(2, 3, -1), r(4, 6, -1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn nested_regions() {
    // Nested Regions
    assert_ranges(
        &[
            "var x;",
            "#region",
            "#region",
            "",
            "#endregion",
            "#endregion",
            "var y;",
        ],
        &[r(2, 6, -1), r(3, 5, 0)],
        false,
        Some(&markers()),
    );
}

#[test]
fn nested_regions_2() {
    // Nested Regions 2
    assert_ranges(
        &[
            "class A {",
            "  #region",
            "",
            "  #region",
            "",
            "  #endregion",
            "  // comment",
            "  #endregion",
            "}",
        ],
        &[r(1, 8, -1), r(2, 8, 0), r(4, 6, 1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn incomplete_regions() {
    // Incomplete Regions
    assert_ranges(
        &["class A {", "#region", "  // comment", "}"],
        &[r(2, 3, -1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn incomplete_regions_2() {
    // Incomplete Regions 2
    assert_ranges(
        &[
            "",
            "#region",
            "#region",
            "#region",
            "  // comment",
            "#endregion",
            "#endregion",
            " // hello",
        ],
        &[r(3, 7, -1), r(4, 6, 0)],
        false,
        Some(&markers()),
    );
}

#[test]
fn indented_region_before() {
    // Indented region before
    assert_ranges(
        &[
            "if (x)",
            "  return;",
            "",
            "#region",
            "  // comment",
            "#endregion",
        ],
        &[r(1, 3, -1), r(4, 6, -1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn indented_region_before_2() {
    // Indented region before 2
    assert_ranges(
        &[
            "if (x)",
            "  log();",
            "",
            "    #region",
            "      // comment",
            "    #endregion",
        ],
        &[r(1, 6, -1), r(2, 6, 0), r(4, 6, 1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn indented_region_in_between() {
    // Indented region in-between
    assert_ranges(
        &[
            "#region",
            "  // comment",
            "  if (x)",
            "    return;",
            "",
            "#endregion",
        ],
        &[r(1, 6, -1), r(3, 5, 0)],
        false,
        Some(&markers()),
    );
}

#[test]
fn indented_region_after() {
    // Indented region after
    assert_ranges(
        &[
            "#region",
            "  // comment",
            "",
            "#endregion",
            "  if (x)",
            "    return;",
        ],
        &[r(1, 4, -1), r(5, 6, -1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn with_off_side() {
    // With off-side
    assert_ranges(
        &["#region", "  ", "", "#endregion", ""],
        &[r(1, 4, -1)],
        true,
        Some(&markers()),
    );
}

#[test]
fn nested_with_off_side() {
    // Nested with off-side
    assert_ranges(
        &[
            "#region",
            "  ",
            "#region",
            "",
            "#endregion",
            "",
            "#endregion",
            "",
        ],
        &[r(1, 7, -1), r(3, 5, 0)],
        true,
        Some(&markers()),
    );
}

#[test]
fn issue_35981() {
    // Issue 35981
    assert_ranges(
        &[
            "function thisFoldsToEndOfPage() {",
            "  const variable = []",
            "    // #region",
            "    .reduce((a, b) => a,[]);",
            "}",
            "",
            "function thisFoldsProperly() {",
            "  const foo = \"bar\"",
            "}",
        ],
        &[r(1, 4, -1), r(2, 4, 0), r(7, 8, -1)],
        false,
        Some(&markers()),
    );
}

#[test]
fn misspelled_markers() {
    // Misspelled Markers
    assert_ranges(
        &[
            "#Region",
            "#endregion",
            "#regionsandmore",
            "#endregion",
            "#region",
            "#end region",
            "#region",
            "#endregionff",
        ],
        &[],
        true,
        Some(&markers()),
    );
}

#[test]
fn issue_79359() {
    // Issue 79359
    assert_ranges(
        &[
            "#region",
            "",
            "class A",
            "  foo",
            "",
            "class A",
            "  foo",
            "",
            "#endregion",
        ],
        &[r(1, 9, -1), r(3, 4, 0), r(6, 7, 0)],
        true,
        Some(&markers()),
    );
}
