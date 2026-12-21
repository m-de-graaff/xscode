//! Tests for `%` in quick access.

use std::fs;
use std::path::Path;

use gpui::{Entity, TestAppContext, VisualTestContext};
use search::{FileResult, RangeLocation, TextSearchMatch};
use settings::SearchSortOrder;

use super::*;
use crate::quick_pick::{QuickEvent, QuickPick};
use crate::search_view::run::tests::{found, setup, start, view};

/// A file with `hello` at the start of each of `lines` lines.
fn file(path: &str, lines: usize) -> FileResult {
    FileResult {
        path: PathBuf::from(path),
        matches: (0..lines)
            .map(|line| TextSearchMatch {
                preview_text: "    hello there".to_owned(),
                ranges: vec![RangeLocation {
                    source: TextRange::new(line, 4, line, 9),
                    preview: TextRange::new(0, 4, 0, 9),
                }],
            })
            .collect(),
        context: Vec::new(),
    }
}

#[test]
fn at_most_thirty_files_of_ten_matches_show() {
    let mut results = SearchResults::new(Some(PathBuf::from("/w")));
    for n in 0..31 {
        results.add(file(&format!("/w/f{n:02}.txt"), 1));
    }
    results.add(file("/w/src/z.rs", 11));
    let rows = text_rows(
        &results,
        SearchSortOrder::Default,
        Some(Path::new("/w/src/z.rs")),
    );
    // The active editor's file first, with ten of its matches and More.
    let (header, kind) = &rows[0];
    assert!(header.header);
    assert_eq!(
        (header.label.as_str(), header.description.as_deref()),
        ("z.rs", Some("src"))
    );
    assert_eq!(*kind, TextRow::File(PathBuf::from("/w/src/z.rs")));
    assert_eq!(
        rows[10].1,
        TextRow::Match(PathBuf::from("/w/src/z.rs"), TextRange::new(9, 4, 9, 9))
    );
    assert_eq!(rows[11].0.label, "More");
    assert_eq!(rows[11].1, TextRow::More);
    // 29 more files, then See More Files.
    let headers = rows.iter().filter(|(item, _)| item.header).count();
    assert_eq!(headers, MAX_FILES_SHOWN);
    let (last, kind) = rows.last().unwrap();
    assert_eq!(
        (last.label.as_str(), kind),
        ("See More Files", &TextRow::More)
    );
    // The line trimmed, the match highlighted.
    let (row, _) = &rows[1];
    assert_eq!(row.label, "hello there");
    assert_eq!(row.highlights, vec![std::ops::Range { start: 0, end: 5 }]);
}

fn pick(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Entity<QuickPick> {
    cx.update(|_, cx| shell.read(cx).quick_input.as_ref().unwrap().pick.clone())
}

fn labels(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    let pick = pick(shell, cx);
    cx.update(|_, cx| {
        let pick = pick.read(cx);
        pick.shown_labels().into_iter().map(str::to_owned).collect()
    })
}

fn type_in_quick_access(shell: &Entity<Shell>, value: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.quick_access(value, window, cx)));
    cx.run_until_parked();
}

/// The active editor's file and its selection, from 1.
fn selected(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
) -> (String, (usize, usize, usize, usize)) {
    cx.update(|_, cx| {
        let doc = shell.read(cx).active_doc().unwrap();
        let name = doc
            .path
            .as_ref()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let range = doc.view.read(cx).editor.primary().range();
        (
            name,
            (
                range.start.line,
                range.start.column,
                range.end.line,
                range.end.column,
            ),
        )
    })
}

#[gpui::test]
fn percent_searches_the_files_and_enter_opens_a_match(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    type_in_quick_access(&shell, "%", cx);
    assert_eq!(
        labels(&shell, cx),
        ["Enter a term to search for across your files."]
    );
    cx.simulate_input("again");
    cx.run_until_parked();
    assert_eq!(labels(&shell, cx), ["a.txt", "hello again"]);
    // The keyboard passes over the file's header to its match.
    let pick = pick(&shell, cx);
    assert_eq!(cx.update(|_, cx| pick.read(cx).active_item()), Some(1));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.update(|_, cx| shell.read(cx).quick_input.is_none()));
    assert_eq!(selected(&shell, cx), ("a.txt".to_owned(), (2, 7, 2, 12)));
}

