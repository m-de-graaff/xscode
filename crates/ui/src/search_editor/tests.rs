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
        // With `defaultNumberOfContextLines` 1, the line before the match.
        "1 result - 1 file\n\na.txt:\n  1  hello world\n  2: hello again\n"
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
    // `  2: hello again`, under its context line: "again" from column 12.
    let at = text_point(&editor, 5, 13, cx);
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
    assert_eq!(marked(cx), [Range::new(5, 12, 5, 17)]);
    cx.update(|window, cx| editor.update(cx, |view, cx| window.focus(&view.focus, cx)));
    cx.simulate_input("x");
    cx.run_until_parked();
    assert!(marked(cx).is_empty());
    // An edit makes it unsaved.
    assert!(tab_name(&shell, cx).1);
}

#[test]
fn context_lines_go_around_the_matches_as_vs_code_writes_them() {
    let mut results = SearchResults::new(Some(PathBuf::from("/w")));
    let mut found = file(
        "/w/a.txt",
        &[(2, "three", &[(0, 5)]), (9, "ten", &[(0, 3)])],
    );
    found.context = [(1, "two"), (3, "four"), (8, "nine"), (10, "eleven")]
        .into_iter()
        .map(|(line, text)| search::ContextLine {
            line,
            text: text.to_owned(),
        })
        .collect();
    results.add(found);
    let serialized = serialize_results(
        &results,
        SearchSortOrder::Default,
        false,
        Some(Path::new("/w")),
    );
    assert_eq!(
        serialized.text,
        "2 results - 1 file\n\na.txt:\n   2  two\n   3: three\n   4  four\n\n   9  nine\n  10: ten\n  11  eleven\n"
    );
    assert_eq!(
        serialized.match_ranges,
        [Range::new(5, 7, 5, 12), Range::new(9, 7, 9, 10)]
    );
}

#[test]
fn the_settings_are_written_at_the_top_of_the_file() {
    let config = SearchConfig {
        query: "a\\b\nc".to_owned(),
        files_to_include: "src".to_owned(),
        is_regex: true,
        is_case_sensitive: true,
        only_open_editors: true,
        context_lines: 2,
        ..SearchConfig::default()
    };
    let header = serialize_config(&config);
    assert_eq!(
        header,
        "# Query: a\\\\b\\nc\n# Flags: CaseSensitive RegExp OpenEditors\n# Including: src\n# ContextLines: 2\n"
    );
    let lines: Vec<&str> = header.split('\n').collect();
    let parsed = parse_config(&lines).unwrap();
    assert_eq!(
        parsed,
        SearchConfig {
            show_includes_excludes: true,
            ..config
        }
    );
    // Without a flag that needs it, `OpenEditors` is not written.
    let plain = SearchConfig {
        only_open_editors: true,
        ..SearchConfig::default()
    };
    assert_eq!(serialize_config(&plain), "# Query: \n");
    assert!(parse_config(&["# Query: a\\b"]).is_err());
}

#[test]
fn a_saved_search_is_its_settings_then_its_results() {
    let text = "# Query: hello\r\n# Flags: WordMatch IgnoreExcludeSettings\r\n\r\n1 result - 1 file\r\n\r\na.txt:\r\n  1: hello\r\n";
    let (config, body) = parse_serialized(text).unwrap();
    assert_eq!(config.query, "hello");
    assert!(config.match_whole_word && !config.use_exclude_settings_and_ignore_files);
    assert!(config.show_includes_excludes);
    assert_eq!(body, "1 result - 1 file\n\na.txt:\n  1: hello\n");
}

#[test]
fn a_saved_search_is_named_after_its_query() {
    assert_eq!(suggested_file_name("hello"), "hello.code-search");
    assert_eq!(suggested_file_name("fn (a|b)*"), "fn _a_b_.code-search");
    assert_eq!(suggested_file_name(""), "Search.code-search");
    assert_eq!(
        saved_editor_name(Path::new("/w/hello.code-search")),
        "Search: hello"
    );
}

#[gpui::test]
fn alt_l_and_alt_equals_change_the_context_lines(cx: &mut TestAppContext) {
    let setup = setup();
    fs::write(
        setup.project.path().join("c.txt"),
        "1\n2\n3\nfind\n5\n6\n7\n",
    )
    .unwrap();
    let (shell, cx) = start(cx, &setup);
    run(&shell, "search.action.openNewEditor", cx);
    cx.simulate_input("find");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let (inputs, editor) = active(&shell, cx);
    assert_eq!(
        text(&editor, cx),
        "1 result - 1 file\n\nc.txt:\n  3  3\n  4: find\n  5  5\n"
    );
    cx.simulate_keystrokes("alt-l");
    cx.run_until_parked();
    assert_eq!(
        text(&editor, cx),
        "1 result - 1 file\n\nc.txt:\n  4: find\n"
    );
    // From the number the input kept: 1 + 1.
    cx.simulate_keystrokes("alt-=");
    cx.run_until_parked();
    assert!(cx.update(|_, cx| inputs.read(cx).context_shown));
    assert_eq!(
        text(&editor, cx),
        "1 result - 1 file\n\nc.txt:\n  2  2\n  3  3\n  4: find\n  5  5\n  6  6\n"
    );
}

