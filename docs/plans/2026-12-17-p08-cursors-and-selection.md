# P08 Cursors and Selection Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** You can move, select, type, undo, cut, copy and paste in the window with VS Code's keys and mouse, with one cursor or many, and VS Code's cursor tests pass.

**Architecture:** A new `editor::Editor` owns the text model, the settings and the cursors, and has one method per command. It needs no window, so VS Code's tests run against it directly. In `ui`, `EditorView` holds an `Editor`, draws its cursors and selections, and turns keys, typed text and the mouse into calls on it.

**Tech stack:** Rust 1.100.1, GPUI 0.3.0, the `buffer` crate from P06. New direct dependency of `editor`: `unicode-segmentation` 1.14.0, which GPUI already brings in.

**Design source:** `docs/design/XSCode design document.md`: P08 row ("Keyboard and mouse movement, selection, clipboard, multi-cursor" / "VS Code's cursor tests pass"), Editor core ("Positions", "Reference"), Tech stack ("Unicode"). Also what P06 and P07 left for P08: typing rules, words, trimming whitespace that Enter added, the current line and relative line numbers.

## Decisions made while planning

From the design document, VS Code's source and GPUI's source. None was put to the user separately, so change them in review.

| Question | Answer |
| --- | --- |
| Multi-cursor | Built. The design document still lists it under "confirm or drop", but the P08 row includes it. Task 5 holds the commands for it. |
| Typing | Included, because the cursor tests and the clipboard need it. Auto-closing brackets, surrounding a selection and indentation by language are not: they need language configuration (P17). |
| Saving | Not possible until P09. Edits are lost when the window closes, without a question. |
| Keys | A table of VS Code's default Windows keys and command ids, bound through one GPUI action that carries the id. P10's command registry replaces the table. |
| Line numbers | `line_numbers` becomes `On`, `Off`, `Relative` or `Interval`, as in VS Code. Set in code until P10. |
| Indent size | Always the tab size. Detecting it from the file comes with the settings (P10). |
| Word characters | `editor.wordSeparators` only. Words of Chinese and Japanese text (`wordSegmenterLocales`) are left out. |
| Character widths | VS Code's own rule (full-width counts as two columns), so `unicode-width` from the design document is not needed. |
| Input methods | Windows gets the line of the primary cursor as if it were the whole text. Composed text goes to every cursor and is one undo step. |
| Clipboard | Holds the pieces of several cursors, and whether a whole line was copied, as a small text in the clipboard's metadata. No `serde`. Copied text has CRLF on Windows, as in VS Code. |
| Order of cursors | Cut and paste keep the primary cursor. VS Code sorts the cursors, so another one can become primary. |
| Edits by one cursor | Cursors without an edit of their own move along with their text. VS Code leaves them at the same numbers. |
| Ctrl+D and Ctrl+Shift+L | Search line by line for the exact text, or the whole word when nothing was selected. Real find comes in P11. |
| Cursor undo (Ctrl+U) | Brings back the cursors and scrolls to them. VS Code also brings back the scroll position. |
| Shape of a selection | Rounded outer corners. VS Code also rounds the inner ones. |
| Blinking | Every 500 ms, only while the editor has the focus, so a window in the background stays idle. |
| Left out | Overtype, sticky tab stops, `trimWhitespaceOnDelete`, dragging selected text, and pasting a copied rectangle as a rectangle into one cursor. |

## VS Code tests not ported

