use std::fs;
use std::path::Path;

use gpui::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};
use search::{FileResult, RangeLocation, TextRange, TextSearchMatch};

use super::*;
use crate::editor_view::EditorView;
use crate::search_view::run::tests::{found, setup, start, view};

/// A line of a file with matches: its index, its text, and the matches' columns from 0.
type MatchLine<'a> = (usize, &'a str, &'a [(usize, usize)]);

/// A file's result: each match a line with its ranges.
fn file(path: &str, lines: &[MatchLine]) -> FileResult {
    FileResult {
        path: PathBuf::from(path),
        matches: lines
            .iter()
            .map(|&(line, text, ranges)| TextSearchMatch {
                preview_text: text.to_owned(),
                ranges: ranges
                    .iter()
                    .map(|&(start, end)| RangeLocation {
                        source: TextRange::new(line, start, line, end),
                        preview: TextRange::new(0, start, 0, end),
                    })
                    .collect(),
            })
            .collect(),
        context: Vec::new(),
    }
}

#[test]
fn the_results_are_written_as_vs_code_writes_them() {
    let mut results = SearchResults::new(Some(PathBuf::from("/w")));
    results.add(file(
        "/w/src/b.rs",
        &[
            (0, "fn hello() {}", &[(3, 8)]),
            (11, "hello hello", &[(0, 5), (6, 11)]),
        ],
    ));
    results.add(file("/w/a.txt", &[(0, "hello world", &[(0, 5)])]));
    let serialized = serialize_results(
        &results,
        SearchSortOrder::Default,
        false,
        Some(Path::new("/w")),
    );
    let name = if cfg!(windows) {
        "src\\b.rs"
    } else {
        "src/b.rs"
    };
    assert_eq!(
        serialized.text,
        format!(
            "4 results - 2 files\n\na.txt:\n  1: hello world\n\n{name}:\n   1: fn hello() {{}}\n  12: hello hello\n"
        )
    );
    assert_eq!(
        serialized.match_ranges,
        [
            Range::new(4, 6, 4, 11),
            Range::new(7, 10, 7, 15),
            Range::new(8, 7, 8, 12),
            Range::new(8, 13, 8, 18),
        ]
    );
}

#[test]
fn no_results_and_a_cut_search_say_so() {
    let results = SearchResults::new(None);
    let empty = serialize_results(&results, SearchSortOrder::Default, false, None);
    assert_eq!(empty.text, "No Results\n");
    let mut one = SearchResults::new(None);
    one.add(file("/x/a.txt", &[(2, "hello", &[(0, 5)])]));
    let cut = serialize_results(&one, SearchSortOrder::Default, true, None);
    let label = file_label(Path::new("/x/a.txt"), None);
    assert_eq!(
        cut.text,
        format!(
            "1 result - 1 file\n{}\n\n{label}:\n  3: hello\n",
            crate::search_view::message::MAX_RESULTS_WARNING
        )
    );
}

#[test]
fn a_tab_is_named_after_its_query() {
    assert_eq!(editor_name(""), "Search");
    assert_eq!(editor_name("  hello "), "Search: hello");
    assert_eq!(editor_name("hello world"), "Search: hello world");
    assert_eq!(editor_name("hello world!"), "Search: hello wor...");
}

#[test]
fn a_line_of_the_results_goes_to_its_file() {
    let lines = [
        "2 results - 1 file",
        "",
        "src/b.rs:",
        "   1: fn hello() {}",
        "  12: \u{27ea} 20 characters skipped \u{27eb}hello",
        "",
    ];
    let at = |row, column| location_at(&lines, row, column);
    let location = |line, column| {
        Some(ResultLocation {
            label: "src/b.rs".to_owned(),
            line,
            column,
        })
    };
    // On the text: the same character in the file.
    assert_eq!(at(3, 9), location(0, 3));
    // On the line number: the line's start.
    assert_eq!(at(3, 2), location(0, 0));
    // Past an elision: what it skipped counts.
    let elided = "  12: \u{27ea} 20 characters skipped \u{27eb}"
        .chars()
        .count();
    assert_eq!(at(4, elided + 2), location(11, 22));
    // A file's name, the counts and the lines between files go nowhere.
    assert_eq!(at(2, 0), None);
    assert_eq!(at(0, 0), None);
    assert_eq!(at(5, 0), None);
}

/// The Search editor that is active, its inputs and its text.
fn active(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
) -> (Entity<SearchView>, Entity<EditorView>) {
    cx.update(|_, cx| {
        let shell = shell.read(cx);
        let doc = shell.active_doc().unwrap();
        (doc.search.as_ref().unwrap().view.clone(), doc.view.clone())
    })
}

fn text(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| view.read(cx).editor.buffer().text())
}

fn tab_name(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (String, bool) {
    cx.update(|_, cx| {
        let doc = shell.read(cx).active_doc().unwrap();
        (doc.name(), doc.is_dirty(cx))
    })
}

fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
    cx.run_until_parked();
}

/// Just right of a character's left edge in the editor's text: line and column from 1.
fn text_point(
    view: &Entity<EditorView>,
    line: usize,
    column: usize,
    cx: &mut VisualTestContext,
) -> Point<Pixels> {
    cx.update(|_, cx| {
        let view = view.read(cx);
        let area = view.text_area.unwrap();
        let font = view.font.as_ref().unwrap();
        point(
            area.left() + px((column - 1) as f32 * font.char_width + font.char_width / 4.0),
            area.top() + px((line - 1) as f32 * font.line_height + font.line_height / 2.0),
        )
    })
}

fn double_click(at: Point<Pixels>, cx: &mut VisualTestContext) {
    for clicks in [1, 2] {
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: clicks,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: clicks,
        });
    }
    cx.run_until_parked();
}