#[gpui::test]
fn a_search_editor_is_saved_with_its_settings_and_opens_again(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    run(&shell, "search.action.openNewEditor", cx);
    cx.simulate_input("again");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let save_name = cx.update(|_, cx| shell.read(cx).active_doc().unwrap().save_name(cx));
    assert_eq!(save_name, "again.code-search");
    let path = setup.project.path().join("again.code-search");
    let (_, editor) = active(&shell, cx);
    cx.update(|window, cx| editor.update(cx, |view, cx| window.focus(&view.focus, cx)));
    cx.simulate_keystrokes("ctrl-s");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    cx.run_until_parked();
    let saved = "# Query: again\n# ContextLines: 1\n\n1 result - 1 file\n\na.txt:\n  1  hello world\n  2: hello again\n";
    assert_eq!(fs::read_to_string(&path).unwrap(), saved);
    assert_eq!(tab_name(&shell, cx), ("Search: again".to_owned(), false));
    // Closed and opened again, it is a Search editor with its query and its results.
    cx.simulate_keystrokes("ctrl-w");
    cx.run_until_parked();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open(path.clone(), window, cx)));
    cx.run_until_parked();
    let (inputs, editor) = active(&shell, cx);
    let (query, context) = cx.update(|_, cx| {
        let inputs = inputs.read(cx);
        (inputs.query.read(cx).text(), inputs.context_line_count(cx))
    });
    assert_eq!((query.as_str(), context), ("again", 1));
    assert_eq!(
        text(&editor, cx),
        "1 result - 1 file\n\na.txt:\n  1  hello world\n  2: hello again\n"
    );
    assert_eq!(tab_name(&shell, cx), ("Search: again".to_owned(), false));
}

#[gpui::test]
fn revert_reads_a_saved_search_editors_settings_and_results_apart(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    let path = setup.project.path().join("again.code-search");
    fs::write(&path, "# Query: again\n\n1 result - 1 file\n").unwrap();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open(path.clone(), window, cx)));
    cx.run_until_parked();
    let (inputs, editor) = active(&shell, cx);
    cx.update(|window, cx| editor.update(cx, |view, cx| window.focus(&view.focus, cx)));
    cx.simulate_input("x");
    cx.update(|_, cx| {
        let query = inputs.read(cx).query.clone();
        query.update(cx, |query, cx| query.set_text("other", cx));
    });
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    crate::notifications::testing::press(&shell, "Revert", cx);
    let (inputs, editor) = active(&shell, cx);
    assert_eq!(text(&editor, cx), "1 result - 1 file\n");
    let query = cx.update(|_, cx| inputs.read(cx).query.read(cx).text());
    assert_eq!(query, "again");
}

#[gpui::test]
fn find_in_files_searches_in_a_search_editor_with_search_mode(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.settings.search.mode = settings::SearchMode::ReuseEditor;
        })
    });
    cx.simulate_keystrokes("ctrl-shift-f");
    cx.run_until_parked();
    let (first, _) = active(&shell, cx);
    cx.simulate_input("again");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    // `reuseEditor` comes back to it; `newEditor` opens another.
    cx.simulate_keystrokes("ctrl-shift-f");
    cx.run_until_parked();
    assert_eq!(active(&shell, cx).0, first);
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.settings.search.mode = settings::SearchMode::NewEditor;
        })
    });
    cx.simulate_keystrokes("ctrl-shift-f");
    cx.run_until_parked();
    assert_ne!(active(&shell, cx).0, first);
}

#[gpui::test]
fn with_no_context_lines_alt_enter_shows_the_views_own_results(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.settings.search.search_editor.context_lines = Some(0);
        })
    });
    cx.simulate_input("again");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    // A file changed since the search: the editor shows what the view found, not a new search.
    fs::write(setup.project.path().join("notes.md"), "again\n").unwrap();
    cx.simulate_keystrokes("alt-enter");
    cx.run_until_parked();
    let (inputs, editor) = active(&shell, cx);
    assert_eq!(
        text(&editor, cx),
        "1 result - 1 file\n\na.txt:\n  2: hello again\n"
    );
    assert!(!cx.update(|_, cx| inputs.read(cx).context_shown));
}

#[gpui::test]
fn f12_on_a_match_in_an_untitled_file_shows_its_editor(cx: &mut TestAppContext) {
    let setup = setup();
    let (shell, cx) = start(cx, &setup);
    run(&shell, "workbench.action.files.newUntitledFile", cx);
    cx.simulate_input("say hello");
    run(&shell, "search.action.openNewEditor", cx);
    cx.simulate_input("say");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let (_, editor) = active(&shell, cx);
    assert_eq!(
        text(&editor, cx),
        "1 result - 1 file\n\nUntitled-1:\n  1: say hello\n"
    );
    cx.update(|window, cx| {
        editor.update(cx, |view, cx| {
            let at = Position::new(4, 6);
            view.editor
                .set_selections(&[buffer::Selection::new(at, at)]);
            window.focus(&view.focus, cx);
        })
    });
    cx.simulate_keystrokes("f12");
    cx.run_until_parked();
    let opened = cx.update(|_, cx| {
        let doc = shell.read(cx).active_doc().unwrap();
        (doc.path.clone(), doc.untitled.clone())
    });
    assert_eq!(opened, (None, "Untitled-1".to_owned()));
}
