//! VS Code 1.150.0's `src/vs/editor/contrib/stickyScroll/test/browser/stickyScroll.test.ts` (MIT,
//! Copyright (c) Microsoft Corporation): which lines stick at a scroll position, with the outline
//! of the tests' symbols. Then where the scopes come from, and what sticks while they are found.

mod common;

use buffer::{Edit, Range};
use common::{open, open_with};
use editor::{
    Editor, EditorOptions, FoldRange, Scroll, ScrollSize, StickyCandidate, StickyElement,
    StickyModel, StickyRange, StickyScrollOptions,
};
use syntax::{Language, Symbol};

/// The line height of VS Code's test editor.
const LINE_HEIGHT: f64 = 19.0;

/// `outerHeight: 500`.
const VIEW_HEIGHT: f64 = 500.0;

const TEXT: [&str; 14] = [
    "function foo() {",
    "",
    "}",
    "/* comment related to TestClass",
    " end of the comment */",
    "@classDecorator",
    "class TestClass {",
    "// comment related to the function functionOfClass",
    "functionOfClass(){",
    "function function1(){",
    "}",
    "}}",
    "function bar() { function insideBar() {}",
    "}",
];

/// A symbol from its range and the line of its name.
fn symbol(start: usize, end: usize, name: usize, children: Vec<Symbol>) -> Symbol {
    Symbol {
        start,
        end,
        name,
        children,
        ..Symbol::default()
    }
}

/// `documentSymbolProviderForTestModel`.
fn symbols() -> Vec<Symbol> {
    vec![
        symbol(1, 3, 1, vec![]),
        symbol(
            4,
            12,
            7,
            vec![symbol(8, 12, 9, vec![symbol(10, 11, 10, vec![])])],
        ),
        symbol(13, 14, 13, vec![symbol(13, 13, 13, vec![])]),
    ]
}

/// `documentSymbolProviderForSecondTestModel`.
fn second_symbols() -> Vec<Symbol> {
    vec![symbol(
        1,
        5,
        1,
        vec![symbol(1, 4, 1, vec![symbol(2, 4, 2, vec![])])],
    )]
}

fn with_outline(lines: &[&str], symbols: &[Symbol]) -> Editor {
    let mut editor = open(lines);
    editor.set_sticky_scopes(StickyElement::from_outline(symbols));
    editor
}

fn candidate(start: usize, end: usize, top: f64) -> StickyCandidate {
    StickyCandidate {
        start,
        end,
        top,
        height: LINE_HEIGHT,
    }
}

/// The view at `top` pixels, 500 pixels high.
fn scrolled(editor: &Editor, top: f64) -> Scroll {
    let mut scroll = Scroll::default();
    scroll.set_size(ScrollSize {
        view_width: 800.0,
        view_height: VIEW_HEIGHT,
        content_width: 800.0,
        content_height: editor.view_row_count() as f64 * LINE_HEIGHT + VIEW_HEIGHT,
    });
    scroll.scroll_to(0.0, top);
    scroll
}

/// The lines that stick with the view at `top`.
fn stuck(editor: &Editor, top: f64) -> Vec<usize> {
    let scroll = scrolled(editor, top);
    editor
        .sticky_lines(&scroll, LINE_HEIGHT)
        .expect("scopes of the text as it is")
        .starts
}

/// "Testing the function getCandidateStickyLinesIntersecting".
#[test]
fn candidates_intersecting_a_range() {
    let editor = with_outline(&TEXT, &symbols());
    assert_eq!(
        editor.sticky_candidates(1, 4, LINE_HEIGHT),
        [candidate(1, 2, 0.0)]
    );
    let class_and_method = [candidate(7, 11, 0.0), candidate(9, 11, LINE_HEIGHT)];
    assert_eq!(
        editor.sticky_candidates(8, 10, LINE_HEIGHT),
        class_and_method
    );
    assert_eq!(
        editor.sticky_candidates(10, 13, LINE_HEIGHT),
        class_and_method
    );
}

