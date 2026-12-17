# P10 Settings and Commands Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** VS Code's default keys work for everything built so far, and you can change settings and keys in `settings.json` and `keybindings.json`.

**Architecture:** A new UI-free crate `settings` reads the text of both files, holds VS Code's default keys, and finds the command for a key. In `ui`, `commands.rs` is the one table of commands, `keymap.rs` turns key presses into commands, and `user_files.rs` reads the two files, applies them and opens them in the editor. The `editor` crate learns to detect the indentation of a file, because VS Code's default settings do that.

**Tech stack:** Rust 1.100.1, GPUI 0.3.0, the `buffer` and `editor` crates. New dependency, reviewed in `docs/reference/crates.md`: `jsonc-parser` 0.34.2. `serde_json` 1.0.157 is already in `Cargo.lock`.

**Design source:** `docs/design/XSCode design document.md`: P10 row ("`settings.json` (JSON with comments), defaults, command registry, keybinding resolver" / "VS Code default keybindings work for everything built so far"), Workbench ("Quick open and command palette", "Settings"), Tech stack ("Settings files").

## Decisions made while planning

From the design document, VS Code's source and GPUI's source. None was put to the user separately, so change them in review.

| Question | Answer |
| --- | --- |
| Where the files are | `User\settings.json` and `User\keybindings.json` in the user data folder, so by default in `%LOCALAPPDATA%\xscode\User`. VS Code's own files are not read or changed. |
| **When a change works** | When you save the file in this window, and when you come back to the window. Watching files comes in P21. |
| A mistake in a file | The last good settings or keys stay, and a message names the line. One bad entry in `keybindings.json` is left out and reported, and the others work. VS Code shows this in the Problems panel and in notifications, which come later (P25). |
| A setting with a wrong value | It has its default, without a message. Text that is a number, such as `"14"`, counts as one. Unknown settings are ignored, so you can paste your VS Code file. |
| Which settings | Those that something here already uses: the list is in Task 2. |
| Indentation | `editor.detectIndentation` is on by default, as in VS Code, so a file with tabs or two spaces now gets more of the same. This changes what P08 does. |
| **Own key handling, not GPUI's** | GPUI lets the binding deepest in the window win and gives a chord one second. VS Code lets the last rule win and gives it five. So we take each key before GPUI looks at it. |
| Default keys | Taken from the list that VS Code 1.150.0 itself shows for "Default Keyboard Shortcuts (JSON)", and only the lines for commands that exist here. Enter is added as a key that types a line break; in VS Code it is not in the list. |
| New commands | Keys whose code already exists or is tiny: scrolling by line and page (Ctrl+Up, Alt+PageUp), indenting lines (Ctrl+] and Ctrl+[), closing the window (Ctrl+Shift+W, Alt+F4), opening the two files (Ctrl+, and Ctrl+K Ctrl+S). |
| Ctrl+, and Ctrl+K Ctrl+S | They open the JSON files. The Settings UI and the keybindings editor are out of scope in the design document. |
| A bad when-clause | The whole rule is left out and reported. VS Code drops the clause, and then the key works everywhere. |
| Regular expressions in when-clauses (`=~`) | Reported as not supported. No context key has a text to match yet. |
| Other keyboard layouts | A rule names the character of a US keyboard, and GPUI translates that to the key with that character here. |
| Not supported in `keybindings.json` | Scan codes (`[KeyA]`) and the names of the number pad (`numpad1`) are reported. GPUI gives the number pad's digits as normal digits. |
| A command that does not exist | Does nothing, without a message. Your VS Code file can have many. |
| A key that does not finish a chord | Does nothing, as in VS Code. The message in the status bar comes with the status bar (P20). |
| Reading at startup | Once, on the UI thread, before the window is drawn, as the window placement does. They are two small files on this machine, and otherwise the first frame would have the wrong font. All later reads are in the background. |

## VS Code tests not ported

- Scan codes of `keybindingIO.test.ts`, and looking up the keys of a command in `keybindingResolver.test.ts`: the second comes with menus and the palette (P23).
- `=~` in `contextkey.test.ts` and `scanner.test.ts`.
- `abstractKeybindingService.test.ts`: it tests through a mock of the whole service. The tests in `keymap.rs` check the same rules about chords in a window.
- `configuration*.test.ts`: layers of settings, of which there is one until there are folders (P21).

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `buffer`, `editor` and `settings` stay UI-free and build on Linux.
- The UI thread never waits for a file, with one exception: `Shell::use_files_in` reads the two user files before the window is drawn.
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Files that follow VS Code name the upstream file. Ported tests keep the MIT notice. Zed's code is GPL: do not copy from it.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand.
- Many files have their tests at the bottom. Such a file is made in two steps: first the tests, and then the code that goes above them, with one empty line between the two.
- Cargo updates `Cargo.lock` on the first build after a `Cargo.toml` change. Commit it with the task.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, without tool attribution trailers, as in the existing history.
- `origin` is public. Benchmark configs and results stay in `D:\bench`.
- Commands are PowerShell 7 from `D:\repos\xscode`. On `could not open 'msvcrt.lib'`, enter the Visual Studio dev shell (`docs/reference/dev-environment.md`).
- Merging to `main` needs the user's go-ahead.

## Starting state (checked 2026-12-17)

| Need | State |
| --- | --- |
| `main` | Clean, level with `origin/main` at `f7279ee`. |
| `crates/editor` | `EditorOptions` has the settings with VS Code's defaults, but they can only be set when an `Editor` is made. No detection of indentation. |
| `crates/ui` | `editor_keys.rs` binds a fixed table of keys through GPUI. File commands are matched by id in `files.rs`. |
| `crates/settings` | Does not exist. The workspace takes every folder in `crates`. |
| `jsonc-parser` | Not in `Cargo.lock` yet. `cargo deny` accepts it without a change to `deny.toml`. |
| VS Code source | `.opensrc/vscode` at tag 1.150.0. |
| Code in this plan | Built and run outside the repo. The code blocks were then taken out of this document and applied to `main` task by task: every "see them fail" failed, every "see them pass" passed, and clippy was clean after each task. After Task 6, all workspace tests, `cargo deny`, the boundary check and `check-window-restore.ps1` passed, and one run of the scroll example was smooth. Clippy also passes for `editor` and `settings` on `x86_64-unknown-linux-musl`. In a debug build, a tab size of 3, a chord, two keys on punctuation and a key for saving worked from the two files, with key messages posted to the window. Not tried: real key presses with Ctrl, AltGr, an input method, another keyboard layout, the tests on Linux, and the benchmarks. |

## File Map

| File | Change | Responsibility |
| --- | --- | --- |
| `crates/editor/src/guess.rs` | Create | Finds how a text is indented |
| `crates/editor/src/options.rs`, `editor.rs`, `indent.rs`, `typing.rs`, `lib.rs` | Modify | Indent size, new settings for an open editor, separate commands for Escape, indenting lines |
| `crates/settings/src/json.rs` | Create | JSON with comments |
| `crates/settings/src/values.rs` | Create | `settings.json` to `Settings` |
| `crates/settings/src/chord.rs`, `when.rs` | Create | Keys and when-clauses |
| `crates/settings/src/keybindings.rs`, `default_keybindings.json` | Create | `keybindings.json` and the defaults |
| `crates/settings/src/resolver.rs` | Create | The command for a key |
| `crates/ui/src/commands.rs` | Create | The table of commands, and running one |
| `crates/ui/src/keymap.rs` | Create | Key presses, chords, the user's rules |
| `crates/ui/src/user_files.rs` | Create | Reading, applying and opening the two files |
| `crates/ui/src/editor_keys.rs` | Delete | Replaced by `commands.rs` and `keymap.rs` |
| `crates/ui/src/editor_view.rs`, `shell.rs`, `files.rs`, `lib.rs` | Modify | Context keys, scrolling, settings in use, commands as methods |
| `scripts/check-gpui-boundary.ps1` | Modify | Also checks `encoding` and `settings` |
| `crates/editor/tests/`, `crates/ui/src/files/tests.rs`, `crates/ui/src/user_files/tests.rs` | Create, modify | Tests |
| `README.md`, `docs/design/XSCode design document.md`, `docs/reference/benchmarks.md` | Modify | Results and decisions |

---

### Task 1: Detect the indentation, and change settings of an open editor

**Files:**
- Create: `crates/editor/src/guess.rs`
- Modify: `crates/editor/src/lib.rs`, `options.rs`, `editor.rs`, `indent.rs`, `typing.rs`, `crates/ui/src/editor_keys.rs`
- Test: `crates/editor/tests/options.rs` (new), `tests/common/mod.rs`, `tests/cursor_moves.rs`, `tests/multi_cursor.rs`

**Interfaces:**
- Consumes: `Editor` and `EditorOptions` as they are on `main`.
- Produces:
  - `EditorOptions::indent_size: Option<usize>` (`None` is the tab size) and `EditorOptions::detect_indentation: bool` (default `true`)
  - `Editor::set_options(&mut self, options: EditorOptions)`
  - `Editor::indent_lines(&mut self)`
  - `Editor::remove_secondary_cursors(&mut self)` and `Editor::cancel_selection(&mut self)`, in place of `Editor::cancel`

`Editor::options()` returns the settings in use, so with the detected indentation. The tests from P08 are about fixed settings, so their helper turns detection off.

- [ ] **Step 1: Create the branch and commit this plan**

```powershell
git switch main
git pull --ff-only
git switch -c feat/p10-settings-and-commands
git add docs/plans/2026-12-17-p10-settings-and-commands.md
git commit -m "docs: plan P10 settings and commands"
```

- [ ] **Step 2: Write the failing tests**

Change `crates/editor/src/lib.rs`:

```diff
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -9,6 +9,7 @@ mod cursors;
 mod display;
 mod edit;
 mod editor;
+mod guess;
 mod indent;
 mod layout;
 mod motion;
```

Create `crates/editor/src/guess.rs`:

```rust
/// Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
/// `src/vs/editor/test/common/model/textModel.test.ts`.
#[cfg(test)]
mod tests {
    use buffer::Eol;

    use super::*;

    fn guess(text: &str, tab_size: usize, insert_spaces: bool) -> (usize, bool) {
        guess_indentation(&TextBuffer::new(text, Eol::Lf), tab_size, insert_spaces)
    }

    /// Checks the guess. `None` is what the text does not tell.
    #[track_caller]
    fn check(insert_spaces: Option<bool>, tab_size: Option<usize>, text: &str) {
        for (size, spaces) in [(13_370, true), (13_371, false)] {
            let expected = (tab_size.unwrap_or(size), insert_spaces.unwrap_or(spaces));
            assert_eq!(guess(text, size, spaces), expected, "{text:?}");
        }
    }

    /// Lines of an `x` with these indentations. A number is that many spaces.
    fn lines(indentations: &[&str]) -> String {
        let line = |text: &&str| match text.parse::<usize>() {
            Ok(spaces) => " ".repeat(spaces) + "x",
            Err(_) => format!("{text}x"),
        };
        indentations.iter().map(line).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn tabs_or_spaces() {
        check(None, None, &lines(&["0"; 7]));
        check(
            Some(false),
            None,
            &lines(&["\t", "0", "0", "0", "0", "0", "0"]),
        );
        check(
            Some(true),
            Some(2),
            &lines(&["2", "0", "0", "0", "0", "0", "0"]),
        );
        check(Some(false), None, &lines(&["\t"; 7]));
        // As many with tabs as with spaces: the width is a guess only for spaces.
        let half = lines(&["\t", "2", "\t", "2", "\t", "2", "\t", "2"]);
        assert_eq!(guess(&half, 13_370, true), (2, true));
        assert_eq!(guess(&half, 13_371, false), (13_371, false));
        for text in [
            lines(&["\t", "1", "\t", "1", "\t", "1", "\t", "1"]),
            lines(&["\t", "\t", "2", "\t", "2", "\t", "2", "\t", "2"]),
            lines(&["\t", "\t", "0", "\t", "0", "\t", "0", "\t", "2"]),
            lines(&["\t", "\t", "0", "\t", "0", "\t", "0", "\t", "4"]),
            lines(&["\t", "\t", "0", "\t", "0", "\t", "2", "\t", "4"]),
            lines(&["\t ", " \t ", "\t"]),
            lines(&["\t", "\t    "]),
        ] {
            check(Some(false), None, &text);
        }
        // Issue #70832.
        let text = lines(&[
            "0", "0", "0", "0", "\t", "\t\t", "4", "\t\t", "\t", "\t\t", "\t", "\t", "\t", "\t",
            "0",
        ]);
        check(Some(false), None, &text);
    }

    #[test]
    fn the_width() {
        // One space is never a step, and lines with only spaces do not count.
        check(
            None,
            None,
            &lines(&["0", "1", "1", "1", "1", "1", "1", "1"]),
        );
        check(None, None, "\n  \n    \n      \n        ");
        check(
            Some(true),
            None,
            &lines(&["0", "10", "1", "1", "1", "1", "1", "1"]),
        );
        for (width, part) in [
            (3, &["0", "3", "3", "4"][..]),
            (5, &["0", "5", "5", "4"]),
            (2, &["0", "2", "2", "2", "2"]),
            (2, &["0", "2", "2"]),
            (2, &["0", "2", "4"]),
            (2, &["0", "2", "2", "4"]),
            (2, &["0", "2", "2", "4", "4"]),
            (2, &["0", "2", "4", "4"]),
            (4, &["0", "4", "4"]),
            (2, &["0", "2", "4", "4", "6"]),
            (4, &["0", "4", "4", "4", "5", "8"]),
            (4, &["0", "0", "4", "4", "5", "8", "8"]),
        ] {
            check(Some(true), Some(width), &lines(&part.repeat(3)));
        }
        let sevens = ["0", "7", "7", "5", "0", "7", "7", "4", "0", "7", "7", "4"];
        check(Some(true), Some(7), &lines(&sevens));
        check(
            Some(true),
            Some(2),
            &lines(&["0", "2", "4", "4", "6", "6", "8"]),
        );
        check(
            Some(true),
            Some(3),
            &lines(&["0", "1", "1", "1", "1", "1", "0", "3", "4", "4"]),
        );
    }

    #[test]
    fn issues_with_real_texts() {
        // Issue #44991.
        let python = "a = 10\nb = 5\nif a > 10:\n    a += 1\n    if b > 5:\n        b += 1\n        b += 1\n        b += 1\n# one\n# two\n# three\n        b += 1\n        b += 1\n        b += 1";
        check(Some(true), Some(4), python);
        // Issue #55818.
        let aligned = "\n/* REQUIRE */\n\nconst foo = require ( 'foo' ),\n      bar = require ( 'bar' );\n\n/* MY FN */\n\nfunction myFn () {\n\n  const asd = 1,\n        dsa = 2;\n\n  return bar ( foo ( asd ) );\n\n}\n\n/* EXPORT */\n\nmodule.exports = myFn;\n";
        check(Some(true), Some(2), aligned);
        // Issue #62143.
        check(Some(true), Some(2), "x\nx\n  x\n  x");
        check(Some(true), Some(2), "x\n  - item2\n  - item3");
        for text in [
            "x x\n  x\n  x",
            "x x\n  x\n  x\n    x",
            "<!--test1.md -->\n- item1\n  - item2\n    - item3",
        ] {
            assert_eq!(guess(text, 2, true), (2, true), "{text:?}");
        }
        // Issue #84217.
        check(Some(true), Some(4), "def main():\n    print('hello')");
        let nested = "def main():\n    with open('foo') as fp:\n        print(fp.read())";
        check(Some(true), Some(4), nested);
        // Issue #65668, shortened.
        let yaml = "jobs:\n  build:\n    docker:\n      - image\n\n  steps:\n    - checkout\n\n    - restore_cache:\n        keys:\n          - v1\n\n    - run:\n        name: dep\n\n    - run:\n        name: Build";
        check(Some(true), Some(2), yaml);
        // Issue #249040.
        let mixed = "function foo() {\n    let a = 1;\n    let b = 2;\n    if (true) {\n        console.log(a);\n        console.log(b);\n    }\n    const obj = {\n      x: 1,\n      y: 2\n    };\n    return obj;\n}";
        check(Some(true), Some(4), mixed);
    }
}
```

Create `crates/editor/tests/options.rs`:

```rust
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
```

Change `crates/editor/tests/common/mod.rs`:

```diff
--- a/crates/editor/tests/common/mod.rs
+++ b/crates/editor/tests/common/mod.rs
@@ -9,7 +9,12 @@ pub fn open(lines: &[&str]) -> Editor {
     open_with(lines, EditorOptions::default())
 }
 
+/// Without looking at how the lines are indented, like most of VS Code's tests.
 pub fn open_with(lines: &[&str], options: EditorOptions) -> Editor {
+    let options = EditorOptions {
+        detect_indentation: false,
+        ..options
+    };
     Editor::new(TextBuffer::new(&lines.join("\n"), Eol::Lf), options)
 }
 
```

Change `crates/editor/tests/cursor_moves.rs`:

```diff
--- a/crates/editor/tests/cursor_moves.rs
+++ b/crates/editor/tests/cursor_moves.rs
@@ -187,10 +187,10 @@ fn select_all_and_cancel() {
     let mut editor = start();
     editor.select_all();
     assert_selections(&editor, &[sel(1, 1, 5, 2)]);
-    editor.cancel();
+    editor.cancel_selection();
     assert_selections(&editor, &[cur(5, 2)]);
     editor.set_selections(&[sel(2, 1, 2, 3), cur(1, 1)]);
-    editor.cancel();
+    editor.remove_secondary_cursors();
     assert_selections(&editor, &[sel(2, 1, 2, 3)]);
 }
 
```

Change `crates/editor/tests/multi_cursor.rs`:

```diff
--- a/crates/editor/tests/multi_cursor.rs
+++ b/crates/editor/tests/multi_cursor.rs
@@ -72,7 +72,7 @@ fn issue_8817_all_occurrences_keep_the_primary_cursor() {
     editor.select_all_occurrences();
     let expected = [sel(2, 9, 2, 16), sel(1, 9, 1, 16), sel(3, 9, 3, 16)];
     assert_selections(&editor, &expected);
-    editor.cancel();
+    editor.remove_secondary_cursors();
     assert_selections(&editor, &[sel(2, 9, 2, 16)]);
 }
 
@@ -83,7 +83,7 @@ fn issue_23541_a_selection_over_several_lines() {
         editor.set_eol(eol);
         editor.set_selections(&[sel(2, 1, 3, 4)]);
         next(&mut editor, &[&[sel(2, 1, 3, 4), sel(8, 1, 9, 4)]]);
-        editor.cancel();
+        editor.remove_secondary_cursors();
         assert_selections(&editor, &[sel(2, 1, 3, 4)]);
     }
 }
```

- [ ] **Step 3: Run them, and see them fail**

Run: `cargo test -p editor`
Expect: it does not compile: ``cannot find function `guess_indentation` in this scope``.

- [ ] **Step 4: Write the code**

Put this above the tests in `crates/editor/src/guess.rs`:

```rust
//! Guesses how a text is indented. Follows VS Code 1.150.0's
//! `src/vs/editor/common/model/indentationGuesser.ts`.

use std::borrow::Cow;

use buffer::TextBuffer;

/// Only this many lines are looked at, and this many characters of a line.
const MAX_LINES: usize = 10_000;
const MAX_CHARS: usize = 1_000;
/// Widths that can be guessed. With equal scores the first wins.
const WIDTHS: [usize; 7] = [2, 4, 6, 8, 3, 5, 7];

/// Guesses the tab size and whether to indent with spaces. What the text does not tell stays as
/// given.
pub(crate) fn guess_indentation(
    buffer: &TextBuffer,
    tab_size: usize,
    insert_spaces: bool,
) -> (usize, bool) {
    let (mut with_tabs, mut with_spaces) = (0, 0);
    // How often the indentation changed by this many spaces.
    let mut scores = [0_usize; 9];
    let mut previous = (Cow::Borrowed(""), 0);

    for line in 1..=buffer.line_count().min(MAX_LINES) {
        let text = buffer.line_prefix(line, MAX_CHARS);
        let Some(indentation) = text.find(|c| c != ' ' && c != '\t') else {
            continue;
        };
        let blank = &text[..indentation];
        if blank.contains('\t') {
            with_tabs += 1;
        } else if blank.len() > 1 {
            with_spaces += 1;
        }
        let (change, aligned) = difference((&previous.0, previous.1), (&text, indentation));
        // `const a = 1,` with `b = 2` right below `a` says nothing. But `- item` with another
        // item below its text does, when the step is the one expected.
        if aligned && !(insert_spaces && tab_size == change) {
            continue;
        }
        if let Some(score) = scores.get_mut(change) {
            *score += 1;
        }
        previous = (text, indentation);
    }

    let insert_spaces = if with_tabs == with_spaces {
        insert_spaces
    } else {
        with_tabs < with_spaces
    };
    if !insert_spaces {
        return (tab_size, false);
    }
    let (mut best, mut guess) = (0, tab_size);
    for width in WIDTHS {
        if scores[width] > best {
            (best, guess) = (scores[width], width);
        }
    }
    // Deeper nesting in a file with steps of 2 often looks like steps of 4.
    if guess == 4 && scores[2] > 0 && scores[2] * 3 >= scores[4] * 2 {
        guess = 2;
    }
    (guess, true)
}

/// By how many spaces, or spaces per tab, the indentation of two lines differs, and whether that
/// looks like text aligned with the line before. Each line comes with the length of its
/// indentation.
fn difference((a, a_len): (&str, usize), (b, b_len): (&str, usize)) -> (usize, bool) {
    let (a_blank, b_blank) = (&a.as_bytes()[..a_len], &b.as_bytes()[..b_len]);
    let same = a_blank.iter().zip(b_blank).take_while(|(a, b)| a == b);
    let same = same.count();
    let count = |blank: &[u8]| {
        let spaces = blank.iter().filter(|byte| **byte == b' ').count();
        (spaces, blank.len() - spaces)
    };
    let (a_spaces, a_tabs) = count(&a_blank[same..]);
    let (b_spaces, b_tabs) = count(&b_blank[same..]);
    if (a_spaces > 0 && a_tabs > 0) || (b_spaces > 0 && b_tabs > 0) {
        return (0, false);
    }
    let (tabs, spaces) = (a_tabs.abs_diff(b_tabs), a_spaces.abs_diff(b_spaces));
    if tabs > 0 {
        let per_tab = if spaces % tabs == 0 { spaces / tabs } else { 0 };
        return (per_tab, false);
    }
    let aligned = spaces > 0
        && b_spaces > 0
        && a.as_bytes().get(b_spaces - 1) == Some(&b' ')
        && b.as_bytes().get(b_spaces).is_some_and(|byte| *byte != b' ')
        && a.ends_with(',');
    (spaces, aligned)
}
```