#[gpui::test]
fn the_arrows_skip_the_headers(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    type_in_quick_access(&shell, "%hello", cx);
    let shown = labels(&shell, cx);
    assert_eq!(shown.len(), 7, "{shown:?}");
    let pick = pick(&shell, cx);
    let active = |cx: &mut VisualTestContext| cx.update(|_, cx| pick.read(cx).active_item());
    let headers: Vec<usize> = cx.update(|_, cx| {
        let pick = pick.read(cx);
        (0..pick.items().len())
            .filter(|&i| pick.items()[i].header)
            .collect()
    });
    assert_eq!(headers.len(), 3);
    for _ in 0..8 {
        cx.simulate_keystrokes("down");
        let row = active(cx).unwrap();
        assert!(!headers.contains(&row), "{row} is a header");
    }
    cx.simulate_keystrokes("up up up");
    assert!(!headers.contains(&active(cx).unwrap()));
}

#[gpui::test]
fn nothing_found_says_so(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    type_in_quick_access(&shell, "%nowhere", cx);
    assert_eq!(labels(&shell, cx), ["No matching results"]);
}

#[gpui::test]
fn the_buttons_open_the_file_or_move_to_the_search_view(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    type_in_quick_access(&shell, "%again", cx);
    let pick = pick(&shell, cx);
    // The header's Open File.
    cx.update(|_, cx| pick.update(cx, |_, cx| cx.emit(QuickEvent::Button(0, 0))));
    cx.run_until_parked();
    assert_eq!(selected(&shell, cx), ("a.txt".to_owned(), (1, 1, 1, 1)));
    // A match's Open in Search View: the view searches for the text.
    type_in_quick_access(&shell, "%hello", cx);
    let pick = self::pick(&shell, cx);
    cx.update(|_, cx| pick.update(cx, |_, cx| cx.emit(QuickEvent::Button(1, 0))));
    cx.run_until_parked();
    assert!(cx.update(|_, cx| shell.read(cx).quick_input.is_none()));
    let query = view(&shell, cx, |view, cx| view.query.read(cx).text());
    assert_eq!(query, "hello");
    assert_eq!(found(&shell, cx), (3, 4));
}

#[gpui::test]
fn quick_search_starts_with_the_selected_text_and_help_lists_it(cx: &mut TestAppContext) {
    let setup = setup();
    fs::write(setup.project.path().join("c.txt"), "world\n").unwrap();
    let (shell, cx) = start(cx, &setup);
    let path = setup.project.path().join("c.txt");
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open(path, window, cx)));
    cx.run_until_parked();
    cx.simulate_keystrokes("shift-end");
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.quick_text_search(window, cx)));
    cx.run_until_parked();
    let pick = pick(&shell, cx);
    assert_eq!(cx.update(|_, cx| pick.read(cx).text(cx)), "%world");
    assert_eq!(
        labels(&shell, cx),
        ["c.txt", "world", "a.txt", "hello world"]
    );
    type_in_quick_access(&shell, "?", cx);
    let help = labels(&shell, cx);
    assert!(help.iter().any(|label| label == "%"), "{help:?}");
}

#[gpui::test]
fn a_match_in_an_untitled_file_shows_its_editor(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.run("workbench.action.files.newUntitledFile", window, cx)
        })
    });
    cx.run_until_parked();
    cx.simulate_input("say hello");
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.run("workbench.action.files.newUntitledFile", window, cx)
        })
    });
    cx.run_until_parked();
    type_in_quick_access(&shell, "%say", cx);
    assert_eq!(labels(&shell, cx), ["Untitled-1", "say hello"]);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let shown = cx.update(|_, cx| {
        let doc = shell.read(cx).active_doc().unwrap();
        let range = doc.view.read(cx).editor.primary().range();
        (
            doc.path.clone(),
            doc.untitled.clone(),
            range.start.column,
            range.end.column,
        )
    });
    assert_eq!(shown, (None, "Untitled-1".to_owned(), 1, 4));
}