/// "issue #157180: Render the correct line corresponding to the scope definition".
#[test]
fn issue_157180_the_line_of_the_scopes_name_sticks() {
    let editor = with_outline(&TEXT, &symbols());
    let at = |lines: f64| stuck(&editor, lines * LINE_HEIGHT + 1.0);
    assert_eq!(at(0.0), [1]);
    assert_eq!(at(1.0), [1]);
    assert_eq!(at(4.0), [] as [usize; 0]);
    assert_eq!(at(8.0), [7, 9]);
    assert_eq!(at(9.0), [7, 9]);
    assert_eq!(at(10.0), [7]);
}

/// "issue #156268 : Do not reveal sticky lines when they are in a folded region".
#[test]
fn issue_156268_no_sticky_lines_in_folded_lines() {
    let mut editor = with_outline(&TEXT, &symbols());
    // `setHiddenAreas`: line 2, and lines 10 to 11.
    let folded = |start, end| FoldRange {
        collapsed: true,
        ..FoldRange::new(start, end)
    };
    editor.set_fold_ranges(vec![folded(1, 2), folded(9, 11)]);
    assert!(editor.is_hidden(2) && editor.is_hidden(10) && editor.is_hidden(11));
    let at = |lines: f64| stuck(&editor, lines * LINE_HEIGHT + 1.0);
    assert_eq!(at(0.0), [1]);
    assert_eq!(at(1.0), [] as [usize; 0]);
    assert_eq!(at(6.0), [7, 9]);
    assert_eq!(at(7.0), [7]);
    assert_eq!(at(10.0), [] as [usize; 0]);
}

/// "issue #159271 : render the correct widget state when the child scope starts on the same line
/// as the parent scope".
#[test]
fn issue_159271_a_scope_on_its_parents_line_gives_way_to_its_children() {
    let lines = [
        "class TestClass { foo() {",
        "function bar(){",
        "",
        "}}",
        "}",
        "",
    ];
    let editor = with_outline(&lines, &second_symbols());
    let at = |lines: f64| stuck(&editor, lines * LINE_HEIGHT + 1.0);
    assert_eq!(at(0.0), [1, 2]);
    assert_eq!(at(1.0), [1, 2]);
    assert_eq!(at(2.0), [1]);
    assert_eq!(at(3.0), [1]);
    assert_eq!(at(4.0), [] as [usize; 0]);
}

/// `_fromFoldingRegions`: each range to the line after it, nested as the ranges are.
#[test]
fn scopes_of_foldable_ranges() {
    let ranges = [
        FoldRange::new(1, 6),
        FoldRange::new(2, 3),
        FoldRange::new(4, 5),
        FoldRange::new(8, 9),
    ];
    let scope = |start, end, children| StickyElement {
        range: Some(StickyRange { start, end }),
        children,
    };
    assert_eq!(
        StickyElement::from_folds(&ranges),
        StickyElement {
            range: None,
            children: vec![
                scope(1, 7, vec![scope(2, 4, vec![]), scope(4, 6, vec![])]),
                scope(8, 10, vec![]),
            ],
        }
    );
}

const RUST: [&str; 12] = [
    "impl Shape {",
    "    fn area(&self) -> f64 {",
    "        if self.round {",
    "            let r = self.size;",
    "            r * r",
    "        } else {",
    "            1.0",
    "        }",
    "    }",
    "}",
    "",
    "",
];

fn parsed(lines: &[&str], model: StickyModel, language: Option<Language>) -> Editor {
    let options = EditorOptions {
        sticky_scroll: StickyScrollOptions {
            default_model: model,
            ..StickyScrollOptions::default()
        },
        ..EditorOptions::default()
    };
    let mut editor = open_with(lines, options);
    editor.set_language(language);
    if let Some(job) = editor.parse_job() {
        editor.parsed(job.run());
    }
    editor.refresh_sticky();
    editor
}

fn starts(candidates: Vec<StickyCandidate>) -> Vec<usize> {
    candidates.iter().map(|candidate| candidate.start).collect()
}