Change `crates/editor/src/options.rs`:

```diff
--- a/crates/editor/src/options.rs
+++ b/crates/editor/src/options.rs
@@ -1,6 +1,6 @@
 //! Editor settings, with VS Code 1.150.0's defaults and limits. Follows
-//! `src/vs/editor/common/config/fontInfo.ts` and `editorOptions.ts`. They are read from
-//! `settings.json` from P10 on.
+//! `src/vs/editor/common/config/fontInfo.ts` and `editorOptions.ts`. The `settings` crate
+//! reads them from `settings.json`.
 
 const DEFAULT_FAMILIES: [&str; 2] = ["Consolas", "Courier New"];
 const DEFAULT_FONT_SIZE: f32 = 14.0;
@@ -39,8 +39,13 @@ pub struct EditorOptions {
     pub font: FontOptions,
     pub line_numbers: LineNumbers,
     pub tab_size: usize,
+    /// `editor.indentSize`: the width of one step. `None` is the tab size.
+    pub indent_size: Option<usize>,
     /// `editor.insertSpaces`: indent with spaces.
     pub insert_spaces: bool,
+    /// `editor.detectIndentation`: an editor takes the three settings above from its text, where
+    /// that has indentation.
+    pub detect_indentation: bool,
     /// `editor.useTabStops`: Backspace and Shift+Tab remove whitespace up to a tab stop.
     pub use_tab_stops: bool,
     /// `editor.trimAutoWhitespace`: remove indentation that Enter or Tab added when the cursor
@@ -61,7 +66,9 @@ impl Default for EditorOptions {
             font: FontOptions::default(),
             line_numbers: LineNumbers::On,
             tab_size: 4,
+            indent_size: None,
             insert_spaces: true,
+            detect_indentation: true,
             use_tab_stops: true,
             trim_auto_whitespace: true,
             word_separators: r#"`~!@#$%^&*()-=+[{]}\|;:'",.<>/?"#.into(),
```

Change `crates/editor/src/editor.rs`:

```diff
--- a/crates/editor/src/editor.rs
+++ b/crates/editor/src/editor.rs
@@ -8,6 +8,7 @@ use crate::column_select::ColumnSelect;
 use crate::cursor::Cursor;
 use crate::cursors::Cursors;
 use crate::edit::EditKind;
+use crate::guess::guess_indentation;
 use crate::multi_cursor::Occurrences;
 
 /// How many cursor positions [`Editor::cursor_undo`] remembers.
