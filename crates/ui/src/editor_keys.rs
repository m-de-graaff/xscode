//! The editor's keys and the commands they run, with VS Code 1.150.0's ids and its keys for
//! Windows. P10 puts the commands in a registry and reads the keys from a file.

use editor::{Clip, Motion, WordStop};
use gpui::{Action, App, ClipboardItem, Context, KeyBinding};

use crate::editor_view::{EditorView, Reveal};

/// Runs the command with this id, in the editor that has the focus or in the window.
#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = editor, no_json)]
pub struct RunCommand(pub &'static str);

/// Keys, and the id of the command. They work while an editor has the focus.
const KEYS: &[(&str, &str)] = &[
    ("left", "cursorLeft"),
    ("shift-left", "cursorLeftSelect"),
    ("right", "cursorRight"),
    ("shift-right", "cursorRightSelect"),
    ("up", "cursorUp"),
    ("shift-up", "cursorUpSelect"),
    ("down", "cursorDown"),
    ("shift-down", "cursorDownSelect"),
    ("pageup", "cursorPageUp"),
    ("shift-pageup", "cursorPageUpSelect"),
    ("pagedown", "cursorPageDown"),
    ("shift-pagedown", "cursorPageDownSelect"),
    ("home", "cursorHome"),
    ("shift-home", "cursorHomeSelect"),
    ("end", "cursorEnd"),
    ("shift-end", "cursorEndSelect"),
    ("ctrl-home", "cursorTop"),
    ("ctrl-shift-home", "cursorTopSelect"),
    ("ctrl-end", "cursorBottom"),
    ("ctrl-shift-end", "cursorBottomSelect"),
    ("ctrl-left", "cursorWordLeft"),
    ("ctrl-shift-left", "cursorWordLeftSelect"),
    ("ctrl-right", "cursorWordEndRight"),
    ("ctrl-shift-right", "cursorWordEndRightSelect"),
    ("ctrl-shift-alt-left", "cursorColumnSelectLeft"),
    ("ctrl-shift-alt-right", "cursorColumnSelectRight"),
    ("ctrl-shift-alt-up", "cursorColumnSelectUp"),
    ("ctrl-shift-alt-down", "cursorColumnSelectDown"),
    ("ctrl-shift-alt-pageup", "cursorColumnSelectPageUp"),
    ("ctrl-shift-alt-pagedown", "cursorColumnSelectPageDown"),
    ("escape", "cancelSelection"),
    ("shift-escape", "cancelSelection"),
    ("ctrl-a", "editor.action.selectAll"),
    ("ctrl-l", "expandLineSelection"),
    ("ctrl-u", "cursorUndo"),
    ("enter", "enter"),
    ("shift-enter", "enter"),
    ("tab", "tab"),
    ("shift-tab", "outdent"),
    ("backspace", "deleteLeft"),
    ("shift-backspace", "deleteLeft"),
    ("delete", "deleteRight"),
    ("ctrl-backspace", "deleteWordLeft"),
    ("ctrl-delete", "deleteWordRight"),
    ("ctrl-z", "undo"),
    ("ctrl-y", "redo"),
    ("ctrl-shift-z", "redo"),
    ("ctrl-x", "editor.action.clipboardCutAction"),
    ("shift-delete", "editor.action.clipboardCutAction"),
    ("ctrl-c", "editor.action.clipboardCopyAction"),
    ("ctrl-insert", "editor.action.clipboardCopyAction"),
    ("ctrl-v", "editor.action.clipboardPasteAction"),
    ("shift-insert", "editor.action.clipboardPasteAction"),
    ("ctrl-alt-up", "editor.action.insertCursorAbove"),
    ("ctrl-alt-down", "editor.action.insertCursorBelow"),
    (
        "shift-alt-i",
        "editor.action.insertCursorAtEndOfEachLineSelected",
    ),
    ("ctrl-d", "editor.action.addSelectionToNextFindMatch"),
    (
        "ctrl-k ctrl-d",
        "editor.action.moveSelectionToNextFindMatch",
    ),
    ("ctrl-shift-l", "editor.action.selectHighlights"),
    ("ctrl-f2", "editor.action.changeAll"),
];

/// Keys that also work without an editor. `files.rs` has their commands.
const WINDOW_KEYS: &[(&str, &str)] = &[
    ("ctrl-n", "workbench.action.files.newUntitledFile"),
    ("ctrl-o", "workbench.action.files.openFile"),
    ("ctrl-s", "workbench.action.files.save"),
    ("ctrl-shift-s", "workbench.action.files.saveAs"),
];

/// Binds the keys.
pub fn bind(cx: &mut App) {
    for (keys, context) in [(KEYS, "Editor"), (WINDOW_KEYS, "Shell")] {
        let bind = |&(keys, id)| KeyBinding::new(keys, RunCommand(id), Some(context));
        cx.bind_keys(keys.iter().map(bind));
    }
}

/// The motion in the id of a command such as `cursorLeft`.
fn motion(name: &str) -> Option<Motion> {
    Some(match name {
        "Left" => Motion::Left,
        "Right" => Motion::Right,
        "Up" => Motion::Up,
        "Down" => Motion::Down,
        "PageUp" => Motion::PageUp,
        "PageDown" => Motion::PageDown,
        "Home" => Motion::LineStart,
        "End" => Motion::LineEnd,
        "Top" => Motion::Top,
        "Bottom" => Motion::Bottom,
        "WordLeft" => Motion::WordLeft,
        "WordEndRight" => Motion::WordRight,
        _ => return None,
    })
}

impl EditorView {
    /// Runs a command. Returns false when there is none with this id.
    pub fn run(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        if self.composing.is_some() {
            return true;
        }
        let editor = &mut self.editor;
        let mut reveal = Reveal::All;
        match id {
            "cancelSelection" => editor.cancel_selection(),
            "editor.action.selectAll" => {
                editor.select_all();
                // As in VS Code, the text does not scroll.
                reveal = Reveal::Nothing;
            }
            "expandLineSelection" => editor.expand_line_selection(),
            "cursorUndo" => editor.cursor_undo(),
            "enter" => editor.type_text("\n"),
            "tab" => editor.tab(),
            "outdent" => editor.outdent(),
            "deleteLeft" => editor.delete_left(),
            "deleteRight" => editor.delete_right(),
            "deleteWordLeft" => editor.delete_word_left(WordStop::Whitespace),
            "deleteWordRight" => editor.delete_word_right(WordStop::Whitespace),
            "undo" => editor.undo(),
            "redo" => editor.redo(),
            "editor.action.clipboardCopyAction" => {
                if let Some(clip) = editor.copy() {
                    write_clip(clip, cx);
                }
                return true;
            }
            "editor.action.clipboardCutAction" => {
                if let Some(clip) = editor.cut() {
                    write_clip(clip, cx);
                }
            }
            "editor.action.clipboardPasteAction" => {
                let Some(item) = cx.read_from_clipboard() else {
                    return true;
                };
                let Some(text) = item.text() else { return true };
                let metadata = item.metadata().map(String::as_str);
                editor.paste(&Clip::from_clipboard(text, metadata));
            }
            "editor.action.insertCursorAbove" => {
                editor.add_cursors(false);
                reveal = Reveal::Top;
            }
            "editor.action.insertCursorBelow" => {
                editor.add_cursors(true);
                reveal = Reveal::Bottom;
            }
            "editor.action.insertCursorAtEndOfEachLineSelected" => editor.cursors_at_line_ends(),
            "editor.action.addSelectionToNextFindMatch" => {
                editor.select_next_occurrence(false);
                reveal = Reveal::LastInCenter;
            }
            "editor.action.moveSelectionToNextFindMatch" => {
                editor.select_next_occurrence(true);
                reveal = Reveal::LastInCenter;
            }
            "editor.action.selectHighlights" | "editor.action.changeAll" => {
                editor.select_all_occurrences();
                reveal = Reveal::Nothing;
            }
            _ => {
                let Some(name) = id.strip_prefix("cursor") else {
                    return false;
                };
                if let Some(name) = name.strip_prefix("ColumnSelect") {
                    let Some(motion) = motion(name) else {
                        return false;
                    };
                    editor.column_select(motion);
                    reveal = Reveal::Last;
                } else {
                    let (name, select) = match name.strip_suffix("Select") {
                        Some(name) => (name, true),
                        None => (name, false),
                    };
                    let Some(motion) = motion(name) else {
                        return false;
                    };
                    editor.move_cursors(motion, select);
                }
            }
        }
        self.changed(reveal, cx);
        true
    }
}

fn write_clip(clip: Clip, cx: &mut App) {
    let metadata = clip.metadata();
    cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(clip.text, metadata));
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::editor_view::tests::open;

    #[gpui::test]
    fn every_key_has_a_command(cx: &mut TestAppContext) {
        let (view, cx) = open("text", cx);
        for (keys, id) in KEYS {
            let known = cx.update(|_, cx| view.update(cx, |view, cx| view.run(id, cx)));
            assert!(known, "{keys}: {id}");
        }
        assert!(!cx.update(|_, cx| view.update(cx, |view, cx| view.run("cursorNowhere", cx))));
    }

    fn text(view: &gpui::Entity<EditorView>, cx: &mut gpui::VisualTestContext) -> String {
        cx.update(|_, cx| view.read(cx).editor.buffer().text())
    }

    #[gpui::test]
    fn keys_change_the_text(cx: &mut TestAppContext) {
        let (view, cx) = open("if x {é🐶}", cx);
        cx.simulate_keystrokes("end left enter left left left enter tab");
        assert_eq!(text(&view, cx), "if x {\n    é🐶\n}");
        cx.simulate_keystrokes("ctrl-a backspace");
        assert_eq!(text(&view, cx), "");
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(text(&view, cx), "if x {\n    é🐶\n}");
    }

    #[gpui::test]
    fn the_clipboard_remembers_whole_lines_and_pieces(cx: &mut TestAppContext) {
        let (view, cx) = open("one\ntwo\n", cx);
        cx.simulate_keystrokes("ctrl-c down ctrl-v");
        assert_eq!(text(&view, cx), "one\none\ntwo\n");
        cx.simulate_keystrokes("ctrl-home ctrl-alt-down shift-end ctrl-x");
        assert_eq!(text(&view, cx), "\n\ntwo\n");
        cx.simulate_keystrokes("ctrl-v");
        assert_eq!(text(&view, cx), "one\none\ntwo\n");
        // Text from another program has no metadata.
        cx.write_to_clipboard(ClipboardItem::new_string("x\r\n".into()));
        cx.simulate_keystrokes("escape ctrl-home ctrl-v");
        assert_eq!(text(&view, cx), "x\none\none\ntwo\n");
    }

    #[gpui::test]
    fn a_chord_skips_an_occurrence(cx: &mut TestAppContext) {
        let (view, cx) = open("ab ab ab", cx);
        cx.simulate_keystrokes("ctrl-d ctrl-d ctrl-k ctrl-d");
        cx.simulate_keystrokes("backspace");
        assert_eq!(text(&view, cx), " ab ");
    }
}