#[gpui::test]
fn alt_enter_opens_the_search_views_results_in_an_editor(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    cx.simulate_input("hello");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(found(&shell, cx), (3, 4));
    cx.simulate_keystrokes("alt-enter");
    cx.run_until_parked();
    let (inputs, editor) = active(&shell, cx);
    let name = if cfg!(windows) {
        "src\\b.rs"
    } else {
        "src/b.rs"
    };
    assert_eq!(
        text(&editor, cx),
        format!(
            "4 results - 3 files\n\na.txt:\n  1: hello world\n  2: hello again\n\nnotes.md:\n  1: Hello\n\n{name}:\n  1: fn hello() {{}}\n"
        )
    );
    // The query and toggles came along; an untitled Search editor is not unsaved.
    let query = cx.update(|_, cx| inputs.read(cx).query.read(cx).text());
    assert_eq!(query, "hello");
    assert_eq!(tab_name(&shell, cx), ("Search: hello".to_owned(), false));
    assert!(cx.debug_bounds("search-editor-widget").is_some());
}

#[gpui::test]
fn a_new_search_editor_searches_what_is_typed_in_it(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    run(&shell, "search.action.openNewEditor", cx);
    assert_eq!(tab_name(&shell, cx), ("Search".to_owned(), false));
    cx.simulate_input("again");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let (inputs, editor) = active(&shell, cx);
    assert_eq!(
        text(&editor, cx),
        "1 result - 1 file\n\na.txt:\n  2: hello again\n"
    );
    assert_eq!(tab_name(&shell, cx).0, "Search: again");
    // Alt+C goes to the Search editor's toggle, not the Search view's.
    cx.simulate_keystrokes("alt-c");
    cx.run_until_parked();
    assert!(cx.update(|_, cx| inputs.read(cx).match_case));
    assert!(!view(&shell, cx, |view, _| view.match_case));
}

#[gpui::test]
fn the_text_selected_in_the_editor_is_searched_in_a_new_search_editor(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    let path = setup.project.path().join("notes.md");
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let selection = buffer::Selection::new(Position::new(1, 1), Position::new(1, 6));
            shell.open_file_selecting(path, Some(selection), true, false, true, window, cx);
        })
    });
    cx.run_until_parked();
    run(&shell, "search.action.openNewEditor", cx);
    let (inputs, editor) = active(&shell, cx);
    let query = cx.update(|_, cx| inputs.read(cx).query.read(cx).text());
    assert_eq!(query, "Hello");
    assert!(text(&editor, cx).starts_with("4 results - 3 files"));
}

#[gpui::test]
fn a_double_click_on_a_result_opens_its_file_there(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    run(&shell, "search.action.openNewEditor", cx);
    cx.simulate_input("again");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let (_, editor) = active(&shell, cx);
    // `  2: hello again`: "again" from column 12.
    let at = text_point(&editor, 4, 13, cx);
    double_click(at, cx);
    let opened = cx.update(|_, cx| {
        let shell = shell.read(cx);
        let doc = shell.active_doc().unwrap();
        (doc.path.clone(), doc.view.read(cx).editor.primary())
    });
    assert_eq!(opened.0, Some(setup.project.path().join("a.txt")));
    assert_eq!(opened.1.range().start, Position::new(2, 8));
}

#[gpui::test]
fn f12_opens_the_result_under_the_cursor(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    run(&shell, "search.action.openNewEditor", cx);
    cx.simulate_input("fn");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let (_, editor) = active(&shell, cx);
    // Escape in the text goes back to the query; the cursor goes on the match's line.
    cx.update(|window, cx| {
        editor.update(cx, |view, cx| {
            let at = Position::new(4, 3);
            view.editor
                .set_selections(&[buffer::Selection::new(at, at)]);
            window.focus(&view.focus, cx);
        })
    });
    cx.simulate_keystrokes("f12");
    cx.run_until_parked();
    let opened = cx.update(|_, cx| {
        let shell = shell.read(cx);
        let doc = shell.active_doc().unwrap();
        (doc.path.clone(), doc.view.read(cx).editor.primary())
    });
    assert_eq!(
        opened.0,
        Some(setup.project.path().join("src").join("b.rs"))
    );
    assert_eq!(opened.1.range().start, Position::new(1, 1));
}

#[gpui::test]
fn ctrl_shift_r_searches_again_and_escape_goes_to_the_query(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    run(&shell, "search.action.openNewEditor", cx);
    cx.simulate_input("again");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    fs::write(setup.project.path().join("notes.md"), "again\n").unwrap();
    let (inputs, editor) = active(&shell, cx);
    cx.update(|window, cx| editor.update(cx, |view, cx| window.focus(&view.focus, cx)));
    cx.simulate_keystrokes("ctrl-shift-r");
    cx.run_until_parked();
    assert!(text(&editor, cx).starts_with("2 results - 2 files"));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let focused = cx.update(|window, cx| inputs.read(cx).query.read(cx).is_focused(window));
    assert!(focused);
}

#[gpui::test]
fn the_matches_are_marked_until_the_text_is_edited(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    run(&shell, "search.action.openNewEditor", cx);
    cx.simulate_input("again");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let (_, editor) = active(&shell, cx);
    let marked =
        |cx: &mut VisualTestContext| cx.update(|_, cx| editor.read(cx).search_matches_shown());
    assert_eq!(marked(cx), [Range::new(4, 12, 4, 17)]);
    cx.update(|window, cx| editor.update(cx, |view, cx| window.focus(&view.focus, cx)));
    cx.simulate_input("x");
    cx.run_until_parked();
    assert!(marked(cx).is_empty());
    // An edit makes it unsaved.
    assert!(tab_name(&shell, cx).1);
}