/// The outline first: only the `impl` and the `fn` stick. With the foldable ranges, the `if`
/// does too. Without a grammar, the indentation gives the scopes.
#[test]
fn scopes_come_from_the_outline_then_the_folds_then_the_indentation() {
    let rust = Some(Language::Rust);
    let outline = parsed(&RUST, StickyModel::Outline, rust);
    assert_eq!(starts(outline.sticky_candidates(5, 5, LINE_HEIGHT)), [1, 2]);
    let folds = parsed(&RUST, StickyModel::FoldingProvider, rust);
    assert_eq!(
        starts(folds.sticky_candidates(5, 5, LINE_HEIGHT)),
        [1, 2, 3]
    );
    let indentation = parsed(&RUST, StickyModel::Indentation, rust);
    assert_eq!(
        starts(indentation.sticky_candidates(5, 5, LINE_HEIGHT)),
        [1, 2, 3]
    );
    let plain = parsed(&RUST, StickyModel::Outline, None);
    assert_eq!(
        starts(plain.sticky_candidates(5, 5, LINE_HEIGHT)),
        [1, 2, 3]
    );
    // A text without symbols falls back on its ranges.
    let json = parsed(&["{", "", "}"], StickyModel::Outline, Some(Language::Json));
    assert_eq!(starts(json.sticky_candidates(2, 2, LINE_HEIGHT)), [1]);
}

/// After an edit, what sticks stays until the scopes are found again.
#[test]
fn what_sticks_waits_for_the_scopes_of_the_edited_text() {
    let mut editor = parsed(&RUST, StickyModel::Outline, Some(Language::Rust));
    let scroll = scrolled(&editor, 3.0 * LINE_HEIGHT);
    assert!(editor.sticky_lines(&scroll, LINE_HEIGHT).is_some());
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 1), "\n")]);
    assert!(editor.sticky_stale());
    assert_eq!(editor.sticky_lines(&scroll, LINE_HEIGHT), None);
    if let Some(job) = editor.parse_job() {
        editor.parsed(job.run());
    }
    editor.refresh_sticky();
    assert!(!editor.sticky_stale());
    assert!(editor.sticky_lines(&scroll, LINE_HEIGHT).is_some());
}

/// The last line is pushed up by the end of its scope, and no more lines stick than a quarter
/// of the view or `maxLineCount`. Turned off, none does.
#[test]
fn the_last_line_is_pushed_up_and_the_lines_are_limited() {
    let mut editor = parsed(&RUST, StickyModel::FoldingProvider, Some(Language::Rust));
    // The `if` ends before line 6, whose top is 45 pixels down: its sticky line, the third, is
    // pushed up 12 pixels.
    let scroll = scrolled(&editor, 50.0);
    let lines = editor.sticky_lines(&scroll, LINE_HEIGHT).unwrap();
    assert_eq!(lines.starts, [1, 2, 3]);
    assert_eq!(lines.ends, [10, 9, 6]);
    assert_eq!(lines.last_line_offset, -12.0);
    let mut options = editor.options().clone();
    options.sticky_scroll.max_line_count = 2;
    editor.set_options(options.clone());
    editor.refresh_sticky();
    assert_eq!(
        editor.sticky_lines(&scroll, LINE_HEIGHT).unwrap().starts,
        [1, 2]
    );
    // A view of 4 lines has room for one.
    let mut small = scroll;
    small.set_size(ScrollSize {
        view_height: 4.0 * LINE_HEIGHT,
        ..scroll.size()
    });
    small.scroll_to(0.0, 4.0 * LINE_HEIGHT);
    assert_eq!(
        editor.sticky_lines(&small, LINE_HEIGHT).unwrap().starts,
        [1]
    );
    options.sticky_scroll.enabled = false;
    editor.set_options(options);
    assert_eq!(
        editor.sticky_lines(&scroll, LINE_HEIGHT).unwrap().starts,
        [] as [usize; 0]
    );
}

/// The indentation's scopes are measured in tabs: those of a job that started before the tab
/// size changed are found again.
#[test]
fn a_tab_size_change_during_a_job_finds_the_scopes_again() {
    let mut editor = parsed(&RUST, StickyModel::Indentation, None);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 1), "\n")]);
    let job = editor.sticky_job().expect("a job for the edited text");
    let mut options = editor.options().clone();
    options.detect_indentation = false;
    options.tab_size = 2;
    editor.set_options(options);
    editor.sticky_found(job.run());
    assert!(editor.sticky_stale());
    assert!(editor.sticky_job().is_some());
}
