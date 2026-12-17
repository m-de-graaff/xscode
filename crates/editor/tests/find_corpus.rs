//! Find and replace against VS Code itself. `corpus/find-cases.json` holds texts and searches;
//! `corpus/find-vscode.json` is what VS Code 1.150.0 did with each, recorded by
//! `scripts/find-corpus`: the matches Alt+Enter selects, four times F3 and four times Shift+F3
//! from the start, and the text after Replace All. Columns count chars.

use buffer::{Eol, Position, Selection, TextBuffer};
use editor::{Editor, EditorOptions, FindArgs};
use serde_json::Value;

type Range4 = [usize; 4];

fn range4(value: &Value) -> Range4 {
    let numbers: Vec<usize> = value
        .as_array()
        .expect("a range")
        .iter()
        .map(|n| n.as_u64().expect("a number") as usize)
        .collect();
    [numbers[0], numbers[1], numbers[2], numbers[3]]
}

fn ranges(value: &Value) -> Vec<Range4> {
    value
        .as_array()
        .expect("ranges")
        .iter()
        .map(range4)
        .collect()
}

fn selection(r: Range4) -> Selection {
    Selection::new(Position::new(r[0], r[1]), Position::new(r[2], r[3]))
}

fn primary(editor: &Editor) -> Range4 {
    let r = editor.primary().range();
    [r.start.line, r.start.column, r.end.line, r.end.column]
}

fn all(editor: &Editor) -> Vec<Range4> {
    editor
        .selections()
        .iter()
        .map(|s| {
            let r = s.range();
            [r.start.line, r.start.column, r.end.line, r.end.column]
        })
        .collect()
}

/// What VS Code got from `editor.actions.findWithArgs` in `run.js`.
fn args(case: &Value) -> FindArgs {
    let flag = |name: &str| Some(case[name].as_bool().unwrap_or(false));
    FindArgs {
        search_string: Some(case["search"].as_str().expect("a search").to_owned()),
        replace_string: Some(case["replace"].as_str().unwrap_or("").to_owned()),
        is_regex: flag("regex"),
        match_whole_word: flag("wholeWord"),
        is_case_sensitive: flag("matchCase"),
        preserve_case: flag("preserveCase"),
        find_in_selection: flag("inSelection"),
    }
}

/// What xscode does with one case, in the shape of the recording.
fn run(text: &str, case: &Value) -> Value {
    // An untitled file in VS Code on Windows: CRLF unless the text says otherwise.
    let buffer = TextBuffer::new(text, Eol::CrLf);
    let mut editor = Editor::new(buffer, EditorOptions::default());
    let start = case
        .get("selection")
        .map_or(selection([1, 1, 1, 1]), |r| selection(range4(r)));
    let args = args(case);
    // Find with Arguments puts the keyboard in the find input. When it was not there yet, the
    // widget reacts to that.
    let restart = |editor: &mut Editor, input_gets_focus: bool| {
        editor.set_selections(&[start]);
        editor.start_find_with_args(args.clone());
        if input_gets_focus {
            editor.find_input_focused();
        }
    };

    restart(&mut editor, true);
    // Select All Matches puts the keyboard back in the text.
    editor.select_all_matches();
    let matches = all(&editor);

    restart(&mut editor, true);
    let next: Vec<Range4> = (0..4)
        .map(|_| {
            editor.find_match_action(true, true);
            primary(&editor)
        })
        .collect();
    restart(&mut editor, false);
    let previous: Vec<Range4> = (0..4)
        .map(|_| {
            editor.find_match_action(false, true);
            primary(&editor)
        })
        .collect();

    restart(&mut editor, false);
    editor.replace_all();
    let eol = match editor.buffer().eol() {
        Eol::CrLf => "crlf",
        Eol::Lf => "lf",
    };
    serde_json::json!({
        "matches": matches,
        "next": next,
        "previous": previous,
        "replaced": editor.buffer().text(),
        "eol": eol,
    })
}

#[test]
fn find_and_replace_do_what_vs_code_does() {
    let cases: Value = serde_json::from_str(include_str!("corpus/find-cases.json")).unwrap();
    let expected: Value = serde_json::from_str(include_str!("corpus/find-vscode.json")).unwrap();
    let texts = &cases["texts"];
    let cases = cases["cases"].as_array().unwrap();
    let expected = expected["cases"].as_array().unwrap();
    assert_eq!(cases.len(), expected.len());

    let mut failures = Vec::new();
    for (index, (case, expected)) in cases.iter().zip(expected).enumerate() {
        let text = texts[case["text"].as_str().unwrap()].as_str().unwrap();
        let actual = run(text, case);
        for key in ["matches", "next", "previous", "replaced", "eol"] {
            if actual[key] != expected[key] {
                let shown = |value: &Value| match key {
                    "matches" | "next" | "previous" => format!("{:?}", ranges(value)),
                    _ => value.to_string(),
                };
                failures.push(format!(
                    "case {index} {case}\n  {key}: expected {}\n  {key}:   actual {}",
                    shown(&expected[key]),
                    shown(&actual[key]),
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} differences:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