@@ -18,6 +19,9 @@ const CURSOR_UNDO_LIMIT: usize = 50;
 pub struct Editor {
     pub(crate) model: TextModel,
     pub(crate) cursors: Cursors,
+    /// As the user set them.
+    settings: EditorOptions,
+    /// The same, with the indentation of the text.
     options: EditorOptions,
     /// Lines that Page Up and Page Down move.
     pub(crate) page_lines: usize,
@@ -34,9 +38,10 @@ pub struct Editor {
 impl Editor {
     pub fn new(buffer: TextBuffer, options: EditorOptions) -> Self {
         Self {
+            options: for_text(&options, &buffer),
+            settings: options,
             model: TextModel::new(buffer),
             cursors: Cursors::new(),
-            options,
             page_lines: 1,
             column_select: None,
             cursor_history: Vec::new(),
@@ -50,10 +55,35 @@ impl Editor {
         self.model.buffer()
     }
 
+    /// The settings in use. The indentation can be that of the text.
     pub fn options(&self) -> &EditorOptions {
         &self.options
     }
 
+    /// Takes new settings. What was detected in the text stays, unless the user changed how to
+    /// indent.
+    pub fn set_options(&mut self, options: EditorOptions) {
+        let indentation = |options: &EditorOptions| {
+            (
+                options.detect_indentation,
+                options.tab_size,
+                options.indent_size,
+                options.insert_spaces,
+            )
+        };
+        self.options = if indentation(&options) == indentation(&self.settings) {
+            EditorOptions {
+                tab_size: self.options.tab_size,
+                indent_size: self.options.indent_size,
+                insert_spaces: self.options.insert_spaces,
+                ..options.clone()
+            }
+        } else {
+            for_text(&options, self.buffer())
+        };
+        self.settings = options;
+    }
+
     /// Goes up with every change of the text.
     pub fn version(&self) -> u64 {
         self.model.version()
@@ -75,6 +105,11 @@ impl Editor {
         self.options.tab_size.max(1)
     }
 
+    /// The width of one step of indentation, at least 1.
+    pub(crate) fn indent_size(&self) -> usize {
+        self.options.indent_size.unwrap_or(self.tab_size()).max(1)
+    }
+
     /// Sets how many lines fit in the view. Page Up and Page Down move two fewer.
     pub fn set_view_lines(&mut self, lines: usize) {
         self.page_lines = lines.saturating_sub(2).max(1);
@@ -145,14 +180,15 @@ impl Editor {
         }
     }
 
-    /// `removeSecondaryCursors`, or `cancelSelection` when there is one cursor.
-    pub fn cancel(&mut self) {
-        let primary = self.cursors.primary();
-        if self.cursors.all().len() > 1 {
-            self.move_cursors_to(vec![primary]);
-        } else if primary.has_selection() {
-            self.move_cursors_to(vec![Cursor::at(primary.head)]);
-        }
+    /// `removeSecondaryCursors`
+    pub fn remove_secondary_cursors(&mut self) {
+        self.move_cursors_to(vec![self.cursors.primary()]);
+    }
+
+    /// `cancelSelection`
+    pub fn cancel_selection(&mut self) {
+        let head = self.cursors.primary().head;
+        self.move_cursors_to(vec![Cursor::at(head)]);
     }
 
     /// `editor.action.selectAll`.
@@ -182,6 +218,18 @@ impl Editor {
     }
 }
 
+/// The settings for a text, with its own indentation where that can be told.
+fn for_text(settings: &EditorOptions, buffer: &TextBuffer) -> EditorOptions {
+    let mut options = settings.clone();
+    if options.detect_indentation {
+        (options.tab_size, options.insert_spaces) =
+            guess_indentation(buffer, options.tab_size, options.insert_spaces);
+        // As in VS Code, also when nothing was found.
+        options.indent_size = None;
+    }
+    options
+}
+
 /// The start of the next line, or the end of the last line.
 pub(crate) fn line_end_or_next(buffer: &TextBuffer, line: usize) -> Position {
     if line < buffer.line_count() {
```

Change `crates/editor/src/indent.rs`:

```diff
--- a/crates/editor/src/indent.rs
+++ b/crates/editor/src/indent.rs
@@ -38,12 +38,21 @@ impl Editor {
         self.execute(EditKind::Other, (true, true), changes);
     }
 
-    /// `outdent`
+    /// `editor.action.indentLines`
+    pub fn indent_lines(&mut self) {
+        self.shift_all(true);
+    }
+
+    /// `outdent` and `editor.action.outdentLines`
     pub fn outdent(&mut self) {
+        self.shift_all(false);
+    }
+
+    fn shift_all(&mut self, more: bool) {
         let changes = self
             .selections()
             .into_iter()
-            .map(|s| self.shift(s, false))
+            .map(|s| self.shift(s, more))
             .collect();
         self.execute(EditKind::Other, (true, true), changes);
     }
@@ -72,7 +81,7 @@ impl Editor {
         // Up to the next tab stop.
         let text = if self.options().insert_spaces {
             let visible = visible_column(&line, range.start.column, self.tab_size());
-            " ".repeat(next_stop(visible, self.tab_size()) - visible)
+            " ".repeat(next_stop(visible, self.indent_size()) - visible)
         } else {
             "\t".into()
         };
@@ -120,21 +129,21 @@ impl Editor {
             let (end, new_text) = if stops {
                 let visible = visible_column(&text, indentation + 1, self.tab_size());
                 let stop = if more {
-                    next_stop(visible, self.tab_size())
+                    next_stop(visible, self.step())
                 } else {
-                    previous_stop(visible, self.tab_size())
+                    previous_stop(visible, self.step())
                 };
-                (indentation + 1, self.indentation(stop / self.tab_size()))
+                (indentation + 1, self.indentation(stop / self.step()))
             } else if more {
                 (1, self.indentation(1))
             } else {
-                // One tab, or as many spaces as a tab is wide.
+                // One tab, or as many spaces as a step is wide.
                 let spaces = text
                     .chars()
-                    .take(self.tab_size())
+                    .take(self.indent_size())
                     .take_while(|c| *c == ' ')
                     .count();
-                let tab = text.chars().nth(spaces) == Some('\t') && spaces < self.tab_size();
+                let tab = text.chars().nth(spaces) == Some('\t') && spaces < self.indent_size();
                 (spaces + usize::from(tab) + 1, String::new())
             };
             change
@@ -148,23 +157,33 @@ impl Editor {
         change
     }
 
+    /// How wide the indentation of one step is drawn.
+    fn step(&self) -> usize {
+        if self.options().insert_spaces {
+            self.indent_size()
+        } else {
+            self.tab_size()
+        }
+    }
+
     /// Indentation of this many steps, in tabs or spaces.
     fn indentation(&self, steps: usize) -> String {
         if self.options().insert_spaces {
-            " ".repeat(steps * self.tab_size())
+            " ".repeat(steps * self.indent_size())
         } else {
             "\t".repeat(steps)
         }
     }
 
-    /// Indentation of the same width in the tabs or spaces of the settings.
+    /// Indentation of the same width in the tabs or spaces of the settings. As in VS Code, a tab
+    /// counts as one step here.
     fn normalized(&self, indentation: &str) -> String {
-        let visible = visible_column(indentation, usize::MAX, self.tab_size());
+        let visible = visible_column(indentation, usize::MAX, self.indent_size());
         if self.options().insert_spaces {
             return " ".repeat(visible);
         }
-        let spaces = " ".repeat(visible % self.tab_size());
-        self.indentation(visible / self.tab_size()) + &spaces
+        let spaces = " ".repeat(visible % self.indent_size());
+        self.indentation(visible / self.indent_size()) + &spaces
     }
 }
 
```

Change `crates/editor/src/typing.rs`:

```diff
--- a/crates/editor/src/typing.rs
+++ b/crates/editor/src/typing.rs
@@ -55,9 +55,10 @@ impl Editor {
 
     /// `deleteLeft`
     pub fn delete_left(&mut self) {
-        let (tab_size, use_tab_stops) = (self.tab_size(), self.options().use_tab_stops);
+        let tab_size = self.tab_size();
+        let stops = self.options().use_tab_stops.then(|| self.indent_size());
         self.delete(EditKind::DeletingLeft, |buffer, at| {
-            before_backspace(buffer, at, tab_size, use_tab_stops)
+            before_backspace(buffer, at, tab_size, stops)
         });
     }
 
@@ -93,12 +94,13 @@ impl Editor {
     }
 }
 
-/// What Backspace deletes up to. In the indentation that is the tab stop before it.
+/// What Backspace deletes up to. In the indentation that is the stop before it, if it uses `stops`
+/// of this width.
 fn before_backspace(
     buffer: &TextBuffer,
     at: Position,
     tab_size: usize,
-    use_tab_stops: bool,
+    stops: Option<usize>,
 ) -> Position {
     if at.column == 1 {
         return left(buffer, at);
@@ -106,8 +108,8 @@ fn before_backspace(
     let line = buffer.line(at.line);
     let text_start = buffer.first_non_whitespace_column(at.line);
     let in_indentation = text_start.is_none_or(|start| at.column <= start);
-    let column = if use_tab_stops && in_indentation {
-        let stop = previous_stop(visible_column(&line, at.column, tab_size), tab_size);
+    let column = if let Some(size) = stops.filter(|_| in_indentation) {
+        let stop = previous_stop(visible_column(&line, at.column, tab_size), size);
         column_at_visible(&line, stop, tab_size)
     } else {
         after_delete_left(&line, at.column)
```

Change `crates/ui/src/editor_keys.rs`:

```diff
--- a/crates/ui/src/editor_keys.rs
+++ b/crates/ui/src/editor_keys.rs
@@ -125,7 +125,7 @@ impl EditorView {
         let editor = &mut self.editor;
         let mut reveal = Reveal::All;
         match id {
-            "cancelSelection" => editor.cancel(),
+            "cancelSelection" => editor.cancel_selection(),
             "editor.action.selectAll" => {
                 editor.select_all();
                 // As in VS Code, the text does not scroll.
```

- [ ] **Step 5: Run the tests, and see them pass**

Run: `cargo test -p editor -p ui`
Expect: PASS.

- [ ] **Step 6: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/editor crates/ui
git commit -m "feat(editor): detect how a text is indented"
```

---

### Task 2: Read `settings.json`

**Files:**
- Create: `crates/settings/Cargo.toml`, `crates/settings/src/lib.rs`, `json.rs`, `values.rs`
- Modify: `scripts/check-gpui-boundary.ps1`, `Cargo.lock`
- Test: at the bottom of `json.rs` and `values.rs`

**Interfaces:**
- Consumes: `EditorOptions`, `FontOptions` and `LineNumbers` from `editor`, with the fields from Task 1; `buffer::Eol`.
- Produces:
  - `settings::Settings { editor: EditorOptions, eol: Eol }`, with `Default`
  - `Settings::parse(text: &str) -> Result<Settings, String>`: the error is for the user. An empty text gives the defaults.
  - Inside the crate: `json::parse(text: &str) -> Result<Option<serde_json::Value>, String>`, where `None` is a text without a value

The settings are `files.eol` and, with `editor.` in front: `fontFamily`, `fontSize`, `fontWeight`, `lineHeight`, `fontLigatures`, `lineNumbers`, `tabSize`, `indentSize`, `insertSpaces`, `detectIndentation`, `useTabStops`, `trimAutoWhitespace`, `wordSeparators`, `emptySelectionClipboard`, `multiCursorPaste` and `scrollBeyondLastLine`.

- [ ] **Step 1: Write the failing tests**

Create `crates/settings/Cargo.toml`:

```toml
[package]
name = "settings"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
publish.workspace = true

[lints]
workspace = true

[dependencies]
buffer.workspace = true
editor.workspace = true
jsonc-parser = { version = "0.34.2", features = ["serde"] }
serde_json = "1.0.157"
```

Create `crates/settings/src/lib.rs`:

```rust
//! The user's `settings.json`, with VS Code 1.150.0's keys and defaults. Reads text, not files: the
//! caller finds and reads those.

mod json;
mod values;

pub use values::Settings;
```

Create `crates/settings/src/json.rs`:

```rust
#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn comments_and_commas_are_forgiven() {
        let text = "\u{feff}// one\n{ /* two */ \"a\": [1, 2,], \"b\": true \"c\": null, }";
        let value = json!({ "a": [1, 2], "b": true, "c": null });
        assert_eq!(parse(text), Ok(Some(value)));
    }

    #[test]
    fn a_text_can_have_no_value() {
        assert_eq!(parse(""), Ok(None));
        assert_eq!(parse(" // nothing\n"), Ok(None));
    }

    #[test]
    fn an_error_names_the_line() {
        let error = parse("{\n  \"a\": \n}").unwrap_err();
        assert!(error.contains("line 3"), "{error}");
        for text in ["{ a: 1 }", "{ 'a': 1 }", "{ \"a\": 0x10 }", "{ \"a\": 1"] {
            assert!(parse(text).is_err(), "{text}");
        }
    }
}
```

Create `crates/settings/src/values.rs`:

```rust
#[cfg(test)]
mod tests {
    use editor::FontOptions;

    use super::*;

    #[test]
    fn every_setting_is_read() {
        let text = r#"{
            // As in VS Code.
            "editor.fontFamily": "'Cascadia Code'",
            "editor.fontSize": 16.5,
            "editor.fontWeight": "bold",
            "editor.lineHeight": 1.5,
            "editor.fontLigatures": true,
            "editor.lineNumbers": "relative",
            "editor.tabSize": 2,
            "editor.indentSize": 3,
            "editor.insertSpaces": false,
            "editor.detectIndentation": false,
            "editor.useTabStops": false,
            "editor.trimAutoWhitespace": false,
            "editor.wordSeparators": "-",
            "editor.emptySelectionClipboard": false,
            "editor.multiCursorPaste": "full",
            "editor.scrollBeyondLastLine": false,
            "files.eol": "\n",
        }"#;
        let expected = Settings {
            editor: EditorOptions {
                font: FontOptions {
                    family: "'Cascadia Code'".into(),
                    size: 16.5,
                    weight: 700.0,
                    line_height: 1.5,
                    ligatures: true,
                },
                line_numbers: LineNumbers::Relative,
                tab_size: 2,
                indent_size: Some(3),
                insert_spaces: false,
                detect_indentation: false,
                use_tab_stops: false,
                trim_auto_whitespace: false,
                word_separators: "-".into(),
                empty_selection_clipboard: false,
                spread_paste: false,
                scroll_beyond_last_line: false,
            },
            eol: Eol::Lf,
        };
        assert_eq!(Settings::parse(text), Ok(expected));
    }

    #[test]
    fn unknown_and_invalid_settings_change_nothing() {
        let text = r#"{
            "workbench.colorTheme": "Default Dark+",
            "[rust]": { "editor.tabSize": 8 },
            "editor.fontSize": "large",
            "editor.fontFamily": 3,
            "editor.tabSize": [2],
            "editor.indentSize": "tabSize",
            "editor.insertSpaces": null,
            "editor.multiCursorPaste": "some",
            "files.eol": "auto"
        }"#;
        assert_eq!(Settings::parse(text), Ok(Settings::default()));
        assert_eq!(Settings::parse(""), Ok(Settings::default()));
        assert!(Settings::parse("[]").is_err());
    }

    #[test]
    fn numbers_and_flags_can_be_in_quotes() {
        let text = r#"{
            "editor.tabSize": "300",
            "editor.insertSpaces": "false",
            "editor.fontWeight": "600",
            "editor.lineNumbers": "none"
        }"#;
        let editor = Settings::parse(text).unwrap().editor;
        assert_eq!(editor.tab_size, 100, "the largest that VS Code allows");
        assert!(!editor.insert_spaces);
        assert_eq!(editor.font.weight, 600.0);
        assert_eq!(editor.line_numbers, LineNumbers::Off);
    }
}
```

- [ ] **Step 2: Run them, and see them fail**

Run: `cargo test -p settings`
Expect: it does not compile: ``unresolved import `values::Settings` ``.

- [ ] **Step 3: Write the code**

Put this above the tests in `crates/settings/src/json.rs`:

```rust
//! JSON with comments, as VS Code reads its own files: a comma too many or too few is fine.

use jsonc_parser::{ParseOptions, parse_to_serde_value};
use serde_json::Value;

/// The value in a text, or `None` when there is only white space and comments. The error is for
/// the user and names the line.
pub(crate) fn parse(text: &str) -> Result<Option<Value>, String> {
    let options = ParseOptions {
        allow_comments: true,
        allow_trailing_commas: true,
        allow_missing_commas: true,
        allow_loose_object_property_names: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_non_finite_numbers: false,
        allow_extended_string_escapes: false,
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    parse_to_serde_value(text, &options).map_err(|err| err.to_string())
}
```

Put this above the tests in `crates/settings/src/values.rs`:

```rust
//! The settings this app knows. Follows the `validate` functions of VS Code 1.150.0's
//! `src/vs/editor/common/config/editorOptions.ts` and `_readModelOptions` in
//! `src/vs/editor/common/services/modelService.ts`.

use buffer::Eol;
use editor::{EditorOptions, LineNumbers};
use serde_json::{Map, Value};

use crate::json;

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub editor: EditorOptions,
    /// `files.eol`: for new files, and for files without a line break.
    pub eol: Eol,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            editor: EditorOptions::default(),
            eol: if cfg!(windows) { Eol::CrLf } else { Eol::Lf },
        }
    }
}

impl Settings {
    /// Reads the text of `settings.json`. What is not in it, not known or not valid has its
    /// default. The error is for the user.
    pub fn parse(text: &str) -> Result<Self, String> {
        let object = match json::parse(text)? {
            Some(Value::Object(object)) => object,
            Some(_) => return Err("Expected an object: { ... }".into()),
            None => Map::new(),
        };
        let mut settings = Self::default();
        for (name, value) in &object {
            settings.set(name, value);
        }
        Ok(settings)
    }

    fn set(&mut self, name: &str, value: &Value) {
        let editor = &mut self.editor;
        match name {
            "files.eol" => match value.as_str() {
                Some("\n") => self.eol = Eol::Lf,
                Some("\r\n") => self.eol = Eol::CrLf,
                _ => {}
            },
            "editor.fontFamily" => set(&mut editor.font.family, text(value)),
            "editor.fontSize" => set(&mut editor.font.size, number(value).map(|n| n as f32)),
            "editor.fontWeight" => set(&mut editor.font.weight, weight(value)),
            "editor.lineHeight" => {
                set(
                    &mut editor.font.line_height,
                    number(value).map(|n| n as f32),
                );
            }
            "editor.fontLigatures" => set(&mut editor.font.ligatures, ligatures(value)),
            "editor.lineNumbers" => {
                editor.line_numbers = match value.as_str() {
                    Some("on") => LineNumbers::On,
                    Some("relative") => LineNumbers::Relative,
                    Some("interval") => LineNumbers::Interval,
                    // As in VS Code, for anything else too.
                    _ => LineNumbers::Off,
                };
            }
            "editor.tabSize" => set(&mut editor.tab_size, width(value)),
            "editor.indentSize" => editor.indent_size = width(value),
            "editor.insertSpaces" => set(&mut editor.insert_spaces, flag(value)),
            "editor.detectIndentation" => set(&mut editor.detect_indentation, flag(value)),
            "editor.useTabStops" => set(&mut editor.use_tab_stops, flag(value)),
            "editor.trimAutoWhitespace" => set(&mut editor.trim_auto_whitespace, flag(value)),
            "editor.wordSeparators" => set(&mut editor.word_separators, text(value)),
            "editor.emptySelectionClipboard" => {
                set(&mut editor.empty_selection_clipboard, flag(value));
            }
            "editor.multiCursorPaste" => match value.as_str() {
                Some("spread") => editor.spread_paste = true,
                Some("full") => editor.spread_paste = false,
                _ => {}
            },
            "editor.scrollBeyondLastLine" => set(&mut editor.scroll_beyond_last_line, flag(value)),
            _ => {}
        }
    }
}

fn set<T>(setting: &mut T, value: Option<T>) {
    if let Some(value) = value {
        *setting = value;
    }
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

/// Also one in quotes, like a number.
fn flag(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(flag) => Some(*flag),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok().filter(|n: &f64| n.is_finite()),
        _ => None,
    }
}

/// The width of a tab or of one step of indentation.
fn width(value: &Value) -> Option<usize> {
    number(value).map(|width| width.clamp(1.0, 100.0) as usize)
}

fn weight(value: &Value) -> Option<f32> {
    match value.as_str() {
        Some("normal") => Some(400.0),
        Some("bold") => Some(700.0),
        _ => number(value).map(|weight| weight as f32),
    }
}

/// VS Code also takes a list of font features. Any list turns ligatures on here.
fn ligatures(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(on) => Some(*on),
        Value::String(features) => Some(!features.is_empty() && features != "false"),
        _ => None,
    }
}
```

Change `scripts/check-gpui-boundary.ps1`:

```diff
--- a/scripts/check-gpui-boundary.ps1
+++ b/scripts/check-gpui-boundary.ps1
@@ -13,8 +13,8 @@ Prints OK and exits 0, or one FAIL line per problem and exits 1.
 $ErrorActionPreference = 'Stop'
 $gpuiCrates = @('gpui', 'gpui_platform')
 # Keep in step with the Global Constraints of the P03 plan and the CI linux job.
-$uiFree = @('agent', 'ai', 'backend', 'bench', 'buffer', 'editor', 'exthost', 'fuzzy', 'git',
-    'lsp', 'search', 'state', 'syntax', 'terminal', 'theme')
+$uiFree = @('agent', 'ai', 'backend', 'bench', 'buffer', 'editor', 'encoding', 'exthost',
+    'fuzzy', 'git', 'lsp', 'search', 'settings', 'state', 'syntax', 'terminal', 'theme')
 
 $json = cargo metadata --format-version 1 --no-deps --locked
 if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed' }
```

- [ ] **Step 4: Run the tests, and see them pass**

Run: `cargo test -p settings; pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`
Expect: PASS, and a line that starts with `OK`.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add Cargo.lock crates/settings scripts/check-gpui-boundary.ps1
git commit -m "feat(settings): read settings.json"
```

---

### Task 3: Read keys and when-clauses

**Files:**
- Create: `crates/settings/src/chord.rs`, `when.rs`
- Modify: `crates/settings/src/lib.rs`
- Test: at the bottom of `chord.rs` and `when.rs`

**Interfaces:**
- Consumes: the crate from Task 2.
- Produces:
  - `Chord { ctrl: bool, shift: bool, alt: bool, win: bool, key: String }`: one key with its modifiers
  - `parse_chords(text: &str) -> Result<Vec<Chord>, String>`: `"ctrl+k ctrl+s"` gives two
  - `Context`, with `Default`, `set_flag(&mut self, key: impl Into<String>)` and `set_text(&mut self, key: impl Into<String>, value: impl Into<String>)`
  - `When`, with `When::parse(text: &str) -> Result<When, String>`, `matches(&self, &Context) -> bool`, `implies(&self, &When) -> bool`, and a `Default` that is always true

A clause is kept as a list of alternatives, each a sorted list of terms that must all be true. That makes `implies` a comparison of sets, as in VS Code.

- [ ] **Step 1: Write the failing tests**

Change `crates/settings/src/lib.rs`:

```diff
--- a/crates/settings/src/lib.rs
+++ b/crates/settings/src/lib.rs
@@ -1,7 +1,11 @@
-//! The user's `settings.json`, with VS Code 1.150.0's keys and defaults. Reads text, not files: the
-//! caller finds and reads those.
+//! The user's `settings.json`, keys and when-clauses, with VS Code 1.150.0's names and defaults.
+//! Reads text, not files: the caller finds and reads those.
 
+mod chord;
 mod json;
 mod values;
+mod when;
 
+pub use chord::{Chord, parse_chords};
 pub use values::Settings;
+pub use when::{Context, When};
```

Create `crates/settings/src/chord.rs`:

```rust
/// Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
/// `src/vs/workbench/services/keybinding/test/browser/keybindingIO.test.ts`.
#[cfg(test)]
mod tests {
    use super::*;

    /// `modifiers` has a letter for each: c, s, a and w.
    fn chord(modifiers: &str, key: &str) -> Chord {
        Chord {
            ctrl: modifiers.contains('c'),
            shift: modifiers.contains('s'),
            alt: modifiers.contains('a'),
            win: modifiers.contains('w'),
            key: key.into(),
        }
    }

    #[test]
    fn modifiers_and_keys() {
        for (text, modifiers, key) in [
            ("0", "", "0"),
            ("a", "", "a"),
            ("up", "", "up"),
            ("f12", "", "f12"),
            ("alt+a", "a", "a"),
            ("ctrl+a", "c", "a"),
            ("shift+a", "s", "a"),
            ("win+a", "w", "a"),
            ("meta+a", "w", "a"),
            ("cmd+a", "w", "a"),
            ("ctrl+shift+alt+win+a", "csaw", "a"),
            ("ctrl-shift-alt-win-a", "csaw", "a"),
            (" ctrl-shift-alt-win-A ", "csaw", "a"),
            ("ctrl+-", "c", "-"),
            ("ctrl--", "c", "-"),
            ("ctrl+\\", "c", "\\"),
            ("OEM_1", "", ";"),
            ("ctrl+OEM_PLUS", "c", "="),
            ("OEM_7", "", "'"),
        ] {
            assert_eq!(
                parse_chords(text),
                Ok(vec![chord(modifiers, key)]),
                "{text}"
            );
        }
        let two = vec![chord("c", "a"), chord("c", "up")];
        assert_eq!(parse_chords("ctrl+a ctrl+up"), Ok(two));
    }

    #[test]
    fn keys_that_do_not_work() {
        for text in [
            "", " ", "ctrl+", "ctrl", "ctrl++", "f25", "f01", "numpad1", "[KeyA]", "é",
        ] {
            assert!(parse_chords(text).is_err(), "{text}");
        }
    }
}
```

Create `crates/settings/src/when.rs`:

```rust
/// Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
/// `src/vs/platform/contextkey/test/common/{parser,contextkey}.test.ts`, and
/// `contextIsEntirelyIncluded` in
/// `src/vs/platform/keybinding/test/common/keybindingResolver.test.ts`.
#[cfg(test)]
mod tests {
    use super::*;

    fn term_text(term: &Term) -> String {
        match term {
            Term::Has(key) => key.clone(),
            Term::Not(key) => format!("!{key}"),
            Term::Equals(key, value) => format!("{key} == '{value}'"),
            Term::NotEquals(key, value) => format!("{key} != '{value}'"),
            Term::In(key, list) => format!("{key} in '{list}'"),
            Term::NotIn(key, list) => format!("{key} not in '{list}'"),
            Term::Greater(key, value) => format!("{key} > {value}"),
            Term::GreaterEquals(key, value) => format!("{key} >= {value}"),
            Term::Smaller(key, value) => format!("{key} < {value}"),
            Term::SmallerEquals(key, value) => format!("{key} <= {value}"),
        }
    }

    /// As VS Code writes it: single terms first.
    fn text(when: &When) -> String {
        let mut all: Vec<_> = when.0.iter().collect();
        all.sort_by_key(|terms| terms.len() > 1);
        let join = |terms: &BTreeSet<Term>| {
            let terms: Vec<String> = terms.iter().map(term_text).collect();
            terms.join(" && ")
        };
        let all: Vec<String> = all.into_iter().map(join).collect();
        all.join(" || ")
    }

    #[test]
    fn clauses_are_worked_out() {
        for (clause, expected) in [
            ("foo", "foo"),
            ("!foo", "!foo"),
            ("foo || (bar || baz)", "bar || baz || foo"),
            (
                "(foo || bar) && (jee || jar)",
                "bar && jar || bar && jee || foo && jar || foo && jee",
            ),
            ("foo.bar==enabled", "foo.bar == 'enabled'"),
            ("foo.bar == 'enabled'", "foo.bar == 'enabled'"),
            ("foo.bar:zed==completed", "foo.bar:zed == 'completed'"),
            ("a && b || c", "c || a && b"),
            (
                "fooBar && baz.jar && fee.bee<K-loo+1>",
                "baz.jar && fee.bee<K-loo+1> && fooBar",
            ),
            ("foo.barBaz<C-r> < 2", "foo.barBaz<C-r> < 2"),
            ("foo.bar >= -1", "foo.bar >= -1"),
            ("foo.bar <= -1", "foo.bar <= -1"),
            ("view == a-b\u{a0}&& c-d", "c-d && view == 'a-b'"),
            ("!cmake:hide && cmake:on", "cmake:on && !cmake:hide"),
            ("!(foo && bar)", "!bar || !foo"),
            (
                "!(foo && bar || boar) || deer",
                "deer || !bar && !boar || !boar && !foo",
            ),
            ("!(!foo)", "foo"),
            ("state == \"stopped\"", "state == '\"stopped\"'"),
            ("a == true && b != true", "a && !b"),
            ("a == 'true'", "a == 'true'"),
            ("languageId == in", "languageId == 'in'"),
            ("a === b && c !== d", "a == 'b' && c != 'd'"),
            ("a not in b", "a not in 'b'"),
            ("foo ==", "foo == ''"),
            ("true && a", "a"),
        ] {
            assert_eq!(text(&When::parse(clause).unwrap()), expected, "{clause}");
        }
        assert_eq!(When::parse("a || !a"), Ok(When::constant(true)));
        assert_eq!(When::parse("a && !a"), Ok(When::constant(false)));
    }

    #[test]
    fn mistakes_are_reported() {
        for (clause, part) in [
            ("", "empty"),
            ("/foo", "'/' at 1"),
            ("!b == 'true'", "'==' at 4"),
            ("!foo &&  in bar", "'in' at 10"),
            ("vim<c-r> == 1 && vim<2<=3", "'=' at 24"),
            ("foo && 'bar", "quote"),
            ("config.foo &&  &&bar", "'&&' at 16"),
            ("!!foo", "'!' at 2"),
            (" viewItem == VSCode WorkSpace", "'WorkSpace' at 21"),
            ("(a && b", "too early"),
            ("a =~ /b/", "'/' at 6"),
            ("a =~ 'b'", "Regular expressions"),
        ] {
            let error = When::parse(clause).unwrap_err();
            assert!(error.contains(part), "{clause}: {error}");
        }
    }

    #[test]
    fn a_clause_is_true_or_false_in_a_context() {
        let mut context = Context::default();
        context.set_flag("a");
        context.set_text("b", "b");
        context.set_text("d", "d");
        context.set_text("n", "5");
        context.set_text("empty", "");
        for (clause, expected) in [
            ("a", true),
            ("!a", false),
            ("a == true", true),
            ("a == 'true'", false),
            ("missing", false),
            ("!missing", true),
            ("missing == ''", false),
            ("empty", false),
            ("b == b && !c || d == e", true),
            ("b != b || c", false),
            ("b != c", true),
            ("n > 4 && n >= 5 && n < 6 && n <= 5", true),
            ("n > 5 || b < 3 || missing < 3", false),
            ("b in d", false),
            ("b not in d", true),
            ("true", true),
            ("false", false),
            ("isWindows", cfg!(windows)),
            ("!isWindows", !cfg!(windows)),
        ] {
            let when = When::parse(clause).unwrap();
            assert_eq!(when.matches(&context), expected, "{clause}");
        }
    }

    #[test]
    fn one_clause_implies_another() {
        let when = |clause| When::parse(clause).unwrap();
        for (a, b) in [
            ("true", "true"),
            ("key1", "true"),
            ("key1", "key1"),
            ("!key1", "!key1"),
            ("key1 && key1 && key2 && key2", "key2"),
            ("key1 && key2", "key1"),
            ("key1", "key1 || key2"),
            ("key1 || !key1", "key2 || !key2"),
            ("key1", "key1 || key2 && key3"),
        ] {
            assert!(when(a).implies(&when(b)), "{a} implies {b}");
        }
        for (a, b) in [
            ("key1", "!key1"),
            ("!key1", "key1"),
            ("key1 && key2", "key3"),
            ("key1", "key2"),
            ("key1 || key2", "key2"),
            ("true", "key2"),
        ] {
            assert!(!when(a).implies(&when(b)), "{a} does not imply {b}");
        }
    }
}
```

- [ ] **Step 2: Run them, and see them fail**

Run: `cargo test -p settings`
Expect: it does not compile: ``unresolved imports `chord::Chord`, `chord::parse_chords` ``.

- [ ] **Step 3: Write the code**

Put this above the tests in `crates/settings/src/chord.rs`:

```rust
//! Keys as `keybindings.json` writes them. Follows VS Code 1.150.0's
//! `src/vs/base/common/keybindingParser.ts` and the key names of `keyCodes.ts`.

/// One key with its modifiers, such as `ctrl+k`. A binding is one or more, pressed in turn.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Chord {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub win: bool,
    /// VS Code's name, in lower case. A character is the one on a US keyboard without Shift.
    pub key: String,
}

/// Names of more than one character, without `f1` to `f24`.
const NAMES: [&str; 18] = [
    "left",
    "up",
    "right",
    "down",
    "pageup",
    "pagedown",
    "end",
    "home",
    "tab",
    "enter",
    "escape",
    "space",
    "backspace",
    "delete",
    "insert",
    "contextmenu",
    "browserback",
    "browserforward",
];

/// Windows' names for keys, which VS Code accepts too.
const OEM_NAMES: [(&str, &str); 11] = [
    ("oem_1", ";"),
    ("oem_plus", "="),
    ("oem_comma", ","),
    ("oem_minus", "-"),
    ("oem_period", "."),
    ("oem_2", "/"),
    ("oem_3", "`"),
    ("oem_4", "["),
    ("oem_5", "\\"),
    ("oem_6", "]"),
    ("oem_7", "'"),
];

/// Reads keys such as `ctrl+k ctrl+d`. The error is for the user.
pub fn parse_chords(text: &str) -> Result<Vec<Chord>, String> {
    let chords: Result<Vec<Chord>, String> = text.split_whitespace().map(parse_chord).collect();
    match chords {
        Ok(chords) if chords.is_empty() => Err("The key is empty.".into()),
        chords => chords,
    }
}

fn parse_chord(text: &str) -> Result<Chord, String> {
    let lower = text.to_lowercase();
    let mut rest = lower.as_str();
    let mut chord = Chord::default();
    'modifiers: loop {
        for (name, modifier) in [
            ("ctrl", &mut chord.ctrl),
            ("shift", &mut chord.shift),
            ("alt", &mut chord.alt),
        ] {
            if let Some(after) = after_modifier(rest, name) {
                (*modifier, rest) = (true, after);
                continue 'modifiers;
            }
        }
        for name in ["meta", "win", "cmd"] {
            if let Some(after) = after_modifier(rest, name) {
                (chord.win, rest) = (true, after);
                continue 'modifiers;
            }
        }
        break;
    }
    chord.key = key_name(rest).ok_or_else(|| format!("The key '{text}' is not supported."))?;
    Ok(chord)
}

fn after_modifier<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.strip_prefix(name)?.strip_prefix(['+', '-'])
}

fn key_name(name: &str) -> Option<String> {
    if let Some((_, key)) = OEM_NAMES.iter().find(|(oem, _)| *oem == name) {
        return Some((*key).into());
    }
    let mut chars = name.chars();
    let known = match (chars.next(), chars.as_str()) {
        (Some(c), "") => c.is_ascii_alphanumeric() || "`-=[]\\;',./".contains(c),
        (Some('f'), number) => (1..=24).any(|n: u32| n.to_string() == number),
        _ => false,
    };
    (known || NAMES.contains(&name)).then(|| name.into())
}
```

Put this above the tests in `crates/settings/src/when.rs`:

```rust
//! When-clauses, such as `editorTextFocus && !editorReadonly`. Follows VS Code 1.150.0's
//! `src/vs/platform/contextkey/common/{contextkey,scanner}.ts`. Matching with a regular
//! expression (`=~`) is not supported: no context key has a text to match yet.

use std::collections::{BTreeSet, HashMap};

/// What is true at the place that has the focus.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Context(HashMap<String, Option<String>>);

impl Context {
    /// Makes a key true.
    pub fn set_flag(&mut self, key: impl Into<String>) {
        self.0.insert(key.into(), None);
    }

    pub fn set_text(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.0.insert(key.into(), Some(value.into()));
    }

    /// As in JavaScript, where an empty text is false.
    fn is_true(&self, key: &str) -> bool {
        let value = self.0.get(key);
        value.is_some_and(|value| value.as_deref() != Some(""))
    }

    fn text(&self, key: &str) -> Option<&str> {
        self.0.get(key)?.as_deref()
    }
}

/// One comparison. The order is that of VS Code's types.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Term {
    Has(String),
    Not(String),
    Equals(String, String),
    NotEquals(String, String),
    In(String, String),
    NotIn(String, String),
    Greater(String, String),
    GreaterEquals(String, String),
    Smaller(String, String),
    SmallerEquals(String, String),
}

impl Term {
    fn negate(self) -> Self {
        match self {
            Term::Has(key) => Term::Not(key),
            Term::Not(key) => Term::Has(key),
            Term::Equals(key, value) => Term::NotEquals(key, value),
            Term::NotEquals(key, value) => Term::Equals(key, value),
            Term::In(key, list) => Term::NotIn(key, list),
            Term::NotIn(key, list) => Term::In(key, list),
            Term::Greater(key, value) => Term::SmallerEquals(key, value),
            Term::GreaterEquals(key, value) => Term::Smaller(key, value),
            Term::Smaller(key, value) => Term::GreaterEquals(key, value),
            Term::SmallerEquals(key, value) => Term::Greater(key, value),
        }
    }

    fn matches(&self, context: &Context) -> bool {
        let compare = |key: &str, value: &str, test: fn(&f64, &f64) -> bool| {
            let number = context.text(key).and_then(|text| text.parse().ok());
            let both = number.zip(value.parse().ok());
            both.is_some_and(|(number, value)| test(&number, &value))
        };
        match self {
            Term::Has(key) => context.is_true(key),
            Term::Not(key) => !context.is_true(key),
            Term::Equals(key, value) => context.text(key) == Some(value),
            Term::NotEquals(key, value) => context.text(key) != Some(value),
            // No context key is a list yet.
            Term::In(..) => false,
            Term::NotIn(..) => true,
            Term::Greater(key, value) => compare(key, value, f64::gt),
            Term::GreaterEquals(key, value) => compare(key, value, f64::ge),
            Term::Smaller(key, value) => compare(key, value, f64::lt),
            Term::SmallerEquals(key, value) => compare(key, value, f64::le),
        }
    }
}

/// A clause, worked out to alternatives that each are a list of terms: `a && b || c`. Without
/// alternatives it is never true, and an alternative without terms is always true.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct When(BTreeSet<BTreeSet<Term>>);

/// Always true.
impl Default for When {
    fn default() -> Self {
        Self::constant(true)
    }
}

impl When {
    /// Reads a clause. The error is for the user.
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.trim().is_empty() {
            return Err("The when-clause is empty.".into());
        }
        let mut parser = Parser {
            tokens: scan(text)?,
            next: 0,
        };
        let when = parser.or()?;
        match parser.peek() {
            (_, Token::End) => Ok(when),
            token => Err(unexpected(token)),
        }
    }

    pub fn matches(&self, context: &Context) -> bool {
        let all = |terms: &BTreeSet<Term>| terms.iter().all(|term| term.matches(context));
        self.0.iter().any(all)
    }

    /// Whether `other` is true whenever this is, as far as the clauses themselves tell.
    pub fn implies(&self, other: &Self) -> bool {
        let included = |terms| other.0.iter().any(|weaker| weaker.is_subset(terms));
        self.0.iter().all(included)
    }

    fn constant(value: bool) -> Self {
        Self(value.then(BTreeSet::new).into_iter().collect())
    }

    fn term(term: Term) -> Self {
        Self([[term].into()].into())
    }

    fn has(key: &str) -> Self {
        match key {
            "isWindows" => Self::constant(cfg!(windows)),
            "isLinux" => Self::constant(cfg!(target_os = "linux")),
            "isMac" | "isMacNative" => Self::constant(cfg!(target_os = "macos")),
            "isWeb" | "isIOS" => Self::constant(false),
            _ => Self::term(Term::Has(key.into())),
        }
    }

    fn or(mut self, other: Self) -> Self {
        self.0.extend(other.0);
        // `a || !a`
        let always = self.0.iter().filter(|terms| terms.len() == 1).any(|terms| {
            let negated = terms.iter().cloned().map(Term::negate).collect();
            self.0.contains(&negated)
        });
        if always { Self::constant(true) } else { self }
    }

    fn and(self, other: Self) -> Self {
        let mut all = BTreeSet::new();
        for a in &self.0 {
            for b in &other.0 {
                let terms: BTreeSet<Term> = a.union(b).cloned().collect();
                // Without `a && !a`.
                if !terms.iter().any(|t| terms.contains(&t.clone().negate())) {
                    all.insert(terms);
                }
            }
        }
        Self(all)
    }

    fn negate(self) -> Self {
        let negated = self.0.into_iter().map(|terms| {
            let terms = terms.into_iter().map(|term| Self::term(term.negate()));
            terms.fold(Self::constant(false), Self::or)
        });
        negated.fold(Self::constant(true), Self::and)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Operator(&'static str),
    Word(String),
    Quoted(String),
    End,
}

/// The longest first, and how the parser knows them. VS Code accepts JavaScript's `===` too.
const OPERATORS: [(&str, &str); 14] = [
    ("===", "=="),
    ("!==", "!="),
    ("==", "=="),
    ("!=", "!="),
    ("=~", "=~"),
    ("<=", "<="),
    (">=", ">="),
    ("&&", "&&"),
    ("||", "||"),
    ("<", "<"),
    (">", ">"),
    ("!", "!"),
    ("(", "("),
    (")", ")"),
];

/// The tokens of a clause and where they start. The last is `End`.
fn scan(text: &str) -> Result<Vec<(usize, Token)>, String> {
    let mut tokens = Vec::new();
    let mut at = 0;
    while let Some(first) = text[at..].chars().next() {
        let rest = &text[at..];
        if first.is_whitespace() {
            at += first.len_utf8();
            continue;
        }
        let operator = OPERATORS.iter().find(|(op, _)| rest.starts_with(op));
        let (length, token) = if let Some((op, name)) = operator {
            (op.len(), Token::Operator(name))
        } else if first == '\'' {
            let Some(end) = rest[1..].find('\'') else {
                return Err(format!("A quote is not closed: {rest}"));
            };
            (end + 2, Token::Quoted(rest[1..=end].into()))
        } else if is_word(first) && first != '/' {
            let end = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
            (end, Token::Word(rest[..end].into()))
        } else {
            return Err(format!("Unexpected '{first}' at {}.", at + 1));
        };
        tokens.push((at, token));
        at += length;
    }
    tokens.push((at, Token::End));
    Ok(tokens)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || "_<>-./\\:*?+[]^,#@;\"%$".contains(c)
}

fn unexpected((at, token): &(usize, Token)) -> String {
    let text = match token {
        Token::Operator(text) => text,
        Token::Word(text) | Token::Quoted(text) => text.as_str(),
        Token::End => return "The when-clause stops too early.".into(),
    };
    format!("Unexpected '{text}' at {}.", at + 1)
}

type MakeTerm = fn(String, String) -> Term;

struct Parser {
    tokens: Vec<(usize, Token)>,
    next: usize,
}

impl Parser {
    /// There always is one: nothing takes the `End`.
    fn peek(&self) -> &(usize, Token) {
        &self.tokens[self.next]
    }

    /// Takes the next token if it is this operator or word.
    fn take(&mut self, text: &str) -> bool {
        let found = match &self.peek().1 {
            Token::Operator(operator) => *operator == text,
            Token::Word(word) => word == text,
            Token::Quoted(_) | Token::End => false,
        };
        self.next += usize::from(found);
        found
    }

    fn expect(&mut self, text: &str) -> Result<(), String> {
        if self.take(text) {
            return Ok(());
        }
        Err(unexpected(self.peek()))
    }

    fn or(&mut self) -> Result<When, String> {
        let mut when = self.and()?;
        while self.take("||") {
            when = when.or(self.and()?);
        }
        Ok(when)
    }

    fn and(&mut self) -> Result<When, String> {
        let mut when = self.term()?;
        while self.take("&&") {
            when = when.and(self.term()?);
        }
        Ok(when)
    }

    fn term(&mut self) -> Result<When, String> {
        if !self.take("!") {
            return self.operand(true);
        }
        // `!a == b` is an error, as in VS Code.
        Ok(self.operand(false)?.negate())
    }

    fn operand(&mut self, compare: bool) -> Result<When, String> {
        if self.take("(") {
            let when = self.or()?;
            self.expect(")")?;
            return Ok(when);
        }
        for value in [true, false] {
            if self.take(&value.to_string()) {
                return Ok(When::constant(value));
            }
        }
        let key = match self.peek() {
            (_, Token::Word(word)) if word != "in" && word != "not" => word.clone(),
            token => return Err(unexpected(token)),
        };
        self.next += 1;
        if compare {
            self.comparison(key)
        } else {
            Ok(When::has(&key))
        }
    }

    fn comparison(&mut self, key: String) -> Result<When, String> {
        if self.take("=~") {
            return Err("Regular expressions (=~) are not supported yet.".into());
        }
        if self.take("not") {
            self.expect("in")?;
            return Ok(When::term(Term::NotIn(key, self.value().0)));
        }
        for (operator, equal) in [("==", true), ("!=", false)] {
            if self.take(operator) {
                let when = match self.value() {
                    (value, false) if value == "true" => When::has(&key),
                    (value, false) if value == "false" => When::has(&key).negate(),
                    (value, _) => When::term(Term::Equals(key, value)),
                };
                return Ok(if equal { when } else { when.negate() });
            }
        }
        let others: [(&str, MakeTerm); 5] = [
            ("in", Term::In),
            ("<=", Term::SmallerEquals),
            (">=", Term::GreaterEquals),
            ("<", Term::Smaller),
            (">", Term::Greater),
        ];
        for (operator, term) in others {
            if self.take(operator) {
                return Ok(When::term(term(key, self.value().0)));
            }
        }
        Ok(When::has(&key))
    }

    /// The right side of a comparison, and whether it was in quotes. As in VS Code it can be
    /// missing.
    fn value(&mut self) -> (String, bool) {
        let value = match &self.peek().1 {
            Token::Word(word) => (word.clone(), false),
            Token::Quoted(text) => (text.clone(), true),
            Token::Operator(_) | Token::End => return (String::new(), false),
        };
        self.next += 1;
        value
    }
}
```

- [ ] **Step 4: Run the tests, and see them pass**

Run: `cargo test -p settings`
Expect: PASS.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/settings
git commit -m "feat(settings): read keys and when-clauses"
```

---

### Task 4: Default keys, `keybindings.json`, and the command for a key

**Files:**
- Create: `crates/settings/src/default_keybindings.json`, `keybindings.rs`, `resolver.rs`
- Modify: `crates/settings/src/lib.rs`
- Test: at the bottom of `keybindings.rs` and `resolver.rs`

**Interfaces:**
- Consumes: `Chord`, `parse_chords`, `Context` and `When` from Task 3; `json::parse` from Task 2.
- Produces:
  - `Rule { keys: Vec<Chord>, command: String, args: Value, when: When }`, and `settings::Value`, which is `serde_json::Value`
  - `default_rules() -> Vec<Rule>`
  - `user_rules(text: &str) -> Result<(Vec<Rule>, Vec<String>), String>`: the rules, and a message for each entry that is left out
  - `Resolver::new(defaults: Vec<Rule>, user: Vec<Rule>) -> Resolver`, with `Default`
  - `Resolver::resolve(&self, context: &Context, before: &[Chord], key: &Chord) -> Resolution<'_>`
  - `Resolution::{Nothing, MoreChords, Run(&str, &Value)}`: `Run` with an empty name is a key that the user made free

`default_keybindings.json` has the lines of VS Code 1.150.0's own list, in its order, for the commands of Tasks 5 and 6. The keys that open the two files are added in Task 6, with their commands.

- [ ] **Step 1: Write the failing tests**

Change `crates/settings/src/lib.rs`:

```diff
--- a/crates/settings/src/lib.rs
+++ b/crates/settings/src/lib.rs
@@ -1,11 +1,16 @@
-//! The user's `settings.json`, keys and when-clauses, with VS Code 1.150.0's names and defaults.
+//! The user's `settings.json` and `keybindings.json`, with VS Code 1.150.0's names and defaults.
 //! Reads text, not files: the caller finds and reads those.
 
 mod chord;
 mod json;
+mod keybindings;
+mod resolver;
 mod values;
 mod when;
 
 pub use chord::{Chord, parse_chords};
+pub use keybindings::{Rule, default_rules, user_rules};
+pub use resolver::{Resolution, Resolver};
+pub use serde_json::Value;
 pub use values::Settings;
 pub use when::{Context, When};
```

Create `crates/settings/src/keybindings.rs`:

```rust
/// Some are ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
/// `src/vs/workbench/services/keybinding/test/browser/keybindingIO.test.ts`.
#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn rules_are_read() {
        let text = r#"// Place your key bindings in this file to override the defaults
        [
            { "key": "ctrl+k ctrl+f", "command": "first", "when": [], "args": { "text": "a" } },
            { "key": "f1", "command": "second", "when": "a && b" },
            { "key": "ctrl+d", "command": "-third" },
            { "command": "-fourth" },
            { "key": "ctrl+s", "command": "" },
        ]"#;
        let rule = |keys: &str, command: &str| Rule {
            keys: parse_chords(keys).unwrap_or_default(),
            command: command.into(),
            args: Value::Null,
            when: When::default(),
        };
        let expected = vec![
            Rule {
                args: json!({ "text": "a" }),
                ..rule("ctrl+k ctrl+f", "first")
            },
            Rule {
                when: When::parse("a && b").unwrap(),
                ..rule("f1", "second")
            },
            rule("ctrl+d", "-third"),
            rule("", "-fourth"),
            rule("ctrl+s", ""),
        ];
        assert_eq!(user_rules(text), Ok((expected, Vec::new())));
    }

    #[test]
    fn invalid_rules_are_left_out_and_reported() {
        let text = r#"[
            { "key": "ctrl+a", "command": ["first", "second"] },
            { "key": [], "command": "first" },
            { "key": "", "command": "first" },
            { "key": "ctrl+[KeyA]", "command": "first" },
            { "key": "ctrl+a", "command": "first", "when": "a &&" },
            { "key": "ctrl+b", "command": "good" },
            "text"
        ]"#;
        let (rules, problems) = user_rules(text).unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(
            problems,
            [
                "Keybinding 1: It has no command.",
                "Keybinding 2: It has no key.",
                "Keybinding 3: The key is empty.",
                "Keybinding 4: The key 'ctrl+[KeyA]' is not supported.",
                "Keybinding 5: The when-clause stops too early.",
                "Keybinding 7: It has no command.",
            ]
        );
    }

    #[test]
    fn a_file_can_be_empty_but_not_something_else() {
        assert_eq!(user_rules(""), Ok((Vec::new(), Vec::new())));
        assert!(user_rules("{}").is_err());
        assert!(user_rules("[").is_err());
    }

    #[test]
    fn the_defaults_are_all_valid() {
        let (rules, problems) = user_rules(include_str!("default_keybindings.json")).unwrap();
        assert_eq!(problems, [""; 0]);
        assert_eq!(default_rules(), rules);
        assert!(rules.iter().all(|rule| !rule.command.is_empty()));
    }
}
```

Create `crates/settings/src/resolver.rs`:

```rust
/// Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
/// `src/vs/platform/keybinding/test/common/keybindingResolver.test.ts`.
#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::{When, parse_chords};

    /// Keys, command and when-clause. Keys and clause can be empty.
    type Parts<'a> = (&'a str, &'a str, &'a str);

    fn rules(parts: &[Parts]) -> Vec<Rule> {
        let rule = |&(keys, command, when): &Parts| Rule {
            keys: parse_chords(keys).unwrap_or_default(),
            command: command.into(),
            args: Value::Null,
            when: When::parse(when).unwrap_or_default(),
        };
        parts.iter().map(rule).collect()
    }

    #[track_caller]
    fn left(defaults: &[Parts], user: &[Parts], expected: &[Parts]) {
        let resolver = Resolver::new(rules(defaults), rules(user));
        assert_eq!(resolver.0, rules(expected));
    }

    const YES1: Parts = ("a", "yes1", "x1 == a");
    const YES2: Parts = ("b", "yes2", "x2 == b");

    #[test]
    fn removals() {
        let yes3 = ("c", "yes3", "x3 == c");
        left(&[YES1, YES2], &[yes3], &[YES1, YES2, yes3]);
        // Another when-clause, and another key.
        for removal in [("a", "-yes1", "x1 == b"), ("b", "-yes1", "x1 == a")] {
            left(&[YES1, YES2], &[removal], &[YES1, YES2]);
        }
        // The same, any key, any when-clause, and neither.
        for removal in [
            ("a", "-yes1", "x1 == a"),
            ("", "-yes1", "x1 == a"),
            ("a", "-yes1", ""),
            ("", "-yes1", ""),
        ] {
            left(&[YES1, YES2], &[removal], &[YES2]);
        }
    }

    #[test]
    fn issues_about_removals() {
        // Issue #138997.
        left(&[YES1, YES2, ("", "-yes1", "")], &[], &[YES2]);
        // Issue #140884.
        let default = ("a", "command1", "");
        let remove = ("a", "-command1", "");
        left(&[default], &[remove, default], &[default]);
        // Issue #141638.
        let narrow = ("a", "command1", "a == 1");
        left(&[default], &[narrow, remove], &[narrow]);
        // Issue #157751.
        let bare = "editorTextFocus && activeEditor != a.notebook && langId in julia.ids";
        let quoted = "editorTextFocus && activeEditor != 'a.notebook' && langId in 'julia.ids'";
        left(
            &[("a", "command1", bare)],
            &[("a", "-command1", quoted)],
            &[],
        );
        // Issue #293802.
        let (wide, narrow) = ("inInput", "inInput && !withinDiff");
        left(
            &[("a", "command1", narrow)],
            &[("a", "-command1", wide)],
            &[],
        );
        let wide = ("a", "command1", wide);
        left(&[wide], &[("a", "-command1", narrow)], &[wide]);
        // Issue #160604.
        left(&[default], &[("a", "-command1", "true")], &[]);
    }

    #[track_caller]
    fn resolves(resolver: &Resolver, keys: &str, flags: &[&str], expected: Resolution) {
        let mut context = Context::default();
        for flag in flags {
            context.set_flag(*flag);
        }
        let keys = parse_chords(keys).unwrap();
        let (key, before) = keys.split_last().unwrap();
        assert_eq!(resolver.resolve(&context, before, key), expected);
    }

    #[test]
    fn a_key_needs_its_when_clause_and_passes_arguments() {
        let args = json!({ "text": "no" });
        let mut rules = rules(&[("ctrl+shift+z", "yes", "bar")]);
        rules[0].args = args.clone();
        let resolver = Resolver::new(rules, Vec::new());
        let yes = Resolution::Run("yes", &args);
        resolves(&resolver, "ctrl+shift+z", &["bar"], yes);
        resolves(&resolver, "ctrl+shift+z", &[], Resolution::Nothing);
        resolves(&resolver, "ctrl+z", &["bar"], Resolution::Nothing);
    }

    #[test]
    fn the_last_rule_that_matches_wins() {
        let defaults = rules(&[
            // Never used: the next has the same key and no when-clause.
            ("ctrl+x", "first", "key1"),
            ("ctrl+x", "second", ""),
            ("ctrl+x", "third", "key2"),
            ("ctrl+y ctrl+z", "fourth", ""),
            // Wins from the longer one before it.
            ("ctrl+y", "fifth", "key3"),
            ("ctrl+k ctrl+a", "sixth", ""),
            ("ctrl+k ctrl+b", "seventh", "key1"),
            ("ctrl+k ctrl+b ctrl+c", "eighth", "key2"),
        ]);
        let resolver = Resolver::new(defaults, rules(&[("ctrl+x", "", "key3")]));
        let run = |command| Resolution::Run(command, &Value::Null);
        let more = || Resolution::MoreChords;
        for (keys, flags, expected) in [
            ("ctrl+x", &["key1"][..], run("second")),
            ("ctrl+x", &["key1", "key2"], run("third")),
            ("ctrl+x", &["key2", "key3"], run("")),
            ("ctrl+y", &[], more()),
            ("ctrl+y ctrl+z", &[], run("fourth")),
            ("ctrl+y", &["key3"], run("fifth")),
            ("ctrl+k", &[], more()),
            ("ctrl+k ctrl+a", &[], run("sixth")),
            ("ctrl+k ctrl+b", &[], Resolution::Nothing),
            ("ctrl+k ctrl+b", &["key1"], run("seventh")),
            ("ctrl+k ctrl+b", &["key2"], more()),
            ("ctrl+k ctrl+b ctrl+c", &["key2"], run("eighth")),
            ("ctrl+a", &[], Resolution::Nothing),
        ] {
            resolves(&resolver, keys, flags, expected);
        }
    }
}
```

- [ ] **Step 2: Run them, and see them fail**

Run: `cargo test -p settings`
Expect: it does not compile: ``unresolved imports `resolver::Resolution`, `resolver::Resolver` ``, and the file with the default keys is missing.

- [ ] **Step 3: Write the code**

Create `crates/settings/src/default_keybindings.json`:

```json
// VS Code 1.150.0's default keys for Windows (MIT, Copyright (c) Microsoft Corporation), for the
// commands that exist here, in VS Code's order: a later line wins. Taken from its "Open Default
// Keyboard Shortcuts (JSON)". A phase that adds a command adds its line.
[
    // Not in VS Code's list: there a hidden text box handles Enter.
    { "key": "enter", "command": "type", "when": "textInputFocus && !editorReadonly", "args": { "text": "\n" } },
    { "key": "shift+enter", "command": "type", "when": "textInputFocus && !editorReadonly", "args": { "text": "\n" } },

    { "key": "shift+escape", "command": "cancelSelection", "when": "editorHasSelection && textInputFocus" },
    { "key": "escape", "command": "cancelSelection", "when": "editorHasSelection && textInputFocus" },
    { "key": "ctrl+end", "command": "cursorBottom", "when": "textInputFocus" },
    { "key": "ctrl+shift+end", "command": "cursorBottomSelect", "when": "textInputFocus" },
    { "key": "ctrl+shift+alt+down", "command": "cursorColumnSelectDown", "when": "textInputFocus" },
    { "key": "ctrl+shift+alt+left", "command": "cursorColumnSelectLeft", "when": "textInputFocus" },
    { "key": "ctrl+shift+alt+pagedown", "command": "cursorColumnSelectPageDown", "when": "textInputFocus" },
    { "key": "ctrl+shift+alt+pageup", "command": "cursorColumnSelectPageUp", "when": "textInputFocus" },
    { "key": "ctrl+shift+alt+right", "command": "cursorColumnSelectRight", "when": "textInputFocus" },
    { "key": "ctrl+shift+alt+up", "command": "cursorColumnSelectUp", "when": "textInputFocus" },
    { "key": "down", "command": "cursorDown", "when": "textInputFocus" },
    { "key": "ctrl+shift+down", "command": "cursorDownSelect", "when": "textInputFocus" },
    { "key": "shift+down", "command": "cursorDownSelect", "when": "textInputFocus" },
    { "key": "end", "command": "cursorEnd", "when": "textInputFocus", "args": {"sticky": false} },
    { "key": "shift+end", "command": "cursorEndSelect", "when": "textInputFocus", "args": {"sticky": false} },
    { "key": "home", "command": "cursorHome", "when": "textInputFocus" },
    { "key": "shift+home", "command": "cursorHomeSelect", "when": "textInputFocus" },
    { "key": "left", "command": "cursorLeft", "when": "textInputFocus" },
    { "key": "shift+left", "command": "cursorLeftSelect", "when": "textInputFocus" },
    { "key": "pagedown", "command": "cursorPageDown", "when": "textInputFocus" },
    { "key": "shift+pagedown", "command": "cursorPageDownSelect", "when": "textInputFocus" },
    { "key": "pageup", "command": "cursorPageUp", "when": "textInputFocus" },
    { "key": "shift+pageup", "command": "cursorPageUpSelect", "when": "textInputFocus" },
    { "key": "right", "command": "cursorRight", "when": "textInputFocus" },
    { "key": "shift+right", "command": "cursorRightSelect", "when": "textInputFocus" },
    { "key": "ctrl+home", "command": "cursorTop", "when": "textInputFocus" },
    { "key": "ctrl+shift+home", "command": "cursorTopSelect", "when": "textInputFocus" },
    { "key": "up", "command": "cursorUp", "when": "textInputFocus" },
    { "key": "ctrl+shift+up", "command": "cursorUpSelect", "when": "textInputFocus" },
    { "key": "shift+up", "command": "cursorUpSelect", "when": "textInputFocus" },
    { "key": "shift+backspace", "command": "deleteLeft", "when": "textInputFocus" },
    { "key": "backspace", "command": "deleteLeft", "when": "textInputFocus" },
    { "key": "delete", "command": "deleteRight", "when": "textInputFocus" },
    { "key": "ctrl+a", "command": "editor.action.selectAll" },
    { "key": "ctrl+l", "command": "expandLineSelection", "when": "textInputFocus" },
    { "key": "shift+tab", "command": "outdent", "when": "editorTextFocus && !editorReadonly && !editorTabMovesFocus" },
    { "key": "ctrl+shift+z", "command": "redo" },
    { "key": "ctrl+y", "command": "redo" },
    { "key": "ctrl+down", "command": "scrollLineDown", "when": "textInputFocus" },
    { "key": "ctrl+up", "command": "scrollLineUp", "when": "textInputFocus" },
    { "key": "alt+pagedown", "command": "scrollPageDown", "when": "textInputFocus" },
    { "key": "alt+pageup", "command": "scrollPageUp", "when": "textInputFocus" },
    { "key": "tab", "command": "tab", "when": "editorTextFocus && !editorReadonly && !editorTabMovesFocus" },
    { "key": "ctrl+z", "command": "undo" },
    { "key": "shift+escape", "command": "removeSecondaryCursors", "when": "editorHasMultipleSelections && textInputFocus" },
    { "key": "escape", "command": "removeSecondaryCursors", "when": "editorHasMultipleSelections && textInputFocus" },
    { "key": "ctrl+u", "command": "cursorUndo", "when": "textInputFocus" },
    { "key": "ctrl+right", "command": "cursorWordEndRight", "when": "textInputFocus && !accessibilityModeEnabled" },
    { "key": "ctrl+shift+right", "command": "cursorWordEndRightSelect", "when": "textInputFocus && !accessibilityModeEnabled" },
    { "key": "ctrl+left", "command": "cursorWordLeft", "when": "textInputFocus && !accessibilityModeEnabled" },
    { "key": "ctrl+shift+left", "command": "cursorWordLeftSelect", "when": "textInputFocus && !accessibilityModeEnabled" },
    { "key": "ctrl+backspace", "command": "deleteWordLeft", "when": "textInputFocus && !editorReadonly" },
    { "key": "ctrl+delete", "command": "deleteWordRight", "when": "textInputFocus && !editorReadonly" },
    { "key": "ctrl+d", "command": "editor.action.addSelectionToNextFindMatch", "when": "editorFocus" },
    { "key": "ctrl+f2", "command": "editor.action.changeAll", "when": "editorTextFocus && !editorReadonly" },
    { "key": "ctrl+insert", "command": "editor.action.clipboardCopyAction" },
    { "key": "ctrl+c", "command": "editor.action.clipboardCopyAction" },
    { "key": "shift+delete", "command": "editor.action.clipboardCutAction" },
    { "key": "ctrl+x", "command": "editor.action.clipboardCutAction" },
    { "key": "shift+insert", "command": "editor.action.clipboardPasteAction" },
    { "key": "ctrl+v", "command": "editor.action.clipboardPasteAction" },
    { "key": "ctrl+]", "command": "editor.action.indentLines", "when": "editorTextFocus && !editorReadonly" },
    { "key": "ctrl+alt+up", "command": "editor.action.insertCursorAbove", "when": "editorTextFocus" },
    { "key": "shift+alt+i", "command": "editor.action.insertCursorAtEndOfEachLineSelected", "when": "editorTextFocus" },
    { "key": "ctrl+alt+down", "command": "editor.action.insertCursorBelow", "when": "editorTextFocus" },
    { "key": "ctrl+k ctrl+d", "command": "editor.action.moveSelectionToNextFindMatch", "when": "editorFocus" },
    { "key": "ctrl+[", "command": "editor.action.outdentLines", "when": "editorTextFocus && !editorReadonly" },
    { "key": "ctrl+shift+l", "command": "editor.action.selectHighlights", "when": "editorFocus" },
    { "key": "ctrl+shift+w", "command": "workbench.action.closeWindow" },
    { "key": "alt+f4", "command": "workbench.action.closeWindow" },
    { "key": "ctrl+n", "command": "workbench.action.files.newUntitledFile" },
    { "key": "ctrl+o", "command": "workbench.action.files.openFile", "when": "true" },
    { "key": "ctrl+s", "command": "workbench.action.files.save" },
    { "key": "ctrl+shift+s", "command": "workbench.action.files.saveAs" }
]
```

Put this above the tests in `crates/settings/src/keybindings.rs`:

```rust
//! The default keys, and `keybindings.json`. Follows VS Code 1.150.0's
//! `src/vs/workbench/services/keybinding/common/keybindingIO.ts`.

use serde_json::Value;

use crate::{Chord, When, json, parse_chords};

/// Keys and what they do.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    /// Pressed one after the other. Empty only in a rule that removes a command from all its keys.
    pub keys: Vec<Chord>,
    /// The id of a command. With `-` before it, the default keys of that command are removed.
    /// Empty when the key does nothing.
    pub command: String,
    pub args: Value,
    pub when: When,
}

/// VS Code's defaults for Windows, for the commands that exist here.
pub fn default_rules() -> Vec<Rule> {
    let rules = user_rules(include_str!("default_keybindings.json"));
    // A test reads the file, so there is nothing to report.
    rules.map(|(rules, _)| rules).unwrap_or_default()
}

/// Reads the text of `keybindings.json`. Returns the rules, and what is wrong with those that are
/// left out. The error means that nothing can be read. All messages are for the user.
pub fn user_rules(text: &str) -> Result<(Vec<Rule>, Vec<String>), String> {
    let items = match json::parse(text)? {
        Some(Value::Array(items)) => items,
        Some(_) => return Err("Expected a list: [ ... ]".into()),
        None => Vec::new(),
    };
    let (mut rules, mut problems) = (Vec::new(), Vec::new());
    for (index, item) in items.iter().enumerate() {
        match rule(item) {
            Ok(rule) => rules.push(rule),
            Err(problem) => problems.push(format!("Keybinding {}: {problem}", index + 1)),
        }
    }
    Ok((rules, problems))
}

fn rule(item: &Value) -> Result<Rule, String> {
    let command = match item.get("command") {
        Some(Value::String(command)) => command.clone(),
        _ => return Err("It has no command.".into()),
    };
    let keys = match item.get("key") {
        Some(Value::String(keys)) => parse_chords(keys)?,
        None if command.starts_with('-') => Vec::new(),
        _ => return Err("It has no key.".into()),
    };
    let when = match item.get("when") {
        Some(Value::String(when)) if !when.trim().is_empty() => When::parse(when)?,
        _ => When::default(),
    };
    Ok(Rule {
        keys,
        command,
        args: item.get("args").cloned().unwrap_or_default(),
        when,
    })
}
```

Put this above the tests in `crates/settings/src/resolver.rs`:

```rust
//! Finds the command for a key. Follows VS Code 1.150.0's
//! `src/vs/platform/keybinding/common/keybindingResolver.ts`.

use crate::{Chord, Context, Rule, Value};

/// What a key does.
#[derive(Debug, PartialEq)]
pub enum Resolution<'a> {
    Nothing,
    /// It is the start of a longer binding.
    MoreChords,
    /// Runs a command. Without a name, the user has made the key free.
    Run(&'a str, &'a Value),
}

/// The rules in order. A later rule wins.
#[derive(Debug, Default)]
pub struct Resolver(Vec<Rule>);

impl Resolver {
    /// A rule with `-` before its command removes defaults.
    pub fn new(defaults: Vec<Rule>, user: Vec<Rule>) -> Self {
        let is_removal = |rule: &Rule| rule.command.starts_with('-');
        let (removals, defaults): (Vec<Rule>, Vec<Rule>) =
            defaults.into_iter().partition(is_removal);
        let (more, user): (Vec<Rule>, Vec<Rule>) = user.into_iter().partition(is_removal);
        let stays = |rule: &Rule| {
            !removals.iter().chain(&more).any(|removal| {
                removal.command[1..] == rule.command
                    && rule.keys.starts_with(&removal.keys)
                    && rule.when.implies(&removal.when)
            })
        };
        Self(defaults.into_iter().filter(stays).chain(user).collect())
    }

    /// Finds what `key` does after the keys in `before`, which wait for the rest of a binding.
    pub fn resolve(&self, context: &Context, before: &[Chord], key: &Chord) -> Resolution<'_> {
        let found = self.0.iter().rev().find(|rule| {
            rule.keys.get(before.len()) == Some(key)
                && rule.keys.starts_with(before)
                && rule.when.matches(context)
        });
        match found {
            None => Resolution::Nothing,
            Some(rule) if rule.keys.len() > before.len() + 1 => Resolution::MoreChords,
            Some(rule) => Resolution::Run(&rule.command, &rule.args),
        }
    }
}
```

- [ ] **Step 4: Run the tests, and see them pass**

Run: `cargo test -p settings`
Expect: PASS.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/settings
git commit -m "feat(settings): default keys, keybindings.json and the resolver"
```

---

### Task 5: Run commands from a registry, with VS Code's keys

**Files:**
- Create: `crates/ui/src/commands.rs`, `keymap.rs`
- Modify: `Cargo.toml`, `Cargo.lock`, `crates/ui/Cargo.toml`, `crates/ui/src/lib.rs`, `editor_view.rs`, `shell.rs`, `files.rs`, `crates/editor/src/editor.rs`
- Delete: `crates/ui/src/editor_keys.rs`
- Test: at the bottom of `commands.rs` and `keymap.rs`; `crates/ui/src/files/tests.rs`

**Interfaces:**
- Consumes: `default_rules`, `Resolver`, `Resolution`, `Rule`, `Chord`, `Context` and `Value` from `settings`; the `Editor` methods from Task 1.
- Produces:
  - `commands::find(id: &str) -> Option<&'static Command>`
  - `EditorView::run(&mut self, id: &str, args: &Value, cx: &mut Context<EditorView>) -> bool` and `Shell::run(&mut self, id: &str, window: &mut Window, cx: &mut Context<Shell>) -> bool`: false when the command is not for them
  - `keymap::RunCommand { id: String, args: Value }`, a GPUI action that goes from the focused editor to the `Shell`
  - `keymap::install(cx: &mut App)` and `keymap::cancel_pending(cx: &mut App)`
  - `Shell::{new_file, choose_file, save_file, save_file_as, close_window}(&mut self, &mut Window, &mut Context<Shell>)` and `Shell::save_placement(&self, &Window, &App)`
  - `EditorView::scroll_lines(&mut self, lines: isize, cx: &mut Context<EditorView>)` and `Editor::page_lines(&self) -> usize`

How a key travels: `keymap::press` sees it first, through `App::intercept_keystrokes`. It builds the context from the `KeyContext` of the focused element and its parents, and asks the `Resolver`. With a command, it sends `RunCommand` and stops the key. Without one, the key goes on to the editor as text. While a chord waits, no key reaches the text.

- [ ] **Step 1: Write the failing tests**

Change `Cargo.toml`:

```diff
--- a/Cargo.toml
+++ b/Cargo.toml
@@ -19,6 +19,7 @@ backend = { path = "crates/backend" }
 buffer = { path = "crates/buffer" }
 editor = { path = "crates/editor" }
 encoding = { path = "crates/encoding" }
+settings = { path = "crates/settings" }
 ui = { path = "crates/ui" }
 state = { path = "crates/state" }
 
```

Change `crates/ui/Cargo.toml`:

```diff
--- a/crates/ui/Cargo.toml
+++ b/crates/ui/Cargo.toml
@@ -15,6 +15,7 @@ editor.workspace = true
 encoding.workspace = true
 gpui.workspace = true
 gpui_platform.workspace = true
+settings.workspace = true
 state.workspace = true
 raw-window-handle = "0.6.2"
 windows-sys = { version = "0.101.0", features = [
```

Change `crates/ui/src/lib.rs`:

```diff
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -1,13 +1,14 @@
 //! Window, rendering, input and layout. The only crate that depends on GPUI.
 
 mod colors;
+mod commands;
 mod editor_font;
 mod editor_input;
-mod editor_keys;
 mod editor_mouse;
 mod editor_shapes;
 mod editor_view;
 mod files;
+mod keymap;
 mod layout;
 mod scroll_test;
 mod shell;
@@ -55,7 +56,7 @@ pub fn run(backend: Arc<dyn Backend>, options: RunOptions) {
     } = options;
     let store = open_store(user_data_dir).map(Rc::new);
     application().run(move |cx: &mut App| {
-        editor_keys::bind(cx);
+        keymap::install(cx);
         let (window_bounds, display_id) = window_state::initial(store.as_deref(), cx);
         let window = cx.open_window(
             WindowOptions {
```

Create `crates/ui/src/commands.rs`:

```rust
#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::editor_view::tests::open;

    #[test]
    fn every_default_key_has_a_command() {
        for rule in settings::default_rules() {
            assert!(find(&rule.command).is_some(), "{}", rule.command);
        }
        assert!(find("cursorNowhere").is_none());
    }

    #[test]
    fn every_id_is_there_once() {
        let mut ids: Vec<&str> = COMMANDS.iter().map(|(id, _)| *id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), COMMANDS.len());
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
        cx.simulate_keystrokes("ctrl-home ctrl-] ctrl-] ctrl-[");
        assert_eq!(text(&view, cx), "    if x {\n    é🐶\n}");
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
    fn escape_first_removes_the_other_cursors(cx: &mut TestAppContext) {
        let (view, cx) = open("ab ab", cx);
        cx.simulate_keystrokes("ctrl-d ctrl-d escape");
        let selections =
            |cx: &mut gpui::VisualTestContext| cx.update(|_, cx| view.read(cx).editor.selections());
        assert_eq!(selections(cx).len(), 1);
        assert!(!selections(cx)[0].range().is_empty());
        cx.simulate_keystrokes("escape");
        assert!(selections(cx)[0].range().is_empty());
    }

    #[gpui::test]
    fn scrolling_leaves_the_cursor(cx: &mut TestAppContext) {
        let (view, cx) = open(&"x\n".repeat(1000), cx);
        let mut top = |keys: &str| {
            cx.simulate_keystrokes(keys);
            cx.update(|_, cx| {
                let view = view.read(cx);
                assert_eq!(view.editor.primary().head.line, 1);
                view.scroll.top()
            })
        };
        assert_eq!(top("ctrl-down ctrl-down"), 2.0 * 19.0);
        // 25 whole lines fit, and two of them stay.
        assert_eq!(top("alt-pagedown"), 25.0 * 19.0);
        assert_eq!(top("ctrl-up alt-pageup"), 19.0);
        assert_eq!(top("ctrl-up ctrl-up"), 0.0);
    }
}
```

Create `crates/ui/src/keymap.rs`:

```rust
#[cfg(test)]
mod tests {
    use gpui::{Entity, TestAppContext, VisualTestContext};

    use super::*;
    use crate::editor_view::EditorView;
    use crate::editor_view::tests::open;

    #[track_caller]
    fn check(view: &Entity<EditorView>, cx: &mut VisualTestContext, expected: &str) {
        let text = cx.update(|_, cx| view.read(cx).editor.buffer().text());
        assert_eq!(text, expected);
    }

    #[gpui::test]
    fn a_chord_skips_an_occurrence(cx: &mut TestAppContext) {
        let (view, cx) = open("ab ab ab", cx);
        cx.simulate_keystrokes("ctrl-d ctrl-d ctrl-k ctrl-d backspace");
        check(&view, cx, " ab ");
    }

    #[gpui::test]
    fn a_key_that_does_not_end_a_chord_does_nothing(cx: &mut TestAppContext) {
        let (view, cx) = open("", cx);
        cx.simulate_keystrokes("ctrl-k x y");
        check(&view, cx, "y");
        // A modifier alone does not end it.
        cx.simulate_keystrokes("ctrl-k");
        cx.simulate_modifiers_change(Modifiers::shift());
        cx.simulate_modifiers_change(Modifiers::none());
        cx.simulate_keystrokes("x z");
        check(&view, cx, "yz");
    }

    #[gpui::test]
    fn a_chord_ends_after_five_seconds(cx: &mut TestAppContext) {
        let (view, cx) = open("", cx);
        cx.simulate_keystrokes("ctrl-k");
        cx.executor().advance_clock(Duration::from_secs(4));
        cx.simulate_keystrokes("x");
        check(&view, cx, "");
        cx.simulate_keystrokes("ctrl-k");
        cx.executor().advance_clock(CHORD_TIMEOUT);
        cx.run_until_parked();
        cx.simulate_keystrokes("x");
        check(&view, cx, "x");
    }
}
```

Change `crates/ui/src/files/tests.rs`:

```diff
--- a/crates/ui/src/files/tests.rs
+++ b/crates/ui/src/files/tests.rs
@@ -18,7 +18,7 @@ fn open<'a>(
     if let Some(bytes) = bytes {
         fs::write(&path, bytes).unwrap();
     }
-    cx.update(crate::editor_keys::bind);
+    cx.update(crate::keymap::install);
     let file = path.clone();
     let (shell, cx) = cx.add_window_view(|window, cx| {
         let options = Default::default();
@@ -237,8 +237,8 @@ fn the_window_closes_after_the_question(cx: &mut TestAppContext) {
     cx.simulate_prompt_answer("Cancel");
     cx.run_until_parked();
     assert_eq!(cx.windows().len(), 1);
-    assert!(!cx.simulate_close());
-    cx.run_until_parked();
+    // The same with a key.
+    cx.simulate_keystrokes("ctrl-shift-w");
     cx.simulate_prompt_answer("Save");
     cx.run_until_parked();
     assert_eq!(cx.windows().len(), 0);
@@ -250,7 +250,7 @@ fn the_window_waits_for_a_running_save(cx: &mut TestAppContext) {
     let (_dir, path, shell, cx) = open(cx, Some(b"one"));
     cx.simulate_input("x");
     shell.update_in(cx, |shell, window, cx| {
-        shell.run("workbench.action.files.save", window, cx);
+        assert!(shell.run("workbench.action.files.save", window, cx));
         assert!(!shell.may_close(window, cx));
     });
     cx.run_until_parked();
```

Change `crates/ui/src/editor_view.rs`:

```diff
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -806,7 +806,7 @@ pub mod tests {
         cx: &'a mut TestAppContext,
     ) -> (Entity<EditorView>, &'a mut VisualTestContext) {
         let buffer = TextBuffer::new(text, Eol::Lf);
-        cx.update(crate::editor_keys::bind);
+        cx.update(crate::keymap::install);
         let (view, cx) = cx.add_window_view(|window, cx| {
             let view = EditorView::new(buffer, EditorOptions::default(), cx);
             window.focus(&view.focus, cx);
```

- [ ] **Step 2: Run them, and see them fail**

Run: `cargo test -p ui`
Expect: it does not compile: ``unresolved import `crate::editor_keys` `` and ``cannot find value `COMMANDS` in this scope``.

- [ ] **Step 3: Write the registry and the key handling**

Put this above the tests in `crates/ui/src/commands.rs`:

```rust
//! The commands, with VS Code 1.150.0's ids. Everything that runs one goes through here: keys now,
//! later also menus, the command palette and extensions.

use editor::{Clip, Editor, Motion, WordStop};
use gpui::{App, ClipboardItem, Context, Window};
use settings::Value;

use crate::editor_view::{EditorView, Reveal};
use crate::shell::Shell;

/// What a command does.
pub enum Command {
    /// Moves the cursors, and selects with `true`.
    Move(Motion, bool),
    ColumnSelect(Motion),
    /// Changes the text or the cursors, and then scrolls.
    Edit(fn(&mut Editor), Reveal),
    /// Does something else in an editor, with the arguments of the keybinding.
    View(fn(&mut EditorView, &Value, &mut Context<EditorView>)),
    /// Works without an editor too.
    Window(fn(&mut Shell, &mut Window, &mut Context<Shell>)),
}

use Command::{ColumnSelect, Edit, Move, View};

const COMMANDS: &[(&str, Command)] = &[
    ("cursorLeft", Move(Motion::Left, false)),
    ("cursorLeftSelect", Move(Motion::Left, true)),
    ("cursorRight", Move(Motion::Right, false)),
    ("cursorRightSelect", Move(Motion::Right, true)),
    ("cursorUp", Move(Motion::Up, false)),
    ("cursorUpSelect", Move(Motion::Up, true)),
    ("cursorDown", Move(Motion::Down, false)),
    ("cursorDownSelect", Move(Motion::Down, true)),
    ("cursorPageUp", Move(Motion::PageUp, false)),
    ("cursorPageUpSelect", Move(Motion::PageUp, true)),
    ("cursorPageDown", Move(Motion::PageDown, false)),
    ("cursorPageDownSelect", Move(Motion::PageDown, true)),
    ("cursorHome", Move(Motion::LineStart, false)),
    ("cursorHomeSelect", Move(Motion::LineStart, true)),
    ("cursorEnd", Move(Motion::LineEnd, false)),
    ("cursorEndSelect", Move(Motion::LineEnd, true)),
    ("cursorTop", Move(Motion::Top, false)),
    ("cursorTopSelect", Move(Motion::Top, true)),
    ("cursorBottom", Move(Motion::Bottom, false)),
    ("cursorBottomSelect", Move(Motion::Bottom, true)),
    ("cursorWordLeft", Move(Motion::WordLeft, false)),
    ("cursorWordLeftSelect", Move(Motion::WordLeft, true)),
    ("cursorWordEndRight", Move(Motion::WordRight, false)),
    ("cursorWordEndRightSelect", Move(Motion::WordRight, true)),
    ("cursorColumnSelectLeft", ColumnSelect(Motion::Left)),
    ("cursorColumnSelectRight", ColumnSelect(Motion::Right)),
    ("cursorColumnSelectUp", ColumnSelect(Motion::Up)),
    ("cursorColumnSelectDown", ColumnSelect(Motion::Down)),
    ("cursorColumnSelectPageUp", ColumnSelect(Motion::PageUp)),
    ("cursorColumnSelectPageDown", ColumnSelect(Motion::PageDown)),
    (
        "scrollLineUp",
        View(|view, _, cx| view.scroll_lines(-1, cx)),
    ),
    (
        "scrollLineDown",
        View(|view, _, cx| view.scroll_lines(1, cx)),
    ),
    (
        "scrollPageUp",
        View(|view, _, cx| view.scroll_lines(-(view.editor.page_lines() as isize), cx)),
    ),
    (
        "scrollPageDown",
        View(|view, _, cx| view.scroll_lines(view.editor.page_lines() as isize, cx)),
    ),
    (
        "cancelSelection",
        Edit(Editor::cancel_selection, Reveal::All),
    ),
    (
        "removeSecondaryCursors",
        Edit(Editor::remove_secondary_cursors, Reveal::All),
    ),
    // As in VS Code, the text does not scroll.
    (
        "editor.action.selectAll",
        Edit(Editor::select_all, Reveal::Nothing),
    ),
    (
        "expandLineSelection",
        Edit(Editor::expand_line_selection, Reveal::All),
    ),
    ("cursorUndo", Edit(Editor::cursor_undo, Reveal::All)),
    ("type", View(type_text)),
    ("tab", Edit(Editor::tab, Reveal::All)),
    ("outdent", Edit(Editor::outdent, Reveal::All)),
    (
        "editor.action.indentLines",
        Edit(Editor::indent_lines, Reveal::All),
    ),
    (
        "editor.action.outdentLines",
        Edit(Editor::outdent, Reveal::All),
    ),
    ("deleteLeft", Edit(Editor::delete_left, Reveal::All)),
    ("deleteRight", Edit(Editor::delete_right, Reveal::All)),
    (
        "deleteWordLeft",
        Edit(
            |editor| editor.delete_word_left(WordStop::Whitespace),
            Reveal::All,
        ),
    ),
    (
        "deleteWordRight",
        Edit(
            |editor| editor.delete_word_right(WordStop::Whitespace),
            Reveal::All,
        ),
    ),
    ("undo", Edit(Editor::undo, Reveal::All)),
    ("redo", Edit(Editor::redo, Reveal::All)),
    ("editor.action.clipboardCopyAction", View(copy)),
    ("editor.action.clipboardCutAction", View(cut)),
    ("editor.action.clipboardPasteAction", View(paste)),
    (
        "editor.action.insertCursorAbove",
        Edit(|editor| editor.add_cursors(false), Reveal::Top),
    ),
    (
        "editor.action.insertCursorBelow",
        Edit(|editor| editor.add_cursors(true), Reveal::Bottom),
    ),
    (
        "editor.action.insertCursorAtEndOfEachLineSelected",
        Edit(Editor::cursors_at_line_ends, Reveal::All),
    ),
    (
        "editor.action.addSelectionToNextFindMatch",
        Edit(
            |editor| editor.select_next_occurrence(false),
            Reveal::LastInCenter,
        ),
    ),
    (
        "editor.action.moveSelectionToNextFindMatch",
        Edit(
            |editor| editor.select_next_occurrence(true),
            Reveal::LastInCenter,
        ),
    ),
    (
        "editor.action.selectHighlights",
        Edit(Editor::select_all_occurrences, Reveal::Nothing),
    ),
    (
        "editor.action.changeAll",
        Edit(Editor::select_all_occurrences, Reveal::Nothing),
    ),
    (
        "workbench.action.files.newUntitledFile",
        Command::Window(Shell::new_file),
    ),
    (
        "workbench.action.files.openFile",
        Command::Window(Shell::choose_file),
    ),
    (
        "workbench.action.files.save",
        Command::Window(Shell::save_file),
    ),
    (
        "workbench.action.files.saveAs",
        Command::Window(Shell::save_file_as),
    ),
    (
        "workbench.action.closeWindow",
        Command::Window(Shell::close_window),
    ),
];

/// The command with this id.
pub fn find(id: &str) -> Option<&'static Command> {
    COMMANDS
        .iter()
        .find(|(known, _)| *known == id)
        .map(|(_, command)| command)
}

impl EditorView {
    /// Runs a command. Returns false when it is not one for an editor.
    pub fn run(&mut self, id: &str, args: &Value, cx: &mut Context<Self>) -> bool {
        if self.composing.is_some() {
            return true;
        }
        match find(id) {
            Some(Move(motion, select)) => {
                self.editor.move_cursors(*motion, *select);
                self.changed(Reveal::All, cx);
            }
            Some(ColumnSelect(motion)) => {
                self.editor.column_select(*motion);
                self.changed(Reveal::Last, cx);
            }
            Some(Edit(edit, reveal)) => {
                edit(&mut self.editor);
                self.changed(*reveal, cx);
            }
            Some(View(run)) => run(self, args, cx),
            Some(Command::Window(_)) | None => return false,
        }
        true
    }
}

impl Shell {
    /// Runs a command that needs no editor. Returns false when there is none with this id.
    pub fn run(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(Command::Window(run)) = find(id) else {
            return false;
        };
        run(self, window, cx);
        true
    }
}

/// `type`: types the `text` of its arguments. Enter is a line break.
fn type_text(view: &mut EditorView, args: &Value, cx: &mut Context<EditorView>) {
    if let Some(text) = args.get("text").and_then(Value::as_str) {
        view.editor.type_text(text);
        view.changed(Reveal::All, cx);
    }
}

fn copy(view: &mut EditorView, _: &Value, cx: &mut Context<EditorView>) {
    if let Some(clip) = view.editor.copy() {
        write_clip(clip, cx);
    }
}

fn cut(view: &mut EditorView, _: &Value, cx: &mut Context<EditorView>) {
    if let Some(clip) = view.editor.cut() {
        write_clip(clip, cx);
    }
    view.changed(Reveal::All, cx);
}

fn paste(view: &mut EditorView, _: &Value, cx: &mut Context<EditorView>) {
    let Some(item) = cx.read_from_clipboard() else {
        return;
    };
    let Some(text) = item.text() else { return };
    let metadata = item.metadata().map(String::as_str);
    view.editor.paste(&Clip::from_clipboard(text, metadata));
    view.changed(Reveal::All, cx);
}

fn write_clip(clip: Clip, cx: &mut App) {
    let metadata = clip.metadata();
    cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(clip.text, metadata));
}
```

Put this above the tests in `crates/ui/src/keymap.rs`:

```rust
//! Turns keys into commands, in place of GPUI's own keymap: that one ranks bindings by where they
//! are in the window, and VS Code by their order. Follows VS Code 1.150.0's
//! `src/vs/platform/keybinding/common/abstractKeybindingService.ts`, and
//! `windowsKeyboardMapper.ts` in `src/vs/workbench/services/keybinding/common`.

use std::time::Duration;

use gpui::{
    Action, App, Global, KeyContext, KeybindingKeystroke, Keystroke, KeystrokeEvent, Modifiers,
    Task, Window,
};
use settings::{Chord, Context, Resolution, Resolver, Rule, Value, default_rules};

/// How long the first key of a longer binding waits for the next.
const CHORD_TIMEOUT: Duration = Duration::from_secs(5);

/// Runs the command with this id, in the editor that has the focus or in the window.
#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = keymap, no_json)]
pub struct RunCommand {
    pub id: String,
    pub args: Value,
}

struct Keymap {
    /// For the current keyboard layout.
    resolver: Resolver,
    pending: Option<Pending>,
}

impl Global for Keymap {}

/// The keys of a longer binding so far.
struct Pending {
    keys: Vec<Chord>,
    _timeout: Task<()>,
}

/// Starts handling keys, with VS Code's defaults.
pub fn install(cx: &mut App) {
    cx.set_global(Keymap {
        resolver: Resolver::default(),
        pending: None,
    });
    rebuild(cx);
    cx.on_keyboard_layout_change(rebuild).detach();
    cx.intercept_keystrokes(press).detach();
}

/// Forgets the first key of a longer binding.
pub fn cancel_pending(cx: &mut App) {
    cx.global_mut::<Keymap>().pending = None;
}

fn rebuild(cx: &mut App) {
    let here = |mut rule: Rule| {
        for chord in &mut rule.keys {
            *chord = on_this_layout(chord, cx);
        }
        rule
    };
    let defaults = default_rules().into_iter().map(here).collect();
    let resolver = Resolver::new(defaults, Vec::new());
    cx.global_mut::<Keymap>().resolver = resolver;
}

/// GPUI's names that are not VS Code's.
const NAMES: [(&str, &str); 3] = [
    ("menu", "contextmenu"),
    ("back", "browserback"),
    ("forward", "browserforward"),
];

/// A binding names the character a key has on a US keyboard. The same key can have another one
/// here.
fn on_this_layout(chord: &Chord, cx: &App) -> Chord {
    let keystroke = Keystroke {
        modifiers: Modifiers {
            control: chord.ctrl,
            alt: chord.alt,
            shift: chord.shift,
            platform: chord.win,
            function: false,
        },
        key: chord.key.clone(),
        key_char: None,
    };
    to_chord(&cx.keyboard_mapper().map_key_equivalent(keystroke, true))
}

fn to_chord(keystroke: &KeybindingKeystroke) -> Chord {
    let key = keystroke.key();
    let name = NAMES.iter().find(|(gpui, _)| *gpui == key);
    let modifiers = keystroke.modifiers();
    Chord {
        ctrl: modifiers.control,
        shift: modifiers.shift,
        alt: modifiers.alt,
        win: modifiers.platform,
        key: name.map_or(key, |(_, vs_code)| vs_code).to_owned(),
    }
}

/// What is true where the focus is, from the outside in.
fn context(stack: &[KeyContext]) -> Context {
    let mut context = Context::default();
    for entry in stack
        .iter()
        .flat_map(|part| part.primary().into_iter().chain(part.secondary()))
    {
        match &entry.value {
            Some(value) => context.set_text(entry.key.as_str(), value.as_str()),
            None => context.set_flag(entry.key.as_str()),
        }
    }
    context
}

/// Handles a key before GPUI and the editor do.
fn press(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
    if event.keystroke.is_modifier_key() {
        return;
    }
    let keystroke = event.keystroke.clone();
    let key = to_chord(&cx.keyboard_mapper().map_key_equivalent(keystroke, false));
    let context = context(&event.context_stack);
    let keymap = cx.global_mut::<Keymap>();
    let mut keys = keymap.pending.take().map_or(Vec::new(), |held| held.keys);
    match keymap.resolver.resolve(&context, &keys, &key) {
        // The key is for the text.
        Resolution::Nothing | Resolution::Run("", _) if keys.is_empty() => return,
        Resolution::Nothing | Resolution::Run("", _) => {}
        Resolution::MoreChords => {
            keys.push(key);
            let timeout = cx.spawn(async |cx| {
                cx.background_executor().timer(CHORD_TIMEOUT).await;
                cx.update(cancel_pending);
            });
            cx.global_mut::<Keymap>().pending = Some(Pending {
                keys,
                _timeout: timeout,
            });
        }
        Resolution::Run(id, args) => {
            let run = RunCommand {
                id: id.to_owned(),
                args: args.clone(),
            };
            window.dispatch_action(Box::new(run), cx);
        }
    }
    cx.stop_propagation();
}
```

- [ ] **Step 4: Use them**

Change `crates/editor/src/editor.rs`:

```diff
--- a/crates/editor/src/editor.rs
+++ b/crates/editor/src/editor.rs
@@ -115,6 +115,11 @@ impl Editor {
         self.page_lines = lines.saturating_sub(2).max(1);
     }
 
+    /// How many lines Page Up and Page Down move.
+    pub fn page_lines(&self) -> usize {
+        self.page_lines
+    }
+
     /// What is selected, per cursor. The first is the primary cursor.
     pub fn selections(&self) -> Vec<Selection> {
         self.cursors.selections()
```

Change `crates/ui/src/editor_view.rs`:

```diff
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -12,17 +12,17 @@ use editor::{
 use gpui::{
     App, Axis, Bounds, ContentMask, Context, Corners, CursorStyle, DispatchPhase,
     ElementInputHandler, Entity, FocusHandle, Focusable, Hitbox, HitboxBehavior, IntoElement,
-    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, ScrollDelta,
-    ScrollEvent, ShapedLine, SharedString, Task, TextAlign, Window, canvas, div, fill, point,
-    prelude::*, px, rgb, rgba, size,
+    KeyContext, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render,
+    ScrollDelta, ScrollEvent, ShapedLine, SharedString, Task, TextAlign, Window, canvas, div, fill,
+    point, prelude::*, px, rgb, rgba, size,
 };
 
 use crate::colors;
 use crate::editor_font::EditorFont;
 use crate::editor_input::Composing;
-use crate::editor_keys::RunCommand;
 use crate::editor_mouse::Selecting;
 use crate::editor_shapes::{Strip, selection_quads};
+use crate::keymap::RunCommand;
 
 pub const VERTICAL_SCROLLBAR_WIDTH: f64 = 14.0;
 const HORIZONTAL_SCROLLBAR_HEIGHT: f64 = 12.0;
@@ -330,6 +330,27 @@ impl EditorView {
         cx.notify();
     }
 
+    /// What is true for the when-clauses of keybindings, as in VS Code's `editorContextKeys.ts`.
+    fn key_context(&self) -> KeyContext {
+        let mut context = KeyContext::default();
+        for key in [
+            "editorFocus",
+            "editorTextFocus",
+            "inputFocus",
+            "textInputFocus",
+        ] {
+            context.add(key);
+        }
+        let selections = self.editor.selections();
+        if selections.len() > 1 {
+            context.add("editorHasMultipleSelections");
+        }
+        if selections.iter().any(|s| !s.range().is_empty()) {
+            context.add("editorHasSelection");
+        }
+        context
+    }
+
     fn restart_blink(&mut self, cx: &mut Context<Self>) {
         self.cursor_visible = true;
         self.blink = self.focused.then(|| {
@@ -418,6 +439,14 @@ impl EditorView {
         moved
     }
 
+    /// Scrolls down this many lines, or up, and leaves the cursors.
+    pub fn scroll_lines(&mut self, lines: isize, cx: &mut Context<Self>) {
+        if let Some(font) = &self.font {
+            let pixels = lines as f64 * f64::from(font.line_height);
+            self.scroll_by(0.0, pixels, cx);
+        }
+    }
+
     fn position(&self, axis: Axis) -> f64 {
         match axis {
             Axis::Horizontal => self.scroll.left(),
@@ -768,11 +797,11 @@ impl Render for EditorView {
         let (view, painted): (Entity<Self>, Entity<Self>) = (cx.entity(), cx.entity());
         div()
             .debug_selector(|| "editor".into())
-            .key_context("Editor")
+            .key_context(self.key_context())
             // This also takes the focus when the mouse goes down here.
             .track_focus(&self.focus)
-            .on_action(cx.listener(|view, RunCommand(id), _, cx| {
-                if !view.run(id, cx) {
+            .on_action(cx.listener(|view, command: &RunCommand, _, cx| {
+                if !view.run(&command.id, &command.args, cx) {
                     // Perhaps one for the window.
                     cx.propagate();
                 }
```

Change `crates/ui/src/shell.rs`:

```diff
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -7,13 +7,14 @@ use std::sync::Arc;
 use backend::Backend;
 use editor::EditorOptions;
 use gpui::{
-    Context, FocusHandle, IntoElement, Render, SharedString, Task, Window, div, prelude::*, px, rgb,
+    App, Context, FocusHandle, IntoElement, Render, SharedString, Task, Window, div, prelude::*,
+    px, rgb,
 };
 use state::StateStore;
 
 use crate::colors;
-use crate::editor_keys::RunCommand;
 use crate::files::Document;
+use crate::keymap::{self, RunCommand};
 use crate::layout::{ACTIVITY_BAR_WIDTH, STATUS_BAR_HEIGHT, Sizes};
 use crate::{WINDOW_TITLE, window_state};
 
@@ -46,16 +47,19 @@ impl Shell {
     ) -> Self {
         // The title bar dims when the window loses focus, and swaps the maximize glyph for the
         // restore glyph while maximized.
-        cx.observe_window_activation(window, |_, _, cx| cx.notify())
-            .detach();
+        cx.observe_window_activation(window, |_, _, cx| {
+            keymap::cancel_pending(cx);
+            cx.notify();
+        })
+        .detach();
         cx.observe_window_bounds(window, |_, _, cx| cx.notify())
             .detach();
         let shell = cx.weak_entity();
         window.on_window_should_close(cx, move |window, cx| {
             let close = shell.update(cx, |shell, cx| {
                 let close = shell.may_close(window, cx);
-                if close && let Some(store) = &shell.store {
-                    window_state::save(window, cx, store);
+                if close {
+                    shell.save_placement(window, cx);
                 }
                 close
             });
@@ -75,6 +79,12 @@ impl Shell {
             focus,
         }
     }
+
+    pub fn save_placement(&self, window: &Window, cx: &App) {
+        if let Some(store) = &self.store {
+            window_state::save(window, cx, store);
+        }
+    }
 }
 
 impl Render for Shell {
@@ -124,10 +134,9 @@ impl Render for Shell {
             .border_color(rgb(colors::BORDER));
 
         div()
-            .key_context("Shell")
             .track_focus(&self.focus)
-            .on_action(cx.listener(|shell, RunCommand(id), window, cx| {
-                shell.run(id, window, cx);
+            .on_action(cx.listener(|shell, command: &RunCommand, window, cx| {
+                shell.run(&command.id, window, cx);
             }))
             .size_full()
             .flex()
```

Change `crates/ui/src/files.rs`:

```diff
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -19,7 +19,6 @@ use gpui::{
 use crate::WINDOW_TITLE;
 use crate::editor_view::EditorView;
 use crate::shell::Shell;
-use crate::window_state;
 
 /// VS Code's name for a file that was never saved.
 const UNTITLED: &str = "Untitled-1";
@@ -99,40 +98,52 @@ async fn ask(
 }
 
 impl Shell {
-    /// Runs a command about files. Returns false when there is none with this id.
-    pub fn run(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
-        match id {
-            "workbench.action.files.newUntitledFile" => {
-                self.start(window, cx, async |shell, cx| {
-                    if may_discard(&shell, cx).await {
-                        show(&shell, None, Loaded::empty(), cx);
-                    }
-                });
+    /// `workbench.action.files.newUntitledFile`
+    pub fn new_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.start(window, cx, async |shell, cx| {
+            if may_discard(&shell, cx).await {
+                show(&shell, None, Loaded::empty(), cx);
             }
-            "workbench.action.files.openFile" => {
-                let chosen = cx.prompt_for_paths(PathPromptOptions {
-                    files: true,
-                    directories: false,
-                    multiple: false,
-                    prompt: None,
-                });
-                self.start(window, cx, async |shell, cx| {
-                    if let Ok(Ok(Some(paths))) = chosen.await
-                        && let Some(path) = paths.into_iter().next()
-                    {
-                        open(&shell, path, false, cx).await;
-                    }
-                });
+        });
+    }
+
+    /// `workbench.action.files.openFile`
+    pub fn choose_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let chosen = cx.prompt_for_paths(PathPromptOptions {
+            files: true,
+            directories: false,
+            multiple: false,
+            prompt: None,
+        });
+        self.start(window, cx, async |shell, cx| {
+            if let Ok(Ok(Some(paths))) = chosen.await
+                && let Some(path) = paths.into_iter().next()
+            {
+                open(&shell, path, false, cx).await;
             }
-            "workbench.action.files.save" => self.start(window, cx, async |shell, cx| {
-                save(&shell, false, cx).await;
-            }),
-            "workbench.action.files.saveAs" => self.start(window, cx, async |shell, cx| {
-                save(&shell, true, cx).await;
-            }),
-            _ => return false,
+        });
+    }
+
+    /// `workbench.action.files.save`
+    pub fn save_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.start(window, cx, async |shell, cx| {
+            save(&shell, false, cx).await;
+        });
+    }
+
+    /// `workbench.action.files.saveAs`
+    pub fn save_file_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        self.start(window, cx, async |shell, cx| {
+            save(&shell, true, cx).await;
+        });
+    }
+
+    /// `workbench.action.closeWindow`
+    pub fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if self.may_close(window, cx) {
+            self.save_placement(window, cx);
+            window.remove_window();
         }
-        true
     }
 
     /// Shows the file from the command line. It can be one that does not exist yet.
@@ -170,9 +181,7 @@ impl Shell {
                 let _ = shell.update_in(cx, |shell, window, cx| {
                     shell.closing = false;
                     if close {
-                        if let Some(store) = &shell.store {
-                            window_state::save(window, cx, store);
-                        }
+                        shell.save_placement(window, cx);
                         window.remove_window();
                     }
                 });
```

Delete `crates/ui/src/editor_keys.rs`.

- [ ] **Step 5: Run the tests, and see them pass**

Run: `cargo test -p editor -p settings -p ui`
Expect: PASS.

- [ ] **Step 6: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add Cargo.toml Cargo.lock crates/editor crates/ui
git commit -m "feat(ui): run commands from a registry with VS Code keybindings"
```

---

### Task 6: Use the user's files

**Files:**
- Create: `crates/ui/src/user_files.rs`
- Modify: `crates/settings/src/default_keybindings.json`, `crates/ui/src/lib.rs`, `commands.rs`, `keymap.rs`, `editor_view.rs`, `shell.rs`, `files.rs`
- Test: `crates/ui/src/user_files/tests.rs` (new), `crates/ui/src/files/tests.rs`, at the bottom of `keymap.rs` and `shell.rs`

**Interfaces:**
- Consumes: `Settings::parse` from Task 2, `user_rules` from Task 4, `Editor::set_options` from Task 1, and from Task 5 the command table, `keymap::install` and `Shell::run`.
- Produces:
  - `keymap::set_user_rules(rules: Vec<Rule>, cx: &mut App)`
  - `Shell::new(backend, store, window, cx)`, without options: it starts with the defaults
  - `Shell::use_files_in(&mut self, user_data_dir: &Path, window: &mut Window, cx: &mut Context<Shell>)`
  - `Shell::reload_user_files(&mut self, &Window, &Context<Shell>)` and `Shell::saved(&mut self, path: &Path, &Window, &Context<Shell>)`
  - `Shell::{open_settings, open_keybindings}(&mut self, &mut Window, &mut Context<Shell>)`
  - `EditorView::set_options(&mut self, options: EditorOptions, cx: &mut Context<EditorView>)`
  - `RunOptions` without `editor`: `app` and the scroll example never set it, so they need no change

The two texts are kept as they were last read, and only a text that changed is applied. So a mistake is reported once, and not again each time you come back to the window.

- [ ] **Step 1: Write the failing tests**

Change `crates/settings/src/default_keybindings.json`:

```diff
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -79,5 +79,7 @@
     { "key": "ctrl+n", "command": "workbench.action.files.newUntitledFile" },
     { "key": "ctrl+o", "command": "workbench.action.files.openFile", "when": "true" },
     { "key": "ctrl+s", "command": "workbench.action.files.save" },
-    { "key": "ctrl+shift+s", "command": "workbench.action.files.saveAs" }
+    { "key": "ctrl+shift+s", "command": "workbench.action.files.saveAs" },
+    { "key": "ctrl+k ctrl+s", "command": "workbench.action.openGlobalKeybindings" },
+    { "key": "ctrl+,", "command": "workbench.action.openSettings" }
 ]
```

Create `crates/ui/src/user_files/tests.rs`:

```rust
use std::sync::Arc;

use backend::LocalBackend;
use editor::{EditorOptions, LineNumbers};
use gpui::{Entity, TestAppContext, VisualTestContext};
use tempfile::{TempDir, tempdir};

use super::*;

/// A window with these user files and an empty text. `None` is a file that does not exist.
fn start<'a>(
    cx: &'a mut TestAppContext,
    settings: Option<&str>,
    keybindings: Option<&str>,
) -> (TempDir, Entity<Shell>, &'a mut VisualTestContext) {
    let dir = tempdir().unwrap();
    for (name, text) in [(SETTINGS, settings), (KEYBINDINGS, keybindings)] {
        if let Some(text) = text {
            write(&dir, name, text);
        }
    }
    cx.update(keymap::install);
    let folder = dir.path().to_owned();
    let (shell, cx) = cx.add_window_view(|window, cx| {
        let mut shell = Shell::new(Arc::new(LocalBackend), None, window, cx);
        shell.use_files_in(&folder, window, cx);
        shell.show_text("", window, cx);
        shell
    });
    cx.run_until_parked();
    (dir, shell, cx)
}

fn path(dir: &TempDir, name: &str) -> PathBuf {
    dir.path().join("User").join(name)
}

fn write(dir: &TempDir, name: &str, text: &str) {
    fs::create_dir_all(dir.path().join("User")).unwrap();
    fs::write(path(dir, name), text).unwrap();
}

fn options(shell: &Entity<Shell>, cx: &VisualTestContext) -> EditorOptions {
    shell.read_with(cx, |shell, cx| {
        let doc = shell.document.as_ref().unwrap();
        doc.view.read(cx).editor.options().clone()
    })
}

fn text(shell: &Entity<Shell>, cx: &VisualTestContext) -> String {
    shell.read_with(cx, |shell, cx| {
        let doc = shell.document.as_ref().unwrap();
        doc.view.read(cx).editor.buffer().text()
    })
}

/// Goes to another program and comes back.
fn come_back(cx: &mut VisualTestContext) {
    cx.deactivate_window();
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
}

#[gpui::test]
fn the_files_are_used_from_the_start(cx: &mut TestAppContext) {
    let settings = r#"{ "editor.lineNumbers": "off", "editor.tabSize": 2, "files.eol": "\n" }"#;
    let keys = r#"[{ "key": "ctrl+e", "command": "type", "args": { "text": "é\n" } }]"#;
    let (_dir, shell, cx) = start(cx, Some(settings), Some(keys));
    assert_eq!(options(&shell, cx).line_numbers, LineNumbers::Off);
    cx.simulate_keystrokes("tab ctrl-e");
    assert_eq!(text(&shell, cx), "  é\n  ");
}

#[gpui::test]
fn missing_files_are_fine(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, None, None);
    assert!(!cx.has_pending_prompt());
    assert_eq!(options(&shell, cx), EditorOptions::default());
    assert!(!dir.path().join("User").exists(), "nothing is created");
}

#[gpui::test]
fn a_saved_settings_file_works_at_once(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, None, None);
    cx.simulate_keystrokes("ctrl-,");
    cx.run_until_parked();
    assert_eq!(text(&shell, cx), NEW_SETTINGS);
    let line_height = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        shell.read_with(cx, |shell, cx| {
            let view = shell.document.as_ref().unwrap().view.read(cx);
            view.font.as_ref().unwrap().line_height
        })
    };
    assert_eq!(line_height(cx), 19.0);
    cx.simulate_keystrokes("end");
    cx.simulate_input("\"editor.lineHeight\": 30");
    assert_eq!(line_height(cx), 19.0);
    cx.simulate_keystrokes("ctrl-s");
    assert_eq!(line_height(cx), 30.0);
    let saved = fs::read_to_string(path(&dir, SETTINGS)).unwrap();
    assert_eq!(saved, "{\"editor.lineHeight\": 30\n}");
    // It is also there for the next file.
    cx.simulate_keystrokes("ctrl-n");
    assert_eq!(line_height(cx), 30.0);
}

#[gpui::test]
fn saved_keybindings_work_at_once(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, None, None);
    cx.simulate_keystrokes("ctrl-k ctrl-s");
    cx.run_until_parked();
    assert_eq!(text(&shell, cx), NEW_KEYBINDINGS);
    let rules = r#"[{ "key": "ctrl+e", "command": "editor.action.selectAll" }]"#;
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input(rules);
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(path(&dir, KEYBINDINGS)).unwrap(), rules);
    cx.simulate_keystrokes("ctrl-e delete");
    assert_eq!(text(&shell, cx), "");
}

#[gpui::test]
fn changes_by_another_program_are_read_on_return(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, Some(r#"{ "editor.tabSize": 2 }"#), None);
    write(&dir, SETTINGS, r#"{ "editor.tabSize": 3 }"#);
    assert_eq!(options(&shell, cx).tab_size, 2);
    come_back(cx);
    assert_eq!(options(&shell, cx).tab_size, 3);
    fs::remove_file(path(&dir, SETTINGS)).unwrap();
    come_back(cx);
    assert_eq!(options(&shell, cx).tab_size, 4);
}

#[gpui::test]
fn a_mistake_is_reported_once_and_changes_nothing(cx: &mut TestAppContext) {
    let (dir, shell, cx) = start(cx, Some(r#"{ "editor.tabSize": 2 }"#), None);
    write(&dir, SETTINGS, "{\n  \"editor.tabSize\": \n}");
    come_back(cx);
    let (message, detail) = cx.pending_prompt().unwrap();
    assert_eq!(message, "There is a problem in 'settings.json'.");
    assert!(detail.contains("line 3"), "{detail}");
    cx.simulate_prompt_answer("OK");
    assert_eq!(options(&shell, cx).tab_size, 2);
    come_back(cx);
    assert!(!cx.has_pending_prompt());
}

#[gpui::test]
fn one_bad_keybinding_does_not_stop_the_others(cx: &mut TestAppContext) {
    let keys = r#"[
        { "key": "ctrl+numpad1", "command": "undo" },
        { "key": "ctrl+e", "command": "type", "args": { "text": "x" } }
    ]"#;
    let (_dir, shell, cx) = start(cx, None, Some(keys));
    let (message, detail) = cx.pending_prompt().unwrap();
    assert_eq!(message, "There is a problem in 'keybindings.json'.");
    assert_eq!(
        detail,
        "Keybinding 1: The key 'ctrl+numpad1' is not supported."
    );
    cx.simulate_prompt_answer("OK");
    cx.simulate_keystrokes("ctrl-e");
    assert_eq!(text(&shell, cx), "x");
}
```

Change `crates/ui/src/files/tests.rs`:

```diff
--- a/crates/ui/src/files/tests.rs
+++ b/crates/ui/src/files/tests.rs
@@ -21,8 +21,7 @@ fn open<'a>(
     cx.update(crate::keymap::install);
     let file = path.clone();
     let (shell, cx) = cx.add_window_view(|window, cx| {
-        let options = Default::default();
-        let mut shell = Shell::new(Arc::new(LocalBackend), options, None, window, cx);
+        let mut shell = Shell::new(Arc::new(LocalBackend), None, window, cx);
         shell.open(file, window, cx);
         shell
     });
```

Change `crates/ui/src/keymap.rs`:

```diff
--- a/crates/ui/src/keymap.rs
+++ b/crates/ui/src/keymap.rs
@@ -155,11 +155,18 @@ fn press(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
 #[cfg(test)]
 mod tests {
     use gpui::{Entity, TestAppContext, VisualTestContext};
+    use settings::user_rules;
 
     use super::*;
     use crate::editor_view::EditorView;
     use crate::editor_view::tests::open;
 
+    fn set_rules(text: &str, cx: &mut VisualTestContext) {
+        let (rules, problems) = user_rules(text).unwrap();
+        assert_eq!(problems, [""; 0]);
+        cx.update(|_, cx| set_user_rules(rules, cx));
+    }
+
     #[track_caller]
     fn check(view: &Entity<EditorView>, cx: &mut VisualTestContext, expected: &str) {
         let text = cx.update(|_, cx| view.read(cx).editor.buffer().text());
@@ -199,4 +206,26 @@ mod tests {
         cx.simulate_keystrokes("x");
         check(&view, cx, "x");
     }
+
+    #[gpui::test]
+    fn the_users_keys_win(cx: &mut TestAppContext) {
+        let (view, cx) = open("ab", cx);
+        let rules = r#"[
+            { "key": "ctrl+e", "command": "type", "args": { "text": "é" } },
+            { "key": "x", "command": "deleteRight", "when": "!editorHasSelection" },
+            { "key": "ctrl+a", "command": "-editor.action.selectAll" },
+            { "key": "enter", "command": "" },
+        ]"#;
+        set_rules(rules, cx);
+        cx.simulate_keystrokes("ctrl-e x");
+        check(&view, cx, "éb");
+        // Without a command, a key is for the text, and Enter types nothing by itself.
+        cx.simulate_keystrokes("ctrl-a delete");
+        check(&view, cx, "é");
+        cx.simulate_keystrokes("shift-home x");
+        check(&view, cx, "x");
+        set_rules("[]", cx);
+        cx.simulate_keystrokes("ctrl-a x");
+        check(&view, cx, "x");
+    }
 }
```

Change `crates/ui/src/shell.rs`:

```diff
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -174,7 +174,7 @@ mod tests {
 
     fn empty(window: &mut Window, cx: &mut Context<Shell>) -> Shell {
         let backend = Arc::new(backend::LocalBackend);
-        Shell::new(backend, EditorOptions::default(), None, window, cx)
+        Shell::new(backend, None, window, cx)
     }
 
     fn bounds(cx: &mut VisualTestContext, name: &'static str) -> Bounds<Pixels> {
```

- [ ] **Step 2: Run them, and see them fail**

Run: `cargo test -p ui`
Expect: it does not compile: ``cannot find function `set_user_rules` in this scope``, and `Shell::new` wants one argument more.

- [ ] **Step 3: Write the code**

Create `crates/ui/src/user_files.rs`:

```rust
//! The user's `settings.json` and `keybindings.json`: reads them, applies them, and opens them in
//! the editor. They are on this machine, whatever backend the other files come from.

#[cfg(test)]
mod tests;

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use gpui::{Context, Window, prelude::*};
use settings::{Settings, user_rules};

use crate::files::{ask, open};
use crate::keymap;
use crate::shell::Shell;

const SETTINGS: &str = "settings.json";
const KEYBINDINGS: &str = "keybindings.json";

/// What VS Code puts in a new file.
const NEW_SETTINGS: &str = "{\n}";
const NEW_KEYBINDINGS: &str =
    "// Place your key bindings in this file to override the defaults\n[\n]";

/// The two files, as last read.
pub struct UserFiles {
    folder: PathBuf,
    texts: Texts,
}

/// The error says why a file could not be read. A missing file is an empty one.
#[derive(Debug, Clone, PartialEq)]
struct Texts {
    settings: Result<String, String>,
    keybindings: Result<String, String>,
}

impl Texts {
    fn read(folder: &Path) -> Self {
        let read = |name| match fs::read(folder.join(name)) {
            Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            Err(err) => Err(err.to_string()),
        };
        Self {
            settings: read(SETTINGS),
            keybindings: read(KEYBINDINGS),
        }
    }
}

impl Shell {
    /// Reads the user's files and applies them, before anything is drawn. `user_data_dir` is the
    /// app's folder; they are in `User` in it, as in VS Code.
    pub fn use_files_in(
        &mut self,
        user_data_dir: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = user_data_dir.join("User");
        let texts = Texts::read(&folder);
        // As if both files were empty until now.
        self.user_files = Some(UserFiles {
            folder,
            texts: Texts {
                settings: Ok(String::new()),
                keybindings: Ok(String::new()),
            },
        });
        self.apply(texts, window, cx);
    }

    /// Reads the files again, in the background, and applies what changed.
    pub fn reload_user_files(&mut self, window: &Window, cx: &Context<Self>) {
        let Some(files) = &self.user_files else {
            return;
        };
        let folder = files.folder.clone();
        self.start(window, cx, async move |shell, cx| {
            let read = cx.background_spawn(async move { Texts::read(&folder) });
            let texts = read.await;
            // Fails only when the window is gone.
            let _ = shell.update_in(cx, |shell, window, cx| shell.apply(texts, window, cx));
        });
    }

    /// Reads the files again if this is one of them.
    pub fn saved(&mut self, path: &Path, window: &Window, cx: &Context<Self>) {
        let files = self.user_files.as_ref();
        if files.is_some_and(|files| path.parent() == Some(&files.folder)) {
            self.reload_user_files(window, cx);
        }
    }

    /// A file that cannot be used changes nothing: what was read before stays.
    fn apply(&mut self, texts: Texts, window: &Window, cx: &mut Context<Self>) {
        let Some(files) = &mut self.user_files else {
            return;
        };
        let before = std::mem::replace(&mut files.texts, texts.clone());
        let mut problems = Vec::new();
        if texts.settings != before.settings {
            match texts.settings.and_then(|text| Settings::parse(&text)) {
                Ok(settings) => self.set_settings(settings, cx),
                Err(error) => problems.push((SETTINGS, error)),
            }
        }
        if texts.keybindings != before.keybindings {
            match texts.keybindings.and_then(|text| user_rules(&text)) {
                Ok((rules, skipped)) => {
                    keymap::set_user_rules(rules, cx);
                    if !skipped.is_empty() {
                        problems.push((KEYBINDINGS, skipped.join("\n")));
                    }
                }
                Err(error) => problems.push((KEYBINDINGS, error)),
            }
        }
        if !problems.is_empty() {
            self.start(window, cx, async move |_, cx| {
                for (name, problem) in problems {
                    let message = format!("There is a problem in '{name}'.");
                    ask(cx, &message, Some(&problem), &["OK"]).await;
                }
            });
        }
    }

    fn set_settings(&mut self, settings: Settings, cx: &mut Context<Self>) {
        if let Some(doc) = &self.document {
            let options = settings.editor.clone();
            doc.view
                .update(cx, |view, cx| view.set_options(options, cx));
        }
        self.settings = settings;
    }

    /// `workbench.action.openSettingsJson`
    pub fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_user_file(SETTINGS, NEW_SETTINGS, window, cx);
    }

    /// `workbench.action.openGlobalKeybindingsFile`
    pub fn open_keybindings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_user_file(KEYBINDINGS, NEW_KEYBINDINGS, window, cx);
    }

    /// Opens one of the files, and makes it first if it is not there.
    fn open_user_file(
        &mut self,
        name: &'static str,
        content: &'static str,
        window: &Window,
        cx: &Context<Self>,
    ) {
        let Some(files) = &self.user_files else {
            return;
        };
        let path = files.folder.join(name);
        self.start(window, cx, async move |shell, cx| {
            let target = path.clone();
            let created = cx.background_spawn(async move { create(&target, content) });
            if let Err(error) = created.await {
                let message = format!("Could not create '{name}'.");
                ask(cx, &message, Some(&error.to_string()), &["OK"]).await;
                return;
            }
            open(&shell, path, false, cx).await;
        });
    }
}

/// Writes a new file. One that exists stays as it is.
fn create(path: &Path, content: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    match File::create_new(path) {
        Ok(mut file) => file.write_all(content.as_bytes()),
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(err) => Err(err),
    }
}
```

Change `crates/ui/src/keymap.rs`:

```diff
--- a/crates/ui/src/keymap.rs
+++ b/crates/ui/src/keymap.rs
@@ -23,6 +23,8 @@ pub struct RunCommand {
 }
 
 struct Keymap {
+    /// From `keybindings.json`.
+    user: Vec<Rule>,
     /// For the current keyboard layout.
     resolver: Resolver,
     pending: Option<Pending>,
@@ -39,6 +41,7 @@ struct Pending {
 /// Starts handling keys, with VS Code's defaults.
 pub fn install(cx: &mut App) {
     cx.set_global(Keymap {
+        user: Vec::new(),
         resolver: Resolver::default(),
         pending: None,
     });
@@ -47,6 +50,12 @@ pub fn install(cx: &mut App) {
     cx.intercept_keystrokes(press).detach();
 }
 
+/// Replaces the user's rules. They win from the defaults.
+pub fn set_user_rules(rules: Vec<Rule>, cx: &mut App) {
+    cx.global_mut::<Keymap>().user = rules;
+    rebuild(cx);
+}
+
 /// Forgets the first key of a longer binding.
 pub fn cancel_pending(cx: &mut App) {
     cx.global_mut::<Keymap>().pending = None;
@@ -60,7 +69,8 @@ fn rebuild(cx: &mut App) {
         rule
     };
     let defaults = default_rules().into_iter().map(here).collect();
-    let resolver = Resolver::new(defaults, Vec::new());
+    let user = cx.global::<Keymap>().user.iter().cloned().map(here);
+    let resolver = Resolver::new(defaults, user.collect());
     cx.global_mut::<Keymap>().resolver = resolver;
 }
 
```

Change `crates/ui/src/commands.rs`:

```diff
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -174,6 +174,23 @@ const COMMANDS: &[(&str, Command)] = &[
         "workbench.action.closeWindow",
         Command::Window(Shell::close_window),
     ),
+    // VS Code opens its own pages with these two. Here they open the files as well.
+    (
+        "workbench.action.openSettings",
+        Command::Window(Shell::open_settings),
+    ),
+    (
+        "workbench.action.openGlobalKeybindings",
+        Command::Window(Shell::open_keybindings),
+    ),
+    (
+        "workbench.action.openSettingsJson",
+        Command::Window(Shell::open_settings),
+    ),
+    (
+        "workbench.action.openGlobalKeybindingsFile",
+        Command::Window(Shell::open_keybindings),
+    ),
 ];
 
 /// The command with this id.
```

Change `crates/ui/src/editor_view.rs`:

```diff
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -144,6 +144,14 @@ impl EditorView {
         }
     }
 
+    /// Takes new settings. The font is measured when the text is drawn next.
+    pub fn set_options(&mut self, options: EditorOptions, cx: &mut Context<Self>) {
+        self.editor.set_options(options);
+        self.font = None;
+        self.max_line_width = 0.0;
+        cx.notify();
+    }
+
     fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window) -> Frame {
         let options = self.editor.options();
         let font = self
```

Change `crates/ui/src/shell.rs`:

```diff
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -5,23 +5,25 @@ use std::rc::Rc;
 use std::sync::Arc;
 
 use backend::Backend;
-use editor::EditorOptions;
 use gpui::{
     App, Context, FocusHandle, IntoElement, Render, SharedString, Task, Window, div, prelude::*,
     px, rgb,
 };
+use settings::Settings;
 use state::StateStore;
 
 use crate::colors;
 use crate::files::Document;
 use crate::keymap::{self, RunCommand};
 use crate::layout::{ACTIVITY_BAR_WIDTH, STATUS_BAR_HEIGHT, Sizes};
+use crate::user_files::UserFiles;
 use crate::{WINDOW_TITLE, window_state};
 
 pub struct Shell {
     pub backend: Arc<dyn Backend>,
-    /// For every editor that opens.
-    pub options: EditorOptions,
+    pub settings: Settings,
+    /// Where the settings come from. `None` without a user data folder: they are the defaults then.
+    pub user_files: Option<UserFiles>,
     /// Where the placement of the window is kept.
     pub store: Option<Rc<StateStore>>,
     /// `None` when no file is open.
@@ -40,15 +42,18 @@ pub struct Shell {
 impl Shell {
     pub fn new(
         backend: Arc<dyn Backend>,
-        options: EditorOptions,
         store: Option<Rc<StateStore>>,
         window: &mut Window,
         cx: &mut Context<Self>,
     ) -> Self {
         // The title bar dims when the window loses focus, and swaps the maximize glyph for the
         // restore glyph while maximized.
-        cx.observe_window_activation(window, |_, _, cx| {
+        cx.observe_window_activation(window, |shell, window, cx| {
             keymap::cancel_pending(cx);
+            // Another program can have changed them.
+            if window.is_window_active() {
+                shell.reload_user_files(window, cx);
+            }
             cx.notify();
         })
         .detach();
@@ -69,7 +74,8 @@ impl Shell {
         window.focus(&focus, cx);
         Self {
             backend,
-            options,
+            settings: Settings::default(),
+            user_files: None,
             store,
             document: None,
             title: WINDOW_TITLE.into(),
```

Change `crates/ui/src/files.rs`:

```diff
--- a/crates/ui/src/files.rs
+++ b/crates/ui/src/files.rs
@@ -48,9 +48,10 @@ struct Loaded {
 }
 
 impl Loaded {
-    fn empty() -> Self {
+    /// Text that is in no file. `eol` is for text without line breaks.
+    fn new(text: &str, eol: Eol) -> Self {
         Self {
-            buffer: new_buffer(""),
+            buffer: TextBuffer::exact(text, eol),
             encoding: Encoding::UTF8,
             exact: true,
             on_disk: Expected::Missing,
@@ -58,11 +59,6 @@ impl Loaded {
     }
 }
 
-/// As in VS Code on Windows, text without line breaks gets CRLF.
-fn new_buffer(text: &str) -> TextBuffer {
-    TextBuffer::exact(text, Eol::CrLf)
-}
-
 /// Why a file was not saved.
 enum SaveError {
     File(FileError),
@@ -86,7 +82,7 @@ fn name(path: &Path) -> String {
 }
 
 /// Asks a question. Returns the button, or the last one when the question was closed.
-async fn ask(
+pub async fn ask(
     cx: &mut AsyncWindowContext,
     message: &str,
     detail: Option<&str>,
@@ -102,7 +98,10 @@ impl Shell {
     pub fn new_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
         self.start(window, cx, async |shell, cx| {
             if may_discard(&shell, cx).await {
-                show(&shell, None, Loaded::empty(), cx);
+                // Fails only when the window is gone.
+                let _ = shell.update_in(cx, |shell, window, cx| {
+                    shell.show_text("", window, cx);
+                });
             }
         });
     }
@@ -160,10 +159,7 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) -> Entity<EditorView> {
-        let loaded = Loaded {
-            buffer: new_buffer(text),
-            ..Loaded::empty()
-        };
+        let loaded = Loaded::new(text, self.settings.eol);
         self.show(None, loaded, window, cx)
     }
 
@@ -192,7 +188,7 @@ impl Shell {
 
     /// Starts something that takes a while, after everything that was started before it. So two
     /// saves never write at the same time, and a window that closes waits for both.
-    fn start(
+    pub fn start(
         &mut self,
         window: &Window,
         cx: &Context<Self>,
@@ -216,7 +212,7 @@ impl Shell {
         window: &mut Window,
         cx: &mut Context<Self>,
     ) -> Entity<EditorView> {
-        let options = self.options.clone();
+        let options = self.settings.editor.clone();
         let view = cx.new(|cx| EditorView::new(loaded.buffer, options, cx));
         window.focus(&view.focus_handle(cx), cx);
         self.document = Some(Document {
@@ -252,19 +248,14 @@ impl Shell {
     }
 }
 
-fn show(
+/// Shows a file in place of the current one. With `create`, a file that does not exist is a new
+/// one with this name.
+pub async fn open(
     shell: &WeakEntity<Shell>,
-    path: Option<PathBuf>,
-    loaded: Loaded,
+    path: PathBuf,
+    create: bool,
     cx: &mut AsyncWindowContext,
 ) {
-    // Fails only when the window is gone.
-    let _ = shell.update_in(cx, |shell, window, cx| shell.show(path, loaded, window, cx));
-}
-
-/// Shows a file in place of the current one. With `create`, a file that does not exist is a new
-/// one with this name.
-async fn open(shell: &WeakEntity<Shell>, path: PathBuf, create: bool, cx: &mut AsyncWindowContext) {
     // Again when the text changed while the file was read.
     loop {
         if !may_discard(shell, cx).await {
@@ -273,7 +264,13 @@ async fn open(shell: &WeakEntity<Shell>, path: PathBuf, create: bool, cx: &mut A
         let version = version(shell, cx);
         match load(shell, &path, create, cx).await {
             Ok(_) if version != self::version(shell, cx) => {}
-            Ok(loaded) => return show(shell, Some(path), loaded, cx),
+            Ok(loaded) => {
+                // Fails only when the window is gone.
+                let _ = shell.update_in(cx, |shell, window, cx| {
+                    shell.show(Some(path), loaded, window, cx);
+                });
+                return;
+            }
             Err(err) => {
                 let message = format!("Could not open '{}'.", name(&path));
                 ask(cx, &message, Some(&err), &["OK"]).await;
@@ -298,17 +295,19 @@ async fn load(
     create: bool,
     cx: &AsyncWindowContext,
 ) -> Result<Loaded, String> {
-    let read = shell.read_with(cx, |shell, _| shell.backend.read(path));
-    let read = read.map_err(|err| err.to_string())?;
+    let start = shell.read_with(cx, |shell, _| {
+        (shell.backend.read(path), shell.settings.eol)
+    });
+    let (read, eol) = start.map_err(|err| err.to_string())?;
     cx.background_spawn(async move {
         let content = match read.await {
-            Err(FileError::NotFound) if create => return Ok(Loaded::empty()),
+            Err(FileError::NotFound) if create => return Ok(Loaded::new("", eol)),
             content => content.map_err(|err| err.to_string())?,
         };
         let decoded = encoding::decode(content.bytes)
             .ok_or("It is a binary file, or its encoding is not supported.")?;
         Ok(Loaded {
-            buffer: new_buffer(&decoded.text),
+            buffer: TextBuffer::exact(&decoded.text, eol),
             encoding: decoded.encoding,
             exact: decoded.exact,
             on_disk: Expected::Same(content.stat),
@@ -494,6 +493,7 @@ async fn write(
         doc.saved_version = version;
         let saved = !doc.is_dirty(cx);
         shell.update_title(window, cx);
+        shell.saved(path, window, cx);
         Some(saved)
     });
     saved.ok()?.map(Ok)
```

Change `crates/ui/src/lib.rs`:

```diff
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -13,16 +13,16 @@ mod layout;
 mod scroll_test;
 mod shell;
 mod title_bar;
+mod user_files;
 mod window_icon;
 mod window_state;
 
-use std::path::PathBuf;
+use std::path::{Path, PathBuf};
 use std::rc::Rc;
 use std::sync::Arc;
 use std::time::Duration;
 
 use backend::Backend;
-pub use editor::{EditorOptions, FontOptions, LineNumbers};
 use gpui::{App, TitlebarOptions, WindowOptions, prelude::*, px, size};
 use gpui_platform::application;
 use state::StateStore;
@@ -35,12 +35,11 @@ const WINDOW_TITLE: &str = "xscode";
 
 #[derive(Clone, Debug, Default, PartialEq)]
 pub struct RunOptions {
-    /// Where state is kept. `None` means `state::default_user_data_dir()`.
+    /// Where state and settings are kept. `None` means `state::default_user_data_dir()`.
     pub user_data_dir: Option<PathBuf>,
     /// The file to show. `None` leaves the editor area empty. Needs an absolute path: a file dialog
     /// can change the current folder.
     pub file: Option<PathBuf>,
-    pub editor: EditorOptions,
     /// Scroll this text for a while, print how even the frames were, and quit.
     pub scroll_test: Option<(String, Duration)>,
 }
@@ -51,10 +50,10 @@ pub fn run(backend: Arc<dyn Backend>, options: RunOptions) {
     let RunOptions {
         user_data_dir,
         file,
-        editor,
         scroll_test,
     } = options;
-    let store = open_store(user_data_dir).map(Rc::new);
+    let user_data_dir = user_data_dir.or_else(state::default_user_data_dir);
+    let store = user_data_dir.as_deref().and_then(open_store).map(Rc::new);
     application().run(move |cx: &mut App| {
         keymap::install(cx);
         let (window_bounds, display_id) = window_state::initial(store.as_deref(), cx);
@@ -81,7 +80,10 @@ pub fn run(backend: Arc<dyn Backend>, options: RunOptions) {
                     window_state::save_on_quit(window, cx, store.clone());
                 }
                 cx.new(|cx| {
-                    let mut shell = Shell::new(backend, editor, store, window, cx);
+                    let mut shell = Shell::new(backend, store, window, cx);
+                    if let Some(dir) = &user_data_dir {
+                        shell.use_files_in(dir, window, cx);
+                    }
                     if let Some((text, duration)) = scroll_test {
                         let view = shell.show_text(&text, window, cx);
                         scroll_test::start(view, duration, window);
@@ -106,11 +108,9 @@ pub fn run(backend: Arc<dyn Backend>, options: RunOptions) {
 }
 
 /// The state store, or `None` (the window still opens, at the default place, and nothing is
-/// saved) when there is no user data folder or the file can't be opened, for example because
-/// another instance has it open.
-fn open_store(user_data_dir: Option<PathBuf>) -> Option<StateStore> {
-    let dir = user_data_dir.or_else(state::default_user_data_dir)?;
-    match StateStore::open(&dir) {
+/// saved) when the file can't be opened, for example because another instance has it open.
+fn open_store(user_data_dir: &Path) -> Option<StateStore> {
+    match StateStore::open(user_data_dir) {
         Ok(store) => Some(store),
         Err(err) => {
             eprintln!("window placement will not be saved: {err}");
```

- [ ] **Step 4: Run the tests, and see them pass**

Run: `cargo test -p settings -p ui`
Expect: PASS.

- [ ] **Step 5: Try it in the app**

Tests cannot press real keys. Use a folder of its own, so your own settings stay as they are:

```powershell
cargo run -p app -- --user-data-dir "$env:TEMP\xscode-p10" README.md
```

1. Press Ctrl+, and change the content to `{ "editor.fontSize": 24 }`. Press Ctrl+S: the text grows at once.
2. Press Ctrl+K Ctrl+S and change the content to `[{ "key": "ctrl+e", "command": "cursorBottom" }]`. Press Ctrl+S and then Ctrl+Home and Ctrl+E: the cursor goes to the end.
3. Press Ctrl+K and wait six seconds. Press `x`: it is typed.
4. Delete the last `]` in the file and press Ctrl+S: a message names the line, and Ctrl+E still works.
5. With a keyboard layout that has AltGr, type a character with it, such as `€`: it is typed.

If a step does something else, use `systematic-debugging` before going on.

- [ ] **Step 6: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/settings crates/ui
git commit -m "feat(ui): use settings.json and keybindings.json"
```

---

### Task 7: Measure, update the documents, open the PR

**Files:**
- Modify: `README.md`, `docs/design/XSCode design document.md`, `docs/reference/benchmarks.md`

**Interfaces:**
- Consumes: the app from Task 6; the `bench` program from P04; `crates/ui/examples/scroll.rs` from P07.
- Produces: the measured P10 row, and an open PR.

- [ ] **Step 1: Check that scrolling is still smooth**

Run three times: `cargo run --release -p ui --example scroll`
Expect: `smooth` every time. If it prints `NOT SMOOTH`, do not loosen the limit: use `systematic-debugging`.

- [ ] **Step 2: Measure startup and idle use**

The config of P09 is still right: the app gets its own user data folder, which has no settings files.

```powershell
cargo build --release -p app -p bench
$bench = 'D:\repos\xscode\target\release\bench.exe'
& $bench startup --config D:\bench\p09.json --scenario xscode-app --out D:\bench\results\p10.jsonl
& $bench idle --config D:\bench\p09.json --scenario xscode-app --out D:\bench\results\p10.jsonl
& $bench report D:\bench\results\p10.jsonl
```

Expect, as targets for this repo: memory ≤ 279 MiB, idle CPU ≤ 0.59 %, startup ≤ 3860 ms. P09 had 68 MiB, 0.30 % and 531 ms. The idle runs take about 20 minutes; leave the machine alone. If one is over its target, stop and report.

- [ ] **Step 3: Update the documents**

In the design document, below the "Our app, P09" row, with the measured values:

```markdown
| Our app, P10 (settings and keybindings) | <startup median> (<min>–<max>) | – | <idle MiB> | <peak MiB> | – | <idle CPU %> | – |
```

In the table under "### Crates", below the `encoding` row:

```markdown
| `settings` | `settings.json`, `keybindings.json`, VS Code's default keys, the command for a key | `jsonc-parser` | App |
```

In the list with "**Quick open and command palette:**", replace the **Settings** line with:

```markdown
- **Settings:** `settings.json` only (JSON with comments), with VS Code's setting keys and defaults. It is in `User` in the user data folder, next to `keybindings.json`. A file that cannot be read changes nothing: the last good settings stay.
- **Keys:** the last rule that matches wins, as in VS Code. GPUI's own keymap is not used, because it ranks by place in the window. Enter and Tab are commands; other keys without a rule are text.
```

In `docs/reference/benchmarks.md` nothing changes: the scenario stays `D:\bench\p09.json`.

In `README.md`:

- Under **Works today**, add at the end:

```markdown
- VS Code's `settings.json` and `keybindings.json` for what is built so far (Ctrl+, and Ctrl+K Ctrl+S open them)
```

- Replace "**Next:** settings and keybindings." with "**Next:** find and replace."
- In the table of arguments, change "Keeps the app's state in `<dir>`" to "Keeps the app's state and settings in `<dir>`"
- In the performance table, put the new startup, memory and CPU.
- Replace "Today the app only has the window, the editor view, the text buffer and local files." with "Today the app only has the window, the editor view, the text buffer, local files and settings."
- In the table of crates, add above the row of `state`:

```markdown
| [`settings`](crates/settings) | `settings.json`, `keybindings.json` and VS Code's default keys | Working |
```

- In the roadmap, change "5 of 9 phases done" to "6 of 9 phases done".

- [ ] **Step 4: Final checks**

Run, all must pass: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check bans licenses sources`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`, `cargo build -p app; pwsh -NoProfile -File scripts/check-window-restore.ps1`.

- [ ] **Step 5: Commit, push, open the PR**

```powershell
git add README.md docs
git commit -m "docs: record the P10 settings decisions and measurements"
git push -u origin feat/p10-settings-and-commands
```

Open the PR with `gh pr create`, using the `writing-commits-and-prs` skill. Name the differences from VS Code under "Decisions made while planning", and the measurements. Wait for CI (fmt, linux, windows, deny). Do not merge: ask the user.

---

## Done when

- Every command built so far runs from VS Code's default key for it, apart from "Not in this phase".
- A change to `settings.json` or `keybindings.json` works when it is saved, or on return to the window, without a restart.
- A mistake in either file is reported and changes nothing else.
- Idle CPU, memory and startup stay within the targets.

## Not in this phase

- **No phase has these yet:** VS Code's other line commands (Alt+Up and Alt+Down to move a line, Shift+Alt+Up and Shift+Alt+Down to copy it, Ctrl+Shift+K to delete it, Ctrl+Enter and Ctrl+Shift+Enter to insert one), and F11 for full screen. The design document has to name a phase for them.
- `files.encoding` (P20), settings per language (`[rust]`, P14 and later), settings of a folder (P21)
- Noticing changes by other programs while the window has the focus (P21)
- The message about a waiting chord in the status bar (P20)
- Names of commands, and finding the keys of a command, for the palette (P23)
- The Settings UI and the keybindings editor: out of scope in the design document

## Changes made while building

The code blocks of the tasks are left as they were; this is what differs now.

| Problem | Change |
| --- | --- |
| `--user-data-dir` with a relative path pointed somewhere else after a file dialog, because the dialog changes the current folder. The settings were then read from a folder without them, and went back to the defaults. | `app` makes the folder absolute, as it already did for the file. |
| A user's rule on Ctrl+Alt and a key took the character that AltGr types with it, because Windows reports AltGr as Ctrl and Alt. GPUI's keymap, used before, did not. | A key that GPUI says types a character goes to the text, unless a chord waits. |
| A user's rule on Ctrl+Shift and a punctuation key lost its Shift on a layout without that key, such as `-` on a French keyboard, and then ran without Shift. | The rule keeps the Shift it was written with. |
| Alt+F4 did nothing while an input method composed text: it is now a key binding, and an editor that composes takes every command. | Closing the window works while composing. |

Known, and not changed: with `editor.indentSize` less than half of `editor.tabSize`, Backspace after a tab in the indentation does nothing. VS Code 1.150.0's `cursorDeleteOperations.ts` does the same.

Step 5 of Task 6 ran with real key presses, except the AltGr step: this machine only has US layouts. The automated test covers it.

Measured in Task 7: startup 522 ms (496–777), idle memory 68 MiB (peak 70), idle CPU 0.39 %. Scrolling was smooth in all three runs.

## Self-review (2026-12-17)

1. **Spec coverage.** "`settings.json` (JSON with comments)": Tasks 2 and 6. "Defaults": Task 2 for settings, Task 4 for keys. "Command registry": Task 5. "Keybinding resolver": Task 4, used in Task 5. "VS Code default keybindings work for everything built so far": the test `every_default_key_has_a_command` and the window tests in Task 5. The benchmark re-run: Task 7.
2. **Placeholders.** Only the `<…>` values in Task 7 Step 3, which are measured in Step 2.
3. **Names.** The code blocks were taken out of this document and applied to `main` task by task. Each result was the same as the code that was built and tested.
