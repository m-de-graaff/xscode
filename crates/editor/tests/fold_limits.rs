//! VS Code 1.150.0's `src/vs/editor/contrib/folding/test/browser/indentFold.test.ts` and
//! `syntaxFold.test.ts` (MIT, Copyright (c) Microsoft Corporation): at most
//! `editor.foldingMaximumRegions` ranges, the deepest left out first. VS Code also reports that
//! ranges were left out; that message is not here.

use buffer::{Eol, TextBuffer};
use editor::{RawFold, indent_ranges, sanitize_ranges};

type Range = (usize, usize);

#[test]
fn limit_by_indent() {
    let lines = [
        "A",
        "  A",
        "  A",
        "    A",
        "      A",
        "    A",
        "      A",
        "      A",
        "         A",
        "      A",
        "         A",
        "  A",
        "              A",
        "                 A",
        "A",
        "  A",
    ];
    let [r1, r2, r3, r4, r5, r6, r7, r8, r9] = [
        (1, 14),
        (3, 11),
        (4, 5),
        (6, 11),
        (8, 9),
        (10, 11),
        (12, 14),
        (13, 14),
        (15, 16),
    ];
    let buffer = TextBuffer::new(&lines.join("\n"), Eol::Lf);
    let assert_limit = |limit: usize, expected: &[Range]| {
        let ranges = indent_ranges(&buffer, 4, true, None, limit);
        let actual: Vec<Range> = ranges.iter().map(|r| (r.start, r.end)).collect();
        assert_eq!(actual, expected, "{limit}");
    };
    assert_limit(1000, &[r1, r2, r3, r4, r5, r6, r7, r8, r9]);
    assert_limit(9, &[r1, r2, r3, r4, r5, r6, r7, r8, r9]);
    assert_limit(8, &[r1, r2, r3, r4, r5, r6, r7, r9]);
    assert_limit(7, &[r1, r2, r3, r4, r5, r7, r9]);
    assert_limit(6, &[r1, r2, r3, r4, r7, r9]);
    assert_limit(5, &[r1, r2, r3, r7, r9]);
    assert_limit(4, &[r1, r2, r7, r9]);
    assert_limit(3, &[r1, r2, r9]);
    assert_limit(2, &[r1, r9]);
    assert_limit(1, &[r1]);
    assert_limit(0, &[]);
}

#[test]
fn limit_by_nesting_level() {
    let [r1, r2, r3, r4, r5, r6, r7, r8, r9] = [
        (1, 20),
        (3, 19),
        (4, 5),
        (7, 18),
        (9, 10),
        (12, 17),
        (13, 16),
        (14, 15),
        (22, 23),
    ];
    let all = [r1, r2, r3, r4, r5, r6, r7, r8, r9];
    let assert_limit = |limit: usize, expected: &[Range]| {
        let mut raw: Vec<RawFold> = all
            .iter()
            .map(|&(start, end)| RawFold {
                start,
                end,
                kind: None,
            })
            .collect();
        let ranges = sanitize_ranges(&mut raw, limit);
        let actual: Vec<Range> = ranges.iter().map(|r| (r.start, r.end)).collect();
        assert_eq!(actual, expected, "{limit}");
    };
    assert_limit(1000, &all);
    assert_limit(9, &all);
    assert_limit(8, &[r1, r2, r3, r4, r5, r6, r7, r9]);
    assert_limit(7, &[r1, r2, r3, r4, r5, r6, r9]);
    assert_limit(6, &[r1, r2, r3, r4, r5, r9]);
    assert_limit(5, &[r1, r2, r3, r4, r9]);
    assert_limit(4, &[r1, r2, r3, r9]);
    assert_limit(3, &[r1, r2, r9]);
    assert_limit(2, &[r1, r9]);
    assert_limit(1, &[r1]);
    assert_limit(0, &[]);
}