- Word wrap (#36740, #41573, #98320, #110376, #112301, #140195, #144041, and cursors above and below in wrapped lines): P12.
- Auto-closing, surrounding, `onEnter` rules and indentation by language (the suites "Autoclosing" and "Editor Controller - Language Configuration", #6862, #11476, #20891, #37967, #41825, #47733, #91855, #115033, #206774): P17.
- Find widget options in the multi-cursor tests (#5400, #26393): P11.
- Replacing the whole text (`setValue`) and read-only files (#44805): P09.
- Moving and deleting by parts of a word, and deleting inside a word: no default key. They come when the command palette does.
- Two editors on one text (#111513): there are no split editors yet.
- Events, tokens (#3071, #46314) and the alternative version number (#90973, covered in `buffer`): internals that are not the same here.
- Overtype and the Japanese word segmenter: left out, see above.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `editor` stays UI-free and builds on Linux.
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Lines and columns start at 1, and columns count chars. UTF-16 appears only in `editor_input.rs`.
- Files that follow VS Code name the upstream file. Ported tests keep the MIT notice. Zed's code is GPL: do not copy from it.
- Scroll positions are `f64`.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, without tool attribution trailers, as in the existing history.
- `origin` is public. Benchmark configs and results stay in `D:\bench`.
- Commands are PowerShell 7 from `D:\repos\xscode`. On `could not open 'msvcrt.lib'`, enter the Visual Studio dev shell (`docs/reference/dev-environment.md`).
- Merging to `main` needs the user's go-ahead.

## Starting state (checked 2026-12-17)

| Need | State |
| --- | --- |
| `main` | Clean, level with `origin/main` at `66f1898`. |
| `crates/buffer` | `TextModel` has edits that return their inverse ranges, undo, redo and undo stops. |
| `crates/editor` | Settings, gutter layout, line display and scrolling. No dependencies. |
| `crates/ui` | `EditorView` draws the lines in view and scrolls. It has no focus and no keys. |
| `unicode-segmentation` | 1.14.0 is in `Cargo.lock` through GPUI, and reviewed in `docs/reference/crates.md`. |
| VS Code source | `.opensrc/vscode` at tag 1.150.0. |
| Code in this plan | Built and run outside the repo, task by task. After every task the tests pass and clippy is clean on Windows. Clippy also passes for `editor` on `x86_64-unknown-linux-musl`, and `cargo deny` accepts the new dependency. In a debug build, a click, typing and a drag were checked by screenshot. Not tried: a real input method, the Windows clipboard, key combinations outside the tests, other display scales, and the benchmarks. |

## File Map

| File | Change | Responsibility |
| --- | --- | --- |
| `crates/editor/src/columns.rs` | Create | Columns, graphemes, tab stops and character widths in one line |
| `crates/editor/src/cursor.rs`, `cursors.rs` | Create | One cursor; all cursors, and merging them |
| `crates/editor/src/editor.rs` | Create | `Editor`: text, settings, cursors, select all, cursor undo |
| `crates/editor/src/motion.rs`, `column_select.rs` | Create | Moving cursors; selecting a rectangle |
| `crates/editor/src/edit.rs`, `typing.rs`, `indent.rs` | Create | One edit for all cursors, with undo stops; typing and deleting; Enter and Tab |
| `crates/editor/src/words.rs`, `pointer.rs` | Create | Word moves and deletes; selecting at a place, for the mouse |
| `crates/editor/src/clipboard.rs`, `multi_cursor.rs` | Create | Cut, copy, paste; adding cursors |
| `crates/editor/src/display.rs`, `options.rs`, `scroll.rs` | Modify | Columns to drawn text and back; new settings; scrolling to the cursor |
| `crates/editor/src/lib.rs`, `crates/editor/Cargo.toml`, `Cargo.lock` | Modify | Modules, exports, dependencies |
| `crates/editor/tests/*.rs` | Create | Tests ported from VS Code |
| `crates/ui/src/editor_view.rs` | Modify | Holds an `Editor`; draws cursors and selections; focus, blinking, scrolling to the cursor |
| `crates/ui/src/editor_shapes.rs` | Create | Rectangles and corners of a selection |
| `crates/ui/src/editor_keys.rs` | Create | Keys, command ids, and the system clipboard |
| `crates/ui/src/editor_input.rs` | Create | Typed text and input methods |
| `crates/ui/src/editor_mouse.rs` | Create | Clicks, dragging, and scrolling while dragging |
| `crates/ui/src/lib.rs`, `crates/ui/src/shell.rs` | Modify | Modules, key bindings, focus at the start |
| `README.md`, `docs/design/XSCode design document.md`, `docs/reference/benchmarks.md`, `docs/reference/crates.md` | Modify | Results and decisions |

---

### Task 1: Cursors, moving them, and selecting a rectangle

**Files:**
- Create: `crates/editor/src/columns.rs`, `cursor.rs`, `cursors.rs`, `editor.rs`, `motion.rs`, `column_select.rs`
- Modify: `crates/editor/Cargo.toml`, `crates/editor/src/lib.rs`, `crates/editor/src/options.rs`, `Cargo.lock`
- Test: `crates/editor/tests/common/mod.rs`, `tests/cursor_moves.rs`, `tests/column_select.rs`, and unit tests in `columns.rs`, `cursor.rs` and `cursors.rs`

**Interfaces:**
- Consumes from `buffer`: `TextBuffer::{line, line_count, line_max_column, first_non_whitespace_column, clamp_range}`, `TextModel::{new, buffer, push_undo_stop}`, `Position`, `Range`, `Selection { anchor, head }`.
- Produces, from the crate root:
  - `Editor::new(TextBuffer, EditorOptions)`, `buffer() -> &TextBuffer`, `options() -> &EditorOptions`, `version() -> u64`
  - `Editor::{selections() -> Vec<Selection>, primary() -> Selection, set_selections(&[Selection]), set_view_lines(usize)}`
  - `Editor::{move_cursors(Motion, select: bool), cancel(), select_all(), expand_line_selection(), cursor_undo()}`
  - `Editor::{column_select(Motion), column_select_to(line, visible, extend: bool)}`
  - `Motion::{Left, Right, Up, Down, PageUp, PageDown, LineStart, LineEnd, Top, Bottom}`
  - `EditorOptions` gains `insert_spaces`, `use_tab_stops`, `trim_auto_whitespace`, `empty_selection_clipboard`, `spread_paste` (`bool`) and `word_separators` (`String`)
- Produces, inside the crate:
  - `Cursor { start: Range, head, leftover: isize, start_leftover: isize }` with `at`, `from_selection`, `selection`, `has_selection`, `moved(select, head, leftover)`
  - `Cursors::{new, primary, all, selections, set}`; `Editor::{set_cursors, move_cursors_to}(Vec<Cursor>)`; `editor::line_end_or_next`
  - `columns::{byte_at, column_at, next_grapheme, previous_grapheme, is_full_width, visible_column, column_at_visible}`; `motion::{left, right, vertical}`
- Produces for tests: `common::{open, open_with, sel, cur, assert_selections, assert_lines, parse_pipes}`

- [ ] **Step 1: Create the branch and commit this plan**

```powershell
git switch main
git pull --ff-only
git switch -c feat/p08-cursors-and-selection
git add docs/plans/2026-12-17-p08-cursors-and-selection.md
git commit -m "docs: plan P08 cursors and selection"
```

- [ ] **Step 2: Write the failing tests**

Change `crates/editor/Cargo.toml`:

```diff
--- a/crates/editor/Cargo.toml
+++ b/crates/editor/Cargo.toml
@@ -9,3 +9,5 @@ publish.workspace = true
 workspace = true
 
 [dependencies]
+buffer.workspace = true
+unicode-segmentation = "1.14.0"
```

End of the new file `crates/editor/src/columns.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grapheme_is_one_step() {
        // A letter with a combining tilde, an emoji family, and a plain letter.
        let line = "a\u{303}👨\u{200d}👩x";
        assert_eq!(next_grapheme(line, 1), 3);
        assert_eq!(next_grapheme(line, 3), 6);
        assert_eq!(next_grapheme(line, 6), 7);
        assert_eq!(next_grapheme(line, 7), 7, "the end of the line");
        assert_eq!(previous_grapheme(line, 7), 6);
        assert_eq!(previous_grapheme(line, 6), 3);
        assert_eq!(previous_grapheme(line, 3), 1);
        assert_eq!(previous_grapheme(line, 1), 1);
    }

    #[test]
    fn visible_columns_count_tabs_and_wide_characters() {
        // The table in cursorColumns.ts, with a wide character behind it.
        let line = "\tx\ty漢z";
        let visible: Vec<usize> = (1..=7).map(|c| visible_column(line, c, 4)).collect();
        assert_eq!(visible, [0, 4, 5, 8, 9, 11, 12]);
        assert_eq!(visible_column(line, 99, 4), 12);
        for (visible, column) in [
            (0, 1),
            (2, 1),
            (3, 2),
            (4, 2),
            (6, 3),
            (7, 4),
            (10, 5),
            (99, 7),
        ] {
            assert_eq!(column_at_visible(line, visible, 4), column, "{visible}");
        }
    }

    #[test]
    fn tab_stops() {
        assert_eq!(
            [next_stop(0, 4), next_stop(3, 4), next_stop(4, 4)],
            [4, 4, 8]
        );
    }
}
```

End of the new file `crates/editor/src/cursor.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clicked_word_stays_selected_on_both_sides() {
        let word = Cursor {
            start: Range::new(1, 5, 1, 9),
            ..Cursor::at(Position::new(1, 9))
        };
        let to = |column| word.moved(true, Position::new(1, column), 0).selection();
        let selection =
            |anchor, head| Selection::new(Position::new(1, anchor), Position::new(1, head));
        assert_eq!(to(12), selection(5, 12));
        assert_eq!(to(2), selection(9, 2));
        assert_eq!(to(5), selection(9, 5));
        assert!(!word.moved(false, Position::new(1, 2), 0).has_selection());
    }
}
```

End of the new file `crates/editor/src/cursors.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    /// Selections on line 1, as (anchor, head) columns.
    fn merged(selections: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let mut cursors = Cursors::new();
        let at = |column| Position::new(1, column);
        cursors.set(
            selections
                .iter()
                .map(|(anchor, head)| {
                    Cursor::from_selection(Selection::new(at(*anchor), at(*head)))
                })
                .collect(),
        );
        cursors
            .selections()
            .iter()
            .map(|selection| (selection.anchor.column, selection.head.column))
            .collect()
    }

    #[test]
    fn selections_merge_when_they_overlap() {
        assert_eq!(merged(&[(1, 4), (4, 7)]), [(1, 4), (4, 7)], "only touching");
        assert_eq!(merged(&[(1, 5), (4, 7)]), [(1, 7)]);
        assert_eq!(merged(&[(1, 4), (4, 4)]), [(1, 4)], "touching a cursor");
        assert_eq!(merged(&[(3, 3), (3, 3)]), [(3, 3)]);
        assert_eq!(merged(&[(1, 9), (3, 4), (5, 6)]), [(1, 9)]);
    }

    #[test]
    fn the_first_cursor_keeps_its_place() {
        assert_eq!(merged(&[(9, 12), (1, 3), (2, 5)]), [(9, 12), (1, 5)]);
        // The last added one decides the direction.
        assert_eq!(merged(&[(1, 5), (7, 4)]), [(7, 1)]);
    }

    #[test]
    fn no_more_than_ten_thousand_cursors() {
        let all: Vec<_> = (1..=10_001)
            .map(|column| (2 * column, 2 * column))
            .collect();
        assert_eq!(merged(&all).len(), 10_000);
    }
}
```

Change `crates/editor/src/lib.rs`:

```diff
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -1,14 +1,22 @@
-//! Editor rules that need no window: settings, layout, scrolling and how a line is shown. Later
-//! also cursors, selections, find and replace, and word wrap over a `buffer`.
+//! Editor rules that need no window: cursors, selections, typing, settings, layout, scrolling and
+//! how a line is shown. Later also find and replace, and word wrap.
 
+mod column_select;
+mod columns;
+mod cursor;
+mod cursors;
 mod display;
+mod editor;
 mod layout;
+mod motion;
 mod options;
 mod scroll;
 mod scrollbar;
 
 pub use display::{MAX_LINE_CHARS, display_text};
+pub use editor::Editor;
 pub use layout::{EditorLayout, LayoutInput};
+pub use motion::Motion;
 pub use options::{EditorOptions, FontOptions};
 pub use scroll::{Scroll, ScrollSize, visible_lines, wheel_pixels, wheel_scroll};
 pub use scrollbar::Scrollbar;
```

Create `crates/editor/tests/column_select.rs`:

```rust
//! Selecting a rectangle. Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
//! `src/vs/editor/test/browser/controller/cursor.test.ts`.

mod common;

use buffer::Selection;
use common::{assert_selections, cur, open, sel};
use editor::Motion;

const REQUIRES: [&str; 7] = [
    "var gulp = require(\"gulp\");",
    "var path = require(\"path\");",
    "var rimraf = require(\"rimraf\");",
    "var isarray = require(\"isarray\");",
    "var merge = require(\"merge-stream\");",
    "var concat = require(\"gulp-concat\");",
    "var newer = require(\"gulp-newer\");",
];

#[test]
fn with_tabs() {
    let mut editor = open(&[
        "\tprivate compute(a:number): boolean {",
        "\t\tif (a + 3 === 0 || a + 5 === 0) {",
        "\t\t\treturn false;",
        "\t\t}",
        "\t}",
    ]);
    editor.set_selections(&[cur(1, 7)]);
    editor.column_select_to(4, 14, true);
    let expected = [
        sel(1, 7, 1, 12),
        sel(2, 4, 2, 9),
        sel(3, 3, 3, 6),
        cur(4, 4),
    ];
    assert_selections(&editor, &expected);
}

#[test]
fn issue_4905_to_the_left() {
    let mut editor = open(&REQUIRES);
    editor.set_selections(&[cur(1, 4)]);
    editor.column_select_to(4, 0, true);
    assert_selections(&editor, &[1, 2, 3, 4].map(|line| sel(line, 4, line, 1)));
}

#[test]
fn issue_20087_upwards_with_the_mouse() {
    let mut editor = open(&["<property id=\"SomeThing\" key=\"SomeKey\" value=\"000\"/>"; 10]);
    editor.set_selections(&[cur(10, 10)]);
    for _ in 0..2 {
        editor.column_select_to(1, 0, true);
        let expected: Vec<Selection> = (1..=10).rev().map(|n| sel(n, 10, n, 1)).collect();
        assert_selections(&editor, &expected);
    }
}

#[test]
fn issue_20087_with_the_keyboard() {
    let mut editor = open(&["<property id=\"SomeThing\" key=\"SomeKey\" value=\"000\"/>"; 10]);
    editor.set_selections(&[cur(10, 10)]);
    for (motion, expected) in [
        (Motion::Left, vec![sel(10, 10, 10, 9)]),
        (Motion::Left, vec![sel(10, 10, 10, 8)]),
        (Motion::Right, vec![sel(10, 10, 10, 9)]),
        (Motion::Up, vec![sel(10, 10, 10, 9), sel(9, 10, 9, 9)]),
        (Motion::Down, vec![sel(10, 10, 10, 9)]),
    ] {
        editor.column_select(motion);
        assert_selections(&editor, &expected);
    }
}

#[test]
fn issue_118062_the_first_column() {
    let mut editor = open(&["hello world"]);
    editor.set_selections(&[cur(1, 2)]);
    editor.column_select(Motion::Left);
    assert_selections(&editor, &[sel(1, 2, 1, 1)]);
}

#[test]
fn to_the_right_until_the_longest_line_ends() {
    let mut editor = open(&REQUIRES);
    editor.set_selections(&[cur(1, 4)]);
    let mut right = |times: usize, ends: &[usize]| {
        for _ in 0..times {
            editor.column_select(Motion::Right);
        }
        while editor.selections().len() < ends.len() {
            editor.column_select(Motion::Down);
        }
        let line = |(index, end): (usize, &usize)| sel(index + 1, 4, index + 1, *end);
        let expected: Vec<Selection> = ends.iter().enumerate().map(line).collect();
        assert_selections(&editor, &expected);
    };
    right(1, &[5]);
    right(0, &[5; 7]);
    right(1, &[6; 7]);
    right(20, &[26; 7]);
    right(2, &[28; 7]);
    right(4, &[28, 28, 32, 32, 32, 32, 32]);
    right(2, &[28, 28, 32, 34, 34, 34, 34]);
    right(1, &[28, 28, 32, 34, 35, 35, 35]);
    right(3, &[28, 28, 32, 34, 37, 37, 35]);
    right(5, &[28, 28, 32, 34, 37, 37, 35]);
    editor.column_select(Motion::Left);
    let ends = [28, 28, 32, 34, 36, 36, 35];
    let expected: Vec<Selection> = (1..=7).map(|n| sel(n, 4, n, ends[n - 1])).collect();
    assert_selections(&editor, &expected);
}

#[test]
fn lines_that_end_before_the_rectangle_get_no_cursor() {
    let mut editor = open(&["long line", "x", "long line"]);
    editor.column_select_to(1, 4, false);
    editor.column_select_to(3, 6, true);
    assert_selections(&editor, &[sel(1, 5, 1, 7), sel(3, 5, 3, 7)]);
}
```

Create `crates/editor/tests/common/mod.rs`:

```rust
//! Helpers for the tests ported from VS Code.
// Every test file uses a part of them.
#![allow(dead_code)]

use buffer::{Eol, Position, Selection, TextBuffer};
use editor::{Editor, EditorOptions};

pub fn open(lines: &[&str]) -> Editor {
    open_with(lines, EditorOptions::default())
}

pub fn open_with(lines: &[&str], options: EditorOptions) -> Editor {
    Editor::new(TextBuffer::new(&lines.join("\n"), Eol::Lf), options)
}

/// A selection from (line, column) to (line, column), where the cursor is.
pub fn sel(line: usize, column: usize, head_line: usize, head_column: usize) -> Selection {
    Selection::new(
        Position::new(line, column),
        Position::new(head_line, head_column),
    )
}

pub fn cur(line: usize, column: usize) -> Selection {
    sel(line, column, line, column)
}

#[track_caller]
pub fn assert_selections(editor: &Editor, expected: &[Selection]) {
    assert_eq!(editor.selections(), expected);
}

#[track_caller]
pub fn assert_lines(editor: &Editor, expected: &[&str]) {
    let text = editor.buffer().text();
    let lines: Vec<&str> = text.split('\n').collect();
    assert_eq!(lines, expected);
}

/// Text with a `|` at every place that matters, as VS Code's word tests write it. Returns the text
/// and the places.
pub fn parse_pipes(marked: &str) -> (String, Vec<Position>) {
    let (mut text, mut places) = (String::new(), Vec::new());
    let mut at = Position::new(1, 1);
    for c in marked.chars() {
        match c {
            '|' => places.push(at),
            '\n' => {
                text.push(c);
                at = Position::new(at.line + 1, 1);
            }
            _ => {
                text.push(c);
                at.column += 1;
            }
        }
    }
    (text, places)
}
```

Create `crates/editor/tests/cursor_moves.rs`:

```rust
//! Moving cursors. Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
//! `src/vs/editor/test/browser/controller/cursor.test.ts`. Columns count chars here, so positions
//! behind an emoji are one lower.

mod common;

use common::{assert_selections, cur, open, sel};
use editor::{Editor, Motion};

const LINE1: &str = "    \tMy First Line\t ";
const LINE2: &str = "\tMy Second Line";
const LINE3: &str = "    Third Line🐶";

fn start() -> Editor {
    open(&[LINE1, LINE2, LINE3, "", "1"])
}

/// The cursor at a place, moved once.
#[track_caller]
fn check(from: buffer::Selection, motion: Motion, select: bool, expected: buffer::Selection) {
    let mut editor = start();
    editor.set_selections(&[from]);
    editor.move_cursors(motion, select);
    assert_selections(&editor, &[expected]);
}

#[test]
fn a_new_editor_has_one_cursor_at_the_start() {
    assert_selections(&start(), &[cur(1, 1)]);
}

#[test]
fn places_outside_the_text_are_clamped() {
    let mut editor = start();
    for (at, expected) in [
        (cur(1, 25), cur(1, 21)),
        (cur(4, 20), cur(4, 1)),
        (cur(5, 20), cur(5, 2)),
        (cur(99, 1), cur(5, 2)),
    ] {
        editor.set_selections(&[at]);
        assert_selections(&editor, &[expected]);
    }
}

#[test]
fn left() {
    check(cur(1, 1), Motion::Left, false, cur(1, 1));
    check(cur(1, 3), Motion::Left, false, cur(1, 2));
    check(cur(3, 16), Motion::Left, false, cur(3, 15));
    check(cur(2, 1), Motion::Left, false, cur(1, 21));
    check(cur(2, 1), Motion::Left, true, sel(2, 1, 1, 21));
    check(sel(1, 3, 2, 4), Motion::Left, false, cur(1, 3));
}

#[test]
fn right() {
    check(cur(5, 2), Motion::Right, false, cur(5, 2));
    check(cur(1, 3), Motion::Right, false, cur(1, 4));
    check(cur(3, 15), Motion::Right, false, cur(3, 16));
    check(cur(1, 21), Motion::Right, false, cur(2, 1));
    check(cur(1, 21), Motion::Right, true, sel(1, 21, 2, 1));
    check(sel(2, 4, 1, 3), Motion::Right, false, cur(2, 4));
}

/// Makes the same motion again and again, and compares the cursor after each.
#[track_caller]
fn steps(editor: &mut Editor, motion: Motion, select: bool, expected: &[buffer::Selection]) {
    for expected in expected {
        editor.move_cursors(motion, select);
        assert_selections(editor, &[*expected]);
    }
}

#[test]
fn down() {
    let down = [cur(2, 1), cur(3, 1), cur(4, 1), cur(5, 1), cur(5, 2)];
    steps(&mut start(), Motion::Down, false, &down);
    let select = [(2, 1), (3, 1), (4, 1), (5, 1), (5, 2)].map(|(l, c)| sel(1, 1, l, c));
    steps(&mut start(), Motion::Down, true, &select);
}

#[test]
fn up_and_down_keep_the_visible_column() {
    let mut editor = start();
    editor.set_selections(&[cur(1, 5)]);
    let down = [cur(2, 2), cur(3, 5), cur(4, 1), cur(5, 2)];
    steps(&mut editor, Motion::Down, false, &down);
    let up = [cur(4, 1), cur(3, 5), cur(2, 2), cur(1, 5)];
    steps(&mut editor, Motion::Up, false, &up);
}

#[test]
fn up_with_a_selection() {
    let mut editor = start();
    editor.set_selections(&[cur(3, 5)]);
    let up = [sel(3, 5, 2, 2), sel(3, 5, 1, 5)];
    steps(&mut editor, Motion::Up, true, &up);
}

#[test]
fn down_and_up_from_the_end_of_a_long_line() {
    let mut editor = start();
    steps(
        &mut editor,
        Motion::LineEnd,
        false,
        &[cur(1, 21), cur(1, 21)],
    );
    let down = [cur(2, 16), cur(3, 16), cur(4, 1), cur(5, 2)];
    steps(&mut editor, Motion::Down, false, &down);
    let up = [cur(4, 1), cur(3, 16), cur(2, 16), cur(1, 21)];
    steps(&mut editor, Motion::Up, false, &up);
}

#[test]
fn issue_44465_up_on_the_first_line_keeps_the_column_once() {
    let mut editor = start();
    editor.set_selections(&[cur(1, 5)]);
    steps(&mut editor, Motion::Up, false, &[cur(1, 1)]);
    steps(&mut editor, Motion::Down, false, &[cur(2, 2)]);
    steps(
        &mut editor,
        Motion::Up,
        false,
        &[cur(1, 5), cur(1, 1), cur(1, 1)],
    );
    steps(&mut editor, Motion::Down, false, &[cur(2, 1)]);
}

#[test]
fn line_start_goes_to_the_text_and_then_to_column_1() {
    let mut editor = start();
    let toggles = [cur(1, 6), cur(1, 1), cur(1, 6)];
    steps(&mut editor, Motion::LineStart, false, &toggles);
    check(cur(1, 8), Motion::LineStart, false, cur(1, 6));
    check(cur(1, 2), Motion::LineStart, false, cur(1, 6));
    check(cur(1, 8), Motion::LineStart, true, sel(1, 8, 1, 6));
}

#[test]
fn line_start_goes_by_the_line_of_the_cursor() {
    check(sel(1, 8, 3, 9), Motion::LineStart, false, cur(3, 5));
    check(sel(3, 9, 1, 8), Motion::LineStart, false, cur(1, 6));
    check(sel(3, 2, 3, 9), Motion::LineStart, false, cur(3, 5));
    check(sel(3, 9, 3, 2), Motion::LineStart, false, cur(3, 5));
    // Issue #17011.
    check(sel(1, 8, 3, 9), Motion::LineStart, true, sel(1, 8, 3, 5));
}

#[test]
fn line_end() {
    check(cur(1, 6), Motion::LineEnd, false, cur(1, 21));
    check(cur(1, 20), Motion::LineEnd, false, cur(1, 21));
    check(cur(1, 6), Motion::LineEnd, true, sel(1, 6, 1, 21));
    check(sel(1, 1, 3, 9), Motion::LineEnd, false, cur(3, 16));
    check(sel(3, 9, 1, 1), Motion::LineEnd, false, cur(1, 21));
    check(sel(3, 1, 3, 9), Motion::LineEnd, false, cur(3, 16));
    check(sel(3, 9, 3, 1), Motion::LineEnd, false, cur(3, 16));
}

#[test]
fn top_and_bottom() {
    check(cur(3, 3), Motion::Top, false, cur(1, 1));
    check(cur(3, 3), Motion::Top, true, sel(3, 3, 1, 1));
    check(cur(3, 3), Motion::Bottom, false, cur(5, 2));
    check(cur(3, 3), Motion::Bottom, true, sel(3, 3, 5, 2));
}

#[test]
fn a_page_is_the_view_less_two_lines() {
    let lines: Vec<String> = (1..=100).map(|n| format!("line {n}")).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut editor = open(&lines);
    editor.set_view_lines(25);
    steps(
        &mut editor,
        Motion::PageDown,
        false,
        &[cur(24, 1), cur(47, 1)],
    );
    steps(&mut editor, Motion::PageUp, true, &[sel(47, 1, 24, 1)]);
}

#[test]
fn select_all_and_cancel() {
    let mut editor = start();
    editor.select_all();
    assert_selections(&editor, &[sel(1, 1, 5, 2)]);
    editor.cancel();
    assert_selections(&editor, &[cur(5, 2)]);
    editor.set_selections(&[sel(2, 1, 2, 3), cur(1, 1)]);
    editor.cancel();
    assert_selections(&editor, &[sel(2, 1, 2, 3)]);
}

#[test]
fn expand_line_selection() {
    let mut editor = start();
    editor.set_selections(&[cur(3, 4)]);
    for expected in [sel(3, 1, 4, 1), sel(3, 1, 5, 1), sel(3, 1, 5, 2)] {
        editor.expand_line_selection();
        assert_selections(&editor, &[expected]);
    }
}

#[test]
fn a_grapheme_is_one_step() {
    let mut editor = open(&[
        "abcabc",
        "a\u{303}a\u{303}a\u{303}a\u{303}a\u{303}a\u{303}",
        "辻\u{e0100}辻\u{e0100}辻\u{e0100}",
        "\u{baa}\u{bc1}",
    ]);
    for line in [2, 3, 4] {
        editor.set_selections(&[cur(line, 1)]);
        steps(&mut editor, Motion::Right, false, &[cur(line, 3)]);
        steps(&mut editor, Motion::Left, false, &[cur(line, 1)]);
    }
    editor.set_selections(&[cur(1, 3)]);
    steps(&mut editor, Motion::Down, false, &[cur(2, 5), cur(3, 3)]);
    steps(&mut editor, Motion::Up, false, &[cur(2, 5), cur(1, 3)]);
}

#[test]
fn issue_22717_wide_characters() {
    let mut editor = open(&["一二三四五六七八九十", "12345678901234567890"]);
    editor.set_selections(&[cur(1, 5)]);
    steps(&mut editor, Motion::Down, false, &[cur(2, 9)]);
    steps(&mut editor, Motion::Right, false, &[cur(2, 10), cur(2, 11)]);
    steps(&mut editor, Motion::Up, false, &[cur(1, 6)]);
}

#[test]
fn issue_105730_every_cursor_moves_the_same_way() {
    let mut editor = open(&["asdfghjkl, asdfghjkl, asdfghjkl, "]);
    let selected = [sel(1, 10, 1, 12), sel(1, 21, 1, 23), sel(1, 32, 1, 34)];
    editor.set_selections(&selected);
    editor.move_cursors(Motion::Left, false);
    assert_selections(&editor, &[cur(1, 10), cur(1, 21), cur(1, 32)]);
    editor.set_selections(&selected);
    editor.move_cursors(Motion::Left, true);
    let shorter = [sel(1, 10, 1, 11), sel(1, 21, 1, 22), sel(1, 32, 1, 33)];
    assert_selections(&editor, &shorter);
}

#[test]
fn cursor_undo_goes_back_through_the_cursors() {
    let mut editor = start();
    editor.move_cursors(Motion::Right, false);
    editor.move_cursors(Motion::Down, true);
    editor.cursor_undo();
    assert_selections(&editor, &[cur(1, 2)]);
    editor.cursor_undo();
    assert_selections(&editor, &[cur(1, 1)]);
    editor.cursor_undo();
    assert_selections(&editor, &[cur(1, 1)]);
}
```

- [ ] **Step 3: Run them, confirm they fail**

Run: `cargo test -p editor`
Expect: compile errors, starting with `file not found for module` for `column_select`, `editor` and `motion`. Cargo adds the two dependencies to `Cargo.lock`.

- [ ] **Step 4: Implement**

Create `crates/editor/src/column_select.rs`:

```rust
//! Selecting a rectangle, with a cursor on every line. Follows VS Code 1.150.0's
//! `src/vs/editor/common/cursor/cursorColumnSelection.ts`.

use buffer::{Position, Selection};

use crate::columns::{column_at_visible, visible_column};
use crate::cursor::Cursor;
use crate::{Editor, Motion};

/// The corners of the rectangle, as a line and a visible column. They can lie outside the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ColumnSelect {
    from: (usize, usize),
    to: (usize, usize),
}

impl Editor {
    /// `cursorColumnSelectLeft` and the like: moves the second corner of the rectangle. Only the
    /// motions by character, line and page exist.
    pub fn column_select(&mut self, motion: Motion) {
        let ColumnSelect { from, to } = self.column_select_corners();
        let last = self.buffer().line_count();
        let (line, visible) = to;
        let to = match motion {
            Motion::Left => (line, visible.saturating_sub(1)),
            Motion::Right => {
                let widest = (from.0.min(line)..=from.0.max(line))
                    .map(|line| self.visible_column(line, usize::MAX))
                    .max();
                (
                    line,
                    if Some(visible) < widest {
                        visible + 1
                    } else {
                        visible
                    },
                )
            }
            Motion::Up => (line.saturating_sub(1).max(1), visible),
            Motion::PageUp => (line.saturating_sub(self.page_lines).max(1), visible),
            Motion::Down => ((line + 1).min(last), visible),
            Motion::PageDown => ((line + self.page_lines).min(last), visible),
            _ => return,
        };
        self.select_rectangle(from, to);
    }

    /// `columnSelect`: selects from the first corner to a place under the mouse. Without `extend`
    /// the place becomes the first corner too.
    pub fn column_select_to(&mut self, line: usize, visible: usize, extend: bool) {
        let to = (line.clamp(1, self.buffer().line_count()), visible);
        let from = if extend {
            self.column_select_corners().from
        } else {
            to
        };
        self.select_rectangle(from, to);
    }

    /// The rectangle so far. Before there is one, both corners follow from the primary cursor.
    fn column_select_corners(&self) -> ColumnSelect {
        self.column_select.unwrap_or_else(|| {
            let Selection { anchor, head } = self.primary();
            ColumnSelect {
                from: (anchor.line, self.visible_column(anchor.line, anchor.column)),
                to: (head.line, self.visible_column(head.line, head.column)),
            }
        })
    }

    fn visible_column(&self, line: usize, column: usize) -> usize {
        visible_column(&self.buffer().line(line), column, self.tab_size())
    }

    fn select_rectangle(&mut self, from: (usize, usize), to: (usize, usize)) {
        let (buffer, tab_size) = (self.buffer(), self.tab_size());
        let lines: Vec<usize> = if from.0 <= to.0 {
            (from.0..=to.0).collect()
        } else {
            (to.0..=from.0).rev().collect()
        };
        let (left, right) = (from.1.min(to.1), from.1.max(to.1));
        let select = |line: usize| {
            let text = buffer.line(line);
            let ends = [from.1, to.1].map(|visible| column_at_visible(&text, visible, tab_size));
            // A line that ends before the rectangle starts gets no cursor.
            let reached = ends.map(|column| visible_column(&text, column, tab_size));
            let outside = left != right
                && (reached[0].min(reached[1]) > right || reached[0].max(reached[1]) < left);
            let [anchor, head] = ends.map(|column| Position::new(line, column));
            (!outside).then(|| Cursor::from_selection(Selection::new(anchor, head)))
        };
        let mut cursors: Vec<Cursor> = lines.iter().filter_map(|line| select(*line)).collect();
        if cursors.is_empty() {
            // All lines end before the rectangle.
            let end =
                |line: &usize| Cursor::at(Position::new(*line, buffer.line_max_column(*line)));
            cursors = lines.iter().map(end).collect();
        }
        self.move_cursors_to(cursors);
        self.column_select = Some(ColumnSelect { from, to });
    }
}
```

Start of `crates/editor/src/columns.rs`, above its tests:

```rust
//! Columns of a line. A column counts chars and starts at 1. A visible column is how many cells
//! lie before a place when tabs and wide characters are drawn, and starts at 0. Follows VS Code
//! 1.150.0's `src/vs/editor/common/core/cursorColumns.ts` and the grapheme functions of
//! `src/vs/base/common/strings.ts`.

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

/// The byte offset of a column. Past the end of the line it is the end.
pub(crate) fn byte_at(line: &str, column: usize) -> usize {
    let index = column.saturating_sub(1);
    if line.is_ascii() {
        return index.min(line.len());
    }
    line.char_indices()
        .nth(index)
        .map_or(line.len(), |(byte, _)| byte)
}

/// The column of a byte offset that lies between two chars.
pub(crate) fn column_at(line: &str, byte: usize) -> usize {
    line[..byte].chars().count() + 1
}

/// The column after the grapheme (what a reader sees as one character) at `column`.
pub(crate) fn next_grapheme(line: &str, column: usize) -> usize {
    let mut cursor = GraphemeCursor::new(byte_at(line, column), line.len(), true);
    // Only fails when the text comes in parts, and here the whole line is there.
    let byte = cursor.next_boundary(line, 0).ok().flatten();
    column_at(line, byte.unwrap_or(line.len()))
}

/// The column before the grapheme that ends at `column`.
pub(crate) fn previous_grapheme(line: &str, column: usize) -> usize {
    let mut cursor = GraphemeCursor::new(byte_at(line, column), line.len(), true);
    let byte = cursor.prev_boundary(line, 0).ok().flatten();
    column_at(line, byte.unwrap_or(0))
}

/// VS Code's `isEmojiImprecise`.
fn is_emoji(c: char) -> bool {
    matches!(c,
        '\u{1f1e6}'..='\u{1f1ff}'
        | '\u{231a}' | '\u{231b}' | '\u{23f0}' | '\u{23f3}'
        | '\u{2600}'..='\u{27bf}'
        | '\u{2b50}' | '\u{2b55}'
        | '\u{1f300}'..='\u{1f64f}'
        | '\u{1f680}'..='\u{1f6fc}'
        | '\u{1f7e0}'..='\u{1f7f0}'
        | '\u{1f900}'..='\u{1f9ff}'
        | '\u{1fa70}'..='\u{1faf6}')
}

/// VS Code's `isFullWidthCharacter`.
pub(crate) fn is_full_width(c: char) -> bool {
    matches!(
        c,
        '\u{2e80}'..='\u{d7af}'
            | '\u{f900}'..='\u{faff}'
            | '\u{ff01}'..='\u{ff5e}'
            | '\u{ffe0}'..='\u{ffe6}'
    )
}

/// The next tab stop after a visible column.
pub(crate) fn next_stop(visible: usize, size: usize) -> usize {
    visible + size - visible % size
}

fn after_grapheme(grapheme: &str, visible: usize, tab_size: usize) -> usize {
    match grapheme.chars().next() {
        Some('\t') => next_stop(visible, tab_size),
        Some(c) if is_full_width(c) || is_emoji(c) => visible + 2,
        _ => visible + 1,
    }
}

/// The visible column of a column.
pub(crate) fn visible_column(line: &str, column: usize, tab_size: usize) -> usize {
    line[..byte_at(line, column)]
        .graphemes(true)
        .fold(0, |visible, grapheme| {
            after_grapheme(grapheme, visible, tab_size)
        })
}

/// The column nearest to a visible column.
pub(crate) fn column_at_visible(line: &str, visible: usize, tab_size: usize) -> usize {
    if visible == 0 {
        return 1;
    }
    let (mut before_visible, mut before) = (0, 1);
    for grapheme in line.graphemes(true) {
        let after_visible = after_grapheme(grapheme, before_visible, tab_size);
        let after = before + grapheme.chars().count();
        if after_visible >= visible {
            let nearer_after = after_visible - visible < visible - before_visible;
            return if nearer_after { after } else { before };
        }
        (before_visible, before) = (after_visible, after);
    }
    before
}
```

Start of `crates/editor/src/cursor.rs`, above its tests:

```rust
//! One cursor. Follows `SingleCursorState` in VS Code 1.150.0's
//! `src/vs/editor/common/cursorCommon.ts`. VS Code keeps two states per cursor, in the text and in
//! wrapped lines; without word wrap (P12) they are the same.

use buffer::{Position, Range, Selection};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cursor {
    /// What was selected first: empty, or the word or line that was clicked. It stays selected
    /// while the selection grows to either side.
    pub(crate) start: Range,
    /// Where the cursor is.
    pub(crate) head: Position,
    /// How far, in visible columns, the cursor would be to the right (or, when negative, the left)
    /// if its line allowed it. Up and down go back there.
    pub(crate) leftover: isize,
    /// The same for `start`, when a cursor is added above or below.
    pub(crate) start_leftover: isize,
}

impl Cursor {
    pub(crate) fn at(position: Position) -> Self {
        Self::from_selection(Selection::cursor(position))
    }

    pub(crate) fn from_selection(selection: Selection) -> Self {
        Self {
            start: Range::between(selection.anchor, selection.anchor),
            head: selection.head,
            leftover: 0,
            start_leftover: 0,
        }
    }

    pub(crate) fn selection(&self) -> Selection {
        let forward = self.start.is_empty() || self.head > self.start.start;
        let anchor = if forward {
            self.start.start
        } else {
            self.start.end
        };
        Selection::new(anchor, self.head)
    }

    /// False only for a plain cursor. A clicked empty line counts as a selection, as in VS Code.
    pub(crate) fn has_selection(&self) -> bool {
        !self.selection().range().is_empty() || !self.start.is_empty()
    }

    /// The cursor at `head`: with `select` the selection reaches there, without it is gone.
    pub(crate) fn moved(self, select: bool, head: Position, leftover: isize) -> Self {
        if select {
            return Self {
                head,
                leftover,
                ..self
            };
        }
        Self {
            leftover,
            start_leftover: leftover,
            ..Self::at(head)
        }
    }
}
```

Start of `crates/editor/src/cursors.rs`, above its tests:

```rust
//! All cursors of an editor. Follows VS Code 1.150.0's
//! `src/vs/editor/common/cursor/cursorCollection.ts`.

use buffer::{Position, Selection};

use crate::cursor::Cursor;

/// `editor.multiCursorLimit`.
const MAX_CURSORS: usize = 10_000;

/// One or more cursors. The first is the primary one: it stays when the others go.
#[derive(Debug, Clone)]
pub(crate) struct Cursors {
    list: Vec<Cursor>,
    /// Place in `list` of the cursor that was added last. Dragging with Alt moves this one.
    last_added: usize,
}

impl Cursors {
    pub(crate) fn new() -> Self {
        Self {
            list: vec![Cursor::at(Position::new(1, 1))],
            last_added: 0,
        }
    }

    pub(crate) fn primary(&self) -> Cursor {
        self.list[0]
    }

    pub(crate) fn all(&self) -> &[Cursor] {
        &self.list
    }

    pub(crate) fn selections(&self) -> Vec<Selection> {
        self.list.iter().map(Cursor::selection).collect()
    }

    /// Replaces all cursors, and merges the ones that overlap. Does nothing for an empty list.
    pub(crate) fn set(&mut self, mut list: Vec<Cursor>) {
        if list.is_empty() {
            return;
        }
        list.truncate(MAX_CURSORS);
        if list.len() > self.list.len() {
            self.last_added = list.len() - 1;
        }
        self.last_added = self.last_added.min(list.len() - 1);
        self.list = list;
        self.merge_overlapping();
    }

    /// Merges cursors that overlap, or that touch when one of them has no selection. The one
    /// that comes first in the list keeps its place in it.
    fn merge_overlapping(&mut self) {
        if self.list.len() == 1 {
            return;
        }
        let start = |cursor: &Cursor| {
            let range = cursor.selection().range();
            (range.start, range.end)
        };
        let mut order: Vec<usize> = (0..self.list.len()).collect();
        order.sort_by_key(|index| start(&self.list[*index]));

        let mut gone = vec![false; self.list.len()];
        let mut current = order[0];
        for next in order.into_iter().skip(1) {
            let (a, b) = (self.list[current].selection(), self.list[next].selection());
            let (first, second) = (a.range(), b.range());
            let overlap = if first.is_empty() || second.is_empty() {
                second.start <= first.end
            } else {
                second.start < first.end
            };
            if !overlap {
                current = next;
                continue;
            }
            let (winner, loser) = (current.min(next), current.max(next));
            if a != b {
                // The cursor the user is dragging decides the direction.
                let decides = if loser == self.last_added {
                    self.last_added = winner;
                    loser
                } else {
                    winner
                };
                let decides = self.list[decides].selection();
                let (from, to) = (first.start, first.end.max(second.end));
                let merged = if decides.anchor <= decides.head {
                    Selection::new(from, to)
                } else {
                    Selection::new(to, from)
                };
                self.list[winner] = Cursor::from_selection(merged);
            }
            gone[loser] = true;
            current = winner;
        }

        let gone_before = gone[..self.last_added].iter().filter(|gone| **gone).count();
        let last_gone = usize::from(gone[self.last_added]);
        self.last_added = self.last_added.saturating_sub(gone_before + last_gone);
        let mut gone = gone.into_iter();
        self.list.retain(|_| gone.next() != Some(true));
    }
}
```

Create `crates/editor/src/editor.rs`:

```rust
//! A text with cursors. Follows VS Code 1.150.0's `src/vs/editor/common/cursor/cursor.ts` and
//! `src/vs/editor/contrib/cursorUndo/browser/cursorUndo.ts`. The other modules add the commands.

use buffer::{Position, Selection, TextBuffer, TextModel};

use crate::EditorOptions;
use crate::column_select::ColumnSelect;
use crate::cursor::Cursor;
use crate::cursors::Cursors;

/// How many cursor positions [`Editor::cursor_undo`] remembers.
const CURSOR_UNDO_LIMIT: usize = 50;

/// A text, its cursors and its undo history, with VS Code's commands as methods.
#[derive(Debug)]
pub struct Editor {
    pub(crate) model: TextModel,
    pub(crate) cursors: Cursors,
    options: EditorOptions,
    /// Lines that Page Up and Page Down move.
    pub(crate) page_lines: usize,
    /// The rectangle being selected, until the cursors change in another way.
    pub(crate) column_select: Option<ColumnSelect>,
    /// Earlier cursors, the latest last. Empty after an edit.
    cursor_history: Vec<Vec<Cursor>>,
}

impl Editor {
    pub fn new(buffer: TextBuffer, options: EditorOptions) -> Self {
        Self {
            model: TextModel::new(buffer),
            cursors: Cursors::new(),
            options,
            page_lines: 1,
            column_select: None,
            cursor_history: Vec::new(),
        }
    }

    pub fn buffer(&self) -> &TextBuffer {
        self.model.buffer()
    }

    pub fn options(&self) -> &EditorOptions {
        &self.options
    }

    /// Goes up with every change of the text.
    pub fn version(&self) -> u64 {
        self.model.version()
    }

    /// At least 1. A visible column can not be divided into stops of 0.
    pub(crate) fn tab_size(&self) -> usize {
        self.options.tab_size.max(1)
    }

    /// Sets how many lines fit in the view. Page Up and Page Down move two fewer.
    pub fn set_view_lines(&mut self, lines: usize) {
        self.page_lines = lines.saturating_sub(2).max(1);
    }

    /// What is selected, per cursor. The first is the primary cursor.
    pub fn selections(&self) -> Vec<Selection> {
        self.cursors.selections()
    }

    pub fn primary(&self) -> Selection {
        self.cursors.primary().selection()
    }

    /// Replaces all cursors. The first becomes the primary one.
    pub fn set_selections(&mut self, selections: &[Selection]) {
        let buffer = self.model.buffer();
        let cursors = selections
            .iter()
            .map(|selection| {
                Cursor::from_selection(Selection::new(
                    buffer.clamp_position(selection.anchor),
                    buffer.clamp_position(selection.head),
                ))
            })
            .collect();
        self.set_cursors(cursors);
    }

    /// Replaces the cursors without changing the text.
    pub(crate) fn set_cursors(&mut self, cursors: Vec<Cursor>) {
        let before = self.cursors.all().to_vec();
        self.cursors.set(cursors);
        self.column_select = None;
        if self.cursors.all() != before {
            if self.cursor_history.len() == CURSOR_UNDO_LIMIT {
                self.cursor_history.remove(0);
            }
            self.cursor_history.push(before);
        }
    }

    /// Replaces the cursors for a command: edits before and after it are undone separately.
    pub(crate) fn move_cursors_to(&mut self, cursors: Vec<Cursor>) {
        self.model.push_undo_stop();
        self.set_cursors(cursors);
    }

    /// `cursorUndo`: puts the cursors back where they were, as long as the text is the same.
    pub fn cursor_undo(&mut self) {
        if let Some(cursors) = self.cursor_history.pop() {
            self.cursors.set(cursors);
            self.column_select = None;
        }
    }

    /// `removeSecondaryCursors`, or `cancelSelection` when there is one cursor.
    pub fn cancel(&mut self) {
        let primary = self.cursors.primary();
        if self.cursors.all().len() > 1 {
            self.move_cursors_to(vec![primary]);
        } else if primary.has_selection() {
            self.move_cursors_to(vec![Cursor::at(primary.head)]);
        }
    }

    /// `editor.action.selectAll`.
    pub fn select_all(&mut self) {
        let buffer = self.model.buffer();
        let last = buffer.line_count();
        let end = Position::new(last, buffer.line_max_column(last));
        let all = Selection::new(Position::new(1, 1), end);
        self.move_cursors_to(vec![Cursor::from_selection(all)]);
    }

    /// `expandLineSelection`: selects whole lines, and one more line every time.
    pub fn expand_line_selection(&mut self) {
        let buffer = self.model.buffer();
        let cursors = self
            .cursors
            .all()
            .iter()
            .map(|cursor| {
                let range = cursor.selection().range();
                let start = Position::new(range.start.line, 1);
                let end = line_end_or_next(buffer, range.end.line);
                Cursor::from_selection(Selection::new(start, end))
            })
            .collect();
        self.move_cursors_to(cursors);
    }
}

/// The start of the next line, or the end of the last line.
pub(crate) fn line_end_or_next(buffer: &TextBuffer, line: usize) -> Position {
    if line < buffer.line_count() {
        Position::new(line + 1, 1)
    } else {
        Position::new(line, buffer.line_max_column(line))
    }
}
```

Create `crates/editor/src/motion.rs`:

```rust
//! Moving cursors. Follows VS Code 1.150.0's
//! `src/vs/editor/common/cursor/{cursorMoveOperations,cursorMoveCommands}.ts`.

use buffer::{Position, TextBuffer};

use crate::Editor;
use crate::columns::{column_at_visible, next_grapheme, previous_grapheme, visible_column};
use crate::cursor::Cursor;

/// Where the cursors go. The VS Code command is in the comment; with `select` it is that name plus
/// `Select`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// `cursorLeft`
    Left,
    /// `cursorRight`
    Right,
    /// `cursorUp`
    Up,
    /// `cursorDown`
    Down,
    /// `cursorPageUp`
    PageUp,
    /// `cursorPageDown`
    PageDown,
    /// `cursorHome`: the first character that is not whitespace, or column 1 from there.
    LineStart,
    /// `cursorEnd`
    LineEnd,
    /// `cursorTop`
    Top,
    /// `cursorBottom`
    Bottom,
}

impl Editor {
    /// Moves every cursor. With `select` the selections reach to the new place.
    pub fn move_cursors(&mut self, motion: Motion, select: bool) {
        let all = self.cursors.all();
        let cursors = all
            .iter()
            .map(|cursor| self.moved(*cursor, motion, select))
            .collect();
        self.move_cursors_to(cursors);
    }

    fn moved(&self, cursor: Cursor, motion: Motion, select: bool) -> Cursor {
        let buffer = self.buffer();
        // Without `select`, a selection first collapses to the side the cursor moves to.
        let collapse = cursor.has_selection() && !select;
        let range = cursor.selection().range();
        let head = cursor.head;
        let vertical_move = |down: bool, count: usize| {
            let from = match (collapse, down) {
                (false, _) => head,
                (true, false) => range.start,
                (true, true) => range.end,
            };
            let (to, leftover) = vertical(
                buffer,
                self.tab_size(),
                from,
                cursor.leftover,
                down,
                count,
                true,
            );
            cursor.moved(select, to, leftover)
        };
        let to = match motion {
            Motion::Left if collapse => range.start,
            Motion::Left => left(buffer, head),
            Motion::Right if collapse => range.end,
            Motion::Right => right(buffer, head),
            Motion::Up => return vertical_move(false, 1),
            Motion::Down => return vertical_move(true, 1),
            Motion::PageUp => return vertical_move(false, self.page_lines),
            Motion::PageDown => return vertical_move(true, self.page_lines),
            Motion::LineStart => {
                let text_start = buffer.first_non_whitespace_column(head.line).unwrap_or(1);
                let column = if head.column == text_start {
                    1
                } else {
                    text_start
                };
                Position::new(head.line, column)
            }
            Motion::LineEnd => Position::new(head.line, buffer.line_max_column(head.line)),
            Motion::Top => Position::new(1, 1),
            Motion::Bottom => {
                let last = buffer.line_count();
                Position::new(last, buffer.line_max_column(last))
            }
        };
        cursor.moved(select, to, 0)
    }
}

/// One grapheme back, or the end of the line above.
pub(crate) fn left(buffer: &TextBuffer, at: Position) -> Position {
    if at.column > 1 {
        Position::new(at.line, previous_grapheme(&buffer.line(at.line), at.column))
    } else if at.line > 1 {
        Position::new(at.line - 1, buffer.line_max_column(at.line - 1))
    } else {
        at
    }
}

/// One grapheme on, or the start of the line below.
pub(crate) fn right(buffer: &TextBuffer, at: Position) -> Position {
    if at.column < buffer.line_max_column(at.line) {
        Position::new(at.line, next_grapheme(&buffer.line(at.line), at.column))
    } else if at.line < buffer.line_count() {
        Position::new(at.line + 1, 1)
    } else {
        at
    }
}

/// `count` lines up or down in the same visible column, and how far that column was missed. Past
/// the first or last line it is the start or end of the text with `to_edge`, else the same column.
pub(crate) fn vertical(
    buffer: &TextBuffer,
    tab_size: usize,
    from: Position,
    leftover: isize,
    down: bool,
    count: usize,
    to_edge: bool,
) -> (Position, isize) {
    let visible = |at: Position| visible_column(&buffer.line(at.line), at.column, tab_size);
    let wanted = visible(from).saturating_add_signed(leftover);
    let last = buffer.line_count();
    let edge = if down {
        Position::new(last, buffer.line_max_column(last))
    } else {
        Position::new(1, 1)
    };

    let fits = if down {
        from.line + count <= last
    } else {
        from.line > count
    };
    let to = if fits {
        let line = if down {
            from.line + count
        } else {
            from.line - count
        };
        let column = column_at_visible(&buffer.line(line), wanted, tab_size);
        Position::new(line, column)
    } else if to_edge {
        edge
    } else {
        Position::new(
            edge.line,
            from.column.min(buffer.line_max_column(edge.line)),
        )
    };
    if from == edge {
        return (to, 0);
    }
    (to, wanted as isize - visible(to) as isize)
}
```

Change `crates/editor/src/options.rs`:

```diff
--- a/crates/editor/src/options.rs
+++ b/crates/editor/src/options.rs
@@ -13,6 +13,19 @@ pub struct EditorOptions {
     /// `editor.lineNumbers`: on or off. Relative and interval need a cursor (P08).
     pub line_numbers: bool,
     pub tab_size: usize,
+    /// `editor.insertSpaces`: indent with spaces.
+    pub insert_spaces: bool,
+    /// `editor.useTabStops`: Backspace and Shift+Tab remove whitespace up to a tab stop.
+    pub use_tab_stops: bool,
+    /// `editor.trimAutoWhitespace`: remove indentation that Enter or Tab added when the cursor
+    /// leaves it unused.
+    pub trim_auto_whitespace: bool,
+    /// `editor.wordSeparators`.
+    pub word_separators: String,
+    /// `editor.emptySelectionClipboard`: copy the whole line when nothing is selected.
+    pub empty_selection_clipboard: bool,
+    /// `editor.multiCursorPaste` is `spread`: one line per cursor when the numbers match.
+    pub spread_paste: bool,
     pub scroll_beyond_last_line: bool,
 }
 
@@ -22,6 +35,12 @@ impl Default for EditorOptions {
             font: FontOptions::default(),
             line_numbers: true,
             tab_size: 4,
+            insert_spaces: true,
+            use_tab_stops: true,
+            trim_auto_whitespace: true,
+            word_separators: r#"`~!@#$%^&*()-=+[{]}\|;:'",.<>/?"#.into(),
+            empty_selection_clipboard: true,
+            spread_paste: true,
             scroll_beyond_last_line: true,
         }
     }
```

- [ ] **Step 5: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy -p editor --all-targets -- -D warnings`, `cargo test -p editor`, `cargo deny check bans licenses sources`
Expect: 27 unit tests, 7 in `column_select` and 20 in `cursor_moves` pass. No warnings.

- [ ] **Step 6: Commit**

```powershell
git add Cargo.lock crates/editor
git commit -m "feat(editor): move one or more cursors and select text as VS Code does"
```

---

### Task 2: Typing, deleting, undo and indentation

**Files:**
- Create: `crates/editor/src/edit.rs`, `typing.rs`, `indent.rs`
- Modify: `crates/editor/src/columns.rs`, `editor.rs`, `lib.rs`
- Test: `crates/editor/tests/typing.rs`, `tests/undo_stops.rs`, `tests/indent.rs`, and unit tests in `columns.rs`

**Interfaces:**
- Consumes: from Task 1 `Editor`, `Cursor`, `Cursors`, `EditorOptions`, `columns::*`, `motion::{left, right}`, `common::*`. From `buffer`: `Edit`, `Eol`, and `TextModel`'s edit, undo and redo.
- Produces, on `Editor`:
  - `type_text(&str)`, where `"\n"` is Enter
  - `compose(&str, replace: (usize, usize), back: usize)`: text of an input method. `replace` counts columns before and after the cursor, `back` is how far the cursor stays from the end
  - `delete_left()`, `delete_right()`, `tab()`, `outdent()`, `undo()`, `redo()`
  - `edit(&[Edit])` for edits that do not come from the cursors, and `set_eol(Eol)`
- Produces, inside the crate:
  - `EditKind`, `After`, `Change { edits, after, auto_whitespace }` with `Change::none()` and `Change::replace(Range, text)`
  - `Editor::execute(EditKind, (stop_before, stop_after), Vec<Change>)`: one `Change` per cursor, as one undo step
  - `columns::{after_delete_left, previous_stop}`, `indent::is_blank(char)`

- [ ] **Step 1: Write the failing tests**

Change `crates/editor/src/columns.rs`:

```diff
--- a/crates/editor/src/columns.rs
+++ b/crates/editor/src/columns.rs
@@ -147,4 +176,17 @@ mod tests {
             [4, 4, 8]
         );
     }
+    #[test]
+    fn the_tab_stop_before() {
+        let previous = [0, 1, 4, 5].map(|visible| previous_stop(visible, 4));
+        assert_eq!(previous, [0, 0, 0, 4]);
+    }
+
+    #[test]
+    fn backspace_takes_a_code_point_or_an_emoji() {
+        assert_eq!(after_delete_left("a\u{303}", 3), 2, "only the tilde");
+        assert_eq!(after_delete_left("a👶🏾", 4), 2, "with its skin tone");
+        assert_eq!(after_delete_left("👨\u{200d}👩", 4), 2, "one person");
+        assert_eq!(after_delete_left("x", 1), 1);
+    }
 }
```

Change `crates/editor/src/lib.rs`:

```diff
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -6,12 +6,15 @@ mod columns;
 mod cursor;
 mod cursors;
 mod display;
+mod edit;
 mod editor;
+mod indent;
 mod layout;
 mod motion;
 mod options;
 mod scroll;
 mod scrollbar;
+mod typing;
 
 pub use display::{MAX_LINE_CHARS, display_text};
 pub use editor::Editor;
```

Create `crates/editor/tests/indent.rs`:

```rust
//! Enter, Tab, Shift+Tab and Backspace in indentation. Ported from VS Code 1.150.0 (MIT,
//! Copyright (c) Microsoft Corporation):
//! `src/vs/editor/test/browser/controller/cursor.test.ts`.

mod common;

use common::{assert_lines, assert_selections, cur, open, open_with, sel};
use editor::{Editor, EditorOptions, Motion};

fn with_tabs() -> EditorOptions {
    EditorOptions {
        insert_spaces: false,
        ..EditorOptions::default()
    }
}

/// Puts the cursor at a place and runs a command.
fn at(editor: &mut Editor, line: usize, column: usize, command: fn(&mut Editor)) {
    editor.set_selections(&[cur(line, column)]);
    command(editor);
}

fn enter(editor: &mut Editor) {
    editor.type_text("\n");
}

#[test]
fn enter_keeps_the_indentation_in_spaces_or_tabs() {
    let mut editor = open(&["    \tMy First Line\t ", "1"]);
    at(&mut editor, 1, 21, enter);
    assert_lines(&editor, &["    \tMy First Line\t ", "        ", "1"]);
    // Issue #148256.
    let mut editor = open(&["  \t"]);
    at(&mut editor, 1, 4, enter);
    assert_lines(&editor, &["  \t", "    "]);
    let mut editor = open_with(&["  \t"], with_tabs());
    at(&mut editor, 1, 4, enter);
    assert_lines(&editor, &["  \t", "\t"]);
}

#[test]
fn tab_goes_to_the_next_tab_stop() {
    for (column, expected) in [
        (1, "             My Second Line123"),
        (2, "M            y Second Line123"),
        (3, "My            Second Line123"),
        (4, "My           Second Line123"),
        (5, "My S         econd Line123"),
        (13, "My Second Li ne123"),
        (14, "My Second Lin             e123"),
    ] {
        let options = EditorOptions {
            tab_size: 13,
            ..EditorOptions::default()
        };
        let mut editor = open_with(&["My Second Line123"], options);
        at(&mut editor, 1, column, Editor::tab);
        assert_lines(&editor, &[expected]);
        editor.undo();
        assert_lines(&editor, &["My Second Line123"]);
    }
}

#[test]
fn issue_3463_tab_between_tabs() {
    let mut editor = open(&["\t\tx: 3"]);
    at(&mut editor, 1, 2, Editor::tab);
    assert_lines(&editor, &["\t    \tx: 3"]);
}

#[test]
fn issue_4312_tab_replaces_a_part_of_a_line() {
    let mut editor = open_with(&["var foo = 123;       // a comment"], with_tabs());
    editor.set_selections(&[sel(1, 15, 1, 22)]);
    editor.tab();
    assert_lines(&editor, &["var foo = 123;\t// a comment"]);
}

#[test]
fn issue_443_tab_indents_a_whole_selected_line() {
    let mut editor = open_with(&["Hello world!", "another line"], with_tabs());
    editor.set_selections(&[sel(1, 1, 1, 13)]);
    editor.tab();
    assert_lines(&editor, &["\tHello world!", "another line"]);
    assert_selections(&editor, &[sel(1, 1, 1, 14)]);
}

#[test]
fn issue_16657_tab_on_an_empty_line() {
    let mut editor = open_with(&["function baz() {", ""], with_tabs());
    at(&mut editor, 2, 1, Editor::tab);
    assert_lines(&editor, &["function baz() {", "\t"]);
    assert_selections(&editor, &[cur(2, 2)]);
}

#[test]
fn tab_and_shift_tab_over_several_lines() {
    let mut editor = open(&["a {", "  b", "", "}", "c"]);
    editor.set_selections(&[sel(5, 1, 1, 2)]);
    editor.tab();
    assert_lines(&editor, &["    a {", "    b", "", "    }", "c"]);
    assert_selections(&editor, &[sel(5, 1, 1, 6)]);
    editor.outdent();
    assert_lines(&editor, &["a {", "b", "", "}", "c"]);
}

#[test]
fn shift_tab_goes_back_to_a_tab_stop() {
    // Issues #16815 and #18293.
    for (text, column, expected, after) in [
        ("     function baz() {", 6, "    function baz() {", 5),
        ("      ", 7, "    ", 5),
        ("    x", 6, "x", 2),
        ("x", 2, "x", 2),
    ] {
        let mut editor = open(&[text]);
        at(&mut editor, 1, column, Editor::outdent);
        assert_lines(&editor, &[expected]);
        assert_selections(&editor, &[cur(1, after)]);
    }
}

#[test]
fn without_tab_stops() {
    let options = EditorOptions {
        use_tab_stops: false,
        ..EditorOptions::default()
    };
    // Issue #95591.
    let mut editor = open_with(&["        ", "  \tx", "        a"], options);
    at(&mut editor, 1, 9, Editor::outdent);
    assert_selections(&editor, &[cur(1, 5)]);
    at(&mut editor, 2, 5, Editor::outdent);
    at(&mut editor, 3, 9, Editor::delete_left);
    assert_lines(&editor, &["    ", "x", "       a"]);
    editor.set_selections(&[sel(2, 1, 3, 1)]);
    editor.tab();
    assert_lines(&editor, &["    ", "    x", "       a"]);
}

#[test]
fn backspace_goes_back_to_a_tab_stop() {
    let mut editor = open(&[" \t \t     x", "        a    ", "    "]);
    let line = |editor: &Editor, line| editor.buffer().line(line).into_owned();
    at(&mut editor, 2, 14, Editor::delete_left);
    assert_eq!(line(&editor, 2), "        a   ");
    at(&mut editor, 2, 9, Editor::delete_left);
    assert_eq!(line(&editor, 2), "    a   ");
    editor.delete_left();
    assert_eq!(line(&editor, 2), "a   ");
    editor.undo();
    assert_eq!(line(&editor, 2), "        a   ");
    at(&mut editor, 1, 1, Editor::delete_left);
    assert_eq!(line(&editor, 1), " \t \t     x");
    editor.set_selections(&[cur(1, 10)]);
    for expected in [" \t \t    x", " \t \tx", " \tx", "x"] {
        editor.delete_left();
        assert_eq!(line(&editor, 1), expected);
    }
    at(&mut editor, 3, 5, Editor::delete_left);
    assert_eq!(line(&editor, 3), "");
    editor.delete_left();
    assert_lines(&editor, &["x", "        a   "]);
    editor.set_selections(&[sel(2, 3, 2, 4)]);
    editor.delete_left();
    assert_eq!(line(&editor, 2), "       a   ");
}

#[test]
fn auto_whitespace_stays_when_the_setting_is_off() {
    let options = EditorOptions {
        trim_auto_whitespace: false,
        ..EditorOptions::default()
    };
    let mut editor = open_with(&["    some  line abc  "], options);
    at(&mut editor, 1, 21, enter);
    enter(&mut editor);
    assert_lines(&editor, &["    some  line abc  ", "    ", "    "]);
}

#[test]
fn only_whitespace_that_enter_added_is_removed() {
    let mut editor = open(&["    "]);
    at(&mut editor, 1, 5, enter);
    assert_lines(&editor, &["    ", "    "]);
    enter(&mut editor);
    assert_lines(&editor, &["    ", "", "    "]);
}

#[test]
fn whitespace_from_tab_is_removed_too() {
    let mut editor = open(&["    if (a) {", "        ", "", "", "    }"]);
    at(&mut editor, 3, 1, Editor::tab);
    assert_lines(&editor, &["    if (a) {", "        ", "    ", "", "    }"]);
    at(&mut editor, 4, 1, Editor::tab);
    assert_lines(&editor, &["    if (a) {", "        ", "", "    ", "    }"]);
    editor.set_selections(&[cur(5, 6)]);
    editor.type_text("something");
    assert_lines(
        &editor,
        &["    if (a) {", "        ", "", "", "    }something"],
    );
}

#[test]
fn auto_whitespace_after_enter_tab_and_enter() {
    let text = "    some  line abc  ";
    let mut editor = open(&[text]);
    at(&mut editor, 1, 21, enter);
    assert_lines(&editor, &[text, "    "]);
    enter(&mut editor);
    assert_lines(&editor, &[text, "", "    "]);
    editor.tab();
    assert_lines(&editor, &[text, "", "        "]);
    enter(&mut editor);
    assert_lines(&editor, &[text, "", "", "        "]);
    at(&mut editor, 1, 5, enter);
    assert_lines(&editor, &["    ", text, "", "", ""]);
    editor.set_selections(&[sel(2, 5, 3, 1)]);
    enter(&mut editor);
    assert_lines(&editor, &["    ", "    ", "    ", "", ""]);
}

/// Bug 9121 and PR #5423: what the text is after each step, and back.
#[test]
fn undo_and_redo_after_enter_and_tab() {
    let options = EditorOptions {
        trim_auto_whitespace: false,
        ..with_tabs()
    };
    let mut editor = open_with(&[""], options);
    let text = |editor: &Editor| editor.buffer().text();
    enter(&mut editor);
    assert_eq!(text(&editor), "\n");
    editor.tab();
    assert_eq!(text(&editor), "\n\t");
    enter(&mut editor);
    assert_eq!(text(&editor), "\n\t\n\t");
    editor.type_text("x");
    editor.move_cursors(Motion::Left, false);
    for expected in ["\n\t\nx", "\n\tx", "\nx", "x"] {
        editor.delete_left();
        assert_eq!(text(&editor), expected);
    }
    for expected in ["\nx", "\n\t\nx", "\n\t\n\tx"] {
        editor.undo();
        assert_eq!(text(&editor), expected);
    }
    for expected in ["\n\t\nx", "\nx", "x"] {
        editor.redo();
        assert_eq!(text(&editor), expected);
    }
}
```

Create `crates/editor/tests/typing.rs`:

```rust
//! Typing and deleting. Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
//! `src/vs/editor/test/browser/controller/cursor.test.ts`. Tests named after an issue have the
//! number of the upstream test.

mod common;

use buffer::{Edit, Eol, Range};
use common::{assert_lines, assert_selections, cur, open, open_with, sel};
use editor::{Editor, EditorOptions, Motion};

/// Runs `delete` until there is no text left, and compares the text after each time.
#[track_caller]
fn delete_all(mut editor: Editor, steps: &[&str]) {
    for expected in steps {
        editor.delete_left();
        assert_eq!(editor.buffer().text(), *expected);
    }
}

#[test]
fn typing_replaces_every_selection() {
    let mut editor = open(&["hello world", "hello world"]);
    editor.set_selections(&[sel(2, 7, 2, 12), sel(1, 7, 1, 12)]);
    editor.type_text("no");
    assert_lines(&editor, &["hello no", "hello no"]);
    assert_selections(&editor, &[cur(2, 9), cur(1, 9)]);
}

#[test]
fn issue_12950_an_emoji() {
    let mut editor = open(&["some lines", "just some text"]);
    editor.set_selections(&[cur(2, 1)]);
    editor.type_text("😍");
    assert_lines(&editor, &["some lines", "😍just some text"]);
    assert_selections(&editor, &[cur(2, 2)]);
}

#[test]
fn all_cursors_delete_left() {
    let mut editor = open(&["var a = ()"]);
    editor.set_selections(&[cur(1, 4), cur(1, 10)]);
    editor.delete_left();
    assert_lines(&editor, &["va a = )"]);
    assert_selections(&editor, &[cur(1, 3), cur(1, 8)]);
}

#[test]
fn issue_1140_backspace_deletes_the_selection() {
    let mut editor = open(&["function baz() {", "  return 1;", "};"]);
    editor.set_selections(&[sel(3, 2, 1, 14)]);
    editor.delete_left();
    assert_lines(&editor, &["function baz(;"]);
    assert_selections(&editor, &[cur(1, 14)]);
}

#[test]
fn delete_right_takes_a_character_or_the_line_break() {
    let mut editor = open(&["a👶🏾", "b"]);
    editor.set_selections(&[cur(1, 2)]);
    editor.delete_right();
    assert_lines(&editor, &["a", "b"]);
    editor.delete_right();
    assert_lines(&editor, &["ab"]);
    editor.delete_right();
    editor.delete_right();
    assert_lines(&editor, &["a"]);
}

#[test]
fn issue_84897_backspace_takes_one_code_point() {
    for use_tab_stops in [true, false] {
        let options = EditorOptions {
            use_tab_stops,
            ..EditorOptions::default()
        };
        let mut editor = open_with(&["สวัสดี"], options);
        editor.set_selections(&[cur(1, 7)]);
        delete_all(editor, &["สวัสด", "สวัส", "สวั", "สว", "ส", ""]);
    }
}

#[test]
fn issue_99629_backspace_takes_an_emoji_with_its_modifiers() {
    let mut editor = open(&["👶🏾"]);
    editor.set_selections(&[cur(1, 99)]);
    delete_all(editor, &[""]);
    let mut editor = open(&["👨\u{200d}👩🏽\u{200d}👧\u{200d}👦"]);
    editor.set_selections(&[cur(1, 99)]);
    let steps = ["👨\u{200d}👩🏽\u{200d}👧", "👨\u{200d}👩🏽", "👨", ""];
    delete_all(editor, &steps);
}

#[test]
fn overlapping_edits_keep_the_first_cursor() {
    let mut editor = open(&["        x"]);
    editor.set_selections(&[cur(1, 7), cur(1, 9)]);
    editor.delete_left();
    assert_lines(&editor, &["      x"]);
    assert_selections(&editor, &[cur(1, 5)]);
}

#[test]
fn issue_9675_composing_is_one_undo_step() {
    let mut editor = open(&[""]);
    editor.type_text("ｓ");
    for (text, replace) in [
        ("せ", 1),
        ("せｎ", 1),
        ("せん", 2),
        ("せんｓ", 2),
        ("せんせ", 3),
    ] {
        editor.compose(text, (replace, 0), 0);
    }
    editor.compose("せんせい", (3, 0), 0);
    editor.compose("せんせい", (4, 0), 0);
    assert_lines(&editor, &["せんせい"]);
    assert_selections(&editor, &[cur(1, 5)]);
    editor.undo();
    assert_lines(&editor, &[""]);
    assert_selections(&editor, &[cur(1, 1)]);
}

#[test]
fn composing_replaces_the_selection_and_can_place_the_cursor_inside() {
    let mut editor = open(&["one two"]);
    editor.set_selections(&[sel(1, 5, 1, 8)]);
    editor.compose("ni", (0, 0), 1);
    assert_lines(&editor, &["one ni"]);
    assert_selections(&editor, &[cur(1, 6)]);
    editor.compose("に", (1, 1), 0);
    assert_lines(&editor, &["one に"]);
}

#[test]
fn an_outside_edit_moves_the_cursor_with_its_text() {
    let mut editor = open(&["    \tMy First Line\t ", "\tMy Second Line"]);
    editor.set_selections(&[cur(1, 8)]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 8), "")]);
    assert_lines(&editor, &[" First Line\t ", "\tMy Second Line"]);
    assert_selections(&editor, &[cur(1, 1)]);
    editor.set_selections(&[sel(2, 5, 2, 11)]);
    editor.edit(&[
        Edit::new(Range::new(1, 1, 1, 1), "\n"),
        Edit::new(Range::new(2, 1, 2, 2), ""),
    ]);
    assert_selections(&editor, &[sel(3, 4, 3, 10)]);
}

#[test]
fn issue_15761_redo_moves_the_cursor() {
    let mut editor = open(&["hello"]);
    editor.set_selections(&[cur(1, 4)]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 1), "*")]);
    assert_selections(&editor, &[cur(1, 5)]);
    editor.undo();
    assert_selections(&editor, &[cur(1, 4)]);
    editor.redo();
    assert_selections(&editor, &[cur(1, 5)]);
}

#[test]
fn issue_42783_undo_of_an_outside_edit_keeps_the_cursor() {
    let mut editor = open(&["ab"]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 3), "")]);
    assert_selections(&editor, &[cur(1, 1)]);
    editor.undo();
    assert_selections(&editor, &[cur(1, 1)]);
    editor.edit(&[Edit::new(Range::new(1, 1, 1, 2), "")]);
    assert_selections(&editor, &[cur(1, 1)]);
}

#[test]
fn issue_46208_undo_and_redo_restore_plain_cursors() {
    let mut editor = open(&[""]);
    editor.type_text("Hello world ");
    editor.move_cursors(Motion::Left, false);
    editor.move_cursors(Motion::Right, false);
    editor.edit(&[Edit::new(Range::new(1, 12, 1, 13), "")]);
    assert_selections(&editor, &[cur(1, 12)]);
    for (text, column) in [
        ("Hello world ", 13),
        ("Hello world", 12),
        ("Hello", 6),
        ("", 1),
    ] {
        editor.undo();
        assert_lines(&editor, &[text]);
        assert_selections(&editor, &[cur(1, column)]);
    }
    for (text, column) in [
        ("Hello", 6),
        ("Hello world", 12),
        ("Hello world ", 13),
        ("Hello world", 12),
    ] {
        editor.redo();
        assert_lines(&editor, &[text]);
        assert_selections(&editor, &[cur(1, column)]);
    }
}

#[test]
fn issue_23539_the_line_ending_can_be_undone() {
    let mut editor = open(&["Hello", "world"]);
    editor.set_selections(&[cur(2, 2)]);
    editor.set_eol(Eol::CrLf);
    assert_eq!(editor.buffer().text(), "Hello\r\nworld");
    assert_selections(&editor, &[cur(2, 2)]);
    editor.undo();
    assert_eq!(editor.buffer().text(), "Hello\nworld");
}
```

Create `crates/editor/tests/undo_stops.rs`:

```rust
//! Where undo stops. Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
//! the suite "Undo stops" in `src/vs/editor/test/browser/controller/cursor.test.ts`, and
//! `src/vs/editor/contrib/cursorUndo/test/browser/cursorUndo.test.ts`.

mod common;

use buffer::{Eol, Selection};
use common::{assert_lines, assert_selections, cur, open};
use editor::{Editor, Motion};

/// A second kind of edit, the line after it and the column of the cursor.
type Case = (fn(&mut Editor), &'static str, usize);

#[track_caller]
fn check(editor: &Editor, line: &str, cursor: Selection) {
    assert_eq!(editor.buffer().line(cursor.head.line), line);
    assert_selections(editor, &[cursor]);
}

#[test]
fn between_typing_and_deleting() {
    let cases: [Case; 2] = [
        (Editor::delete_left, "A fir line", 6),
        (Editor::delete_right, "A firstine", 8),
    ];
    for (delete, text, column) in cases {
        let mut editor = open(&["A  line", "Another line"]);
        editor.set_selections(&[cur(1, 3)]);
        editor.type_text("first");
        check(&editor, "A first line", cur(1, 8));
        delete(&mut editor);
        delete(&mut editor);
        check(&editor, text, cur(1, column));
        editor.undo();
        check(&editor, "A first line", cur(1, 8));
        editor.undo();
        check(&editor, "A  line", cur(1, 3));
    }
}

#[test]
fn between_deleting_left_and_typing_or_deleting_right() {
    let cases: [Case; 2] = [
        (|editor| editor.type_text("Second"), "Second line", 7),
        (|editor| (0..5).for_each(|_| editor.delete_right()), "", 1),
    ];
    for (edit, text, column) in cases {
        let mut editor = open(&["A  line", "Another line"]);
        editor.set_selections(&[cur(2, 8)]);
        (0..7).for_each(|_| editor.delete_left());
        check(&editor, " line", cur(2, 1));
        edit(&mut editor);
        check(&editor, text, cur(2, column));
        editor.undo();
        check(&editor, " line", cur(2, 1));
        editor.undo();
        check(&editor, "Another line", cur(2, 8));
    }
}

#[test]
fn between_deleting_right_and_typing_or_deleting_left() {
    let cases: [Case; 2] = [
        (|editor| editor.type_text("text"), "Another text", 13),
        (|editor| (0..6).for_each(|_| editor.delete_left()), "An", 3),
    ];
    for (edit, text, column) in cases {
        let mut editor = open(&["A  line", "Another line"]);
        editor.set_selections(&[cur(2, 9)]);
        (0..4).for_each(|_| editor.delete_right());
        check(&editor, "Another ", cur(2, 9));
        edit(&mut editor);
        check(&editor, text, cur(2, column));
        editor.undo();
        check(&editor, "Another ", cur(2, 9));
        editor.undo();
        check(&editor, "Another line", cur(2, 9));
    }
}

#[test]
fn before_every_word() {
    let mut editor = open(&["A  line"]);
    editor.set_selections(&[cur(1, 3)]);
    editor.type_text("first and interesting");
    check(&editor, "A first and interesting line", cur(1, 24));
    for (text, column) in [
        ("A first and line", 12),
        ("A first line", 8),
        ("A  line", 3),
    ] {
        editor.undo();
        check(&editor, text, cur(1, column));
    }
}

#[test]
fn several_spaces_are_a_step_and_one_space_is_not() {
    for (typed, steps) in [
        ("ab  cd", vec!["ab  ", "ab", ""]),
        ("ab cd", vec!["ab", ""]),
    ] {
        let mut editor = open(&[""]);
        editor.type_text(typed);
        for expected in steps {
            editor.undo();
            assert_lines(&editor, &[expected]);
        }
    }
}

#[test]
fn a_new_line_ending_belongs_to_the_typing_before_it() {
    let mut editor = open(&["A  line", "Another line"]);
    editor.set_selections(&[cur(1, 3)]);
    editor.type_text("first");
    editor.set_eol(Eol::CrLf);
    assert_eq!(editor.buffer().text(), "A first line\r\nAnother line");
    assert_selections(&editor, &[cur(1, 8)]);
    editor.undo();
    assert_eq!(editor.buffer().text(), "A  line\nAnother line");
    assert_selections(&editor, &[cur(1, 3)]);
}

#[test]
fn issue_93585_undo_with_cursors_in_reverse_order() {
    let mut editor = open(&["hello world", "hello world"]);
    editor.set_selections(&[common::sel(2, 7, 2, 12), common::sel(1, 7, 1, 12)]);
    editor.type_text("no");
    editor.undo();
    assert_lines(&editor, &["hello world", "hello world"]);
}

#[test]
fn issue_82535_cursor_undo_stops_at_an_edit() {
    let mut editor = open(&[""]);
    editor.type_text("hello");
    editor.cursor_undo();
    assert_selections(&editor, &[cur(1, 6)]);
    editor.move_cursors(Motion::Left, false);
    editor.delete_right();
    check(&editor, "hell", cur(1, 5));
    editor.move_cursors(Motion::Left, false);
    editor.cursor_undo();
    assert_selections(&editor, &[cur(1, 5)]);
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor`
Expect: compile errors, starting with `file not found for module` for `edit`, `indent` and `typing`.

- [ ] **Step 3: Implement**

Change `crates/editor/src/columns.rs`:

```diff
--- a/crates/editor/src/columns.rs
+++ b/crates/editor/src/columns.rs
@@ -36,6 +36,29 @@ pub(crate) fn previous_grapheme(line: &str, column: usize) -> usize {
     column_at(line, byte.unwrap_or(0))
 }
 
+/// Where Backspace stops: one code point back, except in an emoji, which goes whole with its
+/// skin tone, or one person at a time from a family.
+pub(crate) fn after_delete_left(line: &str, column: usize) -> usize {
+    let before: Vec<char> = line[..byte_at(line, column)].chars().collect();
+    let mut at = before.len();
+    while at > 0 && is_emoji_suffix(before[at - 1]) {
+        at -= 1;
+    }
+    if at == 0 || !is_emoji(before[at - 1]) {
+        return before.len().max(1);
+    }
+    at -= 1;
+    if at > 0 && before[at - 1] == '\u{200d}' {
+        at -= 1;
+    }
+    at + 1
+}
+
+/// Skin tones, and the two characters that turn the one before them into an emoji.
+fn is_emoji_suffix(c: char) -> bool {
+    matches!(c, '\u{1f3fb}'..='\u{1f3ff}' | '\u{fe0f}' | '\u{20e3}')
+}
+
 /// VS Code's `isEmojiImprecise`.
 fn is_emoji(c: char) -> bool {
     matches!(c,
@@ -66,6 +89,12 @@ pub(crate) fn next_stop(visible: usize, size: usize) -> usize {
     visible + size - visible % size
 }
 
+/// The last tab stop before a visible column.
+pub(crate) fn previous_stop(visible: usize, size: usize) -> usize {
+    let before = visible.saturating_sub(1);
+    before - before % size
+}
+
 fn after_grapheme(grapheme: &str, visible: usize, tab_size: usize) -> usize {
     match grapheme.chars().next() {
         Some('\t') => next_stop(visible, tab_size),
```

Create `crates/editor/src/edit.rs`:

```rust
//! Changing the text at every cursor, and where the cursors go. Follows VS Code 1.150.0's
//! `CommandExecutor` in `src/vs/editor/common/cursor/cursor.ts`, `nodeAcceptEdit` in
//! `src/vs/editor/common/model/intervalTree.ts` and `pushEditOperations` in
//! `src/vs/editor/common/model/textModel.ts`.

use buffer::{Edit, Eol, Position, Range, Selection, TextBuffer};

use crate::Editor;

/// The kind of the last edit. Another kind starts a new undo step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EditKind {
    Other,
    DeletingLeft,
    DeletingRight,
    Typing,
    /// A first space, or a space after a space.
    FirstSpace,
    MoreSpace,
}

impl EditKind {
    /// Whether an undo step ends between an edit of this kind and typing `next`.
    pub(crate) fn stops_before(self, next: EditKind) -> bool {
        match self {
            // A word is undone with the single space before it.
            EditKind::FirstSpace => false,
            EditKind::MoreSpace => !matches!(next, EditKind::FirstSpace | EditKind::MoreSpace),
            _ => self != next,
        }
    }
}

/// Where a cursor goes after its change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum After {
    /// Behind the new text.
    End,
    /// This many columns before the end of the new text.
    Back(usize),
    /// Along with the text around it.
    Keep,
    /// The same, but text inserted at the cursor goes before it.
    KeepBehind,
    /// As `Keep`, but the selection starts no later than it did.
    KeepStart,
}

/// What a command does at one cursor.
#[derive(Debug)]
pub(crate) struct Change {
    pub(crate) edits: Vec<Edit>,
    pub(crate) after: After,
    /// The edits add indentation that nobody asked for. See `trim_auto_whitespace`.
    pub(crate) auto_whitespace: bool,
}

impl Change {
    pub(crate) fn none() -> Self {
        Self {
            edits: Vec::new(),
            after: After::Keep,
            auto_whitespace: false,
        }
    }

    pub(crate) fn replace(range: Range, text: impl Into<String>) -> Self {
        Self {
            edits: vec![Edit::new(range, text)],
            after: After::End,
            auto_whitespace: false,
        }
    }
}

/// An edit, and the cursor it belongs to.
struct Owned {
    cursor: Option<usize>,
    edit: Edit,
}

impl Editor {
    /// Applies one change per cursor, in the order of the cursors. `stops` says whether an undo
    /// step ends before and after it.
    pub(crate) fn execute(&mut self, kind: EditKind, stops: (bool, bool), changes: Vec<Change>) {
        if stops.0 {
            self.model.push_undo_stop();
        }
        self.apply_changes(changes);
        if stops.1 {
            self.model.push_undo_stop();
        }
        self.last_edit = kind;
    }

    fn apply_changes(&mut self, changes: Vec<Change>) {
        let mut edits = Vec::new();
        for (cursor, change) in changes.iter().enumerate() {
            edits.extend(
                change
                    .edits
                    .iter()
                    .filter(|edit| !is_nothing(edit))
                    .map(|edit| Owned {
                        cursor: Some(cursor),
                        edit: edit.clone(),
                    }),
            );
        }
        let lost = drop_overlapping(&mut edits, changes.len());
        if edits.is_empty() {
            return;
        }

        let before = self.selections();
        self.trim_auto_whitespace(&before, &mut edits);
        // The order in the text, which is the order `apply_edits` reports them in.
        edits.sort_by_key(|owned| (owned.edit.range.end, owned.edit.range.start));
        let plain: Vec<Edit> = edits.iter().map(|owned| owned.edit.clone()).collect();

        // Cloning a buffer is cheap, and the cursors are needed before the model has changed.
        let mut next = self.buffer().clone();
        let Ok(applied) = next.apply_edits(&plain) else {
            return;
        };
        let moved = Moved::new(self.buffer(), &next, &plain, &applied);

        let mut last_edit = vec![None; changes.len()];
        let mut new_whitespace = Vec::new();
        for (owned, applied) in edits.iter().zip(&applied) {
            let Some(cursor) = owned.cursor else { continue };
            last_edit[cursor] = Some(applied.new_range.end);
            if changes[cursor].auto_whitespace && owned.edit.range.is_empty() {
                new_whitespace.push((owned.edit.range.start.line, applied.new_range));
            }
        }
        let after: Vec<Selection> = (0..changes.len())
            .filter(|cursor| !lost[*cursor])
            .map(|cursor| match (changes[cursor].after, last_edit[cursor]) {
                (After::End, Some(end)) => Selection::cursor(end),
                (After::Back(columns), Some(end)) => {
                    let column = end.column.saturating_sub(columns).max(1);
                    Selection::cursor(Position::new(end.line, column))
                }
                (after, _) => moved.keep(before[cursor], after),
            })
            .collect();

        let auto_whitespace = if self.options().trim_auto_whitespace {
            auto_whitespace_lines(self.buffer(), &next, &new_whitespace)
        } else {
            Vec::new()
        };
        self.push(before, &plain, &after);
        self.auto_whitespace = auto_whitespace;
    }

    /// Changes the text from outside, such as a formatter. The cursors stay with their text.
    pub fn edit(&mut self, edits: &[Edit]) {
        let mut plain = edits.to_vec();
        plain.sort_by_key(|edit| (edit.range.end, edit.range.start));
        let mut next = self.buffer().clone();
        let Ok(applied) = next.apply_edits(&plain) else {
            return;
        };
        let moved = Moved::new(self.buffer(), &next, &plain, &applied);
        let before = self.selections();
        let after: Vec<Selection> = before
            .iter()
            .map(|selection| moved.follow(*selection))
            .collect();
        self.push(before, &plain, &after);
        self.last_edit = EditKind::Other;
    }

    fn push(&mut self, before: Vec<Selection>, edits: &[Edit], after: &[Selection]) {
        let pushed = self
            .model
            .push_edits(Some(before), edits, |_| Some(after.to_vec()));
        if pushed.is_ok() {
            self.auto_whitespace.clear();
            self.set_cursors_after_edit(after);
        }
    }

    /// Changes the line ending of every line, as a part of the current undo step.
    pub fn set_eol(&mut self, eol: Eol) {
        self.model.push_eol(eol);
    }

    /// `undo`
    pub fn undo(&mut self) {
        let outcome = self.model.undo();
        self.after_undo(outcome);
    }

    /// `redo`
    pub fn redo(&mut self) {
        let outcome = self.model.redo();
        self.after_undo(outcome);
    }

    fn after_undo(&mut self, outcome: Option<buffer::UndoOutcome>) {
        let Some(outcome) = outcome else { return };
        self.auto_whitespace.clear();
        self.last_edit = EditKind::Other;
        // Only a change of the line endings has no cursors.
        let selections = outcome.selections.unwrap_or_else(|| self.selections());
        self.set_cursors_after_edit(&selections);
    }

    /// Removes indentation that Enter or Tab added, where nothing was typed after it and all
    /// cursors are now busy elsewhere.
    fn trim_auto_whitespace(&self, before: &[Selection], edits: &mut Vec<Owned>) {
        let near = |selection: &Selection| {
            let range = selection.range();
            edits.iter().any(|Owned { edit, .. }| {
                edit.range.start.line <= range.end.line && edit.range.end.line >= range.start.line
            })
        };
        if self.auto_whitespace.is_empty() || !before.iter().all(near) {
            return;
        }
        let mut trims = Vec::new();
        for line in &self.auto_whitespace {
            let end = self.buffer().line_max_column(*line);
            let used = edits.iter().any(|Owned { edit, .. }| {
                let (range, text) = (edit.range, edit.text.as_str());
                let breaks_at_end = range.start == Position::new(*line, end)
                    && range.is_empty()
                    && text.starts_with('\n');
                let breaks_at_start = range.start == Position::new(*line, 1)
                    && range.is_empty()
                    && text.ends_with('\n');
                (range.start.line..=range.end.line).contains(line)
                    && !breaks_at_end
                    && !breaks_at_start
            });
            if !used {
                trims.push(Owned {
                    cursor: None,
                    edit: Edit::new(Range::new(*line, 1, *line, end), ""),
                });
            }
        }
        edits.extend(trims);
    }
}

fn is_nothing(edit: &Edit) -> bool {
    edit.range.is_empty() && edit.text.is_empty()
}

/// Of two cursors whose edits overlap, the later one is dropped with all its edits. Returns which
/// cursors those are.
fn drop_overlapping(edits: &mut Vec<Owned>, cursors: usize) -> Vec<bool> {
    let mut lost = vec![false; cursors];
    edits.sort_by_key(|owned| std::cmp::Reverse(owned.edit.range.end));
    let mut kept: Vec<(usize, Range)> = Vec::new();
    for Owned { cursor, edit } in edits.iter() {
        let Some(cursor) = *cursor else { continue };
        while let Some((other, range)) = kept.last() {
            if lost[*other] {
                kept.pop();
            } else if *other != cursor && range.start < edit.range.end {
                lost[cursor.max(*other)] = true;
                if lost[cursor] {
                    break;
                }
            } else {
                break;
            }
        }
        if !lost[cursor] {
            kept.push((cursor, edit.range));
        }
    }
    edits.retain(|owned| owned.cursor.is_none_or(|cursor| !lost[cursor]));
    lost
}

/// The lines that got only whitespace from an insert with automatic whitespace. Each insert is
/// the line it was made in and the range of the new text.
fn auto_whitespace_lines(
    old: &TextBuffer,
    new: &TextBuffer,
    inserts: &[(usize, Range)],
) -> Vec<usize> {
    let mut lines = Vec::new();
    for (old_line, range) in inserts {
        let first = old.line(*old_line);
        for line in range.start.line..=range.end.line {
            let old_text = if line == range.start.line {
                &*first
            } else {
                ""
            };
            let blank =
                |buffer: &TextBuffer, line| buffer.first_non_whitespace_column(line).is_none();
            let was_blank = line != range.start.line || blank(old, *old_line);
            if was_blank && blank(new, line) && new.line(line) != old_text {
                lines.push(line);
            }
        }
    }
    lines.dedup();
    lines
}

/// One edit in char offsets.
struct Shift {
    start: usize,
    deleted: usize,
    inserted: usize,
    /// How far the edits before this one moved it.
    before: isize,
}

/// Where places in the old text are in the new text.
struct Moved<'a> {
    old: &'a TextBuffer,
    new: &'a TextBuffer,
    shifts: Vec<Shift>,
}

impl<'a> Moved<'a> {
    fn new(
        old: &'a TextBuffer,
        new: &'a TextBuffer,
        edits: &[Edit],
        applied: &[buffer::AppliedEdit],
    ) -> Self {
        let mut before = 0;
        let shifts = edits
            .iter()
            .zip(applied)
            .map(|(edit, applied)| {
                let range = old.clamp_range(edit.range);
                let start = old.offset_at(range.start);
                let shift = Shift {
                    start,
                    deleted: old.offset_at(range.end) - start,
                    inserted: applied.change.new_text.chars().count(),
                    before,
                };
                before += shift.inserted as isize - shift.deleted as isize;
                shift
            })
            .collect();
        Self { old, new, shifts }
    }

    /// With `stay`, text inserted at the place goes behind it.
    fn offset(&self, position: Position, stay: bool) -> usize {
        let old = self.old.offset_at(position);
        let first = self
            .shifts
            .partition_point(|shift| shift.start + shift.deleted < old);
        let passed = first.checked_sub(1).map_or(0, |last| {
            let shift = &self.shifts[last];
            shift.before + shift.inserted as isize - shift.deleted as isize
        });
        let mut at = old.saturating_add_signed(passed);
        for shift in &self.shifts[first..] {
            if shift.start > old {
                break;
            }
            at = shift.accept(at, stay);
        }
        at
    }

    /// A selection that is kept while its own cursor changes text.
    fn keep(&self, selection: Selection, after: After) -> Selection {
        let range = selection.range();
        let (start_stays, end_stays) = if after == After::KeepBehind {
            (false, false)
        } else if range.is_empty() {
            let at_end = range.start.column == self.old.line_max_column(range.start.line);
            (at_end, at_end)
        } else {
            (false, true)
        };
        let mut kept = self.range(range, start_stays, end_stays);
        if after == After::KeepStart {
            kept.start.column = kept.start.column.min(range.start.column);
        }
        directed(kept, selection)
    }

    /// A selection when the text changes from outside: text added at its edges becomes part of it.
    fn follow(&self, selection: Selection) -> Selection {
        let range = selection.range();
        let followed = self.range(range, true, false);
        if range.is_empty() {
            return Selection::cursor(followed.end);
        }
        directed(followed, selection)
    }

    fn range(&self, range: Range, start_stays: bool, end_stays: bool) -> Range {
        let start = self.offset(range.start, start_stays);
        let end = self.offset(range.end, end_stays).max(start);
        Range::between(self.new.position_at(start), self.new.position_at(end))
    }
}

impl Shift {
    /// Moves an offset that lies at or behind the start of this edit.
    fn accept(&self, at: usize, stay: bool) -> usize {
        let start = self.start.saturating_add_signed(self.before);
        if at < start || (at == start && (self.deleted > 0 || stay)) {
            return at;
        }
        let common = self.deleted.min(self.inserted);
        let in_common =
            at < start + common || (at == start + common && (self.deleted > self.inserted || stay));
        if common > 0 && in_common {
            return at;
        }
        let end = start + self.deleted;
        if at < end || (at == end && stay) {
            return start + self.inserted;
        }
        at - self.deleted + self.inserted
    }
}

/// `range` as a selection in the direction of `like`.
fn directed(range: Range, like: Selection) -> Selection {
    if like.anchor <= like.head {
        Selection::new(range.start, range.end)
    } else {
        Selection::new(range.end, range.start)
    }
}
```

Change `crates/editor/src/editor.rs`:

```diff
--- a/crates/editor/src/editor.rs
+++ b/crates/editor/src/editor.rs
@@ -7,6 +7,7 @@ use crate::EditorOptions;
 use crate::column_select::ColumnSelect;
 use crate::cursor::Cursor;
 use crate::cursors::Cursors;
+use crate::edit::EditKind;
 
 /// How many cursor positions [`Editor::cursor_undo`] remembers.
 const CURSOR_UNDO_LIMIT: usize = 50;
@@ -23,6 +24,9 @@ pub struct Editor {
     pub(crate) column_select: Option<ColumnSelect>,
     /// Earlier cursors, the latest last. Empty after an edit.
     cursor_history: Vec<Vec<Cursor>>,
+    pub(crate) last_edit: EditKind,
+    /// Lines that got only whitespace from Enter or Tab. The next edit elsewhere removes it.
+    pub(crate) auto_whitespace: Vec<usize>,
 }
 
 impl Editor {
@@ -34,6 +38,8 @@ impl Editor {
             page_lines: 1,
             column_select: None,
             cursor_history: Vec::new(),
+            last_edit: EditKind::Other,
+            auto_whitespace: Vec::new(),
         }
     }
 
@@ -89,6 +95,7 @@ impl Editor {
         let before = self.cursors.all().to_vec();
         self.cursors.set(cursors);
         self.column_select = None;
+        self.last_edit = EditKind::Other;
         if self.cursors.all() != before {
             if self.cursor_history.len() == CURSOR_UNDO_LIMIT {
                 self.cursor_history.remove(0);
@@ -97,6 +104,19 @@ impl Editor {
         }
     }
 
+    /// Replaces the cursors after an edit. The earlier ones belong to the old text.
+    pub(crate) fn set_cursors_after_edit(&mut self, selections: &[Selection]) {
+        self.cursors.set(
+            selections
+                .iter()
+                .copied()
+                .map(Cursor::from_selection)
+                .collect(),
+        );
+        self.column_select = None;
+        self.cursor_history.clear();
+    }
+
     /// Replaces the cursors for a command: edits before and after it are undone separately.
     pub(crate) fn move_cursors_to(&mut self, cursors: Vec<Cursor>) {
         self.model.push_undo_stop();
```

Create `crates/editor/src/indent.rs`:

```rust
//! Enter, Tab and Shift+Tab. Follows VS Code 1.150.0's
//! `src/vs/editor/common/cursor/cursorTypeEditOperations.ts` and
//! `src/vs/editor/common/commands/shiftCommand.ts`. Indenting by language comes with P17.

use buffer::{Edit, Range, Selection};

use crate::Editor;
use crate::columns::{next_stop, previous_stop, visible_column};
use crate::edit::{After, Change, EditKind};

impl Editor {
    /// Enter: a new line with the indentation of the current one.
    pub(crate) fn new_line(&mut self) {
        let change = |selection: Selection| {
            let range = selection.range();
            let line = self.buffer().line(range.start.line);
            let indentation: String = line
                .chars()
                .take(range.start.column - 1)
                .take_while(|c| is_blank(*c))
                .collect();
            Change {
                auto_whitespace: true,
                ..Change::replace(range, format!("\n{}", self.normalized(&indentation)))
            }
        };
        let changes = self.selections().into_iter().map(change).collect();
        self.execute(EditKind::Typing, (true, false), changes);
    }

    /// `tab`
    pub fn tab(&mut self) {
        let changes = self
            .selections()
            .into_iter()
            .map(|s| self.tab_at(s))
            .collect();
        self.execute(EditKind::Other, (true, true), changes);
    }

    /// `outdent`
    pub fn outdent(&mut self) {
        let changes = self
            .selections()
            .into_iter()
            .map(|s| self.shift(s, false))
            .collect();
        self.execute(EditKind::Other, (true, true), changes);
    }

    fn tab_at(&self, selection: Selection) -> Change {
        let range = selection.range();
        let line = self.buffer().line(range.start.line);
        let whole_line = Range::new(
            range.start.line,
            1,
            range.start.line,
            line.chars().count() + 1,
        );
        if range.is_empty() && line.chars().all(is_blank) {
            let indentation = self.indentation(1);
            if !line.starts_with(&indentation) {
                return Change {
                    auto_whitespace: true,
                    ..Change::replace(whole_line, indentation)
                };
            }
        }
        if range.start.line != range.end.line || (range == whole_line && !range.is_empty()) {
            return self.shift(selection, true);
        }
        // Up to the next tab stop.
        let text = if self.options().insert_spaces {
            let visible = visible_column(&line, range.start.column, self.tab_size());
            " ".repeat(next_stop(visible, self.tab_size()) - visible)
        } else {
            "\t".into()
        };
        Change {
            auto_whitespace: range.is_empty(),
            ..Change::replace(range, text)
        }
    }

    /// Indents the selected lines one step more, or less without `more`.
    fn shift(&self, selection: Selection, more: bool) -> Change {
        let range = selection.range();
        let first = range.start.line;
        // A line of which only the start is selected stays as it is.
        let last = if range.end.column == 1 && range.end.line > first {
            range.end.line - 1
        } else {
            range.end.line
        };
        let stops = self.options().use_tab_stops;
        let blank_line = self.buffer().first_non_whitespace_column(first).is_none();
        let empty_line = self.buffer().line_len(first) == 0;

        let mut change = Change::none();
        if range.is_empty()
            && (if stops {
                blank_line
            } else {
                more && empty_line
            })
        {
            change.after = After::End;
        }
        for line in first..=last {
            let text = self.buffer().line(line);
            let indentation = text.chars().take_while(|c| is_blank(*c)).count();
            let skip = if more {
                text.is_empty() && first != last
            } else {
                indentation == 0
            };
            if skip {
                continue;
            }
            let (end, new_text) = if stops {
                let visible = visible_column(&text, indentation + 1, self.tab_size());
                let stop = if more {
                    next_stop(visible, self.tab_size())
                } else {
                    previous_stop(visible, self.tab_size())
                };
                (indentation + 1, self.indentation(stop / self.tab_size()))
            } else if more {
                (1, self.indentation(1))
            } else {
                // One tab, or as many spaces as a tab is wide.
                let spaces = text
                    .chars()
                    .take(self.tab_size())
                    .take_while(|c| *c == ' ')
                    .count();
                let tab = text.chars().nth(spaces) == Some('\t') && spaces < self.tab_size();
                (spaces + usize::from(tab) + 1, String::new())
            };
            change
                .edits
                .push(Edit::new(Range::new(line, 1, line, end), new_text));
            let start_stays = (stops || more) && range.start.column <= end;
            if line == first && !range.is_empty() && start_stays {
                change.after = After::KeepStart;
            }
        }
        change
    }

    /// Indentation of this many steps, in tabs or spaces.
    fn indentation(&self, steps: usize) -> String {
        if self.options().insert_spaces {
            " ".repeat(steps * self.tab_size())
        } else {
            "\t".repeat(steps)
        }
    }

    /// Indentation of the same width in the tabs or spaces of the settings.
    fn normalized(&self, indentation: &str) -> String {
        let visible = visible_column(indentation, usize::MAX, self.tab_size());
        if self.options().insert_spaces {
            return " ".repeat(visible);
        }
        let spaces = " ".repeat(visible % self.tab_size());
        self.indentation(visible / self.tab_size()) + &spaces
    }
}

pub(crate) fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\t')
}
```

Create `crates/editor/src/typing.rs`:

```rust
//! Typing and deleting. Follows VS Code 1.150.0's
//! `src/vs/editor/common/cursor/{cursorTypeOperations,cursorTypeEditOperations}.ts` and
//! `cursorDeleteOperations.ts`. Brackets and quotes that close themselves need a language (P17).

use buffer::{Position, Range, Selection, TextBuffer};
use unicode_segmentation::UnicodeSegmentation;

use crate::Editor;
use crate::columns::{after_delete_left, column_at_visible, previous_stop, visible_column};
use crate::edit::{After, Change, EditKind};
use crate::motion::{left, right};

impl Editor {
    /// Types text from the keyboard, one character at a time. A line break is Enter.
    pub fn type_text(&mut self, text: &str) {
        for grapheme in text.graphemes(true) {
            match grapheme {
                "\n" | "\r" | "\r\n" => self.new_line(),
                _ => self.type_grapheme(grapheme),
            }
        }
    }

    fn type_grapheme(&mut self, text: &str) {
        let kind = match (text, self.last_edit) {
            (" ", EditKind::FirstSpace | EditKind::MoreSpace) => EditKind::MoreSpace,
            (" ", _) => EditKind::FirstSpace,
            _ => EditKind::Typing,
        };
        let replace = |selection: Selection| Change::replace(selection.range(), text);
        let changes = self.selections().into_iter().map(replace).collect();
        let stop = self.last_edit.stops_before(kind);
        self.execute(kind, (stop, false), changes);
    }

    /// Text that an input method is still composing. Replaces the selection, or this many columns
    /// before and after every plain cursor, and puts the cursor `back` columns before the end.
    pub fn compose(&mut self, text: &str, replace: (usize, usize), back: usize) {
        let change = |selection: Selection| {
            let mut range = selection.range();
            if range.is_empty() {
                range.start.column = range.start.column.saturating_sub(replace.0).max(1);
                range.end.column += replace.1;
                range = self.buffer().clamp_range(range);
            }
            Change {
                after: After::Back(back),
                ..Change::replace(range, text)
            }
        };
        let changes = self.selections().into_iter().map(change).collect();
        let stop = self.last_edit.stops_before(EditKind::Typing);
        self.execute(EditKind::Typing, (stop, false), changes);
    }

    /// `deleteLeft`
    pub fn delete_left(&mut self) {
        let (tab_size, use_tab_stops) = (self.tab_size(), self.options().use_tab_stops);
        self.delete(EditKind::DeletingLeft, |buffer, at| {
            before_backspace(buffer, at, tab_size, use_tab_stops)
        });
    }

    /// `deleteRight`
    pub fn delete_right(&mut self) {
        self.delete(EditKind::DeletingRight, right);
    }

    /// Deletes the selections, and from every plain cursor to where `target` says.
    fn delete(&mut self, kind: EditKind, target: impl Fn(&TextBuffer, Position) -> Position) {
        let ranges: Vec<Range> = self
            .selections()
            .iter()
            .map(|selection| {
                let range = selection.range();
                if range.is_empty() {
                    Range::between(range.start, target(self.buffer(), range.start))
                } else {
                    range
                }
            })
            .collect();
        let lines = ranges
            .iter()
            .any(|range| range.start.line != range.end.line);
        let stop = lines || self.last_edit != kind;
        let delete = |range| Change::replace(range, "");
        self.execute(
            kind,
            (stop, false),
            ranges.into_iter().map(delete).collect(),
        );
    }
}

/// What Backspace deletes up to. In the indentation that is the tab stop before it.
fn before_backspace(
    buffer: &TextBuffer,
    at: Position,
    tab_size: usize,
    use_tab_stops: bool,
) -> Position {
    if at.column == 1 {
        return left(buffer, at);
    }
    let line = buffer.line(at.line);
    let text_start = buffer.first_non_whitespace_column(at.line);
    let in_indentation = text_start.is_none_or(|start| at.column <= start);
    let column = if use_tab_stops && in_indentation {
        let stop = previous_stop(visible_column(&line, at.column, tab_size), tab_size);
        column_at_visible(&line, stop, tab_size)
    } else {
        after_delete_left(&line, at.column)
    };
    Position::new(at.line, column)
}
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy -p editor --all-targets -- -D warnings`, `cargo test -p editor`
Expect: 29 unit tests, 15 in `typing`, 8 in `undo_stops` and 15 in `indent` pass, and the tests of Task 1.

- [ ] **Step 5: Commit**

```powershell
git add crates/editor
git commit -m "feat(editor): type, delete, indent and undo with every cursor"
```

---

### Task 3: Words, and selecting at a place

**Files:**
- Create: `crates/editor/src/words.rs`, `pointer.rs`
- Modify: `crates/editor/src/columns.rs`, `cursor.rs`, `cursors.rs`, `motion.rs`, `lib.rs`
- Test: `crates/editor/tests/words.rs`

**Interfaces:**
- Consumes: from Task 1 `Editor`, `Cursor`, `Motion`, `EditorOptions::word_separators`, `editor::line_end_or_next`, `common::*`; from Task 2 `Editor::execute`, `Change`, `EditKind`, `indent::is_blank`.
- Produces, from the crate root:
  - `Motion` gains `WordLeft`, `WordStartLeft`, `WordEndLeft`, `WordRight`, `WordStartRight`
  - `WordStop::{Whitespace, Start, End}`, `Editor::{delete_word_left, delete_word_right}(WordStop)`
  - `Unit::{Char, Word, Line}`, `Editor::{select_at, select_at_last}(Position, Unit, extend: bool)`, `Editor::toggle_cursor(Position, Unit)`
- Produces, inside the crate: `Words::new(line, separators)` with `clicked(column)` and `around(column)`; `Cursor` gains `unit: Unit`; `Cursors::last_added() -> usize`; `columns::grapheme_start`

- [ ] **Step 1: Write the failing tests**

Change `crates/editor/src/lib.rs`:

```diff
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -12,10 +12,13 @@ mod indent;
 mod layout;
 mod motion;
 mod options;
+mod pointer;
 mod scroll;
 mod scrollbar;
 mod typing;
+mod words;
 
+pub use cursor::Unit;
 pub use display::{MAX_LINE_CHARS, display_text};
 pub use editor::Editor;
 pub use layout::{EditorLayout, LayoutInput};
@@ -23,3 +26,4 @@ pub use motion::Motion;
 pub use options::{EditorOptions, FontOptions};
 pub use scroll::{Scroll, ScrollSize, visible_lines, wheel_pixels, wheel_scroll};
 pub use scrollbar::Scrollbar;
+pub use words::WordStop;
```

Create `crates/editor/tests/words.rs`:

```rust
//! Moving, deleting and selecting by word. Ported from VS Code 1.150.0 (MIT, Copyright (c)
//! Microsoft Corporation):
//! `src/vs/editor/contrib/wordOperations/test/browser/wordOperations.test.ts`, and the mouse tests
//! of `src/vs/editor/test/browser/controller/cursor.test.ts`.

mod common;

use buffer::{Position, Selection};
use common::{assert_lines, assert_selections, cur, open, parse_pipes, sel};
use editor::{Editor, Motion, Unit, WordStop};

const TEXT: [&str; 5] = [
    "    \tMy First Line\t ",
    "\tMy Second Line",
    "    Third Line🐶",
    "",
    "1",
];

/// Moves from one end of the text to the other, and compares where the cursor stops with the pipes.
#[track_caller]
fn stops(motion: Motion, marked: &str) {
    let (text, mut expected) = parse_pipes(marked);
    let mut editor = open(&[&text]);
    editor.move_cursors(Motion::Bottom, false);
    let end = editor.primary().head;
    let backwards = matches!(
        motion,
        Motion::WordLeft | Motion::WordStartLeft | Motion::WordEndLeft
    );
    let goal = if backwards {
        expected.reverse();
        Position::new(1, 1)
    } else {
        editor.move_cursors(Motion::Top, false);
        end
    };
    let mut actual = Vec::new();
    while editor.primary().head != goal && actual.len() <= expected.len() {
        editor.move_cursors(motion, false);
        actual.push(editor.primary().head);
    }
    assert_eq!(actual, expected, "{marked}");
}

/// Deletes until there is no text left. The pipes are where the deleted parts meet.
#[track_caller]
fn deletes(marked: &str, left: bool, stop: WordStop) {
    let (text, mut expected) = parse_pipes(marked);
    let length = text.chars().count();
    let mut editor = open(&[&text]);
    if left {
        editor.move_cursors(Motion::Bottom, false);
        expected.reverse();
    }
    let mut actual = Vec::new();
    while editor.buffer().len_chars() > 0 && actual.len() <= expected.len() {
        let column = if left {
            editor.delete_word_left(stop);
            editor.primary().head.column
        } else {
            let column = length - editor.buffer().len_chars() + 1;
            editor.delete_word_right(stop);
            column
        };
        actual.push(Position::new(1, column));
    }
    if !left {
        actual.push(Position::new(1, length + 1));
        expected.push(Position::new(1, length + 1));
        expected.dedup();
    }
    assert_eq!(actual, expected, "{marked}");
}

#[test]
fn word_left() {
    for marked in [
        "|    \t|My |First |Line\t \n|\t|My |Second |Line\n|    |Third |Line🐶\n|\n|1",
        "|   |/* |Just |some   |more   |text |a|+= |3 |+|5-|3 |+ |7 |*/  ",
        "|/* |これはテストです |/*",
        "|deep.|object.|property",
    ] {
        stops(Motion::WordLeft, marked);
    }
}

#[test]
fn word_start_left() {
    for marked in [
        "|   |/* |Just |some   |more   |text |a|+= |3 |+|5|-|3 |+ |7 |*/  ",
        "|this|.|is|.|a|.|test",
    ] {
        stops(Motion::WordStartLeft, marked);
    }
}

#[test]
fn word_end_left() {
    let marked = "|   /*| Just| some|   more|   text| a|+=| 3| +|5|-|3| +| 7| */|  ";
    stops(Motion::WordEndLeft, marked);
}

#[test]
fn word_right() {
    for marked in [
        "    \tMy| First| Line|\t |\n\tMy| Second| Line|\n    Third| Line🐶|\n|\n1|",
        "   /*| Just| some|   more|   text| a|+=| 3| +5|-3| +| 7| */|  |",
        "console|.log|(err|)|",
        "/*| これはテストです|/*|",
    ] {
        stops(Motion::WordRight, marked);
    }
}

#[test]
fn word_start_right() {
    for marked in [
        "   |/* |Just |some   |more   |text |a|+= |3 |+|5|-|3 |+ |7 |*/  |",
        "this|.|is|.|a|.|test|",
        "Hello |World|\n|Hei |mailman|",
    ] {
        stops(Motion::WordStartRight, marked);
    }
}

#[test]
fn moving_by_word_with_a_selection() {
    let mut editor = open(&TEXT);
    editor.move_cursors(Motion::WordRight, true);
    assert_selections(&editor, &[sel(1, 1, 1, 8)]);
    editor.set_selections(&[cur(5, 2)]);
    editor.move_cursors(Motion::WordLeft, true);
    assert_selections(&editor, &[sel(5, 2, 5, 1)]);
}

#[test]
fn issue_169904_several_cursors_stop_in_the_same_way() {
    let mut editor = open(&[
        "    [main-start] minmax(0, 40em) [main-end]",
        "    minmax(1em, 1fr) [full-end];",
    ]);
    editor.set_selections(&[cur(1, 44), cur(2, 32)]);
    editor.move_cursors(Motion::WordLeft, false);
    assert_selections(&editor, &[cur(1, 43), cur(2, 31)]);
}

#[test]
fn deleting_by_word_at_a_place() {
    type Delete = fn(&mut Editor, WordStop);
    let (left, right): (Delete, Delete) = (Editor::delete_word_left, Editor::delete_word_right);
    for (delete, at, line, column) in [
        (left, sel(3, 7, 3, 9), "    Thd Line🐶", 7),
        (left, cur(1, 1), TEXT[0], 1),
        (left, cur(3, 11), "    Line🐶", 5),
        (left, cur(2, 11), "\tMy  Line", 5),
        (left, cur(1, 12), "    \tMy st Line\t ", 9),
        (right, sel(3, 7, 3, 9), "    Thd Line🐶", 7),
        (right, cur(5, 3), "1", 2),
        (right, cur(3, 1), "Third Line🐶", 1),
        (right, cur(2, 5), "\tMy  Line", 5),
        (right, cur(1, 11), "    \tMy Fi Line\t ", 11),
    ] {
        let mut editor = open(&TEXT);
        editor.set_selections(&[at]);
        delete(&mut editor, WordStop::Whitespace);
        assert_eq!(editor.buffer().line(at.head.line), line);
        assert_selections(&editor, &[cur(at.head.line, column)]);
    }
}

#[test]
fn deleting_everything_by_word() {
    use WordStop::{End, Start, Whitespace};
    deletes(
        "|   |/* |Just |some |text |a|+= |3 |+|5 |*/|  ",
        true,
        Whitespace,
    );
    deletes("|   |/* |Just |some |text |a|+= |3 |+|5 |*/  ", true, Start);
    deletes("|   /*| Just| some| text| a|+=| 3| +|5| */|  ", true, End);
    let marked = "|   |/*| |Just| |some| |text| |a|+=| |3| |+|5|-|3| |*/|  |";
    deletes(marked, false, Whitespace);
    deletes(
        "|   |/* |Just |some |text |a|+= |3 |+|5|-|3 |*/  |",
        false,
        Start,
    );
    deletes(
        "|   /*| Just| some| text| a|+=| 3| +|5|-|3| */|  |",
        false,
        End,
    );
}

#[test]
fn deleting_by_word_over_a_line_break() {
    for stop in [WordStop::Whitespace, WordStop::Start, WordStop::End] {
        // Issue #24947.
        let mut editor = open(&["{", "}"]);
        editor.set_selections(&[cur(2, 1)]);
        editor.delete_word_left(stop);
        assert_lines(&editor, &["{}"]);
        // Issue #3882.
        let mut editor = open(&["A line with text.", "   And another one"]);
        editor.set_selections(&[cur(1, 18)]);
        editor.delete_word_right(stop);
        assert_lines(&editor, &["A line with text.And another one"]);
    }
}

#[track_caller]
fn double_click(editor: &mut Editor, line: usize, column: usize, expected: Selection) {
    editor.select_at(Position::new(line, column), Unit::Word, false);
    assert_selections(editor, &[expected]);
}

#[test]
fn double_click_selects_a_word_or_separators() {
    // Issues #33788 and #12887.
    double_click(&mut open(&["Just some text"]), 1, 8, sel(1, 6, 1, 10));
    double_click(&mut open(&["abc def"]), 1, 5, sel(1, 5, 1, 8));
    let mut editor = open(&["// a b c 1 2 3 ~ ! @ # $ % ^ & * ( ) _ + \\ /"]);
    for (column, start, end) in [
        (20, 20, 21),
        (18, 18, 19),
        (1, 1, 3),
        (2, 1, 3),
        (42, 42, 43),
    ] {
        double_click(&mut editor, 1, column, sel(1, start, 1, end));
    }
}

#[test]
fn issue_832_dragging_after_a_double_click() {
    let marked =
        "   |/|*| |Just| |some| | | |more| | | |text| |a|+|=| |3| |+|5|-|3| |+| |7| |*|/| | |";
    let (text, ends) = parse_pipes(marked);
    let mut editor = open(&[&text]);
    double_click(&mut editor, 1, 1, sel(1, 1, 1, 4));
    let is_word = |c: char| c.is_alphanumeric();
    let chars: Vec<char> = text.chars().collect();
    for column in 2..=chars.len() + 1 {
        editor.select_at(Position::new(1, column), Unit::Word, true);
        // Inside a word the selection goes to its end.
        let inside = column > 1
            && column <= chars.len()
            && is_word(chars[column - 2])
            && is_word(chars[column - 1]);
        let expected = if column < 4 {
            4
        } else if inside {
            ends.iter()
                .map(|end| end.column)
                .find(|end| *end >= column)
                .unwrap()
        } else {
            column
        };
        assert_selections(&editor, &[sel(1, 1, 1, expected)]);
    }
}

#[test]
fn extending_goes_by_the_unit_of_the_first_click() {
    // Issue #7100.
    let mut editor = open(&["before.a", "before", "hello:", "there:"]);
    double_click(&mut editor, 3, 7, cur(3, 7));
    editor.select_at(Position::new(4, 7), Unit::Word, true);
    assert_selections(&editor, &[sel(3, 7, 4, 7)]);
    // Issue #112039.
    let mut editor = open(&["just some text", "and another line", "and another one"]);
    double_click(&mut editor, 2, 6, sel(2, 5, 2, 12));
    editor.select_at(Position::new(1, 8), Unit::Char, true);
    assert_selections(&editor, &[sel(2, 12, 1, 6)]);
    // Issue #158236.
    editor.select_at(Position::new(3, 5), Unit::Char, false);
    editor.select_at(Position::new(2, 1), Unit::Line, true);
    assert_selections(&editor, &[sel(3, 5, 2, 1)]);
}

#[test]
fn selecting_lines() {
    let mut editor = open(&["one", "two", "three", "four"]);
    let mut line = |line, extend, expected| {
        editor.select_at(Position::new(line, 2), Unit::Line, extend);
        assert_selections(&editor, &[expected]);
    };
    line(2, false, sel(2, 1, 3, 1));
    line(3, true, sel(2, 1, 4, 1));
    line(1, true, sel(3, 1, 1, 1));
    line(2, true, sel(2, 1, 3, 1));
    line(4, true, sel(2, 1, 4, 5));
}

#[test]
fn adding_and_removing_cursors() {
    let mut editor = open(&["one two", "three", "e\u{301}x"]);
    let at = |line, column| Position::new(line, column);
    editor.toggle_cursor(at(2, 3), Unit::Char);
    editor.select_at_last(at(2, 5), Unit::Char, true);
    assert_selections(&editor, &[cur(1, 1), sel(2, 3, 2, 5)]);
    editor.toggle_cursor(at(1, 6), Unit::Word);
    assert_selections(&editor, &[cur(1, 1), sel(2, 3, 2, 5), sel(1, 5, 1, 8)]);
    editor.toggle_cursor(at(2, 4), Unit::Char);
    assert_selections(&editor, &[cur(1, 1), sel(1, 5, 1, 8)]);
    // Never inside a grapheme.
    editor.select_at(at(3, 2), Unit::Char, false);
    assert_selections(&editor, &[cur(3, 1)]);
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor`
Expect: compile errors: `file not found for module` for `pointer` and `words`.

- [ ] **Step 3: Implement**

Change `crates/editor/src/columns.rs`:

```diff
--- a/crates/editor/src/columns.rs
+++ b/crates/editor/src/columns.rs
@@ -36,6 +36,16 @@ pub(crate) fn previous_grapheme(line: &str, column: usize) -> usize {
     column_at(line, byte.unwrap_or(0))
 }
 
+/// `column`, or the start of the grapheme it lies in.
+pub(crate) fn grapheme_start(line: &str, column: usize) -> usize {
+    let byte = byte_at(line, column);
+    let mut cursor = GraphemeCursor::new(byte, line.len(), true);
+    if cursor.is_boundary(line, 0).unwrap_or(true) {
+        return column_at(line, byte);
+    }
+    previous_grapheme(line, column)
+}
+
 /// Where Backspace stops: one code point back, except in an emoji, which goes whole with its
 /// skin tone, or one person at a time from a family.
 pub(crate) fn after_delete_left(line: &str, column: usize) -> usize {
```

Change `crates/editor/src/cursor.rs`:

```diff
--- a/crates/editor/src/cursor.rs
+++ b/crates/editor/src/cursor.rs
@@ -4,11 +4,20 @@
 
 use buffer::{Position, Range, Selection};
 
+/// How selecting began. Extending the selection later goes by the same unit.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum Unit {
+    Char,
+    Word,
+    Line,
+}
+
 #[derive(Debug, Clone, Copy, PartialEq, Eq)]
 pub(crate) struct Cursor {
     /// What was selected first: empty, or the word or line that was clicked. It stays selected
     /// while the selection grows to either side.
     pub(crate) start: Range,
+    pub(crate) unit: Unit,
     /// Where the cursor is.
     pub(crate) head: Position,
     /// How far, in visible columns, the cursor would be to the right (or, when negative, the left)
@@ -26,6 +35,7 @@ impl Cursor {
     pub(crate) fn from_selection(selection: Selection) -> Self {
         Self {
             start: Range::between(selection.anchor, selection.anchor),
+            unit: Unit::Char,
             head: selection.head,
             leftover: 0,
             start_leftover: 0,
```

Change `crates/editor/src/cursors.rs`:

```diff
--- a/crates/editor/src/cursors.rs
+++ b/crates/editor/src/cursors.rs
@@ -32,6 +32,10 @@ impl Cursors {
         &self.list
     }
 
+    pub(crate) fn last_added(&self) -> usize {
+        self.last_added
+    }
+
     pub(crate) fn selections(&self) -> Vec<Selection> {
         self.list.iter().map(Cursor::selection).collect()
     }
```

Change `crates/editor/src/motion.rs`:

```diff
--- a/crates/editor/src/motion.rs
+++ b/crates/editor/src/motion.rs
@@ -6,6 +6,7 @@ use buffer::{Position, TextBuffer};
 use crate::Editor;
 use crate::columns::{column_at_visible, next_grapheme, previous_grapheme, visible_column};
 use crate::cursor::Cursor;
+use crate::words::{word_end_left, word_end_right, word_start_left, word_start_right};
 
 /// Where the cursors go. The VS Code command is in the comment; with `select` it is that name plus
 /// `Select`.
@@ -31,6 +32,16 @@ pub enum Motion {
     Top,
     /// `cursorBottom`
     Bottom,
+    /// `cursorWordLeft`: the start of a word, past a single separator in front of it.
+    WordLeft,
+    /// `cursorWordStartLeft`
+    WordStartLeft,
+    /// `cursorWordEndLeft`
+    WordEndLeft,
+    /// `cursorWordRight` and `cursorWordEndRight`
+    WordRight,
+    /// `cursorWordStartRight`
+    WordStartRight,
 }
 
 impl Editor {
@@ -67,6 +78,7 @@ impl Editor {
             );
             cursor.moved(select, to, leftover)
         };
+        let separators = &self.options().word_separators;
         let to = match motion {
             Motion::Left if collapse => range.start,
             Motion::Left => left(buffer, head),
@@ -91,6 +103,15 @@ impl Editor {
                 let last = buffer.line_count();
                 Position::new(last, buffer.line_max_column(last))
             }
+            Motion::WordLeft => {
+                // Several cursors would stop at different places.
+                let skip_single = self.cursors.all().len() == 1;
+                word_start_left(buffer, separators, head, skip_single)
+            }
+            Motion::WordStartLeft => word_start_left(buffer, separators, head, false),
+            Motion::WordEndLeft => word_end_left(buffer, separators, head),
+            Motion::WordRight => word_end_right(buffer, separators, head),
+            Motion::WordStartRight => word_start_right(buffer, separators, head),
         };
         cursor.moved(select, to, 0)
     }
```

Create `crates/editor/src/pointer.rs`:

```rust
//! Selecting with the mouse. Follows `moveTo`, `line` and `word` in VS Code 1.150.0's
//! `src/vs/editor/common/cursor/cursorMoveCommands.ts`, and `CreateCursor` and
//! `LastCursorMoveToSelect` in `src/vs/editor/browser/coreCommands.ts`.

use buffer::{Position, Range};

use crate::Editor;
use crate::columns::grapheme_start;
use crate::cursor::{Cursor, Unit};
use crate::editor::line_end_or_next;
use crate::words::Words;

impl Editor {
    /// Puts the primary cursor at a place and drops the others: a click, or two or three on a
    /// word or line. With `extend` the selection reaches there, by the unit it began with.
    pub fn select_at(&mut self, at: Position, unit: Unit, extend: bool) {
        let cursor = self.selected(self.cursors.primary(), at, unit, extend);
        self.move_cursors_to(vec![cursor]);
    }

    /// The same for the cursor that was added last. The others stay.
    pub fn select_at_last(&mut self, at: Position, unit: Unit, extend: bool) {
        let mut cursors = self.cursors.all().to_vec();
        let last = self.cursors.last_added();
        cursors[last] = self.selected(cursors[last], at, unit, extend);
        self.move_cursors_to(cursors);
    }

    /// `createCursor`: adds a cursor, or removes the one that is there already.
    pub fn toggle_cursor(&mut self, at: Position, unit: Unit) {
        let added = self.selected(self.cursors.primary(), at, unit, false);
        let mut cursors = self.cursors.all().to_vec();
        let there = cursors.iter().position(|cursor| {
            let range = cursor.selection().range();
            (range.start..=range.end).contains(&added.head)
        });
        match there {
            Some(index) if cursors.len() > 1 => {
                cursors.remove(index);
            }
            _ => cursors.push(added),
        }
        self.move_cursors_to(cursors);
    }

    fn selected(&self, cursor: Cursor, at: Position, unit: Unit, extend: bool) -> Cursor {
        let at = self.buffer().clamp_position(at);
        let at = Position::new(
            at.line,
            grapheme_start(&self.buffer().line(at.line), at.column),
        );
        let unit = if extend && unit == Unit::Char {
            cursor.unit
        } else {
            unit
        };
        let selected = |start, end| Cursor {
            start: Range::between(start, end),
            unit,
            ..Cursor::at(end)
        };
        match (unit, extend) {
            (Unit::Char, _) => cursor.moved(extend, at, 0),
            (Unit::Word, false) => {
                let line = self.buffer().line(at.line);
                let words = Words::new(&line, &self.options().word_separators);
                let (start, end) = words.clicked(at.column);
                selected(Position::new(at.line, start), Position::new(at.line, end))
            }
            (Unit::Word, true) => cursor.moved(true, self.extended_by_word(cursor, at), 0),
            (Unit::Line, false) => selected(
                Position::new(at.line, 1),
                line_end_or_next(self.buffer(), at.line),
            ),
            (Unit::Line, true) => {
                let head = match at.line.cmp(&cursor.start.start.line) {
                    std::cmp::Ordering::Less => Position::new(at.line, 1),
                    std::cmp::Ordering::Equal => cursor.start.end,
                    std::cmp::Ordering::Greater => line_end_or_next(self.buffer(), at.line),
                };
                cursor.moved(true, head, 0)
            }
        }
    }

    /// Where a selection that began with a word ends when it is extended to a place.
    fn extended_by_word(&self, cursor: Cursor, at: Position) -> Position {
        let first = cursor.start;
        let in_first = |position| (first.start..=first.end).contains(&position);
        if in_first(at) {
            return Position::new(at.line, first.end.column);
        }
        let line = self.buffer().line(at.line);
        let words = Words::new(&line, &self.options().word_separators);
        let (start, end) = words.around(at.column).unwrap_or((at.column, at.column));
        let before = at <= first.start;
        let to = Position::new(at.line, if before { start } else { end });
        match (in_first(to), before) {
            (false, _) => to,
            (true, true) => Position::new(at.line, first.end.column),
            (true, false) => Position::new(at.line, first.start.column),
        }
    }
}
```

Create `crates/editor/src/words.rs`:

```rust
//! Moving, deleting and selecting by word. Follows VS Code 1.150.0's
//! `src/vs/editor/common/cursor/cursorWordOperations.ts`. Words of languages without spaces
//! (`editor.wordSegmenterLocales`) are not found.

use buffer::{Position, Range, TextBuffer};

use crate::Editor;
use crate::edit::{Change, EditKind};

/// How moving or deleting by word finds its place. The VS Code command is in the comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordStop {
    /// `deleteWordLeft` and `deleteWordRight`: like an editor, with whitespace on its own.
    Whitespace,
    /// `deleteWordStartLeft` and `deleteWordStartRight`
    Start,
    /// `deleteWordEndLeft` and `deleteWordEndRight`
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Regular,
    Separator,
    Whitespace,
}

/// A run of regular characters or of separators, as offsets in the line.
#[derive(Debug, Clone, Copy)]
struct Word {
    start: usize,
    end: usize,
    class: Class,
    /// What comes behind the word in the direction of the search.
    beyond: Class,
}

impl Word {
    /// One separator with a word right behind it, such as the dot in `.log`.
    fn is_single_separator(&self) -> bool {
        self.class == Class::Separator
            && self.end - self.start == 1
            && self.beyond == Class::Regular
    }
}

/// A line, cut into words.
pub(crate) struct Words<'a> {
    chars: Vec<char>,
    separators: &'a str,
}

impl<'a> Words<'a> {
    pub(crate) fn new(line: &str, separators: &'a str) -> Self {
        Self {
            chars: line.chars().collect(),
            separators,
        }
    }

    fn class(&self, index: usize) -> Class {
        match self.chars[index] {
            ' ' | '\t' => Class::Whitespace,
            c if self.separators.contains(c) => Class::Separator,
            _ => Class::Regular,
        }
    }

    /// The whole run around `index`, which is not whitespace.
    fn run(&self, index: usize) -> (usize, usize) {
        let class = self.class(index);
        let same = |other: &usize| self.class(*other) == class;
        let start = (0..index).rev().take_while(same).last().unwrap_or(index);
        let end = (index..self.chars.len())
            .take_while(same)
            .last()
            .unwrap_or(index)
            + 1;
        (start, end)
    }

    /// The last word that starts before an offset.
    fn before(&self, offset: usize) -> Option<Word> {
        let last = (0..offset.min(self.chars.len()))
            .rev()
            .find(|index| self.class(*index) != Class::Whitespace)?;
        let (start, end) = self.run(last);
        let beyond = start
            .checked_sub(1)
            .map_or(Class::Whitespace, |i| self.class(i));
        let class = self.class(last);
        Some(Word {
            start,
            end,
            class,
            beyond,
        })
    }

    /// The first word that ends behind an offset.
    fn after(&self, offset: usize) -> Option<Word> {
        let first =
            (offset..self.chars.len()).find(|index| self.class(*index) != Class::Whitespace)?;
        let (start, end) = self.run(first);
        let beyond = if end < self.chars.len() {
            self.class(end)
        } else {
            Class::Whitespace
        };
        let class = self.class(first);
        Some(Word {
            start,
            end,
            class,
            beyond,
        })
    }

    /// The columns a double click selects: a word, separators, or the gap between them.
    pub(crate) fn clicked(&self, column: usize) -> (usize, usize) {
        let offset = column - 1;
        let (before, after) = (self.before(offset), self.after(offset));
        let hit = [before, after].into_iter().flatten().find(|word| {
            let end = match word.class {
                Class::Regular => word.end + 1,
                _ => word.end,
            };
            (word.start..end).contains(&offset)
        });
        if let Some(word) = hit {
            return (word.start + 1, word.end + 1);
        }
        (
            before.map_or(0, |word| word.end) + 1,
            after.map_or(self.chars.len(), |word| word.start) + 1,
        )
    }

    /// The columns of the word that has `column` strictly inside it, for extending a selection.
    pub(crate) fn around(&self, column: usize) -> Option<(usize, usize)> {
        let offset = column - 1;
        let word = self.after(offset)?;
        let inside = word.class == Class::Regular && word.start < offset && offset < word.end;
        inside.then_some((word.start + 1, word.end + 1))
    }
}

/// `cursorWordStartLeft`, or `cursorWordLeft` with `skip_single`, which passes a single separator
/// in front of a word.
pub(crate) fn word_start_left(
    buffer: &TextBuffer,
    separators: &str,
    at: Position,
    skip_single: bool,
) -> Position {
    let at = end_of_line_above(buffer, at);
    let line = buffer.line(at.line);
    let words = Words::new(&line, separators);
    let mut word = words.before(at.column - 1);
    if let Some(found) = word
        && skip_single
        && found.is_single_separator()
    {
        word = words.before(found.start);
    }
    Position::new(at.line, word.map_or(0, |word| word.start) + 1)
}

/// `cursorWordEndLeft`
pub(crate) fn word_end_left(buffer: &TextBuffer, separators: &str, at: Position) -> Position {
    let at = end_of_line_above(buffer, at);
    let line = buffer.line(at.line);
    let word = end_before(&Words::new(&line, separators), at.column - 1);
    Position::new(at.line, word.unwrap_or(0) + 1)
}

/// The end of the last word that ends before an offset.
fn end_before(words: &Words, offset: usize) -> Option<usize> {
    let word = words.before(offset)?;
    if offset <= word.end {
        return Some(words.before(word.start)?.end);
    }
    Some(word.end)
}

/// `cursorWordRight`, which is also `cursorWordEndRight`: passes a single separator in front of a
/// word.
pub(crate) fn word_end_right(buffer: &TextBuffer, separators: &str, at: Position) -> Position {
    let (at, _) = start_of_line_below(buffer, at);
    let line = buffer.line(at.line);
    let words = Words::new(&line, separators);
    let mut word = words.after(at.column - 1);
    if let Some(found) = word
        && found.is_single_separator()
    {
        word = words.after(found.end);
    }
    Position::new(at.line, word.map_or(words.chars.len(), |word| word.end) + 1)
}

/// `cursorWordStartRight`
pub(crate) fn word_start_right(buffer: &TextBuffer, separators: &str, at: Position) -> Position {
    let (at, moved_down) = start_of_line_below(buffer, at);
    let line = buffer.line(at.line);
    let words = Words::new(&line, separators);
    let start = if moved_down {
        words.after(0).map(|word| word.start)
    } else {
        start_after(&words, at.column - 1)
    };
    Position::new(at.line, start.unwrap_or(words.chars.len()) + 1)
}

/// The start of the first word that starts behind an offset.
fn start_after(words: &Words, offset: usize) -> Option<usize> {
    let word = words.after(offset)?;
    if offset >= word.start {
        return Some(words.after(word.end)?.start);
    }
    Some(word.start)
}

fn end_of_line_above(buffer: &TextBuffer, at: Position) -> Position {
    if at.column == 1 && at.line > 1 {
        return Position::new(at.line - 1, buffer.line_max_column(at.line - 1));
    }
    at
}

fn start_of_line_below(buffer: &TextBuffer, at: Position) -> (Position, bool) {
    if at.column == buffer.line_max_column(at.line) && at.line < buffer.line_count() {
        return (Position::new(at.line + 1, 1), true);
    }
    (at, false)
}

impl Editor {
    /// `deleteWordLeft` and its variants.
    pub fn delete_word_left(&mut self, stop: WordStop) {
        self.delete_words(|editor, at| editor.word_to_the_left(at, stop));
    }

    /// `deleteWordRight` and its variants.
    pub fn delete_word_right(&mut self, stop: WordStop) {
        self.delete_words(|editor, at| editor.word_to_the_right(at, stop));
    }

    /// Deletes the selections, and from every plain cursor to where `target` says.
    fn delete_words(&mut self, target: impl Fn(&Editor, Position) -> Position) {
        let changes = self
            .selections()
            .iter()
            .map(|selection| {
                let mut range = selection.range();
                if range.is_empty() {
                    range = Range::between(range.start, target(self, range.start));
                }
                Change::replace(range, "")
            })
            .collect();
        self.execute(EditKind::Other, (true, true), changes);
    }

    fn word_to_the_left(&self, at: Position, stop: WordStop) -> Position {
        let buffer = self.buffer();
        let line = buffer.line(at.line);
        let words = Words::new(&line, &self.options().word_separators);
        let offset = at.column - 1;
        if stop == WordStop::Whitespace {
            // More than one space or tab goes without the word before it.
            let blanks = words.chars[..offset].iter().rev();
            let blanks = blanks.take_while(|c| matches!(c, ' ' | '\t')).count();
            if blanks > 1 {
                return Position::new(at.line, at.column - blanks);
            }
        }
        let target = match stop {
            WordStop::End => end_before(&words, offset),
            _ => words.before(offset).map(|word| word.start),
        };
        match target {
            Some(target) => Position::new(at.line, target + 1),
            None if offset > 0 => Position::new(at.line, 1),
            None => end_of_line_above(buffer, at),
        }
    }

    fn word_to_the_right(&self, at: Position, stop: WordStop) -> Position {
        let buffer = self.buffer();
        let separators = &self.options().word_separators;
        let line = buffer.line(at.line);
        let words = Words::new(&line, separators);
        let offset = at.column - 1;
        if stop == WordStop::Whitespace {
            let blanks = words.chars[offset..].iter();
            let blanks = blanks.take_while(|c| matches!(c, ' ' | '\t')).count();
            if blanks > 0 {
                return Position::new(at.line, at.column + blanks);
            }
        }
        let target = match stop {
            WordStop::Start => start_after(&words, offset),
            _ => words.after(offset).map(|word| word.end),
        };
        if let Some(target) = target {
            return Position::new(at.line, target + 1);
        }
        if offset < words.chars.len() || at.line == buffer.line_count() {
            return Position::new(at.line, words.chars.len() + 1);
        }
        // The line break goes with the indentation of the next line.
        let below = buffer.line(at.line + 1);
        let words = Words::new(&below, separators);
        let start = words.after(0).map_or(words.chars.len(), |word| word.start);
        Position::new(at.line + 1, start + 1)
    }
}
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy -p editor --all-targets -- -D warnings`, `cargo test -p editor`
Expect: 15 tests in `words` pass, and all earlier tests.

- [ ] **Step 5: Commit**

```powershell
git add crates/editor
git commit -m "feat(editor): move, delete and select by word and by line"
```

---

### Task 4: Cut, copy and paste

**Files:**
- Create: `crates/editor/src/clipboard.rs`
- Modify: `crates/editor/src/lib.rs`
- Test: `crates/editor/tests/clipboard.rs`, and a unit test in `clipboard.rs`

**Interfaces:**
- Consumes: from Task 1 `Editor`, `EditorOptions::{empty_selection_clipboard, spread_paste}`, `common::*`; from Task 2 `Editor::execute`, `Change`, `After`, `EditKind`.
- Produces, from the crate root:
  - `Clip { text: String, whole_line: bool, pieces: Vec<String> }`
  - `Clip::metadata() -> String`, `Clip::from_clipboard(String, metadata: Option<&str>) -> Clip`
  - `Editor::{copy() -> Option<Clip>, cut() -> Option<Clip>, paste(&Clip)}`. `None` means there is nothing to copy

- [ ] **Step 1: Write the failing tests**

End of the new file `crates/editor/src/clipboard.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_brings_the_pieces_back() {
        for (text, whole_line, pieces) in [
            ("line\r\n", true, vec![]),
            ("one", false, vec![]),
            ("a\nb\r\né", false, vec!["a\nb", "é"]),
        ] {
            let clip = Clip {
                text: text.into(),
                whole_line,
                pieces: pieces.into_iter().map(String::from).collect(),
            };
            let metadata = clip.metadata();
            assert_eq!(Clip::from_clipboard(text.into(), Some(&metadata)), clip);
        }
        for metadata in [None, Some(""), Some("1 1"), Some("9"), Some("text")] {
            let clip = Clip::from_clipboard("a\nbc".into(), metadata);
            assert!(!clip.whole_line && clip.pieces.is_empty(), "{metadata:?}");
        }
    }
}
```

Change `crates/editor/src/lib.rs`:

```diff
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -1,6 +1,7 @@
 //! Editor rules that need no window: cursors, selections, typing, settings, layout, scrolling and
 //! how a line is shown. Later also find and replace, and word wrap.
 
+mod clipboard;
 mod column_select;
 mod columns;
 mod cursor;
@@ -18,6 +19,7 @@ mod scrollbar;
 mod typing;
 mod words;
 
+pub use clipboard::Clip;
 pub use cursor::Unit;
 pub use display::{MAX_LINE_CHARS, display_text};
 pub use editor::Editor;
```

Create `crates/editor/tests/clipboard.rs`:

```rust
//! Cut, copy and paste. Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
//! `src/vs/editor/test/browser/controller/cursor.test.ts`, and the copy tests of
//! `src/vs/editor/test/browser/viewModel/viewModelImpl.test.ts`.

mod common;

use buffer::Selection;
use common::{assert_lines, assert_selections, cur, open, open_with, sel};
use editor::{Clip, EditorOptions};

fn line(text: &str) -> Clip {
    Clip {
        text: text.into(),
        whole_line: true,
        pieces: Vec::new(),
    }
}

fn text(text: &str, pieces: &[&str]) -> Clip {
    Clip {
        text: text.into(),
        whole_line: false,
        pieces: pieces.iter().map(|piece| (*piece).into()).collect(),
    }
}

#[track_caller]
fn copies(selections: &[Selection], expected: Option<&str>) {
    let mut editor = open(&["line1", "line2", "line3", "line4"]);
    editor.set_selections(selections);
    let copied = editor.copy().map(|clip| clip.text.replace("\r\n", "\n"));
    assert_eq!(copied.as_deref(), expected);
}

#[test]
fn copy_takes_selections_from_the_top_and_whole_lines_once() {
    copies(&[sel(3, 2, 1, 3)], Some("ne1\nline2\nl"));
    copies(&[sel(2, 2, 2, 6), sel(1, 2, 1, 6)], Some("ine1\nine2"));
    copies(&[cur(2, 2)], Some("line2\n"));
    copies(&[cur(2, 2), cur(2, 4)], Some("line2\n"));
    copies(&[cur(2, 2), sel(1, 2, 1, 4)], Some("in\nline2\n"));
}

#[test]
fn copy_without_a_selection_can_be_off() {
    let options = EditorOptions {
        empty_selection_clipboard: false,
        ..EditorOptions::default()
    };
    let mut editor = open_with(&["line1", "line2"], options);
    assert_eq!(editor.copy(), None);
    assert_eq!(editor.cut(), None);
    assert_lines(&editor, &["line1", "line2"]);
}

#[test]
fn copy_and_paste_with_several_cursors_gives_each_its_own() {
    let mut editor = open(&["one 1", "two 2", ""]);
    editor.set_selections(&[sel(2, 1, 2, 4), sel(1, 1, 1, 4)]);
    let clip = editor.cut().unwrap();
    assert_lines(&editor, &[" 1", " 2", ""]);
    editor.set_selections(&[cur(2, 3), cur(1, 3)]);
    editor.paste(&Clip::from_clipboard(
        clip.text.clone(),
        Some(&clip.metadata()),
    ));
    assert_lines(&editor, &[" 1one", " 2two", ""]);
    assert_selections(&editor, &[cur(2, 6), cur(1, 6)]);
}

#[test]
fn issue_16740_cut_takes_the_last_line() {
    let mut editor = open(&["asdasd", "qwerty"]);
    editor.set_selections(&[cur(2, 1)]);
    editor.cut();
    assert_lines(&editor, &["asdasd"]);
    let mut editor = open(&["asdasd", ""]);
    editor.set_selections(&[cur(2, 1)]);
    editor.cut();
    assert_lines(&editor, &["asdasd"]);
    editor.cut();
    assert_lines(&editor, &[""]);
}

#[test]
fn issue_128602_cut_takes_the_line_of_every_cursor() {
    let mut editor = open(&["a1", "a2", "a3"]);
    editor.set_selections(&[cur(1, 1), cur(2, 1), cur(3, 1)]);
    editor.cut();
    assert_lines(&editor, &[""]);
}

#[test]
fn a_whole_line_replaces_a_selection() {
    // Issues #10212 and #74722.
    let mut editor = open(&["line1", "line2"]);
    editor.set_selections(&[sel(2, 1, 2, 6)]);
    editor.paste(&line("line1\n"));
    assert_lines(&editor, &["line1", "line1", ""]);
    let mut editor = open(&["line1", "line sel 2", "line3"]);
    editor.set_selections(&[sel(2, 6, 2, 9)]);
    editor.paste(&line("line1\n"));
    assert_lines(&editor, &["line1", "line line1", " 2", "line3"]);
}

#[test]
fn a_whole_line_goes_above_the_cursor() {
    // Issues #85712 and #40695.
    let mut editor = open(&["abc123", ""]);
    editor.set_selections(&[cur(2, 1)]);
    editor.paste(&line("something\r\n"));
    assert_lines(&editor, &["abc123", "something", ""]);
    assert_selections(&editor, &[cur(3, 1)]);
    let mut editor = open(&["// Another line", "        return 3;"]);
    editor.set_selections(&[cur(2, 10)]);
    editor.paste(&line("// copy\n"));
    let expected = ["// Another line", "// copy", "        return 3;"];
    assert_lines(&editor, &expected);
    assert_selections(&editor, &[cur(3, 10)]);
}

#[test]
fn issue_15118_a_pasted_line_replaces_auto_whitespace() {
    let mut editor = open(&["        return 3;", "    }"]);
    editor.set_selections(&[cur(1, 18)]);
    editor.type_text("\n");
    assert_lines(&editor, &["        return 3;", "        ", "    }"]);
    editor.paste(&line("        // copy\n"));
    let expected = ["        return 3;", "        // copy", "", "    }"];
    assert_lines(&editor, &expected);
    assert_selections(&editor, &[cur(3, 1)]);
}

#[test]
fn issue_4996_every_cursor_gets_its_piece() {
    let mut editor = open(&["line1", "line2", "line3"]);
    editor.set_selections(&[cur(1, 1), cur(2, 1)]);
    editor.paste(&text("a\nb\nc\nd", &["a\nb", "c\nd"]));
    assert_lines(&editor, &["a", "bline1", "c", "dline2", "line3"]);
}

#[test]
fn lines_are_spread_when_there_is_one_for_each_cursor() {
    let all = |line: usize| sel(line, 1, line, 5);
    // Issue #16155: one line fewer than there are cursors.
    let mut editor = open(&["test", "test"]);
    editor.set_selections(&[all(1), all(2)]);
    editor.paste(&text("aaa\n", &[]));
    assert_lines(&editor, &["aaa", "", "aaa", ""]);
    // Issue #43722.
    let mut editor = open(&["test", "test"]);
    editor.set_selections(&[all(1), all(2)]);
    editor.paste(&text("aaa\r\nbbb\r\n", &[]));
    assert_lines(&editor, &["aaa", "bbb"]);
    // Issue #46440.
    for pasted in ["a\nb\nc", "a\nb\nc\n"] {
        let mut editor = open(&["line1", "line2", "line3"]);
        editor.set_selections(&[cur(1, 1), cur(2, 1), cur(3, 1)]);
        editor.paste(&text(pasted, &[]));
        assert_lines(&editor, &["aline1", "bline2", "cline3"]);
    }
}

#[test]
fn issue_256039_full_paste_still_gives_each_cursor_its_piece() {
    let options = EditorOptions {
        spread_paste: false,
        ..EditorOptions::default()
    };
    let mut editor = open_with(&["line1", "line2", "line3"], options);
    editor.set_selections(&[cur(1, 1), cur(2, 1)]);
    editor.paste(&text("line1\nline2\n", &["line1\n", "line2\n"]));
    assert_lines(&editor, &["line1", "line1", "line2", "line2", "line3"]);
    editor.undo();
    editor.paste(&text("a\nb", &[]));
    assert_lines(&editor, &["a", "bline1", "a", "bline2", "line3"]);
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor`
Expect: compile errors: `Clip` and the methods `copy`, `cut` and `paste` do not exist.

- [ ] **Step 3: Implement**

Start of `crates/editor/src/clipboard.rs`, above its tests:

```rust
//! Cut, copy and paste. Follows VS Code 1.150.0's `getPlainTextToCopy` in
//! `src/vs/editor/common/viewModel/viewModelImpl.ts`, `cut` in
//! `src/vs/editor/common/cursor/cursorDeleteOperations.ts` and `PasteOperation` in
//! `src/vs/editor/common/cursor/cursorTypeEditOperations.ts`.

use buffer::{Edit, Position, Range, Selection};

use crate::Editor;
use crate::edit::{After, Change, EditKind};

/// Copied text, and what is needed to paste it the way it was copied.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Clip {
    pub text: String,
    /// The text is the line of a single cursor without a selection. It is pasted above the line.
    pub whole_line: bool,
    /// What each cursor copied, if there were several.
    pub pieces: Vec<String>,
}

impl Clip {
    /// The part that does not fit in plain text, for the metadata of the system clipboard:
    /// `line`, or the length in bytes of each piece.
    pub fn metadata(&self) -> String {
        if self.whole_line {
            return "line".into();
        }
        let lengths: Vec<String> = self
            .pieces
            .iter()
            .map(|piece| piece.len().to_string())
            .collect();
        lengths.join(" ")
    }

    /// The reverse. Metadata that does not fit the text is ignored.
    pub fn from_clipboard(text: String, metadata: Option<&str>) -> Self {
        let metadata = metadata.unwrap_or_default();
        Self {
            whole_line: metadata == "line",
            pieces: pieces(&text, metadata).unwrap_or_default(),
            text,
        }
    }
}

fn pieces(text: &str, metadata: &str) -> Option<Vec<String>> {
    let mut pieces = Vec::new();
    let mut rest = text;
    for length in metadata.split_whitespace() {
        if !pieces.is_empty() {
            rest = rest
                .strip_prefix("\r\n")
                .or_else(|| rest.strip_prefix('\n'))?;
        }
        let length = length.parse().ok()?;
        pieces.push(rest.get(..length)?.to_owned());
        rest = &rest[length..];
    }
    rest.is_empty().then_some(pieces)
}

impl Editor {
    /// `editor.action.clipboardCopyAction`. `None` when there is nothing to copy.
    pub fn copy(&self) -> Option<Clip> {
        // Other Windows programs expect Windows line endings, whatever the file has.
        let eol = if cfg!(windows) {
            "\r\n"
        } else {
            self.buffer().eol().as_str()
        };
        let whole_lines = self.options().empty_selection_clipboard;
        let mut ranges: Vec<Range> = self.selections().iter().map(Selection::range).collect();
        ranges.sort_by_key(|range| (range.start, range.end));

        let mut pieces = Vec::new();
        let mut last_line = 0;
        for range in &ranges {
            let line = range.start.line;
            if !range.is_empty() {
                let text = self.buffer().text_in_range(*range);
                pieces.push(text.replace("\r\n", "\n").replace('\n', eol));
            } else if whole_lines && line != last_line {
                pieces.push(self.buffer().line(line).into_owned() + eol);
            }
            last_line = line;
        }
        if pieces.is_empty() {
            return None;
        }
        Some(Clip {
            text: pieces.join(eol),
            whole_line: ranges.len() == 1 && ranges[0].is_empty(),
            pieces: if pieces.len() > 1 { pieces } else { Vec::new() },
        })
    }

    /// `editor.action.clipboardCutAction`
    pub fn cut(&mut self) -> Option<Clip> {
        let clip = self.copy()?;
        let selections = self.selections();
        let mut changes: Vec<Change> = selections.iter().map(|_| Change::none()).collect();
        let mut last_cut_line = None;
        for cursor in by_start(&selections) {
            let range = selections[cursor].range();
            let cut = if !range.is_empty() {
                range
            } else if self.options().empty_selection_clipboard {
                self.whole_line(range.start.line, last_cut_line)
            } else {
                continue;
            };
            last_cut_line = Some(cut.end.line);
            changes[cursor] = Change::replace(cut, "");
        }
        self.execute(EditKind::Other, (true, true), changes);
        Some(clip)
    }

    /// A line with one of the line breaks around it. `last_cut_line` is where the cut above it
    /// ends: that one may have taken the line break already.
    fn whole_line(&self, line: usize, last_cut_line: Option<usize>) -> Range {
        let buffer = self.buffer();
        let end = Position::new(line, buffer.line_max_column(line));
        if line < buffer.line_count() {
            Range::new(line, 1, line + 1, 1)
        } else if line > 1 && last_cut_line != Some(line) {
            let above = Position::new(line - 1, buffer.line_max_column(line - 1));
            Range::between(above, end)
        } else {
            Range::between(Position::new(line, 1), end)
        }
    }

    /// `editor.action.clipboardPasteAction`
    pub fn paste(&mut self, clip: &Clip) {
        let selections = self.selections();
        let changes = if let Some(pieces) = self.spread(clip, selections.len()) {
            let mut changes: Vec<Change> = selections.iter().map(|_| Change::none()).collect();
            for (cursor, piece) in by_start(&selections).into_iter().zip(pieces) {
                changes[cursor] = Change::replace(selections[cursor].range(), piece);
            }
            changes
        } else {
            let one_line = clip.text.find('\n') == clip.text.len().checked_sub(1);
            let mut above = clip.whole_line && one_line;
            let change = |selection: &Selection| {
                let range = selection.range();
                // From the first selection with text on, the line goes into the text.
                above &= range.is_empty();
                if !above {
                    return Change::replace(range, &*clip.text);
                }
                let start = Position::new(range.start.line, 1);
                Change {
                    edits: vec![Edit::new(Range::between(start, start), &*clip.text)],
                    after: After::KeepBehind,
                    auto_whitespace: false,
                }
            };
            selections.iter().map(change).collect()
        };
        self.execute(EditKind::Other, (true, true), changes);
    }

    /// The text for each cursor, from the top down, when there is a piece or a line for each.
    fn spread(&self, clip: &Clip, cursors: usize) -> Option<Vec<String>> {
        if cursors == 1 {
            return None;
        }
        if clip.pieces.len() == cursors {
            return Some(clip.pieces.clone());
        }
        if clip.whole_line || !self.options().spread_paste {
            return None;
        }
        let text = clip.text.replace("\r\n", "\n").replace('\r', "\n");
        let lines = text.strip_suffix('\n').unwrap_or(&text).split('\n');
        let lines: Vec<String> = lines.map(str::to_owned).collect();
        (lines.len() == cursors).then_some(lines)
    }
}

/// The places of the selections in the list, from the top of the text down.
fn by_start(selections: &[Selection]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..selections.len()).collect();
    order.sort_by_key(|index| selections[*index].range().start);
    order
}
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy -p editor --all-targets -- -D warnings`, `cargo test -p editor`
Expect: 30 unit tests and 11 in `clipboard` pass, and all earlier tests.

- [ ] **Step 5: Commit**

```powershell
git add crates/editor
git commit -m "feat(editor): cut, copy and paste lines, and pieces of several cursors"
```

---

### Task 5: Adding cursors

**Files:**
- Create: `crates/editor/src/multi_cursor.rs`
- Modify: `crates/editor/src/editor.rs`, `words.rs`, `lib.rs`
- Test: `crates/editor/tests/multi_cursor.rs`

**Interfaces:**
- Consumes: from Task 1 `Editor`, `Cursor`, `motion::vertical`, `columns::byte_at`, `common::*`; from Task 3 `Words`; from Task 4 `Editor::{copy, paste}` in a test.
- Produces, on `Editor`:
  - `add_cursors(below: bool)`, `cursors_at_line_ends()`
  - `select_next_occurrence(skip: bool)`: Ctrl+D, or Ctrl+K Ctrl+D with `skip`
  - `select_all_occurrences()`
- Produces, inside the crate: `Words::{touching(column), is_whole(start, end)}`, `Occurrences`

- [ ] **Step 1: Write the failing tests**

Change `crates/editor/src/lib.rs`:

```diff
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -12,6 +12,7 @@ mod editor;
 mod indent;
 mod layout;
 mod motion;
+mod multi_cursor;
 mod options;
 mod pointer;
 mod scroll;
```

Create `crates/editor/tests/multi_cursor.rs`:

```rust
//! Adding cursors. Ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft Corporation):
//! `src/vs/editor/contrib/multicursor/test/browser/multicursor.test.ts`.

mod common;

use buffer::{Eol, Selection};
use common::{assert_lines, assert_selections, cur, open, sel};
use editor::{Clip, Editor, Motion};

const ABC: [&str; 3] = ["abc pizza", "abc house", "abc bar"];

/// Presses Ctrl+D once for every expected list of selections.
#[track_caller]
fn next(editor: &mut Editor, expected: &[&[Selection]]) {
    for expected in expected {
        editor.select_next_occurrence(false);
        assert_selections(editor, expected);
    }
}

#[test]
fn cursors_above_and_below_keep_the_visible_column() {
    let mut editor = open(&["long line", "x", "long line"]);
    editor.set_selections(&[sel(1, 5, 1, 7)]);
    editor.add_cursors(true);
    assert_selections(&editor, &[sel(1, 5, 1, 7), cur(2, 2)]);
    editor.add_cursors(true);
    assert_selections(&editor, &[sel(1, 5, 1, 7), cur(2, 2), sel(3, 5, 3, 7)]);
    editor.set_selections(&[cur(3, 4)]);
    editor.add_cursors(false);
    assert_selections(&editor, &[cur(3, 4), cur(2, 2)]);
}

#[test]
fn issue_1336_no_cursor_below_the_last_line() {
    let mut editor = open(&["abc"]);
    editor.add_cursors(true);
    assert_selections(&editor, &[cur(1, 1)]);
}

#[test]
fn issue_2205_pasting_goes_from_the_top() {
    let mut editor = open(&["abc", "def"]);
    editor.set_selections(&[cur(2, 1)]);
    editor.add_cursors(false);
    editor.paste(&Clip {
        text: "1\n2".into(),
        whole_line: false,
        pieces: vec!["1".into(), "2".into()],
    });
    assert_lines(&editor, &["1abc", "2def"]);
}

#[test]
fn cursors_at_the_ends_of_the_selected_lines() {
    for (from, expected) in [
        (sel(1, 3, 3, 2), vec![cur(1, 10), cur(2, 10), cur(3, 2)]),
        (sel(1, 3, 3, 1), vec![cur(1, 10), cur(2, 10)]),
        (cur(1, 3), vec![cur(1, 3)]),
    ] {
        let mut editor = open(&ABC);
        editor.set_selections(&[from]);
        editor.cursors_at_line_ends();
        assert_selections(&editor, &expected);
    }
}

#[test]
fn issue_8817_all_occurrences_keep_the_primary_cursor() {
    let mut editor = open(&["var x = (3 * 5)", "var y = (3 * 5)", "var z = (3 * 5)"]);
    editor.set_selections(&[sel(2, 9, 2, 16)]);
    editor.select_all_occurrences();
    let expected = [sel(2, 9, 2, 16), sel(1, 9, 1, 16), sel(3, 9, 3, 16)];
    assert_selections(&editor, &expected);
    editor.cancel();
    assert_selections(&editor, &[sel(2, 9, 2, 16)]);
}

#[test]
fn issue_23541_a_selection_over_several_lines() {
    for eol in [Eol::Lf, Eol::CrLf] {
        let mut editor = open(&["", "qwe", "rty", "", "qwe", "", "rty", "qwe", "rty"]);
        editor.set_eol(eol);
        editor.set_selections(&[sel(2, 1, 3, 4)]);
        next(&mut editor, &[&[sel(2, 1, 3, 4), sel(8, 1, 9, 4)]]);
        editor.cancel();
        assert_selections(&editor, &[sel(2, 1, 3, 4)]);
    }
}

#[test]
fn issue_6661_occurrences_that_touch() {
    let mut editor = open(&["abcabc", "abc", "abcabc"]);
    editor.set_selections(&[sel(1, 1, 1, 4)]);
    let all = [(1, 1), (1, 4), (2, 1), (3, 1), (3, 4)];
    let all = all.map(|(line, column)| sel(line, column, line, column + 3));
    next(&mut editor, &[&all[..2], &all[..3], &all[..4], &all]);
    editor.type_text("z");
    let typed = [cur(1, 2), cur(1, 3), cur(2, 2), cur(3, 2), cur(3, 3)];
    assert_selections(&editor, &typed);
    assert_lines(&editor, &["zz", "z", "zz"]);
}

#[test]
fn from_a_cursor_in_a_word() {
    let all = [sel(1, 1, 1, 4), sel(2, 1, 2, 4), sel(3, 1, 3, 4)];
    let mut editor = open(&ABC);
    editor.set_selections(&[cur(1, 2)]);
    next(&mut editor, &[&all[..1], &all[..2], &all, &all]);
    for start in [[sel(1, 1, 1, 4), cur(2, 2)], [cur(1, 2), sel(2, 1, 2, 4)]] {
        editor.set_selections(&start);
        next(&mut editor, &[&all[..2], &all, &all]);
    }
    editor.set_selections(&[cur(1, 2), cur(2, 2), cur(3, 1)]);
    next(&mut editor, &[&all, &all]);
}

#[test]
fn from_cursors_in_different_words() {
    let mut editor = open(&ABC);
    editor.set_selections(&[cur(1, 6), cur(2, 6), cur(3, 6)]);
    let words = [sel(1, 5, 1, 10), sel(2, 5, 2, 10), sel(3, 5, 3, 8)];
    next(&mut editor, &[&words, &words]);
}

#[test]
fn issue_20651_a_word_is_whole_and_a_selection_is_not() {
    let mut editor = open(&["test", "testte", "Test", "testte", "test"]);
    editor.set_selections(&[cur(1, 1)]);
    let whole = [sel(1, 1, 1, 5), sel(5, 1, 5, 5)];
    next(&mut editor, &[&whole[..1], &whole, &whole]);
    let all = [1, 2, 3, 4, 5].map(|line| sel(line, 1, line, 5));
    editor.set_selections(&all[..1]);
    next(&mut editor, &[&all[..2], &all[..3], &all[..4], &all, &all]);
}

#[test]
fn skipping_an_occurrence() {
    let mut editor = open(&ABC);
    editor.set_selections(&[sel(1, 1, 1, 4)]);
    next(&mut editor, &[&[sel(1, 1, 1, 4), sel(2, 1, 2, 4)]]);
    editor.select_next_occurrence(true);
    assert_selections(&editor, &[sel(1, 1, 1, 4), sel(3, 1, 3, 4)]);
}

#[test]
fn a_move_ends_the_search() {
    let mut editor = open(&["ab abx", "ab"]);
    editor.set_selections(&[cur(1, 1)]);
    next(&mut editor, &[&[sel(1, 1, 1, 3)]]);
    editor.move_cursors(Motion::Right, false);
    editor.move_cursors(Motion::LineStart, true);
    // Now it is a selection, so it need not be a whole word.
    next(&mut editor, &[&[sel(1, 3, 1, 1), sel(1, 4, 1, 6)]]);
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor`
Expect: a compile error: `file not found for module` for `multi_cursor`.

- [ ] **Step 3: Implement**

Change `crates/editor/src/editor.rs`:

```diff
--- a/crates/editor/src/editor.rs
+++ b/crates/editor/src/editor.rs
@@ -8,6 +8,7 @@ use crate::column_select::ColumnSelect;
 use crate::cursor::Cursor;
 use crate::cursors::Cursors;
 use crate::edit::EditKind;
+use crate::multi_cursor::Occurrences;
 
 /// How many cursor positions [`Editor::cursor_undo`] remembers.
 const CURSOR_UNDO_LIMIT: usize = 50;
@@ -27,6 +28,7 @@ pub struct Editor {
     pub(crate) last_edit: EditKind,
     /// Lines that got only whitespace from Enter or Tab. The next edit elsewhere removes it.
     pub(crate) auto_whitespace: Vec<usize>,
+    pub(crate) occurrences: Option<Occurrences>,
 }
 
 impl Editor {
@@ -40,6 +42,7 @@ impl Editor {
             cursor_history: Vec::new(),
             last_edit: EditKind::Other,
             auto_whitespace: Vec::new(),
+            occurrences: None,
         }
     }
 
```

Create `crates/editor/src/multi_cursor.rs`:

```rust
//! Adding cursors: above and below, at line ends and at other occurrences of the selected text.
//! Follows VS Code 1.150.0's `src/vs/editor/contrib/multicursor/browser/multicursor.ts`.

use buffer::{Position, Range, Selection, TextBuffer};

use crate::Editor;
use crate::columns::byte_at;
use crate::cursor::Cursor;
use crate::motion::vertical;
use crate::words::Words;

/// What Ctrl+D looks for. It holds until the text or the cursors change in another way.
#[derive(Debug)]
pub(crate) struct Occurrences {
    needle: Needle,
    /// The word under the cursor, which the first Ctrl+D only selects.
    word: Option<Selection>,
    version: u64,
    selections: Vec<Selection>,
}

#[derive(Debug)]
struct Needle {
    /// The lines of the text.
    lines: Vec<String>,
    /// Match whole words only, and tell capitals from small letters.
    exact: bool,
}

impl Editor {
    /// `editor.action.insertCursorAbove`, or `insertCursorBelow` with `below`.
    pub fn add_cursors(&mut self, below: bool) {
        let mut cursors = Vec::new();
        for cursor in self.cursors.all() {
            let shift = |from, leftover| {
                vertical(
                    self.buffer(),
                    self.tab_size(),
                    from,
                    leftover,
                    below,
                    1,
                    false,
                )
            };
            let (start, start_leftover) = shift(cursor.start.start, cursor.start_leftover);
            let (head, leftover) = shift(cursor.head, cursor.leftover);
            cursors.push(*cursor);
            cursors.push(Cursor {
                start_leftover,
                leftover,
                ..Cursor::from_selection(Selection::new(start, head))
            });
        }
        self.move_cursors_to(cursors);
    }

    /// `editor.action.insertCursorAtEndOfEachLineSelected`
    pub fn cursors_at_line_ends(&mut self) {
        let mut cursors = Vec::new();
        for range in self.selections().iter().map(Selection::range) {
            for line in range.start.line..range.end.line {
                let end = self.buffer().line_max_column(line);
                cursors.push(Cursor::at(Position::new(line, end)));
            }
            if !range.is_empty() && range.end.column > 1 {
                cursors.push(Cursor::at(range.end));
            }
        }
        if !cursors.is_empty() {
            self.move_cursors_to(cursors);
        }
    }

    /// `editor.action.addSelectionToNextFindMatch`, or `moveSelectionToNextFindMatch` with `skip`,
    /// which lets go of the last one.
    pub fn select_next_occurrence(&mut self, skip: bool) {
        let mut session = match self.take_occurrences() {
            Some(session) => session,
            None if !skip && !self.selects_one_text() => {
                let words = self.selections().into_iter().map(|selection| {
                    Cursor::from_selection(self.word_at(selection).unwrap_or(selection))
                });
                return self.move_cursors_to(words.collect());
            }
            None => match self.find_occurrences() {
                Some(session) => session,
                None => return,
            },
        };
        let mut selections = self.selections();
        let next = session.word.take().or_else(|| {
            let last = selections.last()?.range();
            let range = session
                .needle
                .next(self.buffer(), self.separators(), last.end)?;
            Some(Selection::new(range.start, range.end))
        });
        if let Some(next) = next {
            if skip {
                selections.pop();
            }
            selections.push(next);
            let cursors = selections.into_iter().map(Cursor::from_selection);
            self.move_cursors_to(cursors.collect());
        }
        session.version = self.version();
        session.selections = self.selections();
        self.occurrences = Some(session);
    }

    /// `editor.action.selectHighlights` and `editor.action.changeAll`. The primary cursor stays
    /// where it is.
    pub fn select_all_occurrences(&mut self) {
        let session = self.take_occurrences().or_else(|| self.find_occurrences());
        let Some(Occurrences { needle, .. }) = session else {
            return;
        };
        let mut found = needle.all(self.buffer(), self.separators());
        let primary = self.primary().range();
        let touches = |range: &Range| range.start <= primary.end && primary.start <= range.end;
        if let Some(index) = found.iter().position(touches) {
            found.swap(0, index);
        }
        let select = |range: Range| Cursor::from_selection(Selection::new(range.start, range.end));
        if !found.is_empty() {
            self.move_cursors_to(found.into_iter().map(select).collect());
        }
    }

    fn separators(&self) -> &str {
        &self.options().word_separators
    }

    /// The search of the last Ctrl+D, if nothing has changed since.
    fn take_occurrences(&mut self) -> Option<Occurrences> {
        let session = self.occurrences.take()?;
        let same = session.version == self.version() && session.selections == self.selections();
        same.then_some(session)
    }

    /// Starts a search for the selected text, or for the word at a single cursor.
    fn find_occurrences(&self) -> Option<Occurrences> {
        let primary = self.primary();
        let is_word = primary.range().is_empty();
        let word = if is_word {
            Some(self.word_at(primary)?)
        } else {
            None
        };
        let range = word.unwrap_or(primary).range();
        let text = self.buffer().text_in_range(range).replace("\r\n", "\n");
        Some(Occurrences {
            needle: Needle {
                lines: text.split('\n').map(str::to_owned).collect(),
                exact: is_word && self.cursors.all().len() == 1,
            },
            word,
            version: self.version(),
            selections: Vec::new(),
        })
    }

    /// The word at a cursor without a selection.
    fn word_at(&self, selection: Selection) -> Option<Selection> {
        let Position { line, column } = selection.head;
        if selection.anchor != selection.head {
            return None;
        }
        let text = self.buffer().line(line);
        let (start, end) = Words::new(&text, self.separators()).touching(column)?;
        Some(Selection::new(
            Position::new(line, start),
            Position::new(line, end),
        ))
    }

    /// Whether there is one cursor, or all have selected the same text.
    fn selects_one_text(&self) -> bool {
        let ranges: Vec<Range> = self.selections().iter().map(Selection::range).collect();
        let text = |range: &Range| self.buffer().text_in_range(*range).to_lowercase();
        let first = text(&ranges[0]);
        let same = |range: &Range| !range.is_empty() && text(range) == first;
        ranges[1..].iter().all(same)
    }
}

impl Needle {
    /// The first match at or behind a place, from the start again after the end of the text.
    fn next(&self, buffer: &TextBuffer, separators: &str, from: Position) -> Option<Range> {
        let count = buffer.line_count();
        (0..=count).find_map(|passed| {
            let line = (from.line - 1 + passed) % count + 1;
            let column = if passed == 0 { from.column } else { 1 };
            self.in_line(buffer, separators, Position::new(line, column))
        })
    }

    fn all(&self, buffer: &TextBuffer, separators: &str) -> Vec<Range> {
        let mut found = Vec::new();
        let mut at = Position::new(1, 1);
        while at.line <= buffer.line_count() {
            match self.in_line(buffer, separators, at) {
                Some(range) => {
                    at = range.end;
                    found.push(range);
                }
                None => at = Position::new(at.line + 1, 1),
            }
        }
        found
    }

    /// The first match that starts on the line of `from`, at or behind it.
    fn in_line(&self, buffer: &TextBuffer, separators: &str, from: Position) -> Option<Range> {
        let [first, others @ ..] = &*self.lines else {
            return None;
        };
        let last_line = from.line + others.len();
        if last_line > buffer.line_count() {
            return None;
        }
        let line = buffer.line(from.line);
        let mut rest = &line[byte_at(&line, from.column)..];
        let mut column = from.column;
        loop {
            let behind = self.strip(rest, first);
            let end = match behind {
                Some(_) if others.is_empty() => Some(column + first.chars().count()),
                Some("") => self.end_column(buffer, from.line + 1, others),
                _ => None,
            };
            if let Some(end) = end
                && (!self.exact || Words::new(&line, separators).is_whole(column - 1, end - 1))
            {
                return Some(Range::new(from.line, column, last_line, end));
            }
            let mut chars = rest.chars();
            chars.next()?;
            rest = chars.as_str();
            column += 1;
        }
    }

    /// The column behind the match, if the lines from `line` on are `others`.
    fn end_column(&self, buffer: &TextBuffer, line: usize, others: &[String]) -> Option<usize> {
        let (last, middle) = others.split_last()?;
        for (index, expected) in middle.iter().enumerate() {
            if self.strip(&buffer.line(line + index), expected) != Some("") {
                return None;
            }
        }
        self.strip(&buffer.line(line + middle.len()), last)?;
        Some(last.chars().count() + 1)
    }

    /// `text` without `start`, if it begins with it.
    fn strip<'a>(&self, text: &'a str, start: &str) -> Option<&'a str> {
        if self.exact {
            return text.strip_prefix(start);
        }
        let mut rest = text.chars();
        for expected in start.chars() {
            let actual = rest.next()?;
            if actual != expected && !actual.to_lowercase().eq(expected.to_lowercase()) {
                return None;
            }
        }
        Some(rest.as_str())
    }
}
```

Change `crates/editor/src/words.rs`:

```diff
--- a/crates/editor/src/words.rs
+++ b/crates/editor/src/words.rs
@@ -116,6 +116,16 @@ impl<'a> Words<'a> {
         })
     }
 
+    /// The columns of the word that touches a column, for finding its occurrences.
+    pub(crate) fn touching(&self, column: usize) -> Option<(usize, usize)> {
+        let offset = column - 1;
+        [self.before(offset), self.after(offset)]
+            .into_iter()
+            .flatten()
+            .find(|word| word.class == Class::Regular && (word.start..=word.end).contains(&offset))
+            .map(|word| (word.start + 1, word.end + 1))
+    }
+
     /// The columns a double click selects: a word, separators, or the gap between them.
     pub(crate) fn clicked(&self, column: usize) -> (usize, usize) {
         let offset = column - 1;
@@ -143,6 +153,14 @@ impl<'a> Words<'a> {
         let inside = word.class == Class::Regular && word.start < offset && offset < word.end;
         inside.then_some((word.start + 1, word.end + 1))
     }
+
+    /// Whether a match at these offsets is a whole word.
+    pub(crate) fn is_whole(&self, start: usize, end: usize) -> bool {
+        let regular = |index: usize| self.class(index) == Class::Regular;
+        let left = start == 0 || !regular(start - 1) || !regular(start);
+        let right = end == self.chars.len() || !regular(end) || !regular(end - 1);
+        left && right
+    }
 }
 
 /// `cursorWordStartLeft`, or `cursorWordLeft` with `skip_single`, which passes a single separator
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy -p editor --all-targets -- -D warnings`, `cargo test -p editor`
Expect: 12 tests in `multi_cursor` pass, and all earlier tests.

- [ ] **Step 5: Commit**

```powershell
git add crates/editor
git commit -m "feat(editor): add cursors above, below, at line ends and at occurrences"
```

---

### Task 6: Rules for drawing and scrolling to the cursor

**Files:**
- Modify: `crates/editor/src/display.rs`, `options.rs`, `scroll.rs`, `lib.rs`
- Modify: `crates/ui/src/editor_view.rs`, only to keep it compiling with the new `LineNumbers`
- Test: unit tests in `display.rs`, `options.rs` and `scroll.rs`

**Interfaces:**
- Consumes: from Tasks 1 and 3 `columns::{byte_at, grapheme_start, is_full_width, next_grapheme}`.
- Produces, from the crate root:
  - `display_offset(line: &str, tab_size, column) -> usize`: where a column starts in `display_text`, in bytes
  - `display_columns(line: &str, tab_size, offset) -> (usize, usize)`: the columns before and after the character drawn at that byte
  - `LineNumbers::{Off, On, Relative, Interval}` with `at(line, cursor, line_count) -> Option<usize>`; `EditorOptions::line_numbers` has this type
  - `reveal(position: f64, view: f64, target: Range<f64>) -> f64`, `drag_scroll_speed(distance: f64, view: f64) -> f64`, both in lines or pixels of one axis

- [ ] **Step 1: Write the failing tests**

Change `crates/editor/src/display.rs`:

```diff
--- a/crates/editor/src/display.rs
+++ b/crates/editor/src/display.rs
@@ -101,4 +119,31 @@ mod tests {
         assert_eq!(cut.chars().count(), 10_001);
         assert!(cut.ends_with("x…"));
     }
+
+    #[test]
+    fn columns_and_offsets_in_the_display_text() {
+        let line = "a\t\u{202e}é\u{301}x";
+        assert_eq!(display_text(line, 4), "a   [U+202E]é\u{301}x");
+        let offsets: Vec<usize> = (1..=7).map(|c| display_offset(line, 4, c)).collect();
+        assert_eq!(offsets, [0, 1, 4, 12, 14, 16, 17]);
+        for (offset, columns) in [
+            (0, (1, 2)),
+            (1, (2, 3)),
+            (3, (2, 3)),
+            (11, (3, 4)),
+            (12, (4, 6)),
+            (14, (4, 6)),
+            (16, (6, 7)),
+            (17, (7, 7)),
+        ] {
+            assert_eq!(display_columns(line, 4, offset), columns, "{offset}");
+        }
+    }
+
+    #[test]
+    fn columns_behind_the_cut_of_a_long_line() {
+        let line = "x".repeat(10_005);
+        assert_eq!(display_offset(&line, 4, 10_004), 10_000);
+        assert_eq!(display_columns(&line, 4, 10_000), (10_001, 10_001));
+    }
 }
```

Change `crates/editor/src/lib.rs`:

```diff
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -22,11 +22,13 @@ mod words;
 
 pub use clipboard::Clip;
 pub use cursor::Unit;
-pub use display::{MAX_LINE_CHARS, display_text};
+pub use display::{MAX_LINE_CHARS, display_columns, display_offset, display_text};
 pub use editor::Editor;
 pub use layout::{EditorLayout, LayoutInput};
 pub use motion::Motion;
-pub use options::{EditorOptions, FontOptions};
-pub use scroll::{Scroll, ScrollSize, visible_lines, wheel_pixels, wheel_scroll};
+pub use options::{EditorOptions, FontOptions, LineNumbers};
+pub use scroll::{
+    Scroll, ScrollSize, drag_scroll_speed, reveal, visible_lines, wheel_pixels, wheel_scroll,
+};
 pub use scrollbar::Scrollbar;
 pub use words::WordStop;
```

Change `crates/editor/src/options.rs`:

```diff
--- a/crates/editor/src/options.rs
+++ b/crates/editor/src/options.rs
@@ -175,4 +201,14 @@ mod tests {
         );
         assert_eq!(families(""), ["Consolas", "Courier New"]);
     }
+
+    #[test]
+    fn line_numbers_go_by_the_cursor() {
+        let numbers = |kind: LineNumbers| [8, 9, 10, 11, 12].map(|line| kind.at(line, 9, 12));
+        assert_eq!(numbers(LineNumbers::Off), [None; 5]);
+        assert_eq!(numbers(LineNumbers::On), [8, 9, 10, 11, 12].map(Some));
+        assert_eq!(numbers(LineNumbers::Relative), [1, 9, 1, 2, 3].map(Some));
+        let interval = [None, Some(9), Some(10), None, Some(12)];
+        assert_eq!(numbers(LineNumbers::Interval), interval);
+    }
 }
```

Change `crates/editor/src/scroll.rs`:

```diff
--- a/crates/editor/src/scroll.rs
+++ b/crates/editor/src/scroll.rs
@@ -172,4 +195,20 @@ mod tests {
         assert_eq!(wheel_scroll(-30.0, 1.0, false), (30.0, 0.0));
         assert_eq!(wheel_scroll(0.0, -30.0, true), (0.0, 150.0));
     }
+
+    #[test]
+    fn revealing_scrolls_as_little_as_possible() {
+        assert_eq!(reveal(100.0, 50.0, 110.0..130.0), 100.0, "in view already");
+        assert_eq!(reveal(100.0, 50.0, 90.0..110.0), 90.0);
+        assert_eq!(reveal(100.0, 50.0, 140.0..160.0), 110.0);
+        assert_eq!(reveal(100.0, 50.0, 120.0..200.0), 120.0, "does not fit");
+    }
+
+    #[test]
+    fn dragging_further_out_scrolls_faster() {
+        assert_eq!(drag_scroll_speed(1.0, 10.0), 30.0);
+        assert_eq!(drag_scroll_speed(1.0, 40.0), 80.0);
+        assert_eq!(drag_scroll_speed(2.0, 40.0), 160.0);
+        assert_eq!(drag_scroll_speed(5.0, 40.0), 480.0);
+    }
 }
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor`
Expect: compile errors: `unresolved imports` for `display_columns`, `display_offset`, `LineNumbers`, `drag_scroll_speed` and `reveal`.

- [ ] **Step 3: Implement**

Change `crates/editor/src/display.rs`:

```diff
--- a/crates/editor/src/display.rs
+++ b/crates/editor/src/display.rs
@@ -3,66 +3,84 @@
 
 use std::fmt::Write;
 
+use crate::columns::{byte_at, grapheme_start, is_full_width, next_grapheme};
+
 /// `editor.stopRenderingLineAfter`.
 pub const MAX_LINE_CHARS: usize = 10_000;
 
 /// The text to draw for a line: tabs as spaces, control characters visible, and cut with `…` when
 /// it is very long. The result has no line breaks or control characters.
 pub fn display_text(line: &str, tab_size: usize) -> String {
-    let tab_size = tab_size.max(1);
     let mut text = String::with_capacity(line.len());
-    let mut column = 0;
+    let mut visible = 0;
     for (index, c) in line.chars().enumerate() {
         if index == MAX_LINE_CHARS {
             text.push('…');
             break;
         }
-        column += match c {
-            '\t' => {
-                let width = tab_size - column % tab_size;
-                text.extend(std::iter::repeat_n(' ', width));
-                width
-            }
-            '\0'..='\u{1f}' => {
-                // Unicode has a picture for each of these, in the same order.
-                text.push(char::from_u32(0x2400 + c as u32).unwrap_or('\u{fffd}'));
-                1
-            }
-            '\u{7f}' => {
-                text.push('\u{2421}');
-                1
-            }
-            '\u{85}' | '\u{2028}' | '\u{2029}' | '\u{feff}' => {
-                text.push('\u{fffd}');
+        visible += push_char(&mut text, c, visible, tab_size.max(1));
+    }
+    text
+}
+
+/// Adds a character as it is drawn. Returns how many cells wide it is.
+fn push_char(text: &mut String, c: char, visible: usize, tab_size: usize) -> usize {
+    match c {
+        '\t' => {
+            let width = tab_size - visible % tab_size;
+            text.extend(std::iter::repeat_n(' ', width));
+            width
+        }
+        '\0'..='\u{1f}' => {
+            // Unicode has a picture for each of these, in the same order.
+            text.push(char::from_u32(0x2400 + c as u32).unwrap_or('\u{fffd}'));
+            1
+        }
+        '\u{7f}' => {
+            text.push('\u{2421}');
+            1
+        }
+        '\u{85}' | '\u{2028}' | '\u{2029}' | '\u{feff}' => {
+            text.push('\u{fffd}');
+            1
+        }
+        '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}'..='\u{200f}' | '\u{61c}' => {
+            // Writing to a String cannot fail.
+            let _ = write!(text, "[U+{:04X}]", c as u32);
+            8
+        }
+        _ => {
+            text.push(c);
+            // VS Code also counts characters that take two UTF-16 units there.
+            if c.len_utf16() == 2 || is_full_width(c) {
+                2
+            } else {
                 1
             }
-            '\u{202a}'..='\u{202e}'
-            | '\u{2066}'..='\u{2069}'
-            | '\u{200e}'..='\u{200f}'
-            | '\u{61c}' => {
-                // Writing to a String cannot fail.
-                let _ = write!(text, "[U+{:04X}]", c as u32);
-                8
-            }
-            _ => {
-                text.push(c);
-                if is_wide(c) { 2 } else { 1 }
-            }
-        };
+        }
     }
-    text
 }
 
-/// VS Code's `isFullWidthCharacter`, plus characters that take two UTF-16 units there.
-fn is_wide(c: char) -> bool {
-    c.len_utf16() == 2
-        || matches!(
-            c,
-            '\u{2e80}'..='\u{d7af}'
-                | '\u{f900}'..='\u{faff}'
-                | '\u{ff01}'..='\u{ff5e}'
-                | '\u{ffe0}'..='\u{ffe6}'
-        )
+/// Where a column starts in the display text, in bytes. Columns that are cut off start at the `…`.
+pub fn display_offset(line: &str, tab_size: usize, column: usize) -> usize {
+    let column = column.min(MAX_LINE_CHARS + 1);
+    display_text(&line[..byte_at(line, column)], tab_size).len()
+}
+
+/// The columns before and after the character that is drawn at a byte of the display text. Behind
+/// the text both are the end of the line.
+pub fn display_columns(line: &str, tab_size: usize, offset: usize) -> (usize, usize) {
+    let mut text = String::new();
+    let (mut visible, mut column) = (0, 1);
+    for c in line.chars().take(MAX_LINE_CHARS) {
+        visible += push_char(&mut text, c, visible, tab_size.max(1));
+        if text.len() > offset {
+            let start = grapheme_start(line, column);
+            return (start, next_grapheme(line, start));
+        }
+        column += 1;
+    }
+    (column, column)
 }
 
 #[cfg(test)]
```

Change `crates/editor/src/options.rs`:

```diff
--- a/crates/editor/src/options.rs
+++ b/crates/editor/src/options.rs
@@ -7,11 +7,37 @@ const DEFAULT_FONT_SIZE: f32 = 14.0;
 const GOLDEN_LINE_HEIGHT_RATIO: f32 = 1.35;
 const MINIMUM_LINE_HEIGHT: f32 = 8.0;
 
+/// `editor.lineNumbers`.
+#[derive(Clone, Copy, Debug, PartialEq, Eq)]
+pub enum LineNumbers {
+    Off,
+    On,
+    /// How far each line is from the cursor.
+    Relative,
+    /// The cursor's line, every tenth line and the last line.
+    Interval,
+}
+
+impl LineNumbers {
+    /// The number to show at a line. `cursor` is the line of the primary cursor.
+    pub fn at(self, line: usize, cursor: usize, line_count: usize) -> Option<usize> {
+        match self {
+            LineNumbers::Off => None,
+            LineNumbers::On => Some(line),
+            LineNumbers::Relative if line == cursor => Some(line),
+            LineNumbers::Relative => Some(line.abs_diff(cursor)),
+            LineNumbers::Interval => {
+                let shown = line == cursor || line.is_multiple_of(10) || line == line_count;
+                shown.then_some(line)
+            }
+        }
+    }
+}
+
 #[derive(Debug, Clone, PartialEq)]
 pub struct EditorOptions {
     pub font: FontOptions,
-    /// `editor.lineNumbers`: on or off. Relative and interval need a cursor (P08).
-    pub line_numbers: bool,
+    pub line_numbers: LineNumbers,
     pub tab_size: usize,
     /// `editor.insertSpaces`: indent with spaces.
     pub insert_spaces: bool,
@@ -33,7 +59,7 @@ impl Default for EditorOptions {
     fn default() -> Self {
         Self {
             font: FontOptions::default(),
-            line_numbers: true,
+            line_numbers: LineNumbers::On,
             tab_size: 4,
             insert_spaces: true,
             use_tab_stops: true,
```

Change `crates/editor/src/scroll.rs`:

```diff
--- a/crates/editor/src/scroll.rs
+++ b/crates/editor/src/scroll.rs
@@ -68,6 +68,29 @@ impl Scroll {
     }
 }
 
+/// The position nearest to `position` that shows `target` in a view of this size. A target that does
+/// not fit is shown from its start.
+pub fn reveal(position: f64, view: f64, target: Range<f64>) -> f64 {
+    if target.start < position || target.end - target.start > view {
+        target.start
+    } else {
+        position.max(target.end - view)
+    }
+}
+
+/// How fast to scroll while the mouse selects outside the view, in lines per second. Both numbers
+/// are in lines. VS Code's `TopBottomDragScrollingOperation` in
+/// `src/vs/editor/browser/controller/dragScrolling.ts`.
+pub fn drag_scroll_speed(distance: f64, view: f64) -> f64 {
+    if distance <= 1.5 {
+        (view * (1.0 + distance)).max(30.0)
+    } else if distance <= 3.0 {
+        (view * (2.0 + distance)).max(60.0)
+    } else {
+        (view * (7.0 + distance)).max(200.0)
+    }
+}
+
 /// The lines at least partly in view. Lines start at 1; the end is not included.
 pub fn visible_lines(scroll: &Scroll, line_height: f64, line_count: usize) -> Range<usize> {
     let first = (scroll.top / line_height).floor() as usize + 1;
```

Change `crates/ui/src/editor_view.rs`:

```diff
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -4,8 +4,8 @@
 
 use buffer::{TextBuffer, TextModel};
 use editor::{
-    EditorLayout, EditorOptions, LayoutInput, MAX_LINE_CHARS, Scroll, ScrollSize, Scrollbar,
-    display_text, visible_lines, wheel_pixels, wheel_scroll,
+    EditorLayout, EditorOptions, LayoutInput, LineNumbers, MAX_LINE_CHARS, Scroll, ScrollSize,
+    Scrollbar, display_text, visible_lines, wheel_pixels, wheel_scroll,
 };
 use gpui::{
     App, Axis, Bounds, ContentMask, Context, CursorStyle, DispatchPhase, Entity, Hitbox,
@@ -96,7 +96,7 @@ impl EditorView {
         let layout = EditorLayout::compute(LayoutInput {
             width: bounds.size.width.as_f32(),
             glyph_margin_width: font.line_height,
-            line_numbers: self.options.line_numbers,
+            line_numbers: self.options.line_numbers != LineNumbers::Off,
             line_count: buffer.line_count(),
             min_digits: EditorLayout::MIN_DIGITS,
             digit_width: font.digit_width,
@@ -113,7 +113,7 @@ impl EditorView {
         for line in visible_lines(&self.scroll, line_height, buffer.line_count()) {
             // Subtract as f64: both numbers can be too large for f32, the result is not.
             let y = bounds.top() + px(((line - 1) as f64 * line_height - self.scroll.top()) as f32);
-            if self.options.line_numbers {
+            if self.options.line_numbers != LineNumbers::Off {
                 let number = shape(line.to_string(), &font, colors::EDITOR_LINE_NUMBER, window);
                 numbers.push((window.pixel_snap_point(point(numbers_left, y)), number));
             }
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy -p editor -p ui --all-targets -- -D warnings`, `cargo test -p editor -p ui`
Expect: 35 unit tests in `editor` and 23 in `ui` pass, and all earlier tests.

- [ ] **Step 5: Commit**

```powershell
git add crates/editor crates/ui
git commit -m "feat(editor): map columns to drawn text, and add relative line numbers"
```

---

### Task 7: Draw cursors and selections

**Files:**
- Create: `crates/ui/src/editor_shapes.rs`
- Modify: `crates/ui/src/editor_view.rs`, `lib.rs`, `shell.rs`
- Test: unit tests in `editor_shapes.rs` and `editor_view.rs`

**Interfaces:**
- Consumes: from Task 1 `Editor`; from Task 6 `display_offset`, `LineNumbers`; from P07 `EditorFont`, `Scroll`, and the colours `EDITOR_CURSOR`, `EDITOR_CURRENT_LINE`, `EDITOR_SELECTION`, `EDITOR_SELECTION_INACTIVE`, `EDITOR_LINE_NUMBER_ACTIVE`.
- Produces:
  - `EditorView::new(TextBuffer, EditorOptions, &mut Context<EditorView>)`; `EditorView` implements `Focusable`
  - fields `editor: Editor`, `focused: bool`, `cursor_visible: bool`, `blink: Option<Task<()>>`; method `restart_blink(cx)`
  - `shape_line(line, &Window) -> Option<(String, ShapedLine)>`: a line as drawn, and its text
  - `editor_shapes::Strip { top, left, right }` and `selection_quads(&[Strip], line_height, slack) -> Vec<(Bounds, Corners)>`
  - test helper `look(&view, cx, |view| …)`
  - `ui` re-exports `LineNumbers`

- [ ] **Step 1: Write the failing tests**

End of the new file `crates/ui/src/editor_shapes.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    /// Which corners are round: top left, top right, bottom right, bottom left.
    fn round(strips: &[(f32, f32)]) -> Vec<[bool; 4]> {
        let strips: Vec<Strip> = strips
            .iter()
            .enumerate()
            .map(|(line, (left, right))| Strip {
                top: px(line as f32 * 19.0),
                left: px(*left),
                right: px(*right),
            })
            .collect();
        selection_quads(&strips, px(19.0), px(2.0))
            .into_iter()
            .map(|(_, c)| [c.top_left, c.top_right, c.bottom_right, c.bottom_left])
            .map(|corners| corners.map(|corner| corner > px(0.0)))
            .collect()
    }

    #[test]
    fn outer_corners_are_round() {
        assert_eq!(round(&[(0.0, 50.0)]), [[true; 4]]);
        // From the middle of a line to the middle of the third.
        let rounded = [
            [true, true, false, false],
            [true, true, true, false],
            [false, false, true, true],
        ];
        assert_eq!(round(&[(30.0, 80.0), (0.0, 100.0), (0.0, 40.0)]), rounded);
        // Edges that almost line up.
        let rounded = [[true, true, false, false], [false, false, true, true]];
        assert_eq!(round(&[(0.0, 50.0), (0.0, 51.0)]), rounded);
    }
}
```

Change `crates/ui/src/editor_view.rs`:

```diff
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -577,4 +744,50 @@ mod tests {
         cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
         close_to(scroll(&view, cx).top(), 189_981.0 / 2.0);
     }
+
+    /// Lets pending work finish, such as drawing, and looks at the view.
+    fn look<R>(
+        view: &Entity<EditorView>,
+        cx: &mut VisualTestContext,
+        read: impl FnOnce(&EditorView) -> R,
+    ) -> R {
+        cx.run_until_parked();
+        cx.update(|_, cx| read(view.read(cx)))
+    }
+
+    #[gpui::test]
+    fn the_cursor_blinks(cx: &mut TestAppContext) {
+        let (view, cx) = open("text", cx);
+        let visible = |cx: &mut VisualTestContext| look(&view, cx, |view| view.cursor_visible);
+        assert!(visible(cx));
+        cx.executor().advance_clock(Duration::from_millis(500));
+        assert!(!visible(cx));
+        cx.executor().advance_clock(Duration::from_millis(500));
+        assert!(visible(cx));
+    }
+
+    #[gpui::test]
+    fn without_focus_nothing_blinks(cx: &mut TestAppContext) {
+        let (view, cx) = open("text", cx);
+        assert!(look(&view, cx, |view| view.focused && view.blink.is_some()));
+        cx.deactivate_window();
+        assert!(look(&view, cx, |view| !view.focused && view.blink.is_none()));
+    }
+
+    #[gpui::test]
+    fn selections_in_every_place_can_be_drawn(cx: &mut TestAppContext) {
+        let (view, cx) = open("one\n\n\ttwo 漢\nthree", cx);
+        let at = Position::new;
+        cx.update(|_, cx| {
+            view.update(cx, |view, cx| {
+                view.editor.set_selections(&[
+                    Selection::new(at(1, 2), at(3, 7)),
+                    Selection::new(at(4, 3), at(4, 1)),
+                    Selection::new(at(4, 6), at(4, 6)),
+                ]);
+                cx.notify();
+            });
+        });
+        assert_eq!(look(&view, cx, |view| view.editor.selections().len()), 3);
+    }
 }
```

Change `crates/ui/src/lib.rs`:

```diff
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -2,6 +2,7 @@
 
 mod colors;
 mod editor_font;
+mod editor_shapes;
 mod editor_view;
 mod layout;
 mod scroll_test;
@@ -15,8 +16,8 @@ use std::rc::Rc;
 use std::time::Duration;
 
 use buffer::{Eol, TextBuffer};
-pub use editor::{EditorOptions, FontOptions};
-use gpui::{App, TitlebarOptions, WindowOptions, prelude::*, px, size};
+pub use editor::{EditorOptions, FontOptions, LineNumbers};
+use gpui::{App, Focusable, TitlebarOptions, WindowOptions, prelude::*, px, size};
 use gpui_platform::application;
 use state::StateStore;
 
@@ -74,8 +75,11 @@ pub fn run(options: RunOptions) {
                 let editor = text.map(|text| {
                     // As in VS Code on Windows, text without line breaks gets CRLF.
                     let buffer = TextBuffer::new(&text, Eol::CrLf);
-                    cx.new(|_| EditorView::new(buffer, editor))
+                    cx.new(|cx| EditorView::new(buffer, editor, cx))
                 });
+                if let Some(editor) = &editor {
+                    window.focus(&editor.focus_handle(cx), cx);
+                }
                 if let (Some(duration), Some(editor)) = (scroll_test, &editor) {
                     scroll_test::start(editor.clone(), duration, window);
                 }
```

Change `crates/ui/src/shell.rs`:

```diff
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -164,7 +164,7 @@ mod tests {
     fn the_editor_fills_the_editor_area(cx: &mut TestAppContext) {
         let (_shell, cx) = cx.add_window_view(|window, cx| {
             let buffer = buffer::TextBuffer::new("hello", buffer::Eol::Lf);
-            let editor = cx.new(|_| EditorView::new(buffer, Default::default()));
+            let editor = cx.new(|cx| EditorView::new(buffer, Default::default(), cx));
             Shell::new(Some(editor), window, cx)
         });
         cx.simulate_resize(size(px(1200.0), px(800.0)));
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui`
Expect: compile errors: `selection_quads`, `Strip` and the field `editor` do not exist, and `EditorView::new` takes 2 arguments.

- [ ] **Step 3: Implement**

Start of `crates/ui/src/editor_shapes.rs`, above its tests:

```rust
//! The shape of a selection. Follows VS Code 1.150.0's
//! `src/vs/editor/browser/viewParts/selections/selections.ts`, without the rounded inner corners.

use gpui::{Bounds, Corners, Pixels, point, px, size};

/// `editor.roundedSelection`.
const RADIUS: Pixels = px(3.0);

/// The part of a selection on one line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strip {
    pub top: Pixels,
    pub left: Pixels,
    pub right: Pixels,
}

/// The rectangles to paint for the strips of one selection, from the top down. A corner is round
/// unless the strip above or below covers it. Edges closer than `slack` count as aligned.
pub fn selection_quads(
    strips: &[Strip],
    line_height: Pixels,
    slack: Pixels,
) -> Vec<(Bounds<Pixels>, Corners<Pixels>)> {
    let corner = |neighbour: Option<&Strip>, x: Pixels| {
        let covers = |strip: &Strip| strip.left - slack <= x && x <= strip.right + slack;
        if neighbour.is_some_and(covers) {
            px(0.0)
        } else {
            RADIUS
        }
    };
    let quad = |(index, strip): (usize, &Strip)| {
        let above = index.checked_sub(1).and_then(|above| strips.get(above));
        let below = strips.get(index + 1);
        let bounds = Bounds::new(
            point(strip.left, strip.top),
            size(strip.right - strip.left, line_height),
        );
        let corners = Corners {
            top_left: corner(above, strip.left),
            top_right: corner(above, strip.right),
            bottom_right: corner(below, strip.right),
            bottom_left: corner(below, strip.left),
        };
        (bounds, corners)
    };
    strips.iter().enumerate().map(quad).collect()
}
```

Change `crates/ui/src/editor_view.rs`:

```diff
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -2,20 +2,24 @@
 //! `src/vs/editor/browser/viewParts/{viewLines,lineNumbers}` and
 //! `src/vs/editor/common/viewLayout/viewLayout.ts`.
 
-use buffer::{TextBuffer, TextModel};
+use std::time::Duration;
+
+use buffer::TextBuffer;
 use editor::{
-    EditorLayout, EditorOptions, LayoutInput, LineNumbers, MAX_LINE_CHARS, Scroll, ScrollSize,
-    Scrollbar, display_text, visible_lines, wheel_pixels, wheel_scroll,
+    Editor, EditorLayout, EditorOptions, LayoutInput, LineNumbers, MAX_LINE_CHARS, Scroll,
+    ScrollSize, Scrollbar, display_offset, display_text, visible_lines, wheel_pixels, wheel_scroll,
 };
 use gpui::{
-    App, Axis, Bounds, ContentMask, Context, CursorStyle, DispatchPhase, Entity, Hitbox,
-    HitboxBehavior, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
-    Point, Render, ScrollDelta, ScrollEvent, ShapedLine, SharedString, TextAlign, Window, canvas,
-    div, fill, point, prelude::*, px, rgba, size,
+    App, Axis, Bounds, ContentMask, Context, Corners, CursorStyle, DispatchPhase, Entity,
+    FocusHandle, Focusable, Hitbox, HitboxBehavior, IntoElement, MouseButton, MouseDownEvent,
+    MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, ScrollDelta, ScrollEvent, ShapedLine,
+    SharedString, Task, TextAlign, Window, canvas, div, fill, point, prelude::*, px, rgb, rgba,
+    size,
 };
 
 use crate::colors;
 use crate::editor_font::EditorFont;
+use crate::editor_shapes::{Strip, selection_quads};
 
 const VERTICAL_SCROLLBAR_WIDTH: f64 = 14.0;
 const HORIZONTAL_SCROLLBAR_HEIGHT: f64 = 12.0;
@@ -23,7 +27,10 @@ const HORIZONTAL_SCROLLBAR_HEIGHT: f64 = 12.0;
 const SCROLL_BEYOND_LAST_COLUMN: f64 = 4.0;
 /// Dragging this far from the scrollbar puts the content back, as Windows scrollbars do.
 const DRAG_RESET_DISTANCE: f64 = 140.0;
-
+/// How long the cursor is visible, and how long it is not.
+const BLINK_INTERVAL: Duration = Duration::from_millis(500);
+/// `editor.cursorWidth` for a line.
+const CURSOR_WIDTH: Pixels = px(2.0);
 /// A slider being dragged.
 struct Drag {
     axis: Axis,
@@ -52,14 +59,18 @@ fn along(point: Point<Pixels>, axis: Axis) -> (f64, f64) {
 }
 
 pub struct EditorView {
-    model: TextModel,
-    options: EditorOptions,
+    editor: Editor,
     /// Measured when first drawn.
     font: Option<EditorFont>,
     scroll: Scroll,
     /// The widest line drawn so far. Measuring every line of a large file would take too long.
     max_line_width: f64,
     drag: Option<Drag>,
+    focus: FocusHandle,
+    /// Whether keys go to this editor: it has the focus, and its window is the active one.
+    focused: bool,
+    cursor_visible: bool,
+    blink: Option<Task<()>>,
 }
 
 /// Everything one frame paints.
@@ -69,81 +80,178 @@ struct Frame {
     lines: Vec<(Point<Pixels>, ShapedLine)>,
     numbers: Vec<(Point<Pixels>, ShapedLine)>,
     numbers_width: Pixels,
+    current_lines: Vec<Bounds<Pixels>>,
+    selections: Vec<(Bounds<Pixels>, Corners<Pixels>)>,
+    cursors: Vec<Bounds<Pixels>>,
     editor: Hitbox,
     text: Hitbox,
     bars: Vec<Bar>,
 }
 
 impl EditorView {
-    pub fn new(buffer: TextBuffer, options: EditorOptions) -> Self {
+    pub fn new(buffer: TextBuffer, options: EditorOptions, cx: &mut Context<Self>) -> Self {
         Self {
-            model: TextModel::new(buffer),
-            options,
+            editor: Editor::new(buffer, options),
             font: None,
             scroll: Scroll::default(),
             max_line_width: 0.0,
             drag: None,
+            focus: cx.focus_handle(),
+            focused: false,
+            cursor_visible: true,
+            blink: None,
         }
     }
 
     fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window) -> Frame {
+        let options = self.editor.options();
         let font = self
             .font
-            .get_or_insert_with(|| EditorFont::resolve(&self.options.font, window))
+            .get_or_insert_with(|| EditorFont::resolve(&options.font, window))
             .clone();
         // Cheap: a clone shares the text.
-        let buffer = self.model.buffer().clone();
+        let buffer = self.editor.buffer().clone();
         let layout = EditorLayout::compute(LayoutInput {
             width: bounds.size.width.as_f32(),
             glyph_margin_width: font.line_height,
-            line_numbers: self.options.line_numbers != LineNumbers::Off,
+            line_numbers: options.line_numbers != LineNumbers::Off,
             line_count: buffer.line_count(),
             min_digits: EditorLayout::MIN_DIGITS,
             digit_width: font.digit_width,
             decorations_width: EditorLayout::DECORATIONS_WIDTH,
         });
+        let (line_numbers, tab_size) = (options.line_numbers, options.tab_size);
+        let content = Bounds::new(
+            point(bounds.left() + px(layout.content_left), bounds.top()),
+            size(px(layout.content_width), bounds.size.height),
+        );
         let view_height = f64::from(bounds.size.height.as_f32());
+        let line_height = f64::from(font.line_height);
         self.resize(&layout, view_height, &font, buffer.line_count());
 
-        let line_height = f64::from(font.line_height);
-        let text_left = bounds.left() + px(layout.content_left - self.scroll.left() as f32);
+        let text_left = content.left() - px(self.scroll.left() as f32);
         let numbers_left = bounds.left() + px(layout.line_numbers_left);
-        let mut lines = Vec::new();
-        let mut numbers = Vec::new();
-        for line in visible_lines(&self.scroll, line_height, buffer.line_count()) {
+        let selections = self.editor.selections();
+        let primary = selections[0].head.line;
+        let only_cursors = selections.iter().all(|s| s.range().is_empty());
+        let mut frame = Frame {
+            line_height: px(font.line_height),
+            content,
+            lines: Vec::new(),
+            numbers: Vec::new(),
+            numbers_width: px(layout.line_numbers_width),
+            current_lines: Vec::new(),
+            selections: Vec::new(),
+            cursors: Vec::new(),
+            // Order matters: later hitboxes lie on top.
+            editor: window.insert_hitbox(bounds, HitboxBehavior::Normal),
+            text: window.insert_hitbox(content, HitboxBehavior::Normal),
+            bars: Vec::new(),
+        };
+        let mut strips = vec![Vec::new(); selections.len()];
+        let visible = visible_lines(&self.scroll, line_height, buffer.line_count());
+        let mut width = 0.0_f64;
+        for line in visible.clone() {
             // Subtract as f64: both numbers can be too large for f32, the result is not.
             let y = bounds.top() + px(((line - 1) as f64 * line_height - self.scroll.top()) as f32);
-            if self.options.line_numbers != LineNumbers::Off {
-                let number = shape(line.to_string(), &font, colors::EDITOR_LINE_NUMBER, window);
-                numbers.push((window.pixel_snap_point(point(numbers_left, y)), number));
+            if let Some(number) = line_numbers.at(line, primary, buffer.line_count()) {
+                let color = if line == primary {
+                    colors::EDITOR_LINE_NUMBER_ACTIVE
+                } else {
+                    colors::EDITOR_LINE_NUMBER
+                };
+                let number = shape(number.to_string(), &font, color, window);
+                let origin = window.pixel_snap_point(point(numbers_left, y));
+                frame.numbers.push((origin, number));
             }
-            // One more than is drawn, so the cut shows.
-            let start = buffer.line_prefix(line, MAX_LINE_CHARS + 1);
-            let text = display_text(&start, self.options.tab_size);
-            if !text.is_empty() {
-                let text = shape(text, &font, colors::EDITOR_FG, window);
-                self.max_line_width = self.max_line_width.max(f64::from(text.width().as_f32()));
-                lines.push((window.pixel_snap_point(point(text_left, y)), text));
+            // Without a font there is no line, but the font is there by now.
+            let Some((text, shaped)) = self.shape_line(line, window) else {
+                continue;
+            };
+            width = width.max(f64::from(shaped.width().as_f32()));
+            let origin = window.pixel_snap_point(point(text_left, y));
+            let x = |column| origin.x + shaped.x_for_index(display_offset(&text, tab_size, column));
+            for (index, selection) in selections.iter().enumerate() {
+                let range = selection.range();
+                if selection.head.line == line {
+                    let cursor = cursor_bounds(x(selection.head.column), origin.y, content, &font);
+                    frame.cursors.push(cursor);
+                    if only_cursors {
+                        let row = point(content.left(), origin.y);
+                        let row = Bounds::new(row, size(content.size.width, frame.line_height));
+                        frame.current_lines.push(row);
+                    }
+                }
+                if range.is_empty() || !(range.start.line..=range.end.line).contains(&line) {
+                    continue;
+                }
+                let starts_here = line == range.start.line;
+                let ends_here = line == range.end.line;
+                if ends_here && range.end.column == 1 {
+                    continue;
+                }
+                let left = if starts_here {
+                    x(range.start.column)
+                } else {
+                    origin.x
+                };
+                let right = if ends_here {
+                    x(range.end.column)
+                } else {
+                    // The line break counts as one character.
+                    origin.x + shaped.width() + px(font.char_width)
+                };
+                let top = origin.y;
+                strips[index].push(Strip { top, left, right });
             }
+            if !shaped.text.is_empty() {
+                frame.lines.push((origin, shaped));
+            }
+        }
+        frame.current_lines.dedup();
+        for strips in &strips {
+            let slack = px(font.char_width / 4.0);
+            let quads = selection_quads(strips, frame.line_height, slack);
+            frame.selections.extend(quads);
         }
+        // With the whole text in view, its width is known again.
+        self.max_line_width = if visible == (1..buffer.line_count() + 1) {
+            width
+        } else {
+            self.max_line_width.max(width)
+        };
         // Again, now that the width of these lines is known.
         self.resize(&layout, view_height, &font, buffer.line_count());
+        frame.bars = self.bars(content, window);
+        frame
+    }
 
-        let content = Bounds::new(
-            point(bounds.left() + px(layout.content_left), bounds.top()),
-            size(px(layout.content_width), bounds.size.height),
-        );
-        Frame {
-            line_height: px(font.line_height),
-            content,
-            lines,
-            numbers,
-            numbers_width: px(layout.line_numbers_width),
-            // Order matters: later hitboxes lie on top.
-            editor: window.insert_hitbox(bounds, HitboxBehavior::Normal),
-            text: window.insert_hitbox(content, HitboxBehavior::Normal),
-            bars: self.bars(content, window),
-        }
+    /// A line as it is drawn, and the part of its text that is.
+    fn shape_line(&self, line: usize, window: &Window) -> Option<(String, ShapedLine)> {
+        let font = self.font.as_ref()?;
+        // One more than is drawn, so the cut shows.
+        let text = self.editor.buffer().line_prefix(line, MAX_LINE_CHARS + 1);
+        let display = display_text(&text, self.editor.options().tab_size);
+        let shaped = shape(display, font, colors::EDITOR_FG, window);
+        Some((text.into(), shaped))
+    }
+
+    fn restart_blink(&mut self, cx: &mut Context<Self>) {
+        self.cursor_visible = true;
+        self.blink = self.focused.then(|| {
+            cx.spawn(async move |view, cx| {
+                loop {
+                    cx.background_executor().timer(BLINK_INTERVAL).await;
+                    let blink = view.update(cx, |view, cx| {
+                        view.cursor_visible = !view.cursor_visible;
+                        cx.notify();
+                    });
+                    if blink.is_err() {
+                        break;
+                    }
+                }
+            })
+        });
     }
 
     /// Scrolls by pixels. Returns whether anything moved.
@@ -271,7 +379,7 @@ impl EditorView {
         let content_width = self.max_line_width
             + SCROLL_BEYOND_LAST_COLUMN * f64::from(font.char_width)
             + VERTICAL_SCROLLBAR_WIDTH;
-        let below_last_line = if self.options.scroll_beyond_last_line {
+        let below_last_line = if self.editor.options().scroll_beyond_last_line {
             (view_height - line_height).max(0.0)
         } else if content_width > view_width {
             HORIZONTAL_SCROLLBAR_HEIGHT
@@ -287,6 +395,20 @@ impl EditorView {
     }
 }
 
+/// The cursor before a character. It starts one pixel early where there is room, as in VS Code.
+fn cursor_bounds(
+    x: Pixels,
+    top: Pixels,
+    content: Bounds<Pixels>,
+    font: &EditorFont,
+) -> Bounds<Pixels> {
+    let x = if x > content.left() { x - px(1.0) } else { x };
+    Bounds::new(
+        point(x.round(), top),
+        size(CURSOR_WIDTH, px(font.line_height)),
+    )
+}
+
 /// GPUI keeps the result for the next frame, so a line that stays in view is shaped once.
 fn shape(text: String, font: &EditorFont, color: u32, window: &Window) -> ShapedLine {
     let text = SharedString::from(text);
@@ -303,6 +425,11 @@ fn paint(
     window: &mut Window,
     cx: &mut App,
 ) {
+    let EditorView {
+        focused,
+        cursor_visible,
+        ..
+    } = *view.read(cx);
     // Painting a line only fails when a glyph cannot be drawn; the rest is still worth showing.
     window.with_content_mask(Some(ContentMask { bounds }), |window| {
         for (origin, number) in &frame.numbers {
@@ -322,6 +449,17 @@ fn paint(
             bounds: frame.content,
         }),
         |window| {
+            for line in &frame.current_lines {
+                window.paint_quad(fill(*line, rgba(colors::EDITOR_CURRENT_LINE)));
+            }
+            let color = if focused {
+                colors::EDITOR_SELECTION
+            } else {
+                colors::EDITOR_SELECTION_INACTIVE
+            };
+            for (bounds, corners) in &frame.selections {
+                window.paint_quad(fill(*bounds, rgba(color)).corner_radii(*corners));
+            }
             for (origin, line) in &frame.lines {
                 let _ = line.paint(
                     *origin,
@@ -332,6 +470,11 @@ fn paint(
                     cx,
                 );
             }
+            if focused && cursor_visible {
+                for cursor in &frame.cursors {
+                    window.paint_quad(fill(*cursor, rgb(colors::EDITOR_CURSOR)));
+                }
+            }
         },
     );
     paint_scrollbars(view, &frame, window, cx);
@@ -424,36 +567,60 @@ fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
     });
 }
 
+impl Focusable for EditorView {
+    fn focus_handle(&self, _cx: &App) -> FocusHandle {
+        self.focus.clone()
+    }
+}
+
 impl Render for EditorView {
-    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
+    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
+        // GPUI draws the window again when either of these changes.
+        let focused = self.focus.is_focused(window) && window.is_window_active();
+        if focused != self.focused {
+            self.focused = focused;
+            self.restart_blink(cx);
+        }
         let (view, painted): (Entity<Self>, Entity<Self>) = (cx.entity(), cx.entity());
-        div().debug_selector(|| "editor".into()).size_full().child(
-            canvas(
-                move |bounds, window, cx| view.update(cx, |view, _| view.prepaint(bounds, window)),
-                move |bounds, frame, window, cx| paint(&painted, bounds, frame, window, cx),
+        div()
+            .debug_selector(|| "editor".into())
+            // This also takes the focus when the mouse goes down here.
+            .track_focus(&self.focus)
+            .size_full()
+            .child(
+                canvas(
+                    move |bounds, window, cx| {
+                        view.update(cx, |view, _| view.prepaint(bounds, window))
+                    },
+                    move |bounds, frame, window, cx| paint(&painted, bounds, frame, window, cx),
+                )
+                .size_full(),
             )
-            .size_full(),
-        )
     }
 }
 
 #[cfg(test)]
 mod tests {
-    use buffer::Eol;
+    use buffer::{Eol, Position, Selection};
     use gpui::{
         Modifiers, MouseButton, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, size,
     };
 
     use super::*;
 
-    /// An editor of 852 x 477 px. GPUI's test font is 0.6 em wide, so 8.4 px at 14 px.
+    /// An editor of 852 x 477 px with the focus. GPUI's test font is 0.6 em wide, so 8.4 px at
+    /// 14 px.
     fn open<'a>(
         text: &str,
         cx: &'a mut TestAppContext,
     ) -> (Entity<EditorView>, &'a mut VisualTestContext) {
         let buffer = TextBuffer::new(text, Eol::Lf);
-        let (view, cx) =
-            cx.add_window_view(|_, _| EditorView::new(buffer, EditorOptions::default()));
+        let (view, cx) = cx.add_window_view(|window, cx| {
+            let view = EditorView::new(buffer, EditorOptions::default(), cx);
+            window.focus(&view.focus, cx);
+            window.activate_window();
+            view
+        });
         cx.simulate_resize(size(px(852.0), px(477.0)));
         cx.run_until_parked();
         (view, cx)
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy -p ui --all-targets -- -D warnings`, `cargo test -p ui`
Expect: 27 tests pass.

- [ ] **Step 5: Look at it**

Run: `cargo run -p app -- README.md`
Expect: a blinking cursor before the first character, a slightly lighter first line, and a brighter number 1. Click another window: the cursor disappears. There are no keys yet.

- [ ] **Step 6: Commit**

```powershell
git add crates/ui
git commit -m "feat(ui): draw cursors, selections and the current line"
```

---

### Task 8: Keys, and scrolling to the cursor

**Files:**
- Create: `crates/ui/src/editor_keys.rs`
- Modify: `crates/ui/src/editor_view.rs`, `lib.rs`
- Test: unit tests in `editor_keys.rs` and `editor_view.rs`

**Interfaces:**
- Consumes: all commands of `Editor` from Tasks 1 to 5, `Clip`, `Motion`, `WordStop`; `reveal` from Task 6; `EditorView`, `shape_line`, `restart_blink` and `look` from Task 7.
- Produces:
  - `editor_keys::bind(&mut App)`, the action `RunCommand(&'static str)`, `EditorView::run(id: &str, cx) -> bool`
  - `Reveal::{Nothing, All, Top, Bottom, Last, LastInCenter}`, `EditorView::changed(Reveal, cx)`: call it after every command
  - `x_at(Position, &Window) -> (f64, f64)`: distance from the start of the line, and the line's width
  - `editor_view::tests::open(text, cx)` is now `pub`, binds the keys, and gives the editor the focus

- [ ] **Step 1: Write the failing tests**

End of the new file `crates/ui/src/editor_keys.rs`:

```rust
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
```

Change `crates/ui/src/editor_view.rs`:

```diff
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -610,11 +719,12 @@ mod tests {
 
     /// An editor of 852 x 477 px with the focus. GPUI's test font is 0.6 em wide, so 8.4 px at
     /// 14 px.
-    fn open<'a>(
+    pub fn open<'a>(
         text: &str,
         cx: &'a mut TestAppContext,
     ) -> (Entity<EditorView>, &'a mut VisualTestContext) {
         let buffer = TextBuffer::new(text, Eol::Lf);
+        cx.update(crate::editor_keys::bind);
         let (view, cx) = cx.add_window_view(|window, cx| {
             let view = EditorView::new(buffer, EditorOptions::default(), cx);
             window.focus(&view.focus, cx);
@@ -756,14 +866,18 @@ mod tests {
     }
 
     #[gpui::test]
-    fn the_cursor_blinks(cx: &mut TestAppContext) {
+    fn the_cursor_blinks_and_is_visible_after_a_key(cx: &mut TestAppContext) {
         let (view, cx) = open("text", cx);
         let visible = |cx: &mut VisualTestContext| look(&view, cx, |view| view.cursor_visible);
         assert!(visible(cx));
         cx.executor().advance_clock(Duration::from_millis(500));
         assert!(!visible(cx));
-        cx.executor().advance_clock(Duration::from_millis(500));
+        cx.simulate_keystrokes("right");
+        assert!(visible(cx));
+        cx.executor().advance_clock(Duration::from_millis(400));
         assert!(visible(cx));
+        cx.executor().advance_clock(Duration::from_millis(100));
+        assert!(!visible(cx));
     }
 
     #[gpui::test]
@@ -775,19 +889,38 @@ mod tests {
     }
 
     #[gpui::test]
-    fn selections_in_every_place_can_be_drawn(cx: &mut TestAppContext) {
-        let (view, cx) = open("one\n\n\ttwo 漢\nthree", cx);
-        let at = Position::new;
-        cx.update(|_, cx| {
-            view.update(cx, |view, cx| {
-                view.editor.set_selections(&[
-                    Selection::new(at(1, 2), at(3, 7)),
-                    Selection::new(at(4, 3), at(4, 1)),
-                    Selection::new(at(4, 6), at(4, 6)),
-                ]);
-                cx.notify();
-            });
-        });
-        assert_eq!(look(&view, cx, |view| view.editor.selections().len()), 3);
+    fn moving_the_cursor_scrolls_it_into_view(cx: &mut TestAppContext) {
+        let (view, cx) = open(&ten_thousand_lines(), cx);
+        cx.simulate_keystrokes("pagedown");
+        // 25 whole lines in view, so line 24, with the line below it.
+        assert_eq!(scroll(&view, cx).top(), 0.0);
+        cx.simulate_keystrokes("down");
+        assert_eq!(scroll(&view, cx).top(), 26.0 * 19.0 - 477.0);
+        cx.simulate_keystrokes("ctrl-end");
+        assert_eq!(scroll(&view, cx).top(), 10_001.0 * 19.0 - 477.0);
+        cx.simulate_keystrokes("ctrl-home");
+        assert_eq!(scroll(&view, cx).top(), 0.0);
+        // All text is selected, and nothing scrolls.
+        cx.simulate_keystrokes("ctrl-a");
+        assert_eq!(scroll(&view, cx).top(), 0.0);
+    }
+
+    #[gpui::test]
+    fn the_end_of_a_long_line_scrolls_into_view(cx: &mut TestAppContext) {
+        let (view, cx) = open(&format!("{}\nx", "x".repeat(200)), cx);
+        cx.simulate_keystrokes("end");
+        // The end of the line and 15 px, left of the vertical scrollbar.
+        let width = 852.0 - 70.0 - 14.0;
+        close_to(scroll(&view, cx).left(), 200.0 * 8.4 + 15.0 - width);
+        cx.simulate_keystrokes("home");
+        assert_eq!(scroll(&view, cx).left(), 0.0);
+    }
+
+    #[gpui::test]
+    fn a_shorter_text_is_narrower_again(cx: &mut TestAppContext) {
+        let (view, cx) = open(&"x".repeat(200), cx);
+        cx.simulate_keystrokes("ctrl-a delete");
+        let width = scroll(&view, cx).size().content_width;
+        close_to(width, 4.0 * 8.4 + 14.0);
     }
 }
```

Change `crates/ui/src/lib.rs`:

```diff
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -2,6 +2,7 @@
 
 mod colors;
 mod editor_font;
+mod editor_keys;
 mod editor_shapes;
 mod editor_view;
 mod layout;
@@ -49,6 +50,7 @@ pub fn run(options: RunOptions) {
     } = options;
     let store = open_store(user_data_dir).map(Rc::new);
     application().run(move |cx: &mut App| {
+        editor_keys::bind(cx);
         let (window_bounds, display_id) = window_state::initial(store.as_deref(), cx);
         let window = cx.open_window(
             WindowOptions {
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui`
Expect: compile errors: `KEYS`, `EditorView` and `bind` are not found in `editor_keys.rs`.

- [ ] **Step 3: Implement**

Start of `crates/ui/src/editor_keys.rs`, above its tests:

```rust
//! The editor's keys and the commands they run, with VS Code 1.150.0's ids and its keys for
//! Windows. P10 puts the commands in a registry and reads the keys from a file.

use editor::{Clip, Motion, WordStop};
use gpui::{Action, App, ClipboardItem, Context, KeyBinding};

use crate::editor_view::{EditorView, Reveal};

/// Runs the command with this id in the editor that has the focus.
#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = editor, no_json)]
pub struct RunCommand(pub &'static str);

/// Keys, and the id of the command.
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

/// Binds the keys. They work while an editor has the focus.
pub fn bind(cx: &mut App) {
    let bind = |&(keys, id)| KeyBinding::new(keys, RunCommand(id), Some("Editor"));
    cx.bind_keys(KEYS.iter().map(bind));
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
        let editor = &mut self.editor;
        let mut reveal = Reveal::All;
        match id {
            "cancelSelection" => editor.cancel(),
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
```

Change `crates/ui/src/editor_view.rs`:

```diff
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -4,7 +4,7 @@
 
 use std::time::Duration;
 
-use buffer::TextBuffer;
+use buffer::{Position, Selection, TextBuffer};
 use editor::{
     Editor, EditorLayout, EditorOptions, LayoutInput, LineNumbers, MAX_LINE_CHARS, Scroll,
     ScrollSize, Scrollbar, display_offset, display_text, visible_lines, wheel_pixels, wheel_scroll,
@@ -19,6 +19,7 @@ use gpui::{
 
 use crate::colors;
 use crate::editor_font::EditorFont;
+use crate::editor_keys::RunCommand;
 use crate::editor_shapes::{Strip, selection_quads};
 
 const VERTICAL_SCROLLBAR_WIDTH: f64 = 14.0;
@@ -31,6 +32,25 @@ const DRAG_RESET_DISTANCE: f64 = 140.0;
 const BLINK_INTERVAL: Duration = Duration::from_millis(500);
 /// `editor.cursorWidth` for a line.
 const CURSOR_WIDTH: Pixels = px(2.0);
+/// Space that stays visible beside the cursor when the text scrolls sideways to it.
+const REVEAL_LEFT: f64 = 30.0;
+const REVEAL_RIGHT: f64 = 15.0;
+
+/// What scrolls into view after a command.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub enum Reveal {
+    Nothing,
+    /// All cursors, if they fit.
+    All,
+    /// The selection nearest to the start or the end of the text.
+    Top,
+    Bottom,
+    /// The selection that was added last.
+    Last,
+    /// The same, in the middle of the view if it was outside.
+    LastInCenter,
+}
+
 /// A slider being dragged.
 struct Drag {
     axis: Axis,
@@ -59,13 +79,15 @@ fn along(point: Point<Pixels>, axis: Axis) -> (f64, f64) {
 }
 
 pub struct EditorView {
-    editor: Editor,
+    pub editor: Editor,
     /// Measured when first drawn.
     font: Option<EditorFont>,
     scroll: Scroll,
     /// The widest line drawn so far. Measuring every line of a large file would take too long.
     max_line_width: f64,
     drag: Option<Drag>,
+    /// Scrolls when the text is drawn next: only then are its size and font known.
+    reveal: Option<Reveal>,
     focus: FocusHandle,
     /// Whether keys go to this editor: it has the focus, and its window is the active one.
     focused: bool,
@@ -96,6 +118,7 @@ impl EditorView {
             scroll: Scroll::default(),
             max_line_width: 0.0,
             drag: None,
+            reveal: None,
             focus: cx.focus_handle(),
             focused: false,
             cursor_visible: true,
@@ -127,7 +150,15 @@ impl EditorView {
         );
         let view_height = f64::from(bounds.size.height.as_f32());
         let line_height = f64::from(font.line_height);
+        self.editor
+            .set_view_lines((view_height / line_height) as usize);
         self.resize(&layout, view_height, &font, buffer.line_count());
+        if let Some(reveal) = self.reveal.take() {
+            let width = self.reveal(reveal, window);
+            self.max_line_width = self.max_line_width.max(width);
+            self.resize(&layout, view_height, &font, buffer.line_count());
+            self.scroll_to_reveal(reveal, window);
+        }
 
         let text_left = content.left() - px(self.scroll.left() as f32);
         let numbers_left = bounds.left() + px(layout.line_numbers_left);
@@ -236,6 +267,23 @@ impl EditorView {
         Some((text.into(), shaped))
     }
 
+    /// How far a place is from the start of its line, and the width of that line.
+    fn x_at(&self, at: Position, window: &Window) -> (f64, f64) {
+        let Some((text, shaped)) = self.shape_line(at.line, window) else {
+            return (0.0, 0.0);
+        };
+        let offset = display_offset(&text, self.editor.options().tab_size, at.column);
+        let x = shaped.x_for_index(offset);
+        (f64::from(x.as_f32()), f64::from(shaped.width().as_f32()))
+    }
+
+    /// Draws again after a command, with the cursor visible.
+    pub fn changed(&mut self, reveal: Reveal, cx: &mut Context<Self>) {
+        self.reveal = Some(reveal);
+        self.restart_blink(cx);
+        cx.notify();
+    }
+
     fn restart_blink(&mut self, cx: &mut Context<Self>) {
         self.cursor_visible = true;
         self.blink = self.focused.then(|| {
@@ -254,6 +302,63 @@ impl EditorView {
         });
     }
 
+    /// The places that must come into view: from the first to the last.
+    fn revealed(&self, reveal: Reveal) -> Option<(Position, Position)> {
+        let selections = self.editor.selections();
+        let ends = |selection: &Selection| {
+            let range = selection.range();
+            (range.start, range.end)
+        };
+        match reveal {
+            Reveal::Nothing => None,
+            Reveal::All if selections.len() == 1 => {
+                let head = selections[0].head;
+                Some((head, head))
+            }
+            Reveal::All => {
+                let starts = selections.iter().map(|selection| ends(selection).0);
+                let last = selections.iter().map(|selection| ends(selection).1);
+                starts.min().zip(last.max())
+            }
+            Reveal::Top => selections.iter().map(ends).min(),
+            Reveal::Bottom => selections.iter().map(ends).max(),
+            Reveal::Last | Reveal::LastInCenter => selections.last().map(ends),
+        }
+    }
+
+    /// The width of the line that must come into view, so that there is room to scroll there.
+    fn reveal(&self, reveal: Reveal, window: &Window) -> f64 {
+        let last = self.revealed(reveal).map(|(_, last)| last);
+        last.map_or(0.0, |last| self.x_at(last, window).1)
+    }
+
+    /// Scrolls as little as needed. Follows `_computeScrollTopToRevealRange` and
+    /// `_computeScrollLeftToReveal` in VS Code's `viewLines.ts`.
+    fn scroll_to_reveal(&mut self, reveal: Reveal, window: &Window) {
+        let Some((first, last)) = self.revealed(reveal) else {
+            return;
+        };
+        let Some(font) = &self.font else { return };
+        let (line_height, size) = (f64::from(font.line_height), self.scroll.size());
+        let start = (first.line - 1) as f64 * line_height;
+        // One line more, so that the cursor does not stick to the bottom edge.
+        let end = (last.line + 1) as f64 * line_height;
+        let (mut left, mut top) = (self.scroll.left(), self.scroll.top());
+        let in_view = start >= top && end <= top + size.view_height;
+        if reveal == Reveal::LastInCenter && !in_view {
+            top = (start + end - size.view_height) / 2.0;
+        } else if first == last || end - start <= size.view_height {
+            top = editor::reveal(top, size.view_height, start..end);
+        }
+        if first.line == last.line {
+            let view = size.view_width - VERTICAL_SCROLLBAR_WIDTH;
+            let start = (self.x_at(first, window).0 - REVEAL_LEFT).max(0.0);
+            let end = self.x_at(last, window).0 + REVEAL_RIGHT;
+            left = editor::reveal(left, view, start..end);
+        }
+        self.scroll.scroll_to(left, top);
+    }
+
     /// Scrolls by pixels. Returns whether anything moved.
     pub fn scroll_by(&mut self, dx: f64, dy: f64, cx: &mut Context<Self>) -> bool {
         let moved = self.scroll.scroll_by(dx, dy);
@@ -584,8 +689,12 @@ impl Render for EditorView {
         let (view, painted): (Entity<Self>, Entity<Self>) = (cx.entity(), cx.entity());
         div()
             .debug_selector(|| "editor".into())
+            .key_context("Editor")
             // This also takes the focus when the mouse goes down here.
             .track_focus(&self.focus)
+            .on_action(cx.listener(|view, RunCommand(id), _, cx| {
+                view.run(id, cx);
+            }))
             .size_full()
             .child(
                 canvas(
@@ -600,8 +709,8 @@ impl Render for EditorView {
 }
 
 #[cfg(test)]
-mod tests {
-    use buffer::{Eol, Position, Selection};
+pub mod tests {
+    use buffer::Eol;
     use gpui::{
         Modifiers, MouseButton, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, size,
     };
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy -p ui --all-targets -- -D warnings`, `cargo test -p ui`
Expect: 33 tests pass.

- [ ] **Step 5: Try it next to VS Code**

Run: `cargo run -p app -- "docs/design/XSCode design document.md"`
Check each in both editors: arrows, Page Up and Down, Home twice, End, Ctrl+Home and Ctrl+End, Ctrl+Left and Ctrl+Right, all with Shift; Enter, Tab, Shift+Tab, Backspace, Ctrl+Backspace; Ctrl+Z and Ctrl+Y; Ctrl+C on a line without a selection, then Ctrl+V; Ctrl+Alt+Down, Ctrl+D, Ctrl+Shift+L, Escape.
Copy from one editor and paste in the other, both ways.

- [ ] **Step 6: Commit**

```powershell
git add crates/ui
git commit -m "feat(ui): run editor commands with VS Code's keys"
```

---

### Task 9: Typed text and input methods

**Files:**
- Create: `crates/ui/src/editor_input.rs`
- Modify: `crates/ui/src/editor_view.rs`, `lib.rs`
- Test: unit tests in `editor_input.rs`

**Interfaces:**
- Consumes: `Editor::{type_text, compose}` from Task 2; `EditorView::{changed, x_at}`, `Reveal` and `open` from Task 8.
- Produces:
  - `EditorView` implements GPUI's `EntityInputHandler`
  - `Composing { before: usize, after: usize }`, the field `composing: Option<Composing>`
  - the field `text_area: Option<Bounds<Pixels>>`: where the text was last drawn
  - `EditorView::point_at(Position, &Window) -> Option<(Point<Pixels>, Pixels)>`: a place in the window, and the line height

Windows sends plain characters and the result of an input method through `replace_text_in_range(None, …)`, and unfinished text through `replace_and_mark_text_in_range`. Enter, Tab and Backspace arrive only as keys, which is why Task 8 binds them.

- [ ] **Step 1: Write the failing tests**

End of the new file `crates/ui/src/editor_input.rs`:

```rust
#[cfg(test)]
mod tests {
    use buffer::Position;
    use gpui::{Entity, EntityInputHandler, TestAppContext, VisualTestContext};

    use super::*;
    use crate::editor_view::tests::open;

    /// What Windows sends while an input method composes: the text and where its cursor is.
    fn compose(view: &Entity<EditorView>, text: &str, caret: usize, cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                let caret = Some(caret..caret);
                view.replace_and_mark_text_in_range(None, text, caret, window, cx);
            });
        });
    }

    fn state(
        view: &Entity<EditorView>,
        cx: &mut VisualTestContext,
    ) -> (String, usize, Option<Range<usize>>) {
        cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                let selected = view.selected_text_range(false, window, cx).unwrap();
                let marked = view.marked_text_range(window, cx);
                (view.editor.buffer().text(), selected.range.end, marked)
            })
        })
    }

    #[test]
    fn utf16_offsets() {
        let line = "a🐶b";
        assert_eq!([1, 2, 3, 4].map(|c| to_utf16(line, c)), [0, 1, 3, 4]);
        assert_eq!(
            [0, 1, 2, 3, 4, 9].map(|o| to_column(line, o)),
            [1, 2, 2, 3, 4, 4]
        );
    }

    #[gpui::test]
    fn typing_goes_to_every_cursor(cx: &mut TestAppContext) {
        let (view, cx) = open("", cx);
        cx.simulate_input("if x {");
        cx.simulate_keystrokes("enter tab");
        cx.simulate_input("é🐶");
        cx.simulate_keystrokes("enter shift-tab");
        cx.simulate_input("}");
        assert_eq!(state(&view, cx).0, "if x {\n    é🐶\n}");
        cx.simulate_keystrokes("ctrl-alt-up");
        cx.simulate_input("//");
        assert_eq!(state(&view, cx).0, "if x {\n //   é🐶\n}//");
    }

    #[gpui::test]
    fn no_text_changes_nothing(cx: &mut TestAppContext) {
        let (view, cx) = open("ab", cx);
        cx.simulate_keystrokes("ctrl-a");
        cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.replace_text_in_range(None, "", window, cx)
            });
        });
        assert_eq!(state(&view, cx).0, "ab");
    }

    #[gpui::test]
    fn composing_replaces_itself_until_it_is_done(cx: &mut TestAppContext) {
        let (view, cx) = open("🐶 x", cx);
        cx.simulate_keystrokes("right");
        compose(&view, "ni", 2, cx);
        assert_eq!(state(&view, cx), ("🐶ni x".into(), 4, Some(2..4)));
        compose(&view, "nih", 1, cx);
        assert_eq!(state(&view, cx), ("🐶nih x".into(), 3, Some(2..5)));
        cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                view.replace_text_in_range(None, "你", window, cx)
            });
        });
        assert_eq!(state(&view, cx), ("🐶你 x".into(), 3, None));
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(state(&view, cx).0, "🐶 x");
    }

    #[gpui::test]
    fn cancelling_removes_the_composed_text(cx: &mut TestAppContext) {
        let (view, cx) = open("ab", cx);
        cx.simulate_keystrokes("right");
        compose(&view, "ni", 2, cx);
        compose(&view, "", 0, cx);
        assert_eq!(state(&view, cx), ("ab".into(), 1, None));
    }

    #[gpui::test]
    fn the_candidate_window_goes_to_the_cursor(cx: &mut TestAppContext) {
        let (view, cx) = open("one\ntwo", cx);
        cx.simulate_keystrokes("down right");
        let bounds = cx.update(|window, cx| {
            view.update(cx, |view, cx| {
                let end = view.editor.primary().head;
                assert_eq!(end, Position::new(2, 2));
                view.bounds_for_range(1..1, Bounds::default(), window, cx)
            })
        });
        let bounds = bounds.unwrap();
        // The text starts at 70 px, and a character is 8.4 px wide.
        assert!((bounds.origin.x.as_f32() - 78.4).abs() < 0.5, "{bounds:?}");
        assert_eq!(bounds.origin.y, px(19.0));
    }
}
```

Change `crates/ui/src/lib.rs`:

```diff
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -2,6 +2,7 @@
 
 mod colors;
 mod editor_font;
+mod editor_input;
 mod editor_keys;
 mod editor_shapes;
 mod editor_view;
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui`
Expect: compile errors: `to_utf16`, `to_column` and `replace_and_mark_text_in_range` do not exist.

- [ ] **Step 3: Implement**

Start of `crates/ui/src/editor_input.rs`, above its tests:

```rust
//! Text from the keyboard and from input methods, such as the ones for Chinese and Japanese.
//! Windows sees one line as the whole text: the line of the primary cursor. Its offsets count
//! UTF-16 units from the start of that line.

use std::ops::Range;

use buffer::{Position, Selection};
use gpui::{Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window, px, size};

use crate::editor_view::{EditorView, Reveal};

/// Text that an input method is still composing, as a number of columns around the cursor.
#[derive(Debug, Clone, Copy)]
pub struct Composing {
    pub before: usize,
    pub after: usize,
}

fn to_utf16(line: &str, column: usize) -> usize {
    line.chars().take(column - 1).map(char::len_utf16).sum()
}

fn to_column(line: &str, offset: usize) -> usize {
    let mut units = 0;
    let before = |c: &char| {
        units += c.len_utf16();
        units <= offset
    };
    line.chars().take_while(before).count() + 1
}

impl EditorView {
    fn input_line(&self) -> String {
        let line = self.editor.primary().head.line;
        self.editor.buffer().line(line).into_owned()
    }

    /// Selects a range that Windows named.
    fn select_offsets(&mut self, range: Range<usize>) {
        let text = self.input_line();
        let line = self.editor.primary().head.line;
        let [start, end] =
            [range.start, range.end].map(|offset| Position::new(line, to_column(&text, offset)));
        self.editor.set_selections(&[Selection::new(start, end)]);
    }

    fn compose(&mut self, text: &str, caret: usize) -> Composing {
        let replace = self
            .composing
            .take()
            .map_or((0, 0), |composing| (composing.before, composing.after));
        let after = text.chars().count() - caret;
        self.editor.compose(text, replace, after);
        Composing {
            before: caret,
            after,
        }
    }
}

impl EntityInputHandler for EditorView {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let line = self.input_line();
        let (start, end) = (to_column(&line, range.start), to_column(&line, range.end));
        Some(line.chars().skip(start - 1).take(end - start).collect())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let line = self.input_line();
        let Selection { anchor, head } = self.editor.primary();
        // The other end can be on another line.
        let anchor_column = match anchor.line.cmp(&head.line) {
            std::cmp::Ordering::Less => 1,
            std::cmp::Ordering::Equal => anchor.column,
            std::cmp::Ordering::Greater => line.chars().count() + 1,
        };
        let (from, to) = (to_utf16(&line, anchor_column), to_utf16(&line, head.column));
        Some(UTF16Selection {
            range: from.min(to)..from.max(to),
            reversed: to < from,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let Composing { before, after } = self.composing?;
        let line = self.input_line();
        let column = self.editor.primary().head.column;
        let start = column.saturating_sub(before).max(1);
        Some(to_utf16(&line, start)..to_utf16(&line, column + after))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.composing = None;
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.composing.is_some() {
            self.compose(text, text.chars().count());
        } else if text.is_empty() && range.is_none() {
            // Windows sends this when composing ends without text. A selection stays.
            return;
        } else {
            if let Some(range) = range {
                self.select_offsets(range);
            }
            self.editor.type_text(text);
        }
        self.changed(Reveal::All, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(range) = range
            && self.composing.is_none()
        {
            self.select_offsets(range);
        }
        let caret = selected.map_or(text.chars().count(), |range| to_column(text, range.end) - 1);
        let composing = self.compose(text, caret);
        self.changed(Reveal::All, cx);
        self.composing = (!text.is_empty()).then_some(composing);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _element_bounds: Bounds<Pixels>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let line = self.input_line();
        let at = Position::new(
            self.editor.primary().head.line,
            to_column(&line, range.start),
        );
        let (origin, line_height) = self.point_at(at, window)?;
        Some(Bounds::new(origin, size(px(1.0), line_height)))
    }

    /// GPUI asks this on macOS only.
    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}
```

Change `crates/ui/src/editor_view.rs`:

```diff
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -10,15 +10,16 @@ use editor::{
     ScrollSize, Scrollbar, display_offset, display_text, visible_lines, wheel_pixels, wheel_scroll,
 };
 use gpui::{
-    App, Axis, Bounds, ContentMask, Context, Corners, CursorStyle, DispatchPhase, Entity,
-    FocusHandle, Focusable, Hitbox, HitboxBehavior, IntoElement, MouseButton, MouseDownEvent,
-    MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, ScrollDelta, ScrollEvent, ShapedLine,
-    SharedString, Task, TextAlign, Window, canvas, div, fill, point, prelude::*, px, rgb, rgba,
-    size,
+    App, Axis, Bounds, ContentMask, Context, Corners, CursorStyle, DispatchPhase,
+    ElementInputHandler, Entity, FocusHandle, Focusable, Hitbox, HitboxBehavior, IntoElement,
+    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, ScrollDelta,
+    ScrollEvent, ShapedLine, SharedString, Task, TextAlign, Window, canvas, div, fill, point,
+    prelude::*, px, rgb, rgba, size,
 };
 
 use crate::colors;
 use crate::editor_font::EditorFont;
+use crate::editor_input::Composing;
 use crate::editor_keys::RunCommand;
 use crate::editor_shapes::{Strip, selection_quads};
 
@@ -82,10 +83,13 @@ pub struct EditorView {
     pub editor: Editor,
     /// Measured when first drawn.
     font: Option<EditorFont>,
+    /// Where the text was last drawn, without the line numbers.
+    pub text_area: Option<Bounds<Pixels>>,
     scroll: Scroll,
     /// The widest line drawn so far. Measuring every line of a large file would take too long.
     max_line_width: f64,
     drag: Option<Drag>,
+    pub composing: Option<Composing>,
     /// Scrolls when the text is drawn next: only then are its size and font known.
     reveal: Option<Reveal>,
     focus: FocusHandle,
@@ -105,6 +109,8 @@ struct Frame {
     current_lines: Vec<Bounds<Pixels>>,
     selections: Vec<(Bounds<Pixels>, Corners<Pixels>)>,
     cursors: Vec<Bounds<Pixels>>,
+    /// The line under text that an input method is composing.
+    composing: Option<Bounds<Pixels>>,
     editor: Hitbox,
     text: Hitbox,
     bars: Vec<Bar>,
@@ -115,9 +121,11 @@ impl EditorView {
         Self {
             editor: Editor::new(buffer, options),
             font: None,
+            text_area: None,
             scroll: Scroll::default(),
             max_line_width: 0.0,
             drag: None,
+            composing: None,
             reveal: None,
             focus: cx.focus_handle(),
             focused: false,
@@ -148,6 +156,7 @@ impl EditorView {
             point(bounds.left() + px(layout.content_left), bounds.top()),
             size(px(layout.content_width), bounds.size.height),
         );
+        self.text_area = Some(content);
         let view_height = f64::from(bounds.size.height.as_f32());
         let line_height = f64::from(font.line_height);
         self.editor
@@ -174,6 +183,7 @@ impl EditorView {
             current_lines: Vec::new(),
             selections: Vec::new(),
             cursors: Vec::new(),
+            composing: None,
             // Order matters: later hitboxes lie on top.
             editor: window.insert_hitbox(bounds, HitboxBehavior::Normal),
             text: window.insert_hitbox(content, HitboxBehavior::Normal),
@@ -235,6 +245,15 @@ impl EditorView {
                 let top = origin.y;
                 strips[index].push(Strip { top, left, right });
             }
+            if let Some(Composing { before, after }) = self.composing
+                && line == primary
+            {
+                let column = selections[0].head.column;
+                let (left, right) = (x(column.saturating_sub(before).max(1)), x(column + after));
+                let top = origin.y + frame.line_height - px(1.0);
+                let underline = Bounds::new(point(left, top), size(right - left, px(1.0)));
+                frame.composing = Some(underline);
+            }
             if !shaped.text.is_empty() {
                 frame.lines.push((origin, shaped));
             }
@@ -277,8 +296,18 @@ impl EditorView {
         (f64::from(x.as_f32()), f64::from(shaped.width().as_f32()))
     }
 
+    /// The top left corner of a place in the window, and the line height.
+    pub fn point_at(&self, at: Position, window: &Window) -> Option<(Point<Pixels>, Pixels)> {
+        let (area, font) = (self.text_area?, self.font.as_ref()?);
+        let x = self.x_at(at, window).0 - self.scroll.left();
+        let y = (at.line - 1) as f64 * f64::from(font.line_height) - self.scroll.top();
+        let origin = area.origin + point(px(x as f32), px(y as f32));
+        Some((origin, px(font.line_height)))
+    }
+
     /// Draws again after a command, with the cursor visible.
     pub fn changed(&mut self, reveal: Reveal, cx: &mut Context<Self>) {
+        self.composing = None;
         self.reveal = Some(reveal);
         self.restart_blink(cx);
         cx.notify();
@@ -533,8 +562,10 @@ fn paint(
     let EditorView {
         focused,
         cursor_visible,
+        ref focus,
         ..
     } = *view.read(cx);
+    let focus = focus.clone();
     // Painting a line only fails when a glyph cannot be drawn; the rest is still worth showing.
     window.with_content_mask(Some(ContentMask { bounds }), |window| {
         for (origin, number) in &frame.numbers {
@@ -575,6 +606,9 @@ fn paint(
                     cx,
                 );
             }
+            if let Some(underline) = frame.composing {
+                window.paint_quad(fill(underline, rgb(colors::EDITOR_FG)));
+            }
             if focused && cursor_visible {
                 for cursor in &frame.cursors {
                     window.paint_quad(fill(*cursor, rgb(colors::EDITOR_CURSOR)));
@@ -582,6 +616,7 @@ fn paint(
             }
         },
     );
+    window.handle_input(&focus, ElementInputHandler::new(bounds, view.clone()), cx);
     paint_scrollbars(view, &frame, window, cx);
     handle_mouse(view, frame, window);
 }
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy -p ui --all-targets -- -D warnings`, `cargo test -p ui`
Expect: 39 tests pass.

- [ ] **Step 5: Try a real input method**

Run: `cargo run -p app -- README.md`
Type some text, and an emoji with Win+period. If a Japanese or Chinese keyboard is installed in Windows, compose a word: the unfinished text is underlined, and the list of candidates is at the cursor. If none is installed, ask the user whether to add one; say in the PR if this was not tried.

- [ ] **Step 6: Commit**

```powershell
git add crates/ui
git commit -m "feat(ui): type text, also with an input method"
```

---

### Task 10: The mouse

**Files:**
- Create: `crates/ui/src/editor_mouse.rs`
- Modify: `crates/ui/src/editor_view.rs`, `lib.rs`
- Test: unit tests in `editor_mouse.rs`

**Interfaces:**
- Consumes: `Editor::{select_at, select_at_last, toggle_cursor}` and `Unit` from Task 3; `Editor::column_select_to` from Task 1; `display_columns`, `display_offset` and `drag_scroll_speed` from Task 6; `EditorView::{changed, shape_line, scroll_by}`, `text_area`, `Reveal` and `open` from Tasks 7 to 9.
- Produces:
  - `EditorView::place_at(Point<Pixels>, &Window) -> Option<Place>`, `press(&MouseDownEvent, on_numbers, window, cx)`, `select_to(&MouseMoveEvent, window, cx)`, `release(MouseButton)`
  - `Selecting`, the field `selecting: Option<Selecting>`, and `Reveal::Minimal`

- [ ] **Step 1: Write the failing tests**

End of the new file `crates/ui/src/editor_mouse.rs`:

```rust
#[cfg(test)]
mod tests {
    use buffer::Selection;
    use gpui::{Entity, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::editor_view::tests::open;

    /// The middle of a line and the left edge of a column, for a file of fewer than 1,000 lines.
    fn at(line: usize, column: usize) -> Point<Pixels> {
        let x = 70.0 + (column - 1) as f32 * 8.4 + 1.0;
        point(px(x), px((line - 1) as f32 * 19.0 + 9.0))
    }

    fn sel(line: usize, column: usize, head_line: usize, head_column: usize) -> Selection {
        Selection::new(
            Position::new(line, column),
            Position::new(head_line, head_column),
        )
    }

    const ALT: Modifiers = Modifiers {
        alt: true,
        control: false,
        shift: false,
        platform: false,
        function: false,
    };
    const ALT_SHIFT: Modifiers = Modifiers { shift: true, ..ALT };
    const SHIFT: Modifiers = Modifiers {
        alt: false,
        ..ALT_SHIFT
    };
    const NONE: Modifiers = Modifiers { alt: false, ..ALT };

    fn down(cx: &mut VisualTestContext, at: Point<Pixels>, clicks: usize, modifiers: Modifiers) {
        cx.simulate_mouse_move(at, None, modifiers);
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers,
            click_count: clicks,
            first_mouse: false,
        });
    }

    fn up(cx: &mut VisualTestContext, at: Point<Pixels>) {
        cx.simulate_mouse_up(at, MouseButton::Left, NONE);
    }

    #[track_caller]
    fn assert_selected(
        view: &Entity<EditorView>,
        cx: &mut VisualTestContext,
        expected: &[Selection],
    ) {
        let selections = cx.update(|_, cx| view.read(cx).editor.selections());
        assert_eq!(selections, expected);
    }

    #[gpui::test]
    fn a_click_goes_to_the_nearest_column(cx: &mut TestAppContext) {
        let (view, cx) = open("\tone\n漢x", cx);
        for (x, y, expected) in [
            (70.0, 9.0, (1, 1)),
            (85.0, 9.0, (1, 1)),
            (90.0, 9.0, (1, 2)),
            (70.0 + 6.4 * 8.4, 9.0, (1, 4)),
            (70.0 + 6.6 * 8.4, 9.0, (1, 5)),
            (400.0, 9.0, (1, 5)),
            // Below the text.
            (70.0, 300.0, (2, 3)),
        ] {
            down(cx, point(px(x), px(y)), 1, NONE);
            up(cx, point(px(x), px(y)));
            let (line, column) = expected;
            assert_selected(&view, cx, &[sel(line, column, line, column)]);
        }
    }

    #[gpui::test]
    fn clicks_select_a_word_a_line_and_everything(cx: &mut TestAppContext) {
        let (view, cx) = open("one two\nthree", cx);
        for (clicks, expected) in [
            (1, sel(1, 6, 1, 6)),
            (2, sel(1, 5, 1, 8)),
            (3, sel(1, 1, 2, 1)),
            (4, sel(1, 1, 2, 6)),
        ] {
            down(cx, at(1, 6), clicks, NONE);
            up(cx, at(1, 6));
            assert_selected(&view, cx, &[expected]);
        }
        down(cx, at(1, 2), 1, NONE);
        up(cx, at(1, 2));
        down(cx, at(2, 3), 1, SHIFT);
        up(cx, at(2, 3));
        assert_selected(&view, cx, &[sel(1, 2, 2, 3)]);
    }

    #[gpui::test]
    fn dragging_selects(cx: &mut TestAppContext) {
        let (view, cx) = open("one two\nthree", cx);
        down(cx, at(1, 2), 1, NONE);
        cx.simulate_mouse_move(at(2, 3), MouseButton::Left, NONE);
        assert_selected(&view, cx, &[sel(1, 2, 2, 3)]);
        up(cx, at(2, 3));
        cx.simulate_mouse_move(at(1, 1), None, NONE);
        assert_selected(&view, cx, &[sel(1, 2, 2, 3)]);
    }

    #[gpui::test]
    fn the_line_numbers_select_lines(cx: &mut TestAppContext) {
        let (view, cx) = open("one\ntwo\nthree", cx);
        let number = |line| point(px(30.0), at(line, 1).y);
        down(cx, number(1), 1, NONE);
        assert_selected(&view, cx, &[sel(1, 1, 2, 1)]);
        cx.simulate_mouse_move(number(2), MouseButton::Left, NONE);
        assert_selected(&view, cx, &[sel(1, 1, 3, 1)]);
        up(cx, number(2));
        // The space between the numbers and the text does nothing.
        down(cx, point(px(55.0), at(3, 1).y), 1, NONE);
        assert_selected(&view, cx, &[sel(1, 1, 3, 1)]);
    }

    #[gpui::test]
    fn alt_adds_cursors_and_alt_shift_selects_a_rectangle(cx: &mut TestAppContext) {
        let (view, cx) = open("one two\nthree\nfour", cx);
        down(cx, at(2, 2), 1, ALT);
        cx.simulate_mouse_move(at(2, 4), MouseButton::Left, ALT);
        up(cx, at(2, 4));
        assert_selected(&view, cx, &[sel(1, 1, 1, 1), sel(2, 2, 2, 4)]);
        down(cx, at(1, 2), 1, NONE);
        up(cx, at(1, 2));
        down(cx, at(3, 4), 1, ALT_SHIFT);
        up(cx, at(3, 4));
        let rectangle = [sel(1, 2, 1, 4), sel(2, 2, 2, 4), sel(3, 2, 3, 4)];
        assert_selected(&view, cx, &rectangle);
    }

    #[gpui::test]
    fn dragging_below_the_editor_scrolls(cx: &mut TestAppContext) {
        let lines = vec!["line"; 500].join("\n");
        let (view, cx) = open(&lines, cx);
        down(cx, at(1, 1), 1, NONE);
        let below = point(px(100.0), px(477.0 + 19.0));
        cx.simulate_mouse_move(below, MouseButton::Left, NONE);
        for _ in 0..10 {
            cx.executor().advance_clock(DRAG_SCROLL_INTERVAL);
            cx.run_until_parked();
        }
        let (top, head) = cx.update(|_, cx| {
            let view = view.read(cx);
            (view.scroll.top(), view.editor.primary().head)
        });
        // 25.1 lines in view, one line outside: 50.2 lines per second.
        assert!((top - 0.16 * 50.2 * 19.0).abs() < 2.0, "{top}");
        assert_eq!(head, Position::new((top + 496.0) as usize / 19 + 1, 5));
        up(cx, below);
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        assert_eq!(cx.update(|_, cx| view.read(cx).scroll.top()), top);
    }
}
```

Change `crates/ui/src/lib.rs`:

```diff
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -4,6 +4,7 @@ mod colors;
 mod editor_font;
 mod editor_input;
 mod editor_keys;
+mod editor_mouse;
 mod editor_shapes;
 mod editor_view;
 mod layout;
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui`
Expect: compile errors: the types and `DRAG_SCROLL_INTERVAL` that the tests import are not found.

- [ ] **Step 3: Implement**

Start of `crates/ui/src/editor_mouse.rs`, above its tests:

```rust
//! Selecting with the mouse. Follows VS Code 1.150.0's
//! `src/vs/editor/browser/view/viewController.ts` and
//! `src/vs/editor/browser/controller/{mouseHandler,dragScrolling}.ts`.

use std::time::Duration;

use buffer::Position;
use editor::{Unit, display_columns, display_offset, drag_scroll_speed};
use gpui::{
    Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Task, Window,
    px,
};

use crate::editor_view::{EditorView, Reveal};

/// How often the text scrolls while the mouse selects outside the editor.
const DRAG_SCROLL_INTERVAL: Duration = Duration::from_millis(16);

/// A place in the text under the mouse.
pub struct Place {
    pub at: Position,
    /// The line, and how many characters would fit to the left. Can lie outside the text.
    cell: (usize, usize),
}

/// A selection being made with the mouse.
pub struct Selecting {
    button: MouseButton,
    unit: Unit,
    /// Moves the cursor that was added last, instead of the primary one.
    last: bool,
    /// Selects a rectangle.
    columns: bool,
    pointer: Point<Pixels>,
    /// Scrolls for as long as the mouse is outside the editor.
    scroll: Option<Task<()>>,
}

impl EditorView {
    /// The place in the text at a point in the window. Above and below the editor it is the start
    /// or end of a line out of view.
    pub fn place_at(&self, pointer: Point<Pixels>, window: &Window) -> Option<Place> {
        let (area, font) = (self.text_area?, self.font.as_ref()?);
        let buffer = self.editor.buffer();
        let x = f64::from((pointer.x - area.left()).as_f32()) + self.scroll.left();
        let y = f64::from((pointer.y - area.top()).as_f32()) + self.scroll.top();
        let wanted = (y.max(0.0) / f64::from(font.line_height)) as usize + 1;
        let line = wanted.min(buffer.line_count());
        let column = if pointer.y < area.top() {
            1
        } else if pointer.y >= area.bottom() || wanted > line {
            buffer.line_max_column(line)
        } else {
            self.column_at(line, px(x as f32), window)
        };
        let chars = (x.max(0.0) / f64::from(font.char_width)).round();
        Some(Place {
            at: Position::new(line, column),
            cell: (line, chars as usize),
        })
    }

    /// The column nearest to a distance from the start of a line.
    fn column_at(&self, line: usize, x: Pixels, window: &Window) -> usize {
        let tab_size = self.editor.options().tab_size;
        let Some((text, shaped)) = self.shape_line(line, window) else {
            return 1;
        };
        if x <= px(0.0) {
            return 1;
        }
        let offset = shaped.index_for_x(x).unwrap_or(shaped.len());
        let (before, after) = display_columns(&text, tab_size, offset);
        let [left, right] = [before, after]
            .map(|column| shaped.x_for_index(display_offset(&text, tab_size, column)));
        if x - left < right - x { before } else { after }
    }

    /// The mouse went down on the text, or on the line numbers.
    pub fn press(
        &mut self,
        event: &MouseDownEvent,
        on_numbers: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(Place { at, cell }) = self.place_at(event.position, window) else {
            return;
        };
        let Modifiers { alt, shift, .. } = event.modifiers;
        let middle = event.button == MouseButton::Middle;
        let columns = middle || (alt && shift && event.click_count == 1 && !on_numbers);
        let unit = match event.click_count {
            _ if on_numbers => Unit::Line,
            1 => Unit::Char,
            2 => Unit::Word,
            _ => Unit::Line,
        };
        self.selecting = None;
        if event.click_count >= 4 && !on_numbers && !middle {
            self.editor.select_all();
            return self.changed(Reveal::Nothing, cx);
        }
        if columns {
            self.editor.column_select_to(cell.0, cell.1, shift);
        } else if !alt {
            self.editor.select_at(at, unit, shift);
        } else if !shift && (on_numbers || unit == Unit::Char) {
            self.editor.toggle_cursor(at, unit);
        } else {
            self.editor.select_at_last(at, unit, shift);
        }
        self.selecting = Some(Selecting {
            button: event.button,
            unit,
            last: alt,
            columns,
            pointer: event.position,
            scroll: None,
        });
        self.changed(
            if columns {
                Reveal::Last
            } else {
                Reveal::Minimal
            },
            cx,
        );
    }

    /// The mouse moved. Extends the selection while the button is down.
    pub fn select_to(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(selecting) = &mut self.selecting else {
            return;
        };
        if event.pressed_button != Some(selecting.button) {
            self.selecting = None;
            return;
        }
        selecting.pointer = event.position;
        let scrolls = selecting.scroll.is_some();
        self.extend_to_pointer(window, cx);
        if !scrolls && self.outside(event.position) != (0.0, 0.0) {
            let task = cx.spawn_in(window, async move |view, cx| {
                loop {
                    cx.background_executor().timer(DRAG_SCROLL_INTERVAL).await;
                    let more = view.update_in(cx, Self::scroll_to_pointer);
                    if !more.unwrap_or(false) {
                        break;
                    }
                }
            });
            if let Some(selecting) = &mut self.selecting {
                selecting.scroll = Some(task);
            }
        }
    }

    pub fn release(&mut self, button: MouseButton) {
        if self
            .selecting
            .as_ref()
            .is_some_and(|selecting| selecting.button == button)
        {
            self.selecting = None;
        }
    }

    fn extend_to_pointer(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(Selecting {
            unit,
            last,
            columns,
            pointer,
            ..
        }) = self.selecting
        else {
            return;
        };
        let Some(Place { at, cell }) = self.place_at(pointer, window) else {
            return;
        };
        let before = self.editor.selections();
        if columns {
            self.editor.column_select_to(cell.0, cell.1, true);
        } else if last {
            self.editor.select_at_last(at, unit, true);
        } else {
            self.editor.select_at(at, unit, true);
        }
        if self.editor.selections() != before {
            // The mouse is there already, or the text is scrolling towards it.
            self.changed(Reveal::Nothing, cx);
        }
    }

    /// How far a point lies to the right of and below the text, in pixels. Negative to the left
    /// and above.
    fn outside(&self, at: Point<Pixels>) -> (f32, f32) {
        let Some(area) = self.text_area else {
            return (0.0, 0.0);
        };
        let beyond = |at: Pixels, start: Pixels, end: Pixels| {
            (at - end).max(px(0.0)).as_f32() - (start - at).max(px(0.0)).as_f32()
        };
        (
            beyond(at.x, area.left(), area.right()),
            beyond(at.y, area.top(), area.bottom()),
        )
    }

    /// One step of scrolling towards the mouse. Returns false when the mouse is back.
    fn scroll_to_pointer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((pointer, font)) = self
            .selecting
            .as_ref()
            .map(|s| s.pointer)
            .zip(self.font.as_ref())
        else {
            return false;
        };
        let (dx, dy) = self.outside(pointer);
        if (dx, dy) == (0.0, 0.0) {
            if let Some(selecting) = &mut self.selecting {
                selecting.scroll = None;
            }
            return false;
        }
        let size = self.scroll.size();
        // Sideways VS Code counts in wide characters, and goes half as fast.
        let wide = f64::from(font.char_width) * 2.0;
        let line_height = f64::from(font.line_height);
        let step = |distance: f32, unit: f64, view: f64| {
            let distance = f64::from(distance);
            let speed = drag_scroll_speed(distance.abs() / unit, view / unit) * unit;
            if distance == 0.0 {
                0.0
            } else {
                speed * DRAG_SCROLL_INTERVAL.as_secs_f64() * distance.signum()
            }
        };
        let left = step(dx, wide, size.view_width) / 2.0;
        let top = step(dy, line_height, size.view_height);
        self.scroll_by(left, top, cx);
        self.extend_to_pointer(window, cx);
        true
    }
}
```

Change `crates/ui/src/editor_view.rs`:

```diff
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -21,6 +21,7 @@ use crate::colors;
 use crate::editor_font::EditorFont;
 use crate::editor_input::Composing;
 use crate::editor_keys::RunCommand;
+use crate::editor_mouse::Selecting;
 use crate::editor_shapes::{Strip, selection_quads};
 
 const VERTICAL_SCROLLBAR_WIDTH: f64 = 14.0;
@@ -43,6 +44,8 @@ pub enum Reveal {
     Nothing,
     /// All cursors, if they fit.
     All,
+    /// The same, without a line of space below.
+    Minimal,
     /// The selection nearest to the start or the end of the text.
     Top,
     Bottom,
@@ -82,13 +85,14 @@ fn along(point: Point<Pixels>, axis: Axis) -> (f64, f64) {
 pub struct EditorView {
     pub editor: Editor,
     /// Measured when first drawn.
-    font: Option<EditorFont>,
+    pub font: Option<EditorFont>,
     /// Where the text was last drawn, without the line numbers.
     pub text_area: Option<Bounds<Pixels>>,
-    scroll: Scroll,
+    pub scroll: Scroll,
     /// The widest line drawn so far. Measuring every line of a large file would take too long.
     max_line_width: f64,
     drag: Option<Drag>,
+    pub selecting: Option<Selecting>,
     pub composing: Option<Composing>,
     /// Scrolls when the text is drawn next: only then are its size and font known.
     reveal: Option<Reveal>,
@@ -112,6 +116,7 @@ struct Frame {
     /// The line under text that an input method is composing.
     composing: Option<Bounds<Pixels>>,
     editor: Hitbox,
+    numbers_area: Hitbox,
     text: Hitbox,
     bars: Vec<Bar>,
 }
@@ -125,6 +130,7 @@ impl EditorView {
             scroll: Scroll::default(),
             max_line_width: 0.0,
             drag: None,
+            selecting: None,
             composing: None,
             reveal: None,
             focus: cx.focus_handle(),
@@ -186,6 +192,13 @@ impl EditorView {
             composing: None,
             // Order matters: later hitboxes lie on top.
             editor: window.insert_hitbox(bounds, HitboxBehavior::Normal),
+            numbers_area: window.insert_hitbox(
+                Bounds::new(
+                    point(numbers_left, bounds.top()),
+                    size(px(layout.line_numbers_width), bounds.size.height),
+                ),
+                HitboxBehavior::Normal,
+            ),
             text: window.insert_hitbox(content, HitboxBehavior::Normal),
             bars: Vec::new(),
         };
@@ -277,7 +290,7 @@ impl EditorView {
     }
 
     /// A line as it is drawn, and the part of its text that is.
-    fn shape_line(&self, line: usize, window: &Window) -> Option<(String, ShapedLine)> {
+    pub fn shape_line(&self, line: usize, window: &Window) -> Option<(String, ShapedLine)> {
         let font = self.font.as_ref()?;
         // One more than is drawn, so the cut shows.
         let text = self.editor.buffer().line_prefix(line, MAX_LINE_CHARS + 1);
@@ -340,11 +353,11 @@ impl EditorView {
         };
         match reveal {
             Reveal::Nothing => None,
-            Reveal::All if selections.len() == 1 => {
+            Reveal::All | Reveal::Minimal if selections.len() == 1 => {
                 let head = selections[0].head;
                 Some((head, head))
             }
-            Reveal::All => {
+            Reveal::All | Reveal::Minimal => {
                 let starts = selections.iter().map(|selection| ends(selection).0);
                 let last = selections.iter().map(|selection| ends(selection).1);
                 starts.min().zip(last.max())
@@ -369,9 +382,10 @@ impl EditorView {
         };
         let Some(font) = &self.font else { return };
         let (line_height, size) = (f64::from(font.line_height), self.scroll.size());
-        let start = (first.line - 1) as f64 * line_height;
         // One line more, so that the cursor does not stick to the bottom edge.
-        let end = (last.line + 1) as f64 * line_height;
+        let below = if reveal == Reveal::Minimal { 0 } else { 1 };
+        let start = (first.line - 1) as f64 * line_height;
+        let end = (last.line + below) as f64 * line_height;
         let (mut left, mut top) = (self.scroll.left(), self.scroll.top());
         let in_view = start >= top && end <= top + size.view_height;
         if reveal == Reveal::LastInCenter && !in_view {
@@ -641,7 +655,13 @@ fn paint_scrollbars(view: &Entity<EditorView>, frame: &Frame, window: &mut Windo
 }
 
 fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
-    let Frame { editor, bars, .. } = frame;
+    let Frame {
+        editor,
+        bars,
+        text,
+        numbers_area,
+        ..
+    } = frame;
 
     let (target, area) = (view.clone(), editor.clone());
     window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
@@ -667,13 +687,20 @@ fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
 
     let (target, pressable) = (view.clone(), bars.clone());
     window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
-        if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
+        let left = event.button == MouseButton::Left;
+        if phase != DispatchPhase::Bubble || !(left || event.button == MouseButton::Middle) {
             return;
         }
-        if let Some(bar) = pressable.iter().find(|bar| bar.track.is_hovered(window)) {
-            target.update(cx, |view, cx| view.start_drag(bar, event.position, cx));
-            cx.stop_propagation();
-        }
+        let bar = pressable.iter().find(|bar| bar.track.is_hovered(window));
+        let on_numbers = numbers_area.is_hovered(window);
+        target.update(cx, |view, cx| match bar {
+            Some(bar) if left => view.start_drag(bar, event.position, cx),
+            Some(_) => {}
+            None if on_numbers || text.is_hovered(window) => {
+                view.press(event, on_numbers, window, cx);
+            }
+            None => {}
+        });
     });
 
     let target = view.clone();
@@ -689,7 +716,10 @@ fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
         if phase != DispatchPhase::Bubble {
             return;
         }
-        target.update(cx, |view, cx| view.drag_to(event, cx));
+        target.update(cx, |view, cx| {
+            view.drag_to(event, cx);
+            view.select_to(event, window, cx);
+        });
         let changed = watched
             .iter()
             .zip(&before)
@@ -701,8 +731,13 @@ fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
 
     let target = view.clone();
     window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
-        if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
-            target.update(cx, |view, cx| view.end_drag(cx));
+        if phase == DispatchPhase::Bubble {
+            target.update(cx, |view, cx| {
+                view.release(event.button);
+                if event.button == MouseButton::Left {
+                    view.end_drag(cx);
+                }
+            });
         }
     });
 }
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo clippy -p ui --all-targets -- -D warnings`, `cargo test -p ui`
Expect: 45 tests pass.

- [ ] **Step 5: Try it next to VS Code**

Run: `cargo run -p app -- "docs/design/XSCode design document.md"`
Check each in both editors: click, double, triple and fourfold click; drag, also far below and above the window; Shift+click; Alt+click twice on one place; Alt+Shift+drag and dragging with the middle button; the line numbers. The scrollbars still work as before.

- [ ] **Step 6: Commit**

```powershell
git add crates/ui
git commit -m "feat(ui): select with the mouse"
```

---

### Task 11: Measure, update the documents, open the PR

**Files:**
- Modify: `README.md`, `docs/design/XSCode design document.md`, `docs/reference/benchmarks.md`, `docs/reference/crates.md`

**Interfaces:**
- Consumes: the app from Task 10; the `bench` program from P04; `crates/ui/examples/scroll.rs` from P07.
- Produces: the measured P08 row, and an open PR.

- [ ] **Step 1: Check that scrolling is still smooth**

Run three times: `cargo run --release -p ui --example scroll`
Expect: `smooth` every time. If it prints `NOT SMOOTH`, do not loosen the limit. Use `systematic-debugging`, and report the numbers if the time is spent inside GPUI.

- [ ] **Step 2: Measure startup and idle use**

```powershell
Copy-Item D:\bench\p07.json D:\bench\p08.json
cargo build --release -p app -p bench
$bench = 'D:\repos\xscode\target\release\bench.exe'
& $bench startup --config D:\bench\p08.json --scenario xscode-app --out D:\bench\results\p08.jsonl
& $bench idle --config D:\bench\p08.json --scenario xscode-app --out D:\bench\results\p08.jsonl
& $bench report D:\bench\results\p08.jsonl
```

Expect, as targets for this repo: memory ≤ 279 MiB, idle CPU ≤ 0.59 %, startup ≤ 3860 ms. The idle runs take about 20 minutes; leave the machine alone.

The cursor now blinks, so the window draws twice per second. P07 measured 0.28 %. If idle CPU is over the target, stop and report.

- [ ] **Step 3: Update the documents**

In the design document, below the "Our app, P07" row, with the measured medians:

```markdown
| Our app, P08 (cursor blinking) | <startup median> (<min>–<max>) | – | <idle MiB> | <peak MiB> | – | <idle CPU %> | – |
```

In its `### Editor core` list, after **Drawing**:

```markdown
- **Cursors:** one `Editor` per open file owns the text, the settings and all cursors, and has a method per command. It needs no window. Every command is one undo step for all cursors together.
```

In its tech stack, replace the **Unicode** row:

```markdown
| Unicode | `unicode-segmentation` | Cursor movement over graphemes. Widths follow VS Code's own rule: full-width characters take two columns |
```

In `docs/reference/crates.md`, change the verdict of `unicode-width` from `keep` to `not needed (P08)`.

In `docs/reference/benchmarks.md`, change "(since P07, `D:\bench\p07.json`)" to "(since P07; now `D:\bench\p08.json`)".

In `README.md`:

- Replace "You can look at a file in XSCode, but not edit or save it yet." with "You can edit a file in XSCode, but not save it yet."
- Under **Works today**, add:

```markdown
- Editing with VS Code's keys and mouse: several cursors, rectangles, words, clipboard, undo
```

- Remove the part **Built, but not connected to the window yet** with its one item.
- Replace "**Next:** cursors and selection, then opening and saving files." with "**Next:** opening and saving files."
- In the table of crates, change the job of `editor` to "Cursors, typing, clipboard, settings, layout and scrolling rules; later find and word wrap".

- [ ] **Step 4: Final checks**

Run, all must pass: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check bans licenses sources`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`, `cargo build -p app; pwsh -NoProfile -File scripts/check-window-restore.ps1`.

- [ ] **Step 5: Commit, push, open the PR**

```powershell
git add README.md docs
git commit -m "docs: record the P08 cursor decisions and measurements"
git push -u origin feat/p08-cursors-and-selection
```

Open the PR with `gh pr create`, using the `writing-commits-and-prs` skill. Name the differences from VS Code under "Decisions made while planning", that edits cannot be saved yet, and the measurements. Wait for CI (fmt, linux, windows, deny). Do not merge: ask the user.

---

## Done when

- VS Code's cursor, multi-cursor, word and cursor undo tests pass on Windows and Linux in CI, except those under "VS Code tests not ported".
- The keys and mouse actions in Task 8 Step 5 and Task 10 Step 5 do the same as in VS Code, apart from "Decisions made while planning".
- Idle CPU, memory and startup stay within the targets.

## Not in this phase

- Opening and saving files, and a question before edits are lost (P09)
- `settings.json`, the command registry and changing keys (P10)
- Find and replace (P11)
- Word wrap and 100 MB files (P12)
- Brackets and indentation by language (P17)

## Self-review (2026-12-17)

1. **Spec coverage.** "Keyboard movement": Tasks 1, 3 and 8. "Mouse movement": Tasks 3 and 10. "Selection": Tasks 1, 3 and 7. "Clipboard": Tasks 4 and 8. "Multi-cursor": Tasks 1, 5 and 8. "VS Code's cursor tests pass": Tasks 1 to 5. Left over from P06: typing rules and whitespace that Enter added in Task 2, words in Task 3. Left over from P07: the current line in Task 7, relative line numbers in Tasks 6 and 7. The benchmark re-run that every rendering phase needs: Task 11.
2. **Placeholders.** Only the `<…>` values in Task 11 Step 3, which are measured in Step 2.
3. **Names.** The code blocks were taken out of this document and applied to `main` task by task. Each result was the same as the code that was built and tested.
4. **Order.** Tasks 1 to 5 build on each other in `editor`. Task 6 needs 1 and 3. Tasks 7 to 10 each need the one before, and Task 11 needs all.
