//! VS Code 1.150.0's `src/vs/editor/contrib/folding/test/browser/foldingRanges.test.ts` (MIT,
//! Copyright (c) Microsoft Corporation): finding ranges, and merging the ranges found with those
//! that were folded.

use buffer::{Eol, TextBuffer};
use editor::{FoldKind, FoldMarkers, FoldRange, FoldRegions, FoldSource, indent_ranges};
use regress::Regex;

fn markers() -> FoldMarkers {
    FoldMarkers {
        start: Regex::new("^#region$").unwrap(),
        end: Regex::new("^#endregion$").unwrap(),
    }
}

fn regions_of(lines: &[&str]) -> FoldRegions {
    let buffer = TextBuffer::new(&lines.join("\n"), Eol::Lf);
    FoldRegions::new(indent_ranges(&buffer, 4, false, Some(&markers()), 5000))
}

fn fold_range(
    start: usize,
    end: usize,
    collapsed: bool,
    source: FoldSource,
    kind: Option<&'static str>,
) -> FoldRange {
    FoldRange {
        start,
        end,
        kind: kind.map(FoldKind),
        collapsed,
        source,
    }
}

fn provider(start: usize, end: usize, collapsed: bool, kind: &'static str) -> FoldRange {
    fold_range(start, end, collapsed, FoldSource::Provider, Some(kind))
}

#[test]
fn max_folding_regions() {
    // test max folding regions
    let mut lines = Vec::new();
    for _ in 0..5000 {
        lines.push("#region");
        lines.push("#endregion");
    }
    assert_eq!(regions_of(&lines).len(), 5000);
}

#[test]
fn find_range() {
    // findRange
    let regions = regions_of(&[
        "#region",
        "#endregion",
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
    ]);
    let expected = [
        Some(0),
        Some(0),
        Some(1),
        Some(2),
        Some(3),
        Some(3),
        Some(2),
        Some(2),
        Some(4),
        Some(4),
        Some(2),
        Some(1),
        None,
    ];
    for (line, expected) in (1..).zip(expected) {
        assert_eq!(regions.find_range(line), expected, "{line}");
    }
}

#[test]
fn set_collapsed() {
    // setCollapsed
    let mut lines = vec!["#region"; 500];
    lines.extend(vec!["#endregion"; 500]);
    let mut regions = regions_of(&lines);
    assert_eq!(regions.len(), 500);
    for index in 0..500 {
        regions.set_collapsed(index, index % 3 == 0);
    }
    for index in 0..500 {
        assert_eq!(regions.get(index).collapsed, index % 3 == 0, "{index}");
    }
}

#[test]
fn sanitize_and_merge_1() {
    // sanitizeAndMerge1
    let a = [
        fold_range(0, 100, false, FoldSource::Provider, None), // invalid, should be removed
        provider(1, 100, false, "A"),                          // valid
        provider(1, 100, false, "Z"),                          // invalid, duplicate start
        fold_range(10, 10, false, FoldSource::Provider, None), // invalid, should be removed
        provider(20, 80, false, "C1"),                         // valid inside 'B'
        provider(22, 80, true, "D1"),                          // valid inside 'C1'
        fold_range(90, 101, false, FoldSource::Provider, None), // invalid, should be removed
    ];
    let b = [
        fold_range(20, 80, true, FoldSource::Provider, None), // should merge with C1
        fold_range(18, 80, true, FoldSource::Provider, None), // invalid, out of order
        provider(21, 81, true, "Z"),                          // invalid, overlapping
        provider(22, 80, true, "D2"),                         // should merge with D1
    ];
    let result = FoldRegions::sanitize_and_merge(&a, &b, 100, &[]);
    assert_eq!(
        result,
        [
            provider(1, 100, false, "A"),
            provider(20, 80, true, "C1"),
            provider(22, 80, true, "D1"),
        ]
    );
}

#[test]
fn sanitize_and_merge_2() {
    // sanitizeAndMerge2
    let user = |start, end, kind| fold_range(start, end, true, FoldSource::UserDefined, Some(kind));
    let a = [
        provider(1, 100, false, "a1"), // valid
        provider(2, 100, false, "a2"), // valid
        provider(3, 19, false, "a3"),  // valid
        provider(20, 71, false, "a4"), // overlaps b3
        provider(21, 29, false, "a5"), // valid
        provider(81, 91, false, "a6"), // overlaps b4
    ];
    let b = [
        provider(30, 39, true, "b1"), // valid, will be recovered
        user(40, 49, "b2"),           // valid
        user(50, 100, "b3"),          // overlaps a4
        user(80, 90, "b4"),           // overlaps a6
        user(92, 100, "b5"),          // valid
    ];
    let result = FoldRegions::sanitize_and_merge(&a, &b, 100, &[]);
    assert_eq!(
        result,
        [
            provider(1, 100, false, "a1"),
            provider(2, 100, false, "a2"),
            provider(3, 19, false, "a3"),
            provider(21, 29, false, "a5"),
            fold_range(30, 39, true, FoldSource::Recovered, Some("b1")),
            user(40, 49, "b2"),
            user(50, 100, "b3"),
            user(80, 90, "b4"),
            user(92, 100, "b5"),
        ]
    );
}

#[test]
fn sanitize_and_merge_3() {
    // sanitizeAndMerge3
    let recovered =
        |start, end, kind| fold_range(start, end, true, FoldSource::Recovered, Some(kind));
    let a = [
        provider(1, 100, false, "a1"), // valid
        provider(10, 29, false, "a2"), // matches manual hidden
        recovered(35, 39, "a3"),       // valid
    ];
    let b = [
        recovered(10, 29, "b1"),      // matches a
        provider(20, 28, true, "b2"), // should remain
        recovered(30, 39, "b3"),      // should remain
    ];
    let result = FoldRegions::sanitize_and_merge(&a, &b, 100, &[]);
    assert_eq!(
        result,
        [
            provider(1, 100, false, "a1"),
            provider(10, 29, true, "a2"),
            recovered(20, 28, "b2"),
            recovered(30, 39, "b3"),
            recovered(35, 39, "a3"),
        ]
    );
}

#[test]
fn sanitize_and_merge_4() {
    // sanitizeAndMerge4
    let a = [provider(1, 100, false, "a1")];
    let b = [
        provider(20, 28, true, "b1"), // hidden
        provider(30, 38, true, "b2"), // hidden
    ];
    let result = FoldRegions::sanitize_and_merge(&a, &b, 100, &[]);
    assert_eq!(
        result,
        [
            provider(1, 100, false, "a1"),
            fold_range(20, 28, true, FoldSource::Recovered, Some("b1")),
            fold_range(30, 38, true, FoldSource::Recovered, Some("b2")),
        ]
    );
}
