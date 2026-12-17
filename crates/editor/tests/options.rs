//! Settings that come from the text, and settings that change while a text is open. Follows VS Code
//! 1.150.0's `_setModelOptionsForModel` in `src/vs/editor/common/services/modelService.ts`.

mod common;

use buffer::{Eol, TextBuffer};
use common::{assert_lines, cur, open_with};
use editor::{Editor, EditorOptions};

fn detecting(text: &str, options: EditorOptions) -> Editor {
    Editor::new(TextBuffer::new(text, Eol::Lf), options)
}

/// The text after Tab in an empty first line.
fn after_tab(editor: &mut Editor) -> String {
    editor.set_selections(&[cur(1, 1)]);
    editor.tab();
    let text = editor.buffer().line(1).into_owned();
    editor.undo();
    text
}

#[test]
fn an_editor_indents_like_its_text() {
    let default = EditorOptions::default;
    let mut spaces = detecting("\nif x {\n  y\n}", default());
    assert_eq!(after_tab(&mut spaces), "  ");
    let mut tabs = detecting("\nif x {\n\ty\n}", default());
    assert_eq!(after_tab(&mut tabs), "\t");
    assert_eq!(tabs.options().tab_size, 4, "only known for spaces");
    // Nothing to go by. As in VS Code, the indent size is the tab size then.
    let options = EditorOptions {
        tab_size: 3,
        indent_size: Some(5),
        ..default()
    };
    assert_eq!(after_tab(&mut detecting("\nx", options)), "   ");
}

#[test]
fn new_settings_keep_what_was_detected() {
    let mut editor = detecting("\nif x {\n  y\n}", EditorOptions::default());
    let mut options = EditorOptions {
        word_separators: "-".into(),
        ..EditorOptions::default()
    };
    editor.set_options(options.clone());
    assert_eq!(editor.options().word_separators, "-");
    assert_eq!(after_tab(&mut editor), "  ");
    // The text wins from a new tab size, until it is not asked.
    options.tab_size = 8;
    editor.set_options(options.clone());
    assert_eq!(after_tab(&mut editor), "  ");
    options.detect_indentation = false;
    editor.set_options(options);
    assert_eq!(after_tab(&mut editor), "        ");
}

#[test]
fn a_step_can_be_narrower_than_a_tab() {
    let options = EditorOptions {
        tab_size: 8,
        indent_size: Some(4),
        ..EditorOptions::default()
    };
    let mut editor = open_with(&["x", "\ty"], options);
    editor.tab();
    assert_lines(&editor, &["    x", "\ty"]);
    // The tab is two steps wide.
    editor.set_selections(&[cur(2, 2)]);
    editor.outdent();
    assert_lines(&editor, &["    x", "    y"]);
    editor.indent_lines();
    assert_lines(&editor, &["    x", "        y"]);
    editor.delete_left();
    assert_lines(&editor, &["    x", "    y"]);
    editor.type_text("\n");
    assert_lines(&editor, &["    x", "    ", "    y"]);
}
