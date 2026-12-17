# P06 Text Buffer Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** The `buffer` crate holds the text of one file, applies edits to it as VS Code does, and undoes and redoes them in VS Code's steps.

**Architecture:** `TextBuffer` is a `ropey` rope plus its line ending and byte order mark; one call applies a list of edits at once and returns what each did. `TextModel` wraps a `TextBuffer` with version numbers and undo steps. The crate has no UI, no file access and no events: later phases call it and use what it returns.

**Tech stack:** Rust 1.100.1, `ropey` 1.6.1, `thiserror` 2.0.21, `proptest` 1.12.0 (tests), Python 3.13 (converts VS Code's recorded tests once), VS Code 1.150.0 source in `.opensrc/vscode` as the reference.

**Design source:** `docs/design/XSCode design document.md`: P06 row ("Rope, edit transactions, undo and redo" / "VS Code's text-buffer tests pass"), Editor core ("a rope (`ropey` to start, or a custom sum-tree later), with edits as transactions for undo/redo and multi-cursor"; "chars internally"; "open a 100 MB file without stalling"), Open questions ("`ropey` or a custom sum-tree for the buffer").

## Decisions made while planning

From the design document, VS Code's source and measurements. None was put to the user separately, so change them in review.

| Question | Answer |
| --- | --- |
| Rope | `ropey` 1.6.1, no custom sum-tree. With 99 MB of text it opened in 230–360 ms, a snapshot took 100 ns, an edit 7–12 µs and an undo 3–4 µs (two runs). 2.0 is still a beta. |
| Columns | They count chars, as the design document says, so 📚 is one column where VS Code counts two. Lines and columns start at 1, as in VS Code, which keeps ported tests readable here and in P08. |
| Positions outside the text | Clamped to the nearest one that exists, as VS Code's text model does. Never an error. |
| Mixed line endings | Made the same when the text is loaded, as VS Code does. P09 wants files to round-trip byte-for-byte, so P09 has to decide what saving such a file does. |
| Snapshots | A clone of `TextBuffer`. It shares the text, and another thread can read it while this one is edited. |
| Undo steps | Edits join one step until an undo stop, as in VS Code. Undo across files comes with rename (P38). |
| Two VS Code bugs are not copied | Undoing edits that share a step with a line ending change can land in the wrong place there. And in a CRLF file, a `\r` at the end of text inserted at the very end of the file is lost there. |

## Global Constraints

- Rust `1.100.1`, pinned in `rust-toolchain.toml`. Edition 2024. Do not change the pin.
- `buffer` is UI-free: it builds and tests on Linux, and stays in `$uiFree` in `scripts/check-gpui-boundary.ps1`.
- `ropey` has only the features `cr_lines` and `simd`.
- Workspace lints apply (`unsafe_code = "deny"`; `dbg_macro`, `todo`, `unimplemented` denied). Clippy runs with `-D warnings`.
- Every file that follows VS Code names the upstream file. Files with ported tests keep the MIT notice.
- New dependencies must pass `cargo deny check bans licenses sources`.
- Source files are LF. Do not write files with `Set-Content`; use the Write tool, or `[IO.File]::WriteAllText`.
- Commit messages follow Conventional Commits, with no tool attribution trailers (as in the existing history).
- `origin` is a **public** repo.
- All local commands are PowerShell 7 from `D:\repos\xscode` unless stated. If a build fails with `could not open 'msvcrt.lib'`, enter the Visual Studio dev shell as in `docs/reference/dev-environment.md` and rerun.
- Pushing the branch and opening the PR are part of this phase; merging to `main` needs the user's go-ahead.

## Starting state (checked 2026-12-17)

| Need | State |
| --- | --- |
| `crates/buffer` | Exists since P03 as an empty crate: one doc line in `src/lib.rs`, no dependencies. Already in `$uiFree`. No crate depends on it. |
| `main` | Clean, level with `origin/main` at `a3edeae`. |
| VS Code source | `.opensrc/vscode` at tag 1.150.0. Tests to port are in `src/vs/editor/test/common/model`. |
| Code in this plan | Built and run outside the repo, task by task. After every task the tests pass and clippy is clean on Windows. Clippy also passes for `x86_64-unknown-linux-musl`, and `cargo deny` accepts the new crates. The tests have not run on Linux; CI does that. |

## File Map

| File | Change | Responsibility |
| --- | --- | --- |
| `crates/buffer/Cargo.toml` | Modify | Dependencies |
| `crates/buffer/src/lib.rs` | Modify | Module list and exports |
| `crates/buffer/src/position.rs` | Create | `Position`, `Range`, `Selection` |
| `crates/buffer/src/eol.rs` | Create | `Eol`; counting, choosing and normalizing line endings |
| `crates/buffer/src/flags.rs` | Create | Does a text have non-ASCII or right-to-left characters |
| `crates/buffer/src/text_buffer.rs` | Create | `TextBuffer`: the rope, its lines and positions |
| `crates/buffer/src/text_change.rs` | Create | `TextChange`, one replaced piece of text |
| `crates/buffer/src/text_buffer/edits.rs` | Create | `Edit`, `AppliedEdit`; applying edits |
| `crates/buffer/src/compress.rs` | Create | Merges consecutive edits into one |
| `crates/buffer/src/undo.rs` | Create | The undo and redo stacks |
| `crates/buffer/src/model.rs` | Create | `TextModel`: buffer, versions, undo |
| `crates/buffer/tests/buffer.rs`, `crates/buffer/tests/edits.rs`, `crates/buffer/tests/undo.rs` | Create | VS Code's tests, ported by hand |
| `crates/buffer/src/text_buffer/piece_tree_tests.rs`, `crates/buffer/tests/recorded_edits.rs` | Create | VS Code's recorded tests, converted, and random ones |
| `crates/buffer/examples/large_file.rs` | Create | Timings with 100 MB of text |
| `Cargo.lock` | Modify | New dependencies |
| `docs/design/XSCode design document.md` | Modify | The decisions above |

## VS Code tests not ported

- Searching in the buffer ("chunk based search", 4 tests): P11.
- Words, and trimming whitespace that Enter added: P08.
- Replacing the whole text (`setValue`): P09.
- Guessing and normalizing indentation: P10.
- Merging 1000 or more edits into one (`_toSingleEditOperation`, 11 tests): works around JavaScript string costs that a rope does not have.
- Piece layout (`getNearestChunk`), edits from inside a change listener, and NaN, fractional or negative positions: none of these exist here.

---

### Task 1: `TextBuffer`: lines and positions

**Files:**
- Create: `crates/buffer/src/position.rs`, `crates/buffer/src/eol.rs`, `crates/buffer/src/flags.rs`, `crates/buffer/src/text_buffer.rs`
- Modify: `crates/buffer/Cargo.toml`, `crates/buffer/src/lib.rs`, `Cargo.lock`
- Test: `crates/buffer/tests/buffer.rs`, and unit tests in `position.rs`, `eol.rs` and `flags.rs`

**Interfaces:**
- Consumes: the empty `buffer` crate from P03.
- Produces (all `pub`, re-exported from the crate root):
  - `Position { line: usize, column: usize }`, `Position::new(line, column)`
  - `Range { start: Position, end: Position }`, `Range::new(start_line, start_column, end_line, end_column)`, `Range::between(a, b)`, `is_empty()`
  - `Selection { anchor: Position, head: Position }`, `Selection::new(anchor, head)`, `Selection::cursor(at)`, `range() -> Range`
  - `Eol` (`Lf`, `CrLf`), `as_str()`
  - `TextBuffer::new(text: &str, default_eol: Eol)`; `Clone`, `PartialEq`
  - `TextBuffer` text: `text() -> String`, `chunks()`, `len_chars()`, `text_in_range(Range) -> String`, `eol()`, `set_eol(Eol) -> bool`, `has_bom()`, `might_contain_rtl()`, `might_contain_non_basic_ascii()`
  - `TextBuffer` lines: `line_count()`, `line(usize) -> Cow<str>`, `line_len(usize)`, `line_max_column(usize)`, `first_non_whitespace_column(usize) -> Option<usize>`, `last_non_whitespace_column(usize) -> Option<usize>`
  - `TextBuffer` positions: `offset_at(Position) -> usize`, `position_at(usize) -> Position`, `clamp_position(Position)`, `clamp_range(Range)`
- Produces, inside the crate: `eol::normalize(&str, Eol) -> Cow<str>`, `flags::{has_non_basic_ascii, has_rtl}(&str) -> bool`; private to `text_buffer`: `TextBuffer::from_raw(&str, Eol)`, which keeps mixed line endings, and `line_start(usize)`

- [ ] **Step 1: Create the branch and commit this plan**

```powershell
git switch main
git pull --ff-only
git switch -c feat/p06-text-buffer
```

```powershell
git add docs/plans/2026-12-17-p06-text-buffer.md
git commit -m "docs: plan P06 text buffer"
```

- [ ] **Step 2: Add the rope**

`crates/buffer/Cargo.toml`:

```toml
[package]
name = "buffer"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
publish.workspace = true

[lints]
workspace = true

[dependencies]
# cr_lines: a lone \r ends a line, as in VS Code. Not unicode_lines: U+2028, NEL and form feed do
# not end a line there.
ropey = { version = "1.6.1", default-features = false, features = ["cr_lines", "simd"] }
```

- [ ] **Step 3: Write the failing tests**

`crates/buffer/tests/buffer.rs`:

```rust
//! Ported from VS Code 1.150.0, `src/vs/editor/test/common/model` (MIT, Copyright (c) Microsoft
//! Corporation): `linesTextBuffer/*.test.ts`, `model.test.ts`, `textModel.test.ts` and the equality
//! tests of `pieceTreeTextBuffer.test.ts`. Columns count chars, so a test around 📚 has other
//! columns than upstream.

use buffer::{Eol, Position, Range, TextBuffer};

const LINES: [&str; 5] = [
    "My First Line",
    "\t\tMy Second Line",
    "    Third Line",
    "",
    "1",
];

fn buffer(text: &str) -> TextBuffer {
    TextBuffer::new(text, Eol::Lf)
}

/// The text upstream's model tests start from: `LINES` with mixed line endings.
fn five_lines() -> TextBuffer {
    buffer("My First Line\r\n\t\tMy Second Line\n    Third Line\n\r\n1")
}

fn lines(buffer: &TextBuffer) -> Vec<String> {
    (1..=buffer.line_count())
        .map(|line| buffer.line(line).into_owned())
        .collect()
}

fn range(start_line: usize, start_column: usize, end_line: usize, end_column: usize) -> Range {
    Range::new(start_line, start_column, end_line, end_column)
}

#[test]
fn detects_line_ending_and_characters() {
    // Text, line ending, might contain non basic ASCII, might contain RTL.
    let cases = [
        ("", Eol::Lf, false, false),
        ("Hello world", Eol::Lf, false, false),
        ("Hello world\nHow are you?", Eol::Lf, false, false),
        ("a\nb\nc\nd", Eol::Lf, false, false),
        ("a\r\nb\nc\nd", Eol::Lf, false, false),
        ("a\r\nb\r\nc\nd", Eol::CrLf, false, false),
        ("a\r\nb\r\nc\r\nd", Eol::CrLf, false, false),
        ("\u{FEFF}Hello world!", Eol::Lf, false, false),
        ("Hello world!זוהי עובדה מבוססת שדעתו", Eol::Lf, true, true),
        ("Hello world!זוהי \nעובדה מבוססת שדעתו", Eol::Lf, true, true),
        ("Hello world!!\nHow do you do?", Eol::Lf, false, false),
        ("How do you do?Züricha📚📚b", Eol::Lf, true, false),
    ];
    for (text, eol, non_basic_ascii, rtl) in cases {
        let buffer = buffer(text);
        assert_eq!(buffer.eol(), eol, "{text:?}");
        assert_eq!(
            buffer.might_contain_non_basic_ascii(),
            non_basic_ascii,
            "{text:?}"
        );
        assert_eq!(buffer.might_contain_rtl(), rtl, "{text:?}");
    }
}

#[test]
fn splits_lines_and_makes_line_endings_the_same() {
    let mixed = buffer("Hello,\r\ndear friend\nHow\rare\r\nyou?");
    assert_eq!(mixed.eol(), Eol::CrLf);
    assert_eq!(
        lines(&mixed),
        ["Hello,", "dear friend", "How", "are", "you?"]
    );
    assert_eq!(mixed.text(), "Hello,\r\ndear friend\r\nHow\r\nare\r\nyou?");

    assert_eq!(lines(&buffer("Hello world!")), ["Hello world!"]);
    assert_eq!(lines(&buffer("Hello,\nZürich")), ["Hello,", "Zürich"]);
    assert_eq!(five_lines().text(), LINES.join("\n"));
    assert_eq!(lines(&five_lines()), LINES);
}

#[test]
fn bug_13333_a_lonely_cr_ends_a_line() {
    let buffer = buffer("Hello\rWorld!\r\nAnother line");
    assert_eq!(buffer.line_count(), 3);
    assert_eq!(buffer.text(), "Hello\r\nWorld!\r\nAnother line");
}

#[test]
fn unicode_line_separators_do_not_end_a_line() {
    let text = "My First Line\u{2028}\t\tMy Second Line\n    Third Line\u{2028}\n1";
    let separators = buffer(text);
    assert_eq!(separators.text(), text);
    assert_eq!(separators.line_count(), 3);
    assert_eq!(
        buffer("a\u{2029}b\u{85}c\u{b}d\u{c}e").line_count(),
        1,
        "other characters Unicode calls line breaks"
    );
}

#[test]
fn the_byte_order_mark_is_not_text() {
    let with = buffer("\u{FEFF}Hello");
    assert!(with.has_bom());
    assert_eq!(with.line(1), "Hello");
    assert_eq!(with.text(), "Hello");
    assert!(!buffer("Hello").has_bom());
}

#[test]
fn equal_compares_text_line_ending_and_byte_order_mark() {
    assert_eq!(buffer("abc"), buffer("abc"));
    assert_ne!(buffer("abc"), buffer("abd"));
    assert_ne!(buffer("abc"), buffer("abcd"));
    assert_eq!(buffer(""), buffer(""));
    assert_ne!(buffer("a"), buffer(""));
    assert_ne!(buffer("a\n"), buffer("a\r\n"));
    assert_ne!(buffer("a"), buffer("\u{FEFF}a"));
}

#[test]
fn text_in_range() {
    let buffer = five_lines();
    let cases = [
        (range(1, 1, 1, 1), ""),
        (range(1, 1, 1, 2), "M"),
        (range(1, 2, 1, 3), "y"),
        (range(1, 1, 1, 14), "My First Line"),
        (range(1, 1, 2, 1), "My First Line\n"),
        (range(1, 1, 2, 2), "My First Line\n\t"),
        (range(1, 1, 2, 3), "My First Line\n\t\t"),
        (range(1, 1, 2, 17), "My First Line\n\t\tMy Second Line"),
        (range(1, 1, 3, 1), "My First Line\n\t\tMy Second Line\n"),
        (
            range(1, 1, 4, 1),
            "My First Line\n\t\tMy Second Line\n    Third Line\n",
        ),
    ];
    for (range, expected) in cases {
        assert_eq!(buffer.text_in_range(range), expected, "{range:?}");
    }
}

#[test]
fn text_in_range_clamps() {
    for eol in ["\r\n", "\n"] {
        let text = ["My First Line", "My Second Line", "My Third Line"].join(eol);
        let buffer = buffer(&text);
        let from_y = &text[1..];
        let cases = [
            (range(1, 2, 2, 1), format!("y First Line{eol}")),
            (range(1, 2, 2, 2), format!("y First Line{eol}M")),
            (
                range(1, 2, 2, 1000),
                format!("y First Line{eol}My Second Line"),
            ),
            (range(1, 2, 3, 1000), from_y.to_string()),
            (range(1, 1, 1000, 1000), text.clone()),
            (range(1, 0, 1, 3), "My".to_string()),
            (range(0, 0, 0, 0), String::new()),
        ];
        for (range, expected) in cases {
            assert_eq!(buffer.text_in_range(range), expected, "{range:?}");
        }
    }
}

#[test]
fn clamp_position() {
    let buffer = buffer("line one\nline two");
    let cases = [
        ((0, 0), (1, 1)),
        ((0, 1), (1, 1)),
        ((0, 7), (1, 1)),
        ((1, 1), (1, 1)),
        ((1, 2), (1, 2)),
        ((1, 30), (1, 9)),
        ((2, 0), (2, 1)),
        ((2, 1), (2, 1)),
        ((2, 2), (2, 2)),
        ((2, 30), (2, 9)),
        ((3, 0), (2, 9)),
        ((3, 1), (2, 9)),
        ((30, 30), (2, 9)),
        ((usize::MAX, usize::MAX), (2, 9)),
    ];
    for ((line, column), (clamped_line, clamped_column)) in cases {
        assert_eq!(
            buffer.clamp_position(Position::new(line, column)),
            Position::new(clamped_line, clamped_column),
            "{line}:{column}"
        );
    }
}

/// Upstream's tests around surrogate pairs: here 📚 is one column, so no position is inside it.
#[test]
fn an_emoji_is_one_column() {
    let buffer = buffer("a📚📚b");
    assert_eq!(buffer.line_len(1), 4);
    assert_eq!(buffer.offset_at(Position::new(1, 3)), 2);
    assert_eq!(buffer.text_in_range(range(1, 2, 1, 3)), "📚");
    assert_eq!(
        buffer.clamp_range(range(1, 3, 1, 30)),
        range(1, 3, 1, 5),
        "the end moves, the start does not"
    );
}

/// Upstream's `modifyPosition`: go to the offset, add, and come back.
#[test]
fn positions_and_offsets_stay_in_the_text() {
    let buffer = buffer("line one\nline two");
    let cases = [
        ((1, 1), 0, (1, 1)),
        ((0, 0), 0, (1, 1)),
        ((30, 1), 0, (2, 9)),
        ((1, 1), 17, (2, 9)),
        ((1, 1), 1, (1, 2)),
        ((1, 1), 3, (1, 4)),
        ((1, 2), 10, (2, 3)),
        ((1, 5), 13, (2, 9)),
        ((1, 2), 16, (2, 9)),
        ((2, 9), -17, (1, 1)),
        ((1, 2), -1, (1, 1)),
        ((1, 4), -3, (1, 1)),
        ((2, 3), -10, (1, 2)),
        ((2, 9), -13, (1, 5)),
        ((2, 9), -16, (1, 2)),
        ((1, 2), 100, (2, 9)),
    ];
    for ((line, column), by, (to_line, to_column)) in cases {
        let offset = buffer.offset_at(Position::new(line, column));
        let moved = buffer.position_at(offset.strict_add_signed(by));
        assert_eq!(moved, Position::new(to_line, to_column), "{line}:{column}");
    }
}

#[test]
fn first_non_whitespace_column() {
    let buffer = buffer("asd\n asd\n\tasd\n  asd\n\t\tasd\n \n  \n\t\n\t\t\n  \tasd\n\n");
    let columns: Vec<_> = (1..=12)
        .map(|line| buffer.first_non_whitespace_column(line).unwrap_or(0))
        .collect();
    assert_eq!(columns, [1, 2, 2, 3, 3, 0, 0, 0, 0, 4, 0, 0]);
}

#[test]
fn last_non_whitespace_column() {
    let buffer = buffer("asd\nasd \nasd\t\nasd  \nasd\t\t\n \n  \n\t\n\t\t\nasd  \t\n\n");
    let columns: Vec<_> = (1..=12)
        .map(|line| buffer.last_non_whitespace_column(line).unwrap_or(0))
        .collect();
    assert_eq!(columns, [4, 4, 4, 4, 4, 0, 0, 0, 0, 4, 0, 0]);
}

#[test]
fn issue_1580_set_eol_changes_every_line() {
    let mut buffer = buffer("Hello\nWorld!");
    assert!(buffer.set_eol(Eol::CrLf));
    assert_eq!(buffer.text(), "Hello\r\nWorld!");
    assert_eq!(buffer.offset_at(Position::new(2, 1)), 7);
    assert!(!buffer.set_eol(Eol::CrLf));
    assert!(buffer.set_eol(Eol::Lf));
    assert_eq!(buffer.text(), "Hello\nWorld!");
}

#[test]
fn chunks_are_the_whole_text() {
    assert_eq!(buffer("").chunks().collect::<String>(), "");
    let text = ["Just some text that is a bit long"; 1000].join("\n");
    assert_eq!(buffer(&text).chunks().collect::<String>(), text);
}
```

The unit tests, each at the end of its file. `crates/buffer/src/position.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_puts_its_ends_in_order() {
        assert_eq!(Range::new(2, 5, 1, 9), Range::new(1, 9, 2, 5));
        assert_eq!(Range::new(1, 9, 1, 2), Range::new(1, 2, 1, 9));
        assert!(Range::new(3, 4, 3, 4).is_empty());
    }

    #[test]
    fn a_selection_made_backwards_covers_the_same_range() {
        let (a, b) = (Position::new(1, 4), Position::new(2, 2));
        assert_eq!(Selection::new(b, a).range(), Selection::new(a, b).range());
        assert!(Selection::cursor(a).range().is_empty());
    }
}
```

`crates/buffer/src/eol.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_each_line_ending_once() {
        assert_eq!(
            EolCounts::of("a\r\nb\rc\nd\r\r\n"),
            EolCounts {
                cr: 2,
                lf: 1,
                crlf: 2
            }
        );
    }

    #[test]
    fn crlf_needs_more_than_half() {
        assert_eq!(EolCounts::of("a\r\nb\n").dominant(Eol::CrLf), Eol::Lf);
        assert_eq!(EolCounts::of("a\r\nb\r\nc\n").dominant(Eol::Lf), Eol::CrLf);
        assert_eq!(EolCounts::of("abc").dominant(Eol::CrLf), Eol::CrLf);
    }

    #[test]
    fn normalizes_every_kind() {
        assert_eq!(normalize("a\r\nb\rc\nd\r", Eol::Lf), "a\nb\nc\nd\n");
        assert_eq!(
            normalize("a\r\nb\rc\nd\r", Eol::CrLf),
            "a\r\nb\r\nc\r\nd\r\n"
        );
    }

    #[test]
    fn leaves_normalized_text_alone() {
        assert!(matches!(normalize("a\nb", Eol::Lf), Cow::Borrowed(_)));
        assert!(matches!(normalize("a\r\nb", Eol::CrLf), Cow::Borrowed(_)));
        assert!(matches!(normalize("ab", Eol::CrLf), Cow::Borrowed(_)));
    }
}
```

`crates/buffer/src/flags.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_ascii_is_tab_line_breaks_and_printable() {
        assert!(!has_non_basic_ascii("a~ \t\r\n"));
        assert!(has_non_basic_ascii("\u{7f}"));
        assert!(has_non_basic_ascii("\u{0}"));
        assert!(has_non_basic_ascii("Zürich"));
    }

    #[test]
    fn rtl_is_what_vs_code_calls_rtl() {
        // The count and the checksum come from running VS Code's regular expression over every
        // char in Node.
        let rtl = ('\0'..=char::MAX).filter(|&c| is_rtl(c));
        let (count, checksum) = rtl.fold((0, 0), |(count, sum): (u32, u64), c| {
            (count + 1, (sum * 31 + u64::from(c)) % 1_000_000_007)
        });
        assert_eq!((count, checksum), (4677, 210_119_810));
        assert!(has_rtl("Hello זוהי"));
        assert!(!has_rtl("Hello Zürich 📚"));
    }
}
```

- [ ] **Step 4: Run it, confirm it fails**

Run: `cargo test -p buffer`
Expect: does not compile, ``unresolved imports `buffer::Eol`, `buffer::Position`, `buffer::Range`, `buffer::TextBuffer` ``.

- [ ] **Step 5: Implement**

`crates/buffer/src/position.rs`, above the tests:

```rust
//! Positions, ranges and selections. Follows VS Code's
//! `src/vs/editor/common/core/{position,range,selection}.ts`.

/// A place between two chars. `line` and `column` start at 1; `column` counts chars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl Position {
    pub fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

/// The text from `start` up to `end`. The constructors put the two in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Range {
    pub start: Position,
    pub end: Position,
}

impl Range {
    pub fn new(start_line: usize, start_column: usize, end_line: usize, end_column: usize) -> Self {
        Self::between(
            Position::new(start_line, start_column),
            Position::new(end_line, end_column),
        )
    }

    /// The range between two positions, given in either order.
    pub fn between(a: Position, b: Position) -> Self {
        Self {
            start: a.min(b),
            end: a.max(b),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

/// A cursor and what it has selected: from `anchor`, where selecting began, to `head`, where the
/// cursor is. Either can come first in the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Selection {
    pub anchor: Position,
    pub head: Position,
}

impl Selection {
    pub fn new(anchor: Position, head: Position) -> Self {
        Self { anchor, head }
    }

    /// A cursor at `at` with nothing selected.
    pub fn cursor(at: Position) -> Self {
        Self::new(at, at)
    }

    pub fn range(&self) -> Range {
        Range::between(self.anchor, self.head)
    }
}
```

`crates/buffer/src/eol.rs`, above the tests:

```rust
//! Line endings. Follows VS Code's `src/vs/editor/common/core/misc/eolCounter.ts` and the choice
//! of line ending in `pieceTreeTextBufferBuilder.ts`.

use std::borrow::Cow;

/// The line ending a buffer uses for every line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eol {
    Lf,
    CrLf,
}

impl Eol {
    pub fn as_str(self) -> &'static str {
        match self {
            Eol::Lf => "\n",
            Eol::CrLf => "\r\n",
        }
    }
}

/// How often each line ending occurs in a text.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct EolCounts {
    cr: usize,
    lf: usize,
    crlf: usize,
}

impl EolCounts {
    pub(crate) fn of(text: &str) -> Self {
        let mut counts = Self::default();
        let mut after_cr = false;
        for byte in text.bytes() {
            match byte {
                b'\n' if after_cr => {
                    counts.cr -= 1;
                    counts.crlf += 1;
                }
                b'\n' => counts.lf += 1,
                b'\r' => counts.cr += 1,
                _ => {}
            }
            after_cr = byte == b'\r';
        }
        counts
    }

    /// CRLF when more than half of the line endings contain a \r; `default` when there are none.
    pub(crate) fn dominant(&self, default: Eol) -> Eol {
        let total = self.cr + self.lf + self.crlf;
        if total == 0 {
            default
        } else if (self.cr + self.crlf) * 2 > total {
            Eol::CrLf
        } else {
            Eol::Lf
        }
    }

    fn are_all(&self, eol: Eol) -> bool {
        self.cr == 0
            && match eol {
                Eol::Lf => self.crlf == 0,
                Eol::CrLf => self.lf == 0,
            }
    }
}

/// `text` with every \r\n, \r and \n replaced by `eol`.
pub(crate) fn normalize(text: &str, eol: Eol) -> Cow<'_, str> {
    if EolCounts::of(text).are_all(eol) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['\r', '\n']) {
        out.push_str(&rest[..at]);
        out.push_str(eol.as_str());
        let len = if rest[at..].starts_with("\r\n") { 2 } else { 1 };
        rest = &rest[at + len..];
    }
    out.push_str(rest);
    Cow::Owned(out)
}
```

`crates/buffer/src/flags.rs`, above the tests:

```rust
//! What kinds of characters a text contains, so rendering can take shortcuts later. Follows
//! `isBasicASCII` and `containsRTL` in VS Code's `src/vs/base/common/strings.ts`.

/// Anything but tab, line breaks and the printable ASCII characters.
pub(crate) fn has_non_basic_ascii(text: &str) -> bool {
    text.bytes()
        .any(|b| !matches!(b, b'\t' | b'\n' | b'\r' | 0x20..=0x7e))
}

/// Any character with the bidirectional class "R" or "AL" (Hebrew, Arabic and others).
pub(crate) fn has_rtl(text: &str) -> bool {
    text.chars().any(is_rtl)
}

fn is_rtl(c: char) -> bool {
    // Below the first one: nearly all text, so answer it first.
    c >= '\u{05BE}'
        && matches!(c,
            '\u{05BE}' | '\u{05C0}' | '\u{05C3}' | '\u{05C6}' | '\u{05D0}'..='\u{05F4}'
            | '\u{0608}' | '\u{060B}' | '\u{060D}' | '\u{061B}'..='\u{064A}'
            | '\u{066D}'..='\u{066F}' | '\u{0671}'..='\u{06D5}' | '\u{06E5}' | '\u{06E6}'
            | '\u{06EE}' | '\u{06EF}' | '\u{06FA}'..='\u{0710}' | '\u{0712}'..='\u{072F}'
            | '\u{074D}'..='\u{07A5}' | '\u{07B1}'..='\u{07EA}' | '\u{07F4}' | '\u{07F5}'
            | '\u{07FA}' | '\u{07FE}'..='\u{0815}' | '\u{081A}' | '\u{0824}' | '\u{0828}'
            | '\u{0830}'..='\u{0858}' | '\u{085E}'..='\u{088E}' | '\u{08A0}'..='\u{08C9}'
            | '\u{200F}' | '\u{FB1D}' | '\u{FB1F}'..='\u{FB28}' | '\u{FB2A}'..='\u{FD3D}'
            | '\u{FD50}'..='\u{FDC7}' | '\u{FDF0}'..='\u{FDFC}' | '\u{FE70}'..='\u{FEFC}'
            | '\u{10800}'..='\u{1091B}' | '\u{10920}'..='\u{10A00}' | '\u{10A10}'..='\u{10A35}'
            | '\u{10A40}'..='\u{10AE4}' | '\u{10AEB}'..='\u{10B35}' | '\u{10B40}'..='\u{10BFF}'
            | '\u{10C00}'..='\u{10D23}' | '\u{10E80}'..='\u{10EA9}' | '\u{10EAD}'..='\u{10F45}'
            | '\u{10F51}'..='\u{10F81}' | '\u{10F86}'..='\u{10FF6}' | '\u{1E800}'..='\u{1E8CF}'
            | '\u{1E900}'..='\u{1E943}' | '\u{1E94B}'..='\u{1EBFF}' | '\u{1EC00}'..='\u{1EEBB}')
}
```

`crates/buffer/src/text_buffer.rs`:

```rust
//! The text of one file: a rope, its line ending and its byte order mark. Follows VS Code's
//! `src/vs/editor/common/model/pieceTreeTextBuffer/pieceTreeTextBuffer.ts`, on a rope instead of
//! a piece tree, and the range checks in `src/vs/editor/common/model/textModel.ts`.

use std::borrow::Cow;

use ropey::Rope;

use crate::eol::{self, Eol, EolCounts};
use crate::flags;
use crate::position::{Position, Range};

const BOM: char = '\u{FEFF}';

/// Text in memory. Every line ends in the same [`Eol`]. Cloning is cheap and shares the text, so
/// a clone is a snapshot that another thread can read while this one is edited.
#[derive(Debug, Clone)]
pub struct TextBuffer {
    rope: Rope,
    eol: Eol,
    has_bom: bool,
    might_contain_rtl: bool,
    might_contain_non_basic_ascii: bool,
}

/// Equal text, line ending and byte order mark.
impl PartialEq for TextBuffer {
    fn eq(&self, other: &Self) -> bool {
        self.eol == other.eol && self.has_bom == other.has_bom && self.rope == other.rope
    }
}

impl Eq for TextBuffer {}

impl TextBuffer {
    /// A buffer with `text`, in the line ending most of its lines use: mixed line endings are
    /// made the same. `default_eol` is for text without line breaks. A byte order mark at the
    /// start is remembered but is not part of the text.
    pub fn new(text: &str, default_eol: Eol) -> Self {
        let body = text.strip_prefix(BOM).unwrap_or(text);
        let eol = EolCounts::of(body).dominant(default_eol);
        Self {
            has_bom: body.len() < text.len(),
            ..Self::from_raw(&eol::normalize(body, eol), eol)
        }
    }

    /// A buffer with exactly `text`, whatever its line endings are.
    fn from_raw(text: &str, eol: Eol) -> Self {
        let non_basic_ascii = flags::has_non_basic_ascii(text);
        Self {
            rope: Rope::from_str(text),
            eol,
            has_bom: false,
            might_contain_rtl: non_basic_ascii && flags::has_rtl(text),
            might_contain_non_basic_ascii: non_basic_ascii,
        }
    }

    pub fn eol(&self) -> Eol {
        self.eol
    }

    /// Changes the line ending of every line. Lines and columns stay the same, char offsets do
    /// not. Returns false when the buffer already used `eol`.
    pub fn set_eol(&mut self, eol: Eol) -> bool {
        if self.eol == eol {
            return false;
        }
        self.rope = Rope::from_str(&eol::normalize(&self.text(), eol));
        self.eol = eol;
        true
    }

    /// The file started with a byte order mark.
    pub fn has_bom(&self) -> bool {
        self.has_bom
    }

    /// False only when there is certainly no right-to-left text. Stays true after deleting it.
    pub fn might_contain_rtl(&self) -> bool {
        self.might_contain_rtl
    }

    /// False only when the text is certainly tabs, line breaks and printable ASCII. Stays true
    /// after deleting the rest.
    pub fn might_contain_non_basic_ascii(&self) -> bool {
        self.might_contain_non_basic_ascii
    }

    pub fn len_chars(&self) -> usize {
        self.rope.len_chars()
    }

    /// The whole text, without the byte order mark.
    pub fn text(&self) -> String {
        self.rope.to_string()
    }

    /// The whole text in pieces, in order, without the byte order mark.
    pub fn chunks(&self) -> impl Iterator<Item = &str> {
        self.rope.chunks()
    }

    /// At least 1: an empty buffer has one empty line.
    pub fn line_count(&self) -> usize {
        self.rope.len_lines()
    }

    /// The text of a line without its line break.
    ///
    /// # Panics
    /// When there is no such line. Lines start at 1.
    pub fn line(&self, line: usize) -> Cow<'_, str> {
        let start = self.line_start(line);
        self.rope.slice(start..start + self.line_len(line)).into()
    }

    /// The number of chars in a line without its line break.
    ///
    /// # Panics
    /// When there is no such line. Lines start at 1.
    pub fn line_len(&self, line: usize) -> usize {
        let start = self.line_start(line);
        if line == self.line_count() {
            return self.len_chars() - start;
        }
        let next = self.line_start(line + 1);
        let ends_in_crlf = next - start >= 2
            && self.rope.char(next - 2) == '\r'
            && self.rope.char(next - 1) == '\n';
        next - start - if ends_in_crlf { 2 } else { 1 }
    }

    /// The column after the last char of a line.
    ///
    /// # Panics
    /// When there is no such line. Lines start at 1.
    pub fn line_max_column(&self, line: usize) -> usize {
        self.line_len(line) + 1
    }

    /// The column of the first char that is not a space or a tab, or `None` if there is none.
    ///
    /// # Panics
    /// When there is no such line. Lines start at 1.
    pub fn first_non_whitespace_column(&self, line: usize) -> Option<usize> {
        let at = self
            .line(line)
            .chars()
            .position(|c| c != ' ' && c != '\t')?;
        Some(at + 1)
    }

    /// The column after the last char that is not a space or a tab, or `None` if there is none.
    ///
    /// # Panics
    /// When there is no such line. Lines start at 1.
    pub fn last_non_whitespace_column(&self, line: usize) -> Option<usize> {
        let text = self.line(line);
        let trimmed = text.trim_end_matches([' ', '\t']);
        (!trimmed.is_empty()).then(|| trimmed.chars().count() + 1)
    }

    /// The nearest position that exists: in the text, and not inside a line break.
    pub fn clamp_position(&self, position: Position) -> Position {
        if position.line < 1 {
            return Position::new(1, 1);
        }
        let last = self.line_count();
        if position.line > last {
            return Position::new(last, self.line_max_column(last));
        }
        let max = self.line_max_column(position.line);
        Position::new(position.line, position.column.clamp(1, max))
    }

    /// The range with both ends moved to the nearest position that exists.
    pub fn clamp_range(&self, range: Range) -> Range {
        Range::between(
            self.clamp_position(range.start),
            self.clamp_position(range.end),
        )
    }

    /// The number of chars before a position. The position is clamped first.
    pub fn offset_at(&self, position: Position) -> usize {
        let position = self.clamp_position(position);
        self.line_start(position.line) + position.column - 1
    }

    /// The position after `offset` chars, or the end of the text if it is shorter. An offset
    /// between \r and \n gives the position before the \r.
    pub fn position_at(&self, offset: usize) -> Position {
        let offset = offset.min(self.len_chars());
        let line = self.rope.char_to_line(offset) + 1;
        let column = offset - self.line_start(line) + 1;
        Position::new(line, column.min(self.line_max_column(line)))
    }

    /// The text in a range, with the buffer's line ending. The range is clamped first.
    pub fn text_in_range(&self, range: Range) -> String {
        let (start, end) = (self.offset_at(range.start), self.offset_at(range.end));
        self.rope.slice(start..end).to_string()
    }

    fn line_start(&self, line: usize) -> usize {
        self.rope.line_to_char(line - 1)
    }
}
```

`crates/buffer/src/lib.rs`:

```rust
//! Text storage: the rope and its lines. UI-free, so it builds and is tested on Linux.
//!
//! Follows VS Code 1.150.0's `src/vs/editor/common/model` (MIT, Copyright (c) Microsoft
//! Corporation): same line breaks, edit rules and undo stops. Lines and columns start at 1, as
//! there, but a column counts chars where VS Code counts UTF-16 code units.

mod eol;
mod flags;
mod position;
mod text_buffer;

pub use eol::Eol;
pub use position::{Position, Range, Selection};
pub use text_buffer::TextBuffer;
```

- [ ] **Step 6: Run it, confirm it passes**

Run: `cargo test -p buffer`
Expect: 8 unit tests and 15 tests in `buffer.rs` pass.

- [ ] **Step 7: Commit**

```powershell
cargo fmt --all --check
cargo clippy -p buffer --all-targets -- -D warnings
git add crates/buffer Cargo.lock
git commit -m "feat(buffer): store text in a rope with VS Code's lines and positions"
```

---

### Task 2: Applying edits

**Files:**
- Create: `crates/buffer/src/text_change.rs`, `crates/buffer/src/text_buffer/edits.rs`
- Modify: `crates/buffer/Cargo.toml`, `crates/buffer/src/text_buffer.rs`, `crates/buffer/src/lib.rs`, `Cargo.lock`
- Test: `crates/buffer/tests/edits.rs`

**Interfaces:**
- Consumes (Task 1): `TextBuffer` and its private fields, `Position`, `Range`, `Eol`, `eol::normalize`, `flags::{has_non_basic_ascii, has_rtl}`.
- Produces (all `pub`, re-exported from the crate root):
  - `Edit { range: Range, text: String }`, `Edit::new(range, text: impl Into<String>)`
  - `AppliedEdit { old_range: Range, new_range: Range, change: TextChange }`, `inverse() -> Edit`, `is_noop() -> bool`
  - `TextChange { old_position: usize, old_text: String, new_position: usize, new_text: String }`, `old_len()`, `old_end()`, `new_len()`, `new_end()`
  - `EditError::Overlapping`
  - `TextBuffer::apply_edits(&mut self, edits: &[Edit]) -> Result<Vec<AppliedEdit>, EditError>`
- Produces, inside the crate: `text_buffer::edits::Op { index: usize, start: usize, end: usize, text: String }`, `TextBuffer::apply_ops(&mut self, Vec<Op>) -> Vec<AppliedEdit>`, `TextBuffer::replace(&mut self, start, end, &str)` (within `text_buffer`), `TextChange::delta() -> isize`, `text_change::shift(position: usize, by: isize) -> usize`

- [ ] **Step 1: Write the failing tests**

`crates/buffer/tests/edits.rs`:

```rust
//! Ported from VS Code 1.150.0, `src/vs/editor/test/common/model` (MIT, Copyright (c) Microsoft
//! Corporation): `model.test.ts`, `modelEditOperation.test.ts`, `editableTextModel.test.ts` and the
//! snapshot tests of `pieceTreeTextBuffer.test.ts`. Columns count chars, so a test around 📚 has
//! other columns than upstream.

use buffer::{Edit, EditError, Eol, Range, TextBuffer};

const LINES: [&str; 5] = [
    "My First Line",
    "\t\tMy Second Line",
    "    Third Line",
    "",
    "1",
];

fn buffer(text: &str) -> TextBuffer {
    TextBuffer::new(text, Eol::Lf)
}

/// The text upstream's model tests start from: `LINES` with mixed line endings.
fn five_lines() -> TextBuffer {
    buffer("My First Line\r\n\t\tMy Second Line\n    Third Line\n\r\n1")
}

fn lines(buffer: &TextBuffer) -> Vec<String> {
    (1..=buffer.line_count())
        .map(|line| buffer.line(line).into_owned())
        .collect()
}

fn range(start_line: usize, start_column: usize, end_line: usize, end_column: usize) -> Range {
    Range::new(start_line, start_column, end_line, end_column)
}

fn insert(line: usize, column: usize, text: &str) -> Edit {
    Edit::new(range(line, column, line, column), text)
}

fn delete(range: Range) -> Edit {
    Edit::new(range, "")
}

/// Applies one edit to `five_lines` and compares all lines, then undoes it with the inverse.
fn check_edit(edit: Edit, expected: &[&str]) {
    let mut buffer = five_lines();
    let applied = buffer.apply_edits(std::slice::from_ref(&edit)).unwrap();
    assert_eq!(lines(&buffer), expected);

    let applied = buffer.apply_edits(&[applied[0].inverse()]).unwrap();
    assert_eq!(lines(&buffer), LINES);
    assert_eq!(applied[0].inverse(), edit);
}

#[test]
fn single_inserts() {
    let [_, second, third, fourth, fifth] = LINES;
    check_edit(insert(1, 1, ""), &LINES);
    check_edit(
        insert(1, 1, "foo "),
        &["foo My First Line", second, third, fourth, fifth],
    );
    check_edit(
        insert(1, 3, " incredibly awesome"),
        &[
            "My incredibly awesome First Line",
            second,
            third,
            fourth,
            fifth,
        ],
    );
    check_edit(
        insert(1, 14, " with text at the end."),
        &[
            "My First Line with text at the end.",
            second,
            third,
            fourth,
            fifth,
        ],
    );
    check_edit(
        insert(1, 3, " new line\nOne more line in the middle\nNo longer"),
        &[
            "My new line",
            "One more line in the middle",
            "No longer First Line",
            second,
            third,
            fourth,
            fifth,
        ],
    );
    check_edit(
        insert(1, 3, "\n\n\n\n"),
        &[
            "My",
            "",
            "",
            "",
            " First Line",
            second,
            third,
            fourth,
            fifth,
        ],
    );
    check_edit(
        insert(1, 1, "1\n2\n3\n4\n"),
        &["1", "2", "3", "4", LINES[0], second, third, fourth, fifth],
    );
}

#[test]
fn single_deletes_and_replaces() {
    let [_, second, third, fourth, fifth] = LINES;
    check_edit(
        delete(range(1, 1, 1, 2)),
        &["y First Line", second, third, fourth, fifth],
    );
    check_edit(
        delete(range(1, 1, 1, 14)),
        &["", second, third, fourth, fifth],
    );
    check_edit(
        delete(range(1, 4, 2, 6)),
        &["My Second Line", third, fourth, fifth],
    );
    check_edit(delete(range(1, 4, 3, 5)), &["My Third Line", fourth, fifth]);
    check_edit(delete(range(1, 1, 5, 2)), &[""]);
    check_edit(
        Edit::new(range(1, 1, 1, 14), "My new First Line."),
        &["My new First Line.", second, third, fourth, fifth],
    );
    check_edit(
        Edit::new(range(1, 1, 3, 15), "My new First Line."),
        &["My new First Line.", fourth, fifth],
    );
    check_edit(
        Edit::new(range(1, 2, 3, 15), "My new First Line."),
        &["MMy new First Line.", fourth, fifth],
    );
    check_edit(
        Edit::new(range(1, 2, 3, 2), "My new First Line."),
        &["MMy new First Line.   Third Line", fourth, fifth],
    );
}

/// Upstream's `_getInverseEditRanges` tests: where the new text of each edit ends up.
#[test]
fn new_ranges() {
    type Ops<'a> = &'a [(usize, usize, usize, usize, &'a str)];
    type Expected<'a> = &'a [(usize, usize, usize, usize)];
    let cases: [(Ops, Expected); 18] = [
        (&[(1, 1, 1, 1, "hello")], &[(1, 1, 1, 6)]),
        (
            &[(2, 1, 2, 2, ""), (3, 1, 4, 2, "")],
            &[(2, 1, 2, 1), (3, 1, 3, 1)],
        ),
        (
            &[(1, 1, 1, 1, "hello"), (2, 1, 2, 1, "world")],
            &[(1, 1, 1, 6), (2, 1, 2, 6)],
        ),
        (
            &[(1, 1, 1, 1, "hello"), (1, 2, 1, 2, "world")],
            &[(1, 1, 1, 6), (1, 7, 1, 12)],
        ),
        (
            &[(1, 1, 1, 1, "hello"), (1, 4, 1, 4, "world")],
            &[(1, 1, 1, 6), (1, 9, 1, 14)],
        ),
        (&[(1, 1, 1, 1, "hello\nworld")], &[(1, 1, 2, 6)]),
        (
            &[(1, 1, 1, 1, "hello\nworld"), (2, 1, 2, 1, "how\nare\nyou?")],
            &[(1, 1, 2, 6), (3, 1, 5, 5)],
        ),
        (
            &[(1, 1, 1, 1, "hello\nworld"), (1, 2, 1, 2, "how\nare\nyou?")],
            &[(1, 1, 2, 6), (2, 7, 4, 5)],
        ),
        (&[(1, 1, 1, 6, "")], &[(1, 1, 1, 1)]),
        (
            &[(1, 1, 1, 6, ""), (2, 1, 2, 6, "")],
            &[(1, 1, 1, 1), (2, 1, 2, 1)],
        ),
        (
            &[(1, 1, 1, 6, ""), (1, 7, 1, 12, "")],
            &[(1, 1, 1, 1), (1, 2, 1, 2)],
        ),
        (
            &[(1, 1, 1, 6, ""), (1, 9, 1, 14, "")],
            &[(1, 1, 1, 1), (1, 4, 1, 4)],
        ),
        (&[(1, 1, 2, 6, "")], &[(1, 1, 1, 1)]),
        (
            &[(1, 1, 2, 6, ""), (3, 1, 5, 5, "")],
            &[(1, 1, 1, 1), (2, 1, 2, 1)],
        ),
        (
            &[(1, 1, 2, 6, ""), (2, 7, 4, 5, "")],
            &[(1, 1, 1, 1), (1, 2, 1, 2)],
        ),
        (&[(1, 1, 1, 6, "Hello world")], &[(1, 1, 1, 12)]),
        (
            &[(1, 1, 1, 6, "Hello world"), (1, 7, 1, 8, "How are you?")],
            &[(1, 1, 1, 12), (1, 13, 1, 25)],
        ),
        (
            &[(1, 2, 1, 2, "\n  "), (1, 5, 1, 6, ""), (1, 9, 1, 9, "\n")],
            &[(1, 2, 2, 3), (2, 6, 2, 6), (2, 9, 3, 1)],
        ),
    ];
    for (ops, expected) in cases {
        let mut buffer = buffer(&["xxxxxxxxxxxxxxxxxxxx"; 6].join("\n"));
        let edits: Vec<Edit> = ops
            .iter()
            .map(|&(a, b, c, d, text)| Edit::new(range(a, b, c, d), text))
            .collect();
        let applied = buffer.apply_edits(&edits).unwrap();
        let actual: Vec<Range> = applied.iter().map(|edit| edit.new_range).collect();
        let expected: Vec<Range> = expected
            .iter()
            .map(|&(a, b, c, d)| range(a, b, c, d))
            .collect();
        assert_eq!(actual, expected, "{ops:?}");
    }
}

#[test]
fn issue_46342_results_are_in_the_order_given() {
    let applied = five_lines()
        .apply_edits(&[insert(2, 1, "a"), insert(1, 1, "b")])
        .unwrap();
    assert_eq!(applied[0].new_range, range(2, 1, 2, 2));
    assert_eq!(applied[1].new_range, range(1, 1, 1, 2));
}

#[test]
fn issue_48741_inverse_of_touching_edits_out_of_order() {
    let mut buffer = buffer("line1\nline2\nline3\n");
    let applied = buffer
        .apply_edits(&[
            insert(4, 1, "line3"),
            delete(range(3, 1, 3, 6)),
            delete(range(2, 1, 3, 1)),
            insert(3, 6, "\nline2"),
        ])
        .unwrap();
    let inverse: Vec<Edit> = applied.iter().map(|edit| edit.inverse()).collect();
    buffer.apply_edits(&inverse).unwrap();
    assert_eq!(buffer.text(), "line1\nline2\nline3\n");
}

#[test]
fn issue_47733_edits_next_to_an_emoji() {
    let mut buffer = buffer("'👁'");
    buffer
        .apply_edits(&[insert(1, 1, "\""), insert(1, 2, "\"")])
        .unwrap();
    assert_eq!(buffer.text(), "\"'\"👁'");
    buffer
        .apply_edits(&[delete(range(1, 1, 1, 2)), delete(range(1, 3, 1, 4))])
        .unwrap();
    assert_eq!(buffer.text(), "'👁'");
}

#[test]
fn high_low_surrogates_replace_an_emoji() {
    let mut buffer = buffer("📚some\nvery nice\ntext");
    buffer
        .apply_edits(&[Edit::new(range(1, 1, 1, 2), "a")])
        .unwrap();
    assert_eq!(buffer.text(), "asome\nvery nice\ntext");
}

#[test]
fn overlapping_edits_fail_and_change_nothing() {
    let edits = [
        [
            Edit::new(range(1, 1, 1, 2), "b"),
            Edit::new(range(1, 1, 1, 3), "ab"),
        ],
        [delete(range(1, 1, 1, 2)), delete(range(1, 1, 1, 3))],
    ];
    for edits in edits {
        let mut buffer = buffer("hello world");
        assert_eq!(buffer.apply_edits(&edits), Err(EditError::Overlapping));
        assert_eq!(buffer.text(), "hello world");
    }
}

#[test]
fn inserted_text_updates_what_the_buffer_might_contain() {
    let (hebrew, arabic) = ("זוהי עובדה מבוססת שדעתו", "هناك حقيقة مثبتة منذ زمن طويل");
    let everything = range(1, 1, 10, 10);
    // Text, edit, and then might contain non basic ASCII and might contain RTL.
    let cases = [
        (
            format!("Hello,\n{hebrew}"),
            insert(1, 1, "hello"),
            (true, true),
        ),
        (
            format!("Hello,\n{hebrew}"),
            delete(everything),
            (true, true),
        ),
        (
            format!("Hello,\n{hebrew}"),
            insert(1, 1, arabic),
            (true, true),
        ),
        (
            "Hello,\nworld!".into(),
            insert(1, 1, "hello\nsecond line"),
            (false, false),
        ),
        ("Hello,\nworld!".into(), insert(1, 1, arabic), (true, true)),
        ("Hello,\nworld!".into(), insert(1, 1, hebrew), (true, true)),
        (
            "Hello,\nZürich".into(),
            insert(1, 1, "hello\nsecond line"),
            (true, false),
        ),
        ("Hello,\nZürich".into(), delete(everything), (true, false)),
        (
            "Hello,\nZürich".into(),
            insert(1, 1, "Zürich"),
            (true, false),
        ),
        (
            "Hello,\nworld!".into(),
            insert(1, 1, "Zürich\nZürich"),
            (true, false),
        ),
    ];
    for (text, edit, expected) in cases {
        let mut buffer = buffer(&text);
        buffer.apply_edits(std::slice::from_ref(&edit)).unwrap();
        let actual = (
            buffer.might_contain_non_basic_ascii(),
            buffer.might_contain_rtl(),
        );
        assert_eq!(actual, expected, "{text:?} {edit:?}");
    }
}

/// Upstream's "CRLF edit normalization": new text that ends in half a line break.
#[test]
fn a_trailing_cr_joins_the_line_break_after_the_range() {
    let abc = range(1, 1, 1, 4);
    // Text, edit, text afterwards.
    let cases = [
        ("abc\r\ndef\r\n", Edit::new(abc, "xyz\r"), "xyz\r\ndef\r\n"),
        (
            "abc\r\ndef\r\n",
            Edit::new(abc, "xyz\r\n"),
            "xyz\r\n\r\ndef\r\n",
        ),
        ("abc\ndef\n", Edit::new(abc, "xyz\r"), "xyz\n\ndef\n"),
        (
            "#include \"a.h\"\r\n#include \"c.h\"\r\n#include \"b.h\"\r\n",
            Edit::new(
                range(1, 1, 3, 15),
                "#include \"a.h\"\r\n#include \"b.h\"\r\n#include \"c.h\"\r",
            ),
            "#include \"a.h\"\r\n#include \"b.h\"\r\n#include \"c.h\"\r\n",
        ),
        // Not upstream: at the end of the text there is no line break to join, so it stays.
        // Upstream drops it.
        ("a\r\nb", insert(2, 2, "c\r"), "a\r\nbc\r\n"),
    ];
    for (text, edit, expected) in cases {
        let mut buffer = buffer(text);
        buffer.apply_edits(std::slice::from_ref(&edit)).unwrap();
        assert_eq!(buffer.text(), expected, "{text:?} {edit:?}");
    }

    let mut one_line = TextBuffer::new("abcdef", Eol::CrLf);
    one_line.apply_edits(&[Edit::new(abc, "xyz\r")]).unwrap();
    assert_eq!(one_line.text(), "xyz\r\ndef");
}

#[test]
fn a_snapshot_does_not_change() {
    let mut buffer = buffer("abc\ndef");
    let snapshot = buffer.clone();
    buffer
        .apply_edits(&[delete(range(2, 1, 2, 4)), insert(1, 1, "!")])
        .unwrap();
    assert_eq!(buffer.text(), "!abc\n");
    assert_eq!(snapshot.text(), "abc\ndef");
}

#[test]
fn a_buffer_made_by_edits_equals_one_made_at_once() {
    let mut edited = buffer("ade");
    edited.apply_edits(&[insert(1, 2, "bc")]).unwrap();
    assert_eq!(edited, buffer("abcde"));
}
```

- [ ] **Step 2: Run it, confirm it fails**

Run: `cargo test -p buffer --test edits`
Expect: does not compile, ``unresolved imports `buffer::Edit`, `buffer::EditError` `` and ``no method named `apply_edits` ``.

- [ ] **Step 3: Implement**

`crates/buffer/Cargo.toml`, at the end:

```toml
thiserror = "2.0.21"
```

`crates/buffer/src/text_change.rs`:

```rust
//! One replaced piece of text. Follows `TextChange` in VS Code's
//! `src/vs/editor/common/core/textChange.ts`.

/// `old_text` at `old_position` became `new_text` at `new_position`. Positions are char offsets:
/// the old one into the text before the whole edit, the new one into the text after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextChange {
    pub old_position: usize,
    pub old_text: String,
    pub new_position: usize,
    pub new_text: String,
}

impl TextChange {
    pub fn old_len(&self) -> usize {
        self.old_text.chars().count()
    }

    pub fn old_end(&self) -> usize {
        self.old_position + self.old_len()
    }

    pub fn new_len(&self) -> usize {
        self.new_text.chars().count()
    }

    pub fn new_end(&self) -> usize {
        self.new_position + self.new_len()
    }

    /// How many chars longer (or shorter) this makes the text.
    pub(crate) fn delta(&self) -> isize {
        self.new_len() as isize - self.old_len() as isize
    }
}

/// Moves an offset by a number of chars added (or removed) before it.
pub(crate) fn shift(position: usize, by: isize) -> usize {
    position
        .checked_add_signed(by)
        .expect("a change never moves to before the start of the text")
}
```

`crates/buffer/src/text_buffer/edits.rs`:

```rust
//! Applying edits. Follows `applyEdits` in VS Code's
//! `src/vs/editor/common/model/pieceTreeTextBuffer/pieceTreeTextBuffer.ts`.

use super::TextBuffer;
use crate::eol::{self, Eol};
use crate::flags;
use crate::position::Range;
use crate::text_change::{TextChange, shift};

/// Replace the text in `range` with `text`. Both can be empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub range: Range,
    pub text: String,
}

impl Edit {
    pub fn new(range: Range, text: impl Into<String>) -> Self {
        Self {
            range,
            text: text.into(),
        }
    }
}

/// What one [`Edit`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedEdit {
    /// The replaced range, in the text before all edits.
    pub old_range: Range,
    /// Where the new text is, in the text after all edits.
    pub new_range: Range,
    /// The old and the new text, with their char offsets.
    pub change: TextChange,
}

impl AppliedEdit {
    /// The edit that puts the old text back. Apply the inverses of all edits together.
    pub fn inverse(&self) -> Edit {
        Edit::new(self.new_range, self.change.old_text.as_str())
    }

    /// Nothing was removed and nothing was inserted.
    pub fn is_noop(&self) -> bool {
        self.change.old_text.is_empty() && self.change.new_text.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    /// Two edits replace the same text. Nothing was changed.
    #[error("edits overlap")]
    Overlapping,
}

/// An edit as char offsets, with its text in the buffer's line ending.
pub(crate) struct Op {
    /// Place in the list the caller gave.
    pub(crate) index: usize,
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) text: String,
}

impl TextBuffer {
    /// Applies all edits at once. Every range is in the text as it is now and is clamped to it.
    /// Edits may touch but not overlap; inserts at the same place keep their order. Line breaks
    /// in the new text become the buffer's line ending.
    ///
    /// Returns what each edit did, in the order given. When edits touch, it is in text order
    /// instead, because then the order of the inverse edits matters.
    pub fn apply_edits(&mut self, edits: &[Edit]) -> Result<Vec<AppliedEdit>, EditError> {
        let mut ops: Vec<Op> = edits
            .iter()
            .enumerate()
            .map(|(index, edit)| self.op(index, edit))
            .collect();
        ops.sort_by_key(|op| (op.end, op.start, op.index));
        if ops.windows(2).any(|pair| pair[1].start < pair[0].end) {
            return Err(EditError::Overlapping);
        }
        Ok(self.apply_ops(ops))
    }

    fn op(&self, index: usize, edit: &Edit) -> Op {
        let range = self.clamp_range(edit.range);
        let mut text = edit.text.as_str();
        // Some language servers send text that ends in half a line break. When the rest of the
        // line break is already in the buffer, keeping the \r would add an empty line.
        if self.eol == Eol::CrLf
            && range.end.line < self.line_count()
            && range.end.column == self.line_max_column(range.end.line)
        {
            text = text.strip_suffix('\r').unwrap_or(text);
        }
        Op {
            index,
            start: self.offset_at(range.start),
            end: self.offset_at(range.end),
            text: eol::normalize(text, self.eol).into_owned(),
        }
    }

    /// Applies ops that are in text order and do not overlap.
    pub(crate) fn apply_ops(&mut self, ops: Vec<Op>) -> Vec<AppliedEdit> {
        let touching = ops.windows(2).any(|pair| pair[1].start == pair[0].end);

        // First everything that needs the old text.
        let mut applied = Vec::with_capacity(ops.len());
        let mut delta = 0;
        for op in ops {
            self.update_flags(&op.text);
            let change = TextChange {
                old_position: op.start,
                old_text: self.rope.slice(op.start..op.end).to_string(),
                new_position: shift(op.start, delta),
                new_text: op.text,
            };
            delta += change.delta();
            let old_range = Range::between(self.position_at(op.start), self.position_at(op.end));
            let edit = AppliedEdit {
                old_range,
                new_range: old_range,
                change,
            };
            applied.push((op.index, edit));
        }

        // The last one first, so that the offsets of the others stay right.
        for (_, edit) in applied.iter().rev() {
            let change = &edit.change;
            self.replace(change.old_position, change.old_end(), &change.new_text);
        }

        for (_, edit) in &mut applied {
            edit.new_range = Range::between(
                self.position_at(edit.change.new_position),
                self.position_at(edit.change.new_end()),
            );
        }
        if !touching {
            applied.sort_by_key(|(index, _)| *index);
        }
        applied.into_iter().map(|(_, edit)| edit).collect()
    }

    pub(super) fn replace(&mut self, start: usize, end: usize, text: &str) {
        if start < end {
            self.rope.remove(start..end);
        }
        if !text.is_empty() {
            self.rope.insert(start, text);
        }
    }

    fn update_flags(&mut self, inserted: &str) {
        if flags::has_non_basic_ascii(inserted) {
            self.might_contain_non_basic_ascii = true;
            self.might_contain_rtl = self.might_contain_rtl || flags::has_rtl(inserted);
        }
    }
}
```

`crates/buffer/src/text_buffer.rs`, above `const BOM`:

```rust
pub(crate) mod edits;

pub use edits::{AppliedEdit, Edit, EditError};
```

`crates/buffer/src/lib.rs`, the whole file:

```rust
//! Text storage: the rope and its edits. UI-free, so it builds and is tested on Linux.
//!
//! Follows VS Code 1.150.0's `src/vs/editor/common/model` (MIT, Copyright (c) Microsoft
//! Corporation): same line breaks, edit rules and undo stops. Lines and columns start at 1, as
//! there, but a column counts chars where VS Code counts UTF-16 code units.

mod eol;
mod flags;
mod position;
mod text_buffer;
mod text_change;

pub use eol::Eol;
pub use position::{Position, Range, Selection};
pub use text_buffer::{AppliedEdit, Edit, EditError, TextBuffer};
pub use text_change::TextChange;
```

- [ ] **Step 4: Run it, confirm it passes**

Run: `cargo test -p buffer`
Expect: 8 unit tests, 15 in `buffer.rs` and 12 in `edits.rs` pass.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all --check
cargo clippy -p buffer --all-targets -- -D warnings
git add crates/buffer Cargo.lock
git commit -m "feat(buffer): apply a list of edits at once as VS Code does"
```

---

### Task 3: VS Code's recorded edits, and random ones

VS Code's suites hold 109 recorded edit sequences, most of them once a bug. A script converts them; random tests cover what the recordings do not.

**Files:**
- Create: `crates/buffer/src/text_buffer/piece_tree_tests.rs`, `crates/buffer/tests/recorded_edits.rs`
- Modify: `crates/buffer/Cargo.toml`, `crates/buffer/src/text_buffer.rs`, `Cargo.lock`

**Interfaces:**
- Consumes: `TextBuffer::from_raw` and everything public (Task 1), `TextBuffer::replace`, `apply_edits`, `AppliedEdit::inverse` (Task 2).
- Produces: tests only.

- [ ] **Step 1: Write the test helpers and the random tests**

`crates/buffer/Cargo.toml`, at the end:

```toml

[dev-dependencies]
proptest = "1.12.0"
```

`crates/buffer/src/text_buffer.rs`, at the end:

```rust

#[cfg(test)]
mod piece_tree_tests;
```

`crates/buffer/src/text_buffer/piece_tree_tests.rs`:

```rust
//! Ported from VS Code 1.150.0,
//! `src/vs/editor/test/common/model/pieceTreeTextBuffer/pieceTreeTextBuffer.test.ts`
//! (MIT, Copyright (c) Microsoft Corporation).
//!
//! The recorded tests replay inserts and deletes, with mixed line endings, on the buffer and on a
//! plain list of chars, and compare all lines and positions after every step. Upstream compares
//! some of them at the end.

use proptest::prelude::*;

use super::*;

#[derive(Debug, Clone)]
enum Step {
    /// Offset and text.
    Insert(usize, &'static str),
    /// Offset and length.
    Delete(usize, usize),
}
use Step::{Delete, Insert};

fn replay(text: &str, steps: &[Step]) {
    let mut buffer = TextBuffer::from_raw(text, Eol::Lf);
    let mut chars: Vec<char> = text.chars().collect();
    assert_same(&buffer, &chars);
    for step in steps {
        match *step {
            Insert(at, text) => {
                buffer.replace(at, at, text);
                chars.splice(at..at, text.chars());
            }
            Delete(at, len) => {
                let end = (at + len).min(chars.len());
                buffer.replace(at, end, "");
                chars.drain(at..end);
            }
        }
        assert_same(&buffer, &chars);
    }
}

/// Compares everything the buffer says about lines and positions with a simple scan.
fn assert_same(buffer: &TextBuffer, chars: &[char]) {
    assert_eq!(buffer.text(), chars.iter().collect::<String>());
    assert_eq!(buffer.len_chars(), chars.len());

    let mut line = 1;
    let mut start = 0;
    let mut at = 0;
    loop {
        // `at` is the end of the text or a place between two chars, never inside a \r\n.
        let position = Position::new(line, at - start + 1);
        assert_eq!(buffer.position_at(at), position);
        assert_eq!(buffer.offset_at(position), at);

        let break_len = match chars[at..] {
            ['\r', '\n', ..] => 2,
            ['\r' | '\n', ..] => 1,
            [] => 0,
            _ => {
                at += 1;
                continue;
            }
        };
        assert_eq!(
            buffer.line(line),
            chars[start..at].iter().collect::<String>()
        );
        assert_eq!(buffer.line_len(line), at - start);
        if break_len == 0 {
            break;
        }
        if break_len == 2 {
            assert_eq!(buffer.position_at(at + 1), position);
        }
        at += break_len;
        start = at;
        line += 1;
    }
    assert_eq!(buffer.line_count(), line);
}

fn random_step() -> impl Strategy<Value = (bool, f64, usize, String)> {
    (
        prop::bool::weighted(0.6),
        0.0..=1.0,
        0..10usize,
        "[a-cé📚\r\n]{1,100}",
    )
}

proptest! {
    // Each case compares thousands of positions.
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Upstream's "random insert delete" and "random chunks". The first text is long enough for
    /// the rope to need several nodes.
    #[test]
    fn random_inserts_and_deletes(
        text in "[a-cé📚\r\n]{0,2000}",
        steps in prop::collection::vec(random_step(), 1..40),
    ) {
        let mut buffer = TextBuffer::from_raw(&text, Eol::Lf);
        let mut chars: Vec<char> = text.chars().collect();
        for (insert, at, len, text) in steps {
            let at = (at * chars.len() as f64) as usize;
            if insert {
                buffer.replace(at, at, &text);
                chars.splice(at..at, text.chars());
            } else {
                let end = (at + len).min(chars.len());
                buffer.replace(at, end, "");
                chars.drain(at..end);
            }
        }
        assert_same(&buffer, &chars);
    }
}
```

`crates/buffer/tests/recorded_edits.rs`:

```rust
//! Ported from VS Code 1.150.0, `editableTextModel.test.ts` and `editableTextModelAuto.test.ts` in
//! `src/vs/editor/test/common/model` (MIT, Copyright (c) Microsoft Corporation). Columns count
//! chars, so a test around 📚 has other columns than upstream.

use buffer::{Edit, Eol, Range, TextBuffer};
use proptest::prelude::*;

fn op(
    start_line: usize,
    start_column: usize,
    end_line: usize,
    end_column: usize,
    text: &[&str],
) -> Edit {
    Edit::new(
        Range::new(start_line, start_column, end_line, end_column),
        text.join("\n"),
    )
}

/// The edits give the expected text, their inverses give the original back, and the inverses of
/// those are the edits again.
fn check(original: &[&str], edits: &[Edit], expected: &[&str]) {
    check_text(&original.join("\n"), edits, &expected.join("\n"));
}

fn check_text(original: &str, edits: &[Edit], expected: &str) {
    let mut buffer = TextBuffer::new(original, Eol::Lf);
    let applied = buffer.apply_edits(edits).unwrap();
    assert_eq!(buffer.text(), expected);

    let inverse: Vec<Edit> = applied.iter().map(|edit| edit.inverse()).collect();
    let applied = buffer.apply_edits(&inverse).unwrap();
    assert_eq!(buffer.text(), original);

    let again: Vec<Edit> = applied.iter().map(|edit| edit.inverse()).collect();
    assert_eq!(again, edits);
}

/// Turns random fractions into edits that are sorted and do not overlap, and applies them to a
/// plain list of chars. Upstream's `TestModel`, which it leaves switched off.
fn random_edits(original: &str, picks: &[(f64, f64, String)]) -> (Vec<Edit>, String) {
    let buffer = TextBuffer::new(original, Eol::Lf);
    let mut chars: Vec<char> = original.chars().collect();
    let mut edits = Vec::new();
    let mut max = chars.len();
    for (offset, length, text) in picks {
        let start = (offset * max as f64) as usize;
        let end = start + (length * (max - start) as f64) as usize;
        let range = Range::between(buffer.position_at(start), buffer.position_at(end));
        edits.push(Edit::new(range, text.as_str()));
        chars.splice(start..end, text.chars());
        max = start;
    }
    edits.reverse();
    (edits, chars.into_iter().collect())
}

proptest! {
    #[test]
    fn random_edits_and_back(
        original in "[a-zé📚\n]{0,80}",
        picks in prop::collection::vec((0.0..=1.0, 0.0..=1.0, "[a-zé📚\n]{0,8}"), 1..=5),
    ) {
        let (edits, expected) = random_edits(&original, &picks);
        check_text(&original, &edits, &expected);
    }

    /// Whatever line breaks come in, the buffer only ever holds its own.
    #[test]
    fn a_crlf_buffer_stays_crlf(
        original in "[ab\r\n]{0,30}",
        picks in prop::collection::vec((0..8usize, 0..8usize, 0..8usize, 0..8usize, "[a\r\n]{0,4}"), 1..4),
    ) {
        let mut buffer = TextBuffer::new(&original, Eol::CrLf);
        let eol = buffer.eol();
        for (a, b, c, d, text) in picks {
            buffer.apply_edits(&[Edit::new(Range::new(a, b, c, d), text)]).unwrap();
            let text = buffer.text();
            prop_assert_eq!(text.replace("\r\n", "\n").replace('\r', "\n").replace('\n', eol.as_str()), text);
        }
    }
}
```

- [ ] **Step 2: Convert the recorded tests**

Save as `$env:TEMP\convert_tests.py`. It is not committed: the tests it writes are ours from then on.

```python
"""Turns VS Code's recorded text-buffer tests into Rust tests. Run once; the output is ours after that.

Usage: python port_tests.py <vscode checkout> <crates/buffer>
"""
import re
import sys
from pathlib import Path

vscode, crate = Path(sys.argv[1]), Path(sys.argv[2])
tests = vscode / "src/vs/editor/test/common/model"

STRING = r"'(?:[^'\\]|\\.)*'"

def rust_string(js):
    body = js[1:-1].replace("\\'", "'").replace('"', '\\"')
    return f'"{body}"'


def snake(name):
    return re.sub(r"[^a-z0-9]+", "_", name.lower().replace("\\\\r", "cr")).strip("_")


def cases(source):
    """(suite, test name, body) for every test."""
    suite = ""
    for m in re.finditer(r"^suite\('(.*?)'|^\ttest\('((?:[^'\\]|\\.)*)', (?:\(\) =>|function \(\)) \{\n(.*?)^\t\}\);", source, re.M | re.S):
        if m[1]:
            suite = m[1]
        else:
            yield suite, m[2], m[3]


def piece_tree():
    """Recorded inserts and deletes, checked against a plain string after every step."""
    name = "pieceTreeTextBuffer/pieceTreeTextBuffer.test.ts"
    source = (tests / name).read_text(encoding="utf8")
    # Ported by hand in tests/buffer.rs and tests/edits.rs, or not ported: see the plan.
    skip = {"buffer api", "snapshot", "chunk based search"}
    # Random edits: the property test in piece_tree_tests.rs.
    skip_tests = {"random insert delete", "random chunks", "random chunks 2"}
    out, count = [], 0
    for suite, test, body in cases(source):
        if suite in skip or test in skip_tests:
            continue
        start = re.search(r"createTextBuffer\(\[\s*(.*?)\s*\](, false)?\)", body, re.S)
        text = start[1] if re.fullmatch(STRING, start[1]) else re.search(rf"let str = ({STRING})", body)[1]
        steps = []
        for m in re.finditer(rf"\.insert\((\d+), ({STRING})\)|\.delete\((\d+), (\d+)\)", body):
            steps.append(f"Insert({m[1]}, {rust_string(m[2])})" if m[1] else f"Delete({m[3]}, {m[4]})")
        calls = len(re.findall(r"(?:pieceTable|pt)\.(?:insert|delete)\(", body))
        assert calls == len(steps), (test, calls, len(steps))
        count += 1
        out.append(f"#[test]\nfn {snake(suite)}_{snake(test)}() {{\n    replay({rust_string(text)}, &[{', '.join(steps)}]);\n}}\n")
    return out, count


def synced_edits(name):
    """Edits, the text they give, and their inverse."""
    source = (tests / name).read_text(encoding="utf8")
    out, count = [], 0
    for _, test, body in cases(source):
        call = re.match(r"\s*testApplyEditsWithSyncedModels\((.*)\);\s*$", body, re.S)
        if not call or "surrogates" in test:
            continue
        code = re.sub(rf"{STRING}|\[", lambda m: "&[" if m[0] == "[" else rust_string(m[0]), call[1])
        code = code.replace("editOp(", "op(")
        count += 1
        out.append(f"#[test]\nfn {snake(test)}() {{\n    check({code.strip()});\n}}\n")
    return out, count


steps, n = piece_tree()
path = crate / "src/text_buffer/piece_tree_tests.rs"
head = path.read_text(encoding="utf8")
path.write_text(head + "\n" + "\n".join(steps), encoding="utf8", newline="\n")
print(f"{path.name}: {n} tests")

path = crate / "tests/recorded_edits.rs"
head = path.read_text(encoding="utf8")
first, n1 = synced_edits("editableTextModel.test.ts")
second, n2 = synced_edits("editableTextModelAuto.test.ts")
path.write_text(head + "\n" + "\n".join(first + second), encoding="utf8", newline="\n")
print(f"{path.name}: {n1} + {n2} tests")
```

It appends to both files from Step 1, so run it once:

```powershell
python "$env:TEMP\convert_tests.py" .opensrc\vscode crates\buffer
cargo fmt --all
```

Expect:

```text
piece_tree_tests.rs: 70 tests
recorded_edits.rs: 35 + 4 tests
```

- [ ] **Step 3: Watch them fail on a rope that splits lines differently**

The code they test exists, so break it once. In `crates/buffer/Cargo.toml`, remove `"cr_lines", `.

Run: `cargo test -p buffer --lib`
Expect: about 30 of the 79 tests fail, most with `crlf` in their name. Put `"cr_lines", ` back and delete `crates\buffer\proptest-regressions`.

- [ ] **Step 4: Run it, confirm it passes**

Run: `cargo test -p buffer`
Expect: 79 unit tests, 15 in `buffer.rs`, 12 in `edits.rs` and 41 in `recorded_edits.rs` pass. If a recorded test fails, the buffer is wrong, not the recording: use `systematic-debugging`.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all --check
cargo clippy -p buffer --all-targets -- -D warnings
git add crates/buffer Cargo.lock
git commit -m "test(buffer): replay VS Code's recorded edits"
```

---

### Task 4: Merging consecutive edits

One undo takes back a run of typing, so its edits must become one. This is VS Code's `TextChangeCompressor`.

**Files:**
- Create: `crates/buffer/src/compress.rs`
- Modify: `crates/buffer/src/lib.rs`
- Test: in `compress.rs`

**Interfaces:**
- Consumes (Task 2): `TextChange`, `TextChange::delta()`, `text_change::shift`.
- Produces, inside the crate: `compress::compress(prev: Vec<TextChange>, curr: Vec<TextChange>) -> Vec<TextChange>`

- [ ] **Step 1: Write the failing tests**

`crates/buffer/src/compress.rs`:

```rust
#[cfg(test)]
mod tests {
    //! Ported from VS Code 1.150.0, `src/vs/editor/test/common/model/textChange.test.ts`
    //! (MIT, Copyright (c) Microsoft Corporation). Its serialization test is the undo test
    //! `issue_118041_undo_restores_a_zero_width_char` in `tests/undo.rs`.

    use super::*;
    use proptest::prelude::*;

    /// Offset, length and new text, all in chars.
    type Edit<'a> = (usize, usize, &'a str);

    /// Applies edits that are sorted by offset, last one first.
    fn apply(text: &str, edits: &[Edit]) -> String {
        let mut chars: Vec<char> = text.chars().collect();
        for &(offset, len, new) in edits.iter().rev() {
            chars.splice(offset..offset + len, new.chars());
        }
        chars.into_iter().collect()
    }

    fn changes(text: &str, edits: &[Edit]) -> Vec<TextChange> {
        let chars: Vec<char> = text.chars().collect();
        let mut delta = 0;
        let change = |&(offset, len, new): &Edit| {
            let change = TextChange {
                old_position: offset,
                old_text: chars[offset..offset + len].iter().collect(),
                new_position: shift(offset, delta),
                new_text: new.into(),
            };
            delta += change.delta();
            change
        };
        edits.iter().map(change).collect()
    }

    fn check(text: &str, first: &[Edit], second: &[Edit]) {
        let between = apply(text, first);
        let end = apply(&between, second);
        let merged = compress(changes(text, first), changes(&between, second));

        let redo: Vec<Edit> = merged
            .iter()
            .map(|c| (c.old_position, c.old_len(), c.new_text.as_str()))
            .collect();
        assert_eq!(apply(text, &redo), end);

        let undo: Vec<Edit> = merged
            .iter()
            .map(|c| (c.new_position, c.new_len(), c.old_text.as_str()))
            .collect();
        assert_eq!(apply(&end, &undo), text);
    }

    #[test]
    fn simple_1() {
        check("", &[(0, 0, "h")], &[(1, 0, "e")]);
    }

    #[test]
    fn simple_2() {
        check("|", &[(0, 0, "h")], &[(2, 0, "e")]);
    }

    #[test]
    fn complex_1() {
        check(
            "abcdefghij",
            &[(0, 3, "qh"), (5, 0, "1"), (8, 2, "X")],
            &[(1, 0, "Z"), (3, 3, "Y")],
        );
    }

    #[test]
    fn gen_1() {
        check("kxm", &[(0, 1, "tod_neu")], &[(1, 2, "sag_e")]);
    }

    #[test]
    fn gen_2() {
        check("kpb_r_v", &[(5, 2, "a_jvf_l")], &[(10, 2, "w")]);
    }

    #[test]
    fn gen_3() {
        check("slu_w", &[(4, 1, "_wfw")], &[(3, 5, "")]);
    }

    #[test]
    fn gen_4() {
        check("_e", &[(2, 0, "zo_b")], &[(1, 3, "tra")]);
    }

    #[test]
    fn gen_5() {
        check("ssn_", &[(0, 2, "tat_nwe")], &[(2, 6, "jm")]);
    }

    #[test]
    fn gen_6() {
        check("kl_nru", &[(4, 1, "")], &[(1, 4, "__ut")]);
    }

    #[test]
    fn typing_merges_into_one_change() {
        let merged = compress(
            changes("ab", &[(1, 0, "h")]),
            changes("ahb", &[(2, 0, "é")]),
        );
        assert_eq!(merged, changes("ab", &[(1, 0, "hé")]));
    }

    #[test]
    fn typing_and_deleting_it_again_leaves_nothing() {
        let merged = compress(changes("ab", &[(1, 0, "x")]), changes("axb", &[(1, 1, "")]));
        assert_eq!(merged, []);
    }

    /// Turns random fractions into sorted edits of a text of `len` chars.
    fn edits(picks: &[(f64, f64, String)], len: usize) -> Vec<Edit<'_>> {
        let mut max = len;
        let mut edits = Vec::new();
        for (offset, length, text) in picks {
            let start = (offset * max as f64) as usize;
            let length = (length * (max - start) as f64) as usize;
            edits.push((start, length, text.as_str()));
            max = start;
        }
        edits.reverse();
        edits
    }

    fn picks() -> impl Strategy<Value = Vec<(f64, f64, String)>> {
        prop::collection::vec((0.0..=1.0, 0.0..=1.0, "[a-cé📚\r\n]{0,6}"), 1..=5)
    }

    proptest! {
        /// VS Code's `GeneratedTest`, which it leaves switched off.
        #[test]
        fn random_edits(text in "[a-zé📚\r\n]{0,60}", first in picks(), second in picks()) {
            let first = edits(&first, text.chars().count());
            let between = apply(&text, &first);
            let second = edits(&second, between.chars().count());
            check(&text, &first, &second);
        }
    }
}
```

`crates/buffer/src/lib.rs`, above `mod eol;`. Nothing but the tests uses the module until Task 5, hence the `expect`:

```rust
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the undo stack in Task 5 uses it")
)]
mod compress;
```

- [ ] **Step 2: Run it, confirm it fails**

Run: `cargo test -p buffer --lib compress`
Expect: does not compile, ``cannot find function `compress` in this scope``.

- [ ] **Step 3: Implement**

`crates/buffer/src/compress.rs`, above the tests:

```rust
//! Merging the changes of consecutive edits, so that one undo takes back a whole run of typing.
//! Follows `TextChangeCompressor` in VS Code's `src/vs/editor/common/core/textChange.ts`.

use crate::text_change::{TextChange, shift};

/// Merges two edits made one after the other into one. `prev` turned text A into text B and
/// `curr` turned B into C; the result turns A into C. Each list is sorted by position and its
/// changes do not overlap, and so is the result.
pub(crate) fn compress(prev: Vec<TextChange>, curr: Vec<TextChange>) -> Vec<TextChange> {
    let mut out = Merged::default();
    let (mut prev, mut curr) = (prev.into_iter(), curr.into_iter());
    let (mut next_prev, mut next_curr) = (prev.next(), curr.next());

    loop {
        // In B, a change of `prev` covers its new text and a change of `curr` its old text.
        let (p, c) = match (next_prev.take(), next_curr.take()) {
            (None, None) => break,
            (Some(p), None) => {
                out.push_prev(p);
                next_prev = prev.next();
                continue;
            }
            (None, Some(c)) => {
                out.push_curr(c);
                next_curr = curr.next();
                continue;
            }
            (Some(p), Some(c)) => (p, c),
        };

        if c.old_end() <= p.new_position {
            out.push_curr(c);
            (next_prev, next_curr) = (Some(p), curr.next());
        } else if p.new_end() <= c.old_position {
            out.push_prev(p);
            (next_prev, next_curr) = (prev.next(), Some(c));
        } else if c.old_position < p.new_position {
            let at = p.new_position - c.old_position;
            let (before, rest) = c.split_old(at);
            out.push_curr(before);
            (next_prev, next_curr) = (Some(p), Some(rest));
        } else if p.new_position < c.old_position {
            let at = c.old_position - p.new_position;
            let (before, rest) = p.split_new(at);
            out.push_prev(before);
            (next_prev, next_curr) = (Some(rest), Some(c));
        } else {
            // Both start at the same place: merge as much as the shorter one covers.
            let (p_len, c_len) = (p.new_len(), c.old_len());
            if c_len < p_len {
                let (p, rest) = p.split_new(c_len);
                out.push_both(p, c);
                (next_prev, next_curr) = (Some(rest), curr.next());
            } else if p_len < c_len {
                let (c, rest) = c.split_old(p_len);
                out.push_both(p, c);
                (next_prev, next_curr) = (prev.next(), Some(rest));
            } else {
                out.push_both(p, c);
                (next_prev, next_curr) = (prev.next(), curr.next());
            }
        }
    }

    out.changes
        .retain(|change| change.old_text != change.new_text);
    out.changes
}

/// The changes merged so far, and how much longer (or shorter) each edit has made the text.
#[derive(Default)]
struct Merged {
    changes: Vec<TextChange>,
    prev_delta: isize,
    curr_delta: isize,
}

impl Merged {
    fn push_prev(&mut self, mut change: TextChange) {
        self.prev_delta += change.delta();
        change.new_position = shift(change.new_position, self.curr_delta);
        self.push(change);
    }

    fn push_curr(&mut self, mut change: TextChange) {
        self.curr_delta += change.delta();
        change.old_position = shift(change.old_position, -self.prev_delta);
        self.push(change);
    }

    fn push_both(&mut self, prev: TextChange, curr: TextChange) {
        self.prev_delta += prev.delta();
        self.curr_delta += curr.delta();
        self.push(TextChange {
            old_position: prev.old_position,
            old_text: prev.old_text,
            new_position: curr.new_position,
            new_text: curr.new_text,
        });
    }

    /// Adds a change, joined to the one before it when they touch.
    fn push(&mut self, change: TextChange) {
        match self.changes.last_mut() {
            Some(last) if last.old_end() == change.old_position => {
                last.old_text.push_str(&change.old_text);
                last.new_text.push_str(&change.new_text);
            }
            _ => self.changes.push(change),
        }
    }
}

impl TextChange {
    /// Splits the new text after `at` chars. The first part keeps all the old text.
    fn split_new(mut self, at: usize) -> (Self, Self) {
        let rest = Self {
            old_position: self.old_end(),
            old_text: String::new(),
            new_position: self.new_position + at,
            new_text: self.new_text.split_off(byte_of_char(&self.new_text, at)),
        };
        (self, rest)
    }

    /// Splits the old text after `at` chars. The first part keeps all the new text.
    fn split_old(mut self, at: usize) -> (Self, Self) {
        let rest = Self {
            old_position: self.old_position + at,
            old_text: self.old_text.split_off(byte_of_char(&self.old_text, at)),
            new_position: self.new_end(),
            new_text: String::new(),
        };
        (self, rest)
    }
}

fn byte_of_char(text: &str, at: usize) -> usize {
    text.char_indices().nth(at).map_or(text.len(), |(i, _)| i)
}
```

- [ ] **Step 4: Run it, confirm it passes**

Run: `cargo test -p buffer --lib compress`
Expect: 12 tests pass.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all --check
cargo clippy -p buffer --all-targets -- -D warnings
git add crates/buffer
git commit -m "feat(buffer): merge consecutive edits into one"
```

---

### Task 5: `TextModel`: versions, undo and redo

**Files:**
- Create: `crates/buffer/src/undo.rs`, `crates/buffer/src/model.rs`
- Modify: `crates/buffer/src/lib.rs`
- Test: `crates/buffer/tests/undo.rs`

**Interfaces:**
- Consumes: `TextBuffer`, `Eol`, `Selection` (Task 1); `Edit`, `AppliedEdit`, `EditError`, `TextChange`, `edits::Op`, `apply_ops` (Task 2); `compress::compress` (Task 4).
- Produces (all `pub`, re-exported from the crate root):
  - `TextModel::new(buffer: TextBuffer)`, `buffer() -> &TextBuffer`
  - `version() -> u64`: goes up with every change
  - `alternative_version() -> u64`: goes back to its old number on undo. P09 compares it with the one at the last save to see unsaved changes.
  - `push_edits(&mut self, before: Option<Vec<Selection>>, edits: &[Edit], after: impl FnOnce(&[AppliedEdit]) -> Option<Vec<Selection>>) -> Result<PushOutcome, EditError>`
  - `push_eol(Eol) -> bool`, `push_undo_stop()`, `can_undo() -> bool`, `can_redo() -> bool`
  - `undo() -> Option<UndoOutcome>`, `redo() -> Option<UndoOutcome>`
  - `PushOutcome { edits: Vec<AppliedEdit>, selections: Option<Vec<Selection>> }`
  - `UndoOutcome { edits: Vec<AppliedEdit>, eol_changed: bool, selections: Option<Vec<Selection>> }`

- [ ] **Step 1: Write the failing tests**

`crates/buffer/tests/undo.rs`:

```rust
//! Undo, redo and versions. Tests named after an issue are ported from VS Code 1.150.0 (MIT,
//! Copyright (c) Microsoft Corporation): `src/vs/editor/test/common/model/editStack.test.ts`,
//! `model.test.ts` and the undo tests of `src/vs/editor/test/browser/controller/cursor.test.ts`
//! that need no typing rules.

use buffer::{Edit, EditError, Eol, Position, Range, Selection, TextBuffer, TextModel};
use proptest::prelude::*;

fn model(text: &str) -> TextModel {
    TextModel::new(TextBuffer::new(text, Eol::Lf))
}

fn insert(line: usize, column: usize, text: &str) -> Edit {
    Edit::new(Range::new(line, column, line, column), text)
}

fn cursor(line: usize, column: usize) -> Vec<Selection> {
    vec![Selection::cursor(Position::new(line, column))]
}

/// Pushes edits without recording cursors.
fn push(model: &mut TextModel, edits: &[Edit]) {
    model.push_edits(None, edits, |_| None).unwrap();
}

/// Types at the cursor, as P08 will: the cursor ends after the new text.
fn type_text(model: &mut TextModel, line: usize, column: usize, text: &str) {
    let outcome = model
        .push_edits(
            Some(cursor(line, column)),
            &[insert(line, column, text)],
            |edits| Some(vec![Selection::cursor(edits[0].new_range.end)]),
        )
        .unwrap();
    assert!(outcome.selections.is_some());
}

#[test]
fn edits_are_one_step_until_an_undo_stop() {
    let mut model = model("");
    type_text(&mut model, 1, 1, "a");
    type_text(&mut model, 1, 2, "b");
    model.push_undo_stop();
    type_text(&mut model, 1, 3, "c");
    assert_eq!(model.buffer().text(), "abc");

    let undone = model.undo().unwrap();
    assert_eq!(model.buffer().text(), "ab");
    assert_eq!(undone.selections, Some(cursor(1, 3)));
    let undone = model.undo().unwrap();
    assert_eq!(model.buffer().text(), "");
    assert_eq!(undone.selections, Some(cursor(1, 1)));
    assert_eq!(model.undo(), None);

    let redone = model.redo().unwrap();
    assert_eq!(model.buffer().text(), "ab");
    assert_eq!(redone.selections, Some(cursor(1, 3)));
    let redone = model.redo().unwrap();
    assert_eq!(model.buffer().text(), "abc");
    assert_eq!(redone.selections, Some(cursor(1, 4)));
    assert_eq!(model.redo(), None);
}

#[test]
fn an_edit_after_undo_is_a_new_step_and_drops_the_redo() {
    let mut model = model("");
    type_text(&mut model, 1, 1, "a");
    model.push_undo_stop();
    type_text(&mut model, 1, 2, "b");
    model.undo();
    assert!(model.can_redo());

    type_text(&mut model, 1, 2, "c");
    assert!(!model.can_redo());
    assert_eq!(model.buffer().text(), "ac");
    model.undo();
    assert_eq!(model.buffer().text(), "a");
    model.undo();
    assert_eq!(model.buffer().text(), "");
    assert!(!model.can_undo());
}

#[test]
fn an_edit_after_redo_is_a_new_step() {
    let mut model = model("");
    type_text(&mut model, 1, 1, "a");
    model.undo();
    model.redo();
    type_text(&mut model, 1, 2, "b");
    model.undo();
    assert_eq!(model.buffer().text(), "a");
}

#[test]
fn undo_brings_back_the_alternative_version() {
    let mut model = model("");
    let saved = model.alternative_version();
    type_text(&mut model, 1, 1, "a");
    let typed = model.alternative_version();
    assert_ne!(typed, saved);
    let version = model.version();

    model.undo();
    assert_eq!(model.alternative_version(), saved);
    assert!(model.version() > version);
    model.redo();
    assert_eq!(model.alternative_version(), typed);
    assert!(model.version() > version + 1);
}

/// Upstream's "does not trigger eventing" tests.
#[test]
fn an_edit_that_does_nothing_keeps_the_version() {
    let mut model = model("My First Line");
    let outcome = model
        .push_edits(None, &[insert(1, 1, "")], |_| None)
        .unwrap();
    assert!(outcome.edits[0].is_noop());
    assert_eq!(model.version(), 1);
    push(&mut model, &[insert(1, 1, "foo ")]);
    assert_eq!(model.version(), 2);
}

#[test]
fn overlapping_edits_leave_the_model_alone() {
    let mut model = model("hello");
    let edits = [
        Edit::new(Range::new(1, 1, 1, 3), "a"),
        Edit::new(Range::new(1, 2, 1, 4), "b"),
    ];
    let result = model.push_edits(None, &edits, |_| unreachable!());
    assert_eq!(result, Err(EditError::Overlapping));
    assert_eq!(model.buffer().text(), "hello");
    assert_eq!(model.version(), 1);
    assert!(!model.can_undo());
}

#[test]
fn issue_118041_undo_restores_a_zero_width_char() {
    let mut model = model("a\u{FEFF}b");
    push(&mut model, &[Edit::new(Range::new(1, 2, 1, 3), "")]);
    assert_eq!(model.buffer().text(), "ab");
    model.undo();
    assert_eq!(model.buffer().text(), "a\u{FEFF}b");
}

#[test]
fn issue_47733_undo_next_to_an_emoji() {
    let mut model = model("'👁'");
    push(&mut model, &[insert(1, 1, "%"), insert(1, 2, "%")]);
    assert_eq!(model.buffer().text(), "%'%👁'");
    model.undo();
    assert_eq!(model.buffer().text(), "'👁'");
}

#[test]
fn issue_93585_undo_multi_cursor_edit() {
    let mut model = model("hello world\nhello world");
    for (from, to, text) in [(7, 12, "n"), (8, 8, "o")] {
        push(
            &mut model,
            &[
                Edit::new(Range::new(2, from, 2, to), text),
                Edit::new(Range::new(1, from, 1, to), text),
            ],
        );
    }
    assert_eq!(model.buffer().text(), "hello no\nhello no");
    model.undo();
    assert_eq!(model.buffer().text(), "hello world\nhello world");
}

#[test]
fn issue_46208_empty_selections_are_kept() {
    let mut model = model("Hello world ");
    let edit = Edit::new(Range::new(1, 12, 1, 13), "");
    model
        .push_edits(Some(vec![]), &[edit], |_| Some(vec![]))
        .unwrap();
    assert_eq!(model.undo().unwrap().selections, Some(vec![]));
    assert_eq!(model.redo().unwrap().selections, Some(vec![]));
}

#[test]
fn issue_23539_a_line_ending_change_can_be_undone() {
    let mut model = model("Hello\nworld");
    assert!(!model.push_eol(Eol::Lf));
    assert!(!model.can_undo());

    assert!(model.push_eol(Eol::CrLf));
    assert_eq!(model.buffer().text(), "Hello\r\nworld");
    let undone = model.undo().unwrap();
    assert!(undone.eol_changed);
    assert_eq!(model.buffer().text(), "Hello\nworld");
    assert_eq!(model.alternative_version(), 1);
    assert!(model.redo().unwrap().eol_changed);
    assert_eq!(model.buffer().text(), "Hello\r\nworld");
}

#[test]
fn typing_and_a_line_ending_change_are_one_step() {
    let mut model = model("A  line\nAnother line");
    type_text(&mut model, 1, 3, "first");
    model.push_eol(Eol::CrLf);
    assert_eq!(model.buffer().text(), "A first line\r\nAnother line");
    let undone = model.undo().unwrap();
    assert_eq!(model.buffer().text(), "A  line\nAnother line");
    assert_eq!(undone.selections, Some(cursor(1, 3)));
    assert!(!model.can_undo());
}

/// Not upstream: there, char offsets from before and after the line ending change get mixed up.
#[test]
fn edits_below_the_first_line_survive_a_line_ending_change() {
    let mut model = model("a\nb\nc");
    push(&mut model, &[insert(3, 2, "\nd")]);
    model.push_eol(Eol::CrLf);
    push(&mut model, &[insert(4, 2, "\ne")]);
    assert_eq!(model.buffer().text(), "a\r\nb\r\nc\r\nd\r\ne");

    model.undo();
    assert_eq!(model.buffer().text(), "a\r\nb\r\nc\r\nd");
    model.undo();
    assert_eq!(model.buffer().text(), "a\nb\nc");
    model.redo();
    assert_eq!(model.buffer().text(), "a\r\nb\r\nc\r\nd");
    model.redo();
    assert_eq!(model.buffer().text(), "a\r\nb\r\nc\r\nd\r\ne");
}

#[derive(Debug, Clone)]
enum Action {
    /// Two lines and columns, and the new text.
    Edit(usize, usize, usize, usize, String),
    Stop,
    Eol(Eol),
}

fn action() -> impl Strategy<Value = Action> {
    prop_oneof![
        6 => (0..6usize, 0..6usize, 0..6usize, 0..6usize, "[aé📚\r\n]{0,5}")
            .prop_map(|(a, b, c, d, text)| Action::Edit(a, b, c, d, text)),
        2 => Just(Action::Stop),
        1 => Just(Action::Eol(Eol::Lf)),
        1 => Just(Action::Eol(Eol::CrLf)),
    ]
}

proptest! {
    /// Undoing everything gives the first text and redoing everything the last, and a version
    /// number always stands for the same text.
    #[test]
    fn undo_all_and_redo_all(
        text in "[ab\r\n]{0,20}",
        actions in prop::collection::vec(action(), 0..25),
    ) {
        let mut model = model(&text);
        let mut seen = std::collections::HashMap::new();
        seen.insert(model.alternative_version(), model.buffer().clone());
        for action in actions {
            match action {
                Action::Edit(a, b, c, d, text) => {
                    push(&mut model, &[Edit::new(Range::new(a, b, c, d), text)]);
                }
                Action::Stop => model.push_undo_stop(),
                Action::Eol(eol) => {
                    model.push_eol(eol);
                }
            }
            seen.insert(model.alternative_version(), model.buffer().clone());
        }
        let last = model.buffer().clone();
        while model.undo().is_some() {
            prop_assert_eq!(&seen[&model.alternative_version()], model.buffer());
        }
        prop_assert_eq!(model.alternative_version(), 1);
        while model.redo().is_some() {
            prop_assert_eq!(&seen[&model.alternative_version()], model.buffer());
        }
        prop_assert_eq!(&last, model.buffer());
    }
}
```

- [ ] **Step 2: Run it, confirm it fails**

Run: `cargo test -p buffer --test undo`
Expect: does not compile, ``unresolved import `buffer::TextModel` ``.

- [ ] **Step 3: Implement**

`crates/buffer/src/undo.rs`:

```rust
//! The undo and redo stacks. Follows `SingleModelEditStackElement` in VS Code's
//! `src/vs/editor/common/model/editStack.ts`.

use crate::compress::compress;
use crate::eol::Eol;
use crate::position::Selection;
use crate::text_change::TextChange;

/// Everything one undo takes back: one or more edits, and possibly a change of line ending.
#[derive(Debug)]
pub(crate) struct UndoStep {
    /// The edits merged into one, in text order. Offsets and text are in `before_eol`.
    pub(crate) changes: Vec<TextChange>,
    pub(crate) before_eol: Eol,
    pub(crate) after_eol: Eol,
    pub(crate) before_version: u64,
    pub(crate) after_version: u64,
    pub(crate) before_selections: Option<Vec<Selection>>,
    pub(crate) after_selections: Option<Vec<Selection>>,
    /// The next edit joins this step.
    pub(crate) open: bool,
}

#[derive(Debug, Default)]
pub(crate) struct UndoStack {
    past: Vec<UndoStep>,
    future: Vec<UndoStep>,
}

impl UndoStack {
    /// Adds a step for something that just happened, or joins it to the last step if that one is
    /// still open. Either way there is nothing left to redo.
    pub(crate) fn push(&mut self, step: UndoStep) {
        self.future.clear();
        match self.past.last_mut() {
            Some(last) if last.open => {
                last.changes = compress(std::mem::take(&mut last.changes), step.changes);
                last.after_eol = step.after_eol;
                last.after_version = step.after_version;
                last.after_selections = step.after_selections;
                last.open = step.open;
            }
            _ => self.past.push(step),
        }
    }

    /// The next edit starts a step of its own.
    pub(crate) fn close_last(&mut self) {
        if let Some(last) = self.past.last_mut() {
            last.open = false;
        }
    }

    pub(crate) fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub(crate) fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Moves the last step to the redo stack and returns it.
    pub(crate) fn undo(&mut self) -> Option<&UndoStep> {
        let mut step = self.past.pop()?;
        step.open = false;
        self.future.push(step);
        self.future.last()
    }

    /// Moves the last undone step back and returns it.
    pub(crate) fn redo(&mut self) -> Option<&UndoStep> {
        self.past.push(self.future.pop()?);
        self.past.last()
    }
}
```

`crates/buffer/src/model.rs`:

```rust
//! A text buffer with versions and undo. Follows the editing part of VS Code's
//! `src/vs/editor/common/model/textModel.ts` and `editStack.ts`.

use crate::eol::Eol;
use crate::position::Selection;
use crate::text_buffer::edits::Op;
use crate::text_buffer::{AppliedEdit, Edit, EditError, TextBuffer};
use crate::text_change::TextChange;
use crate::undo::{UndoStack, UndoStep};

/// What [`TextModel::push_edits`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushOutcome {
    pub edits: Vec<AppliedEdit>,
    /// The cursors after the edit, as the caller computed them.
    pub selections: Option<Vec<Selection>>,
}

/// What an undo or a redo did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoOutcome {
    pub edits: Vec<AppliedEdit>,
    /// The line ending of every line changed too, so char offsets from before are worthless.
    pub eol_changed: bool,
    /// Where the cursors go, if the edits recorded it.
    pub selections: Option<Vec<Selection>>,
}

/// The text of an open file, its version and its undo history.
#[derive(Debug)]
pub struct TextModel {
    buffer: TextBuffer,
    undo: UndoStack,
    version: u64,
    alternative_version: u64,
}

impl TextModel {
    pub fn new(buffer: TextBuffer) -> Self {
        Self {
            buffer,
            undo: UndoStack::default(),
            version: 1,
            alternative_version: 1,
        }
    }

    /// The text, to read. Clone it for a snapshot.
    pub fn buffer(&self) -> &TextBuffer {
        &self.buffer
    }

    /// Goes up with every change, undo and redo included.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Like `version`, but undo and redo bring back the number the text had. The file has unsaved
    /// changes when this differs from its value at the last save.
    pub fn alternative_version(&self) -> u64 {
        self.alternative_version
    }

    /// Applies `edits` as [`TextBuffer::apply_edits`] does and makes them undoable, as one step
    /// with the edits since the last [`push_undo_stop`](Self::push_undo_stop).
    ///
    /// `before` is where the cursors are now: undo puts them back. `after` computes where they
    /// go: redo puts them there.
    pub fn push_edits(
        &mut self,
        before: Option<Vec<Selection>>,
        edits: &[Edit],
        after: impl FnOnce(&[AppliedEdit]) -> Option<Vec<Selection>>,
    ) -> Result<PushOutcome, EditError> {
        let before_version = self.alternative_version;
        let edits = self.buffer.apply_edits(edits)?;
        self.note_edits(&edits);
        let selections = after(&edits);

        let mut changes: Vec<_> = edits.iter().map(|edit| edit.change.clone()).collect();
        changes.sort_by_key(|change| change.old_position);
        self.undo.push(UndoStep {
            changes,
            before_eol: self.buffer.eol(),
            after_eol: self.buffer.eol(),
            before_version,
            after_version: self.alternative_version,
            before_selections: before,
            after_selections: selections.clone(),
            open: true,
        });
        Ok(PushOutcome { edits, selections })
    }

    /// Changes the line ending of every line, undoable as one step with the edits since the last
    /// undo stop. Returns false when the buffer already used `eol`.
    pub fn push_eol(&mut self, eol: Eol) -> bool {
        let before_eol = self.buffer.eol();
        let before_version = self.alternative_version;
        if !self.change_eol(eol) {
            return false;
        }
        self.undo.push(UndoStep {
            changes: Vec::new(),
            before_eol,
            after_eol: eol,
            before_version,
            after_version: self.alternative_version,
            before_selections: None,
            after_selections: None,
            // Char offsets of later edits count the new line ending and those of earlier edits the
            // old one, so they cannot be merged. VS Code merges them when no undo stop comes
            // between, and then undoes at the wrong place.
            open: false,
        });
        true
    }

    /// The edits before and after this are undone separately.
    pub fn push_undo_stop(&mut self) {
        self.undo.close_last();
    }

    pub fn can_undo(&self) -> bool {
        self.undo.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.undo.can_redo()
    }

    /// Takes back the last step. `None` when there is nothing to undo.
    pub fn undo(&mut self) -> Option<UndoOutcome> {
        let step = self.undo.undo()?;
        let op = |(index, change): (usize, &TextChange)| Op {
            index,
            start: change.new_position,
            end: change.new_end(),
            text: change.old_text.clone(),
        };
        let ops = step.changes.iter().enumerate().map(op).collect();
        let (eol, version) = (step.before_eol, step.before_version);
        let selections = step.before_selections.clone();

        // The step's offsets count the line ending from before it, so that comes back first.
        let eol_changed = self.change_eol(eol);
        let edits = self.buffer.apply_ops(ops);
        self.note_edits(&edits);
        self.alternative_version = version;
        Some(UndoOutcome {
            edits,
            eol_changed,
            selections,
        })
    }

    /// Does the last undone step again. `None` when there is nothing to redo.
    pub fn redo(&mut self) -> Option<UndoOutcome> {
        let step = self.undo.redo()?;
        let op = |(index, change): (usize, &TextChange)| Op {
            index,
            start: change.old_position,
            end: change.old_end(),
            text: change.new_text.clone(),
        };
        let ops = step.changes.iter().enumerate().map(op).collect();
        let (eol, version) = (step.after_eol, step.after_version);
        let selections = step.after_selections.clone();

        let edits = self.buffer.apply_ops(ops);
        self.note_edits(&edits);
        let eol_changed = self.change_eol(eol);
        self.alternative_version = version;
        Some(UndoOutcome {
            edits,
            eol_changed,
            selections,
        })
    }

    fn change_eol(&mut self, eol: Eol) -> bool {
        let changed = self.buffer.set_eol(eol);
        if changed {
            self.note_change();
        }
        changed
    }

    fn note_edits(&mut self, edits: &[AppliedEdit]) {
        if edits.iter().any(|edit| !edit.is_noop()) {
            self.note_change();
        }
    }

    fn note_change(&mut self) {
        self.version += 1;
        self.alternative_version = self.version;
    }
}
```

`crates/buffer/src/lib.rs`, the whole file (the `expect` from Task 4 is gone):

```rust
//! Text storage: the rope, edit transactions, undo and redo. UI-free, so it builds and is tested
//! on Linux.
//!
//! Follows VS Code 1.150.0's `src/vs/editor/common/model` (MIT, Copyright (c) Microsoft
//! Corporation): same line breaks, edit rules and undo stops. Lines and columns start at 1, as
//! there, but a column counts chars where VS Code counts UTF-16 code units.

mod compress;
mod eol;
mod flags;
mod model;
mod position;
mod text_buffer;
mod text_change;
mod undo;

pub use eol::Eol;
pub use model::{PushOutcome, TextModel, UndoOutcome};
pub use position::{Position, Range, Selection};
pub use text_buffer::{AppliedEdit, Edit, EditError, TextBuffer};
pub use text_change::TextChange;
```

- [ ] **Step 4: Run it, confirm it passes**

Run: `cargo test -p buffer`
Expect: 91 unit tests, 15 in `buffer.rs`, 12 in `edits.rs`, 41 in `recorded_edits.rs` and 14 in `undo.rs` pass.

- [ ] **Step 5: Watch the line ending tests catch VS Code's bug**

In `push_eol` in `model.rs`, change `open: false` to `open: true`, which is what VS Code does.

Run: `cargo test -p buffer --test undo`
Expect: `edits_below_the_first_line_survive_a_line_ending_change` and `undo_all_and_redo_all` fail. Change it back, delete `crates\buffer\tests\undo.proptest-regressions`, and run again: 14 pass.

- [ ] **Step 6: Commit**

```powershell
cargo fmt --all --check
cargo clippy -p buffer --all-targets -- -D warnings
git add crates/buffer
git commit -m "feat(buffer): undo and redo edits in VS Code's steps"
```

---

### Task 6: Large file timings, the design document, and the PR

**Files:**
- Create: `crates/buffer/examples/large_file.rs`
- Modify: `docs/design/XSCode design document.md`

**Interfaces:**
- Consumes: `TextBuffer::new`, `TextModel::{new, buffer, push_edits, push_undo_stop, undo}`.
- Produces: the updated design document; a pushed branch and an open PR.

- [ ] **Step 1: Time a 100 MB buffer**

`crates/buffer/examples/large_file.rs`:

```rust
//! Times a buffer with 100 MB of text: `cargo run --release -p buffer --example large_file`.

use std::time::Instant;

use buffer::{Edit, Eol, Position, Range, TextBuffer, TextModel};

fn main() {
    let line = "    let total = items.iter().map(|item| item.price * item.count).sum();\n";
    let text = line.repeat(100_000_000 / line.len());

    let start = Instant::now();
    let buffer = TextBuffer::new(&text, Eol::Lf);
    println!(
        "open {} MB: {:.1?}",
        text.len() / 1_000_000,
        start.elapsed()
    );

    let lines = buffer.line_count();
    let mut model = TextModel::new(buffer);
    let start = Instant::now();
    let snapshot = model.buffer().clone();
    println!("snapshot: {:.1?}", start.elapsed());

    let count = 10_000;
    let start = Instant::now();
    for i in 0..count {
        // Jump around, so that no edit profits from the one before it.
        let at = Position::new(1 + i * 7919 % lines, 5);
        let edit = Edit::new(Range::between(at, at), "x");
        model
            .push_edits(None, &[edit], |_| None)
            .expect("one edit cannot overlap");
        model.push_undo_stop();
    }
    println!(
        "edit, mean of {count}: {:.1?}",
        start.elapsed() / count as u32
    );

    let start = Instant::now();
    while model.undo().is_some() {}
    println!(
        "undo, mean of {count}: {:.1?}",
        start.elapsed() / count as u32
    );
    assert_eq!(*model.buffer(), snapshot);

    let start = Instant::now();
    let read: usize = (1..=count)
        .map(|line| model.buffer().line(line).len())
        .sum();
    println!(
        "read a line, mean of {count} ({read} bytes): {:.1?}",
        start.elapsed() / count as u32
    );
}
```

Run: `cargo run --release -p buffer --example large_file`
Expect: well under a second to open, and microseconds for an edit and an undo. If an edit takes a millisecond or more, stop: the choice for `ropey` rests on this, so report the numbers to the user.

- [ ] **Step 2: Update the design document**

In `### Crates`, the `buffer` / `editor` row: replace `` `ropey` or own sum-tree `` with `` `ropey` ``.

In `### Editor core`, replace the **Text storage** and **Positions** bullets with:

```markdown
- **Text storage:** a rope (`ropey`), with edits as transactions for undo/redo and multi-cursor. Mixed line endings are made the same on loading, as in VS Code.
- **Positions:** chars internally; lines and columns start at 1, as in VS Code. Converted to UTF-16 only at the LSP and extension boundaries, the way rscode does it.
```

In `### Open questions`, replace the `ropey` line with the first line below, with the numbers from Step 1, and add the second:

```markdown
- [x] `ropey` or a custom sum-tree for the buffer: `ropey`, decided in P06. With 99 MB of text it opens in <open> ms, an edit takes <edit> µs and an undo <undo> µs
- [ ] How a file with mixed line endings is saved: the buffer makes them the same, P09 wants a byte-for-byte round trip
```

The P04 benchmarks are not re-run: the app does not use the buffer until P07.

- [ ] **Step 3: Final checks**

Run, all must pass: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check bans licenses sources`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`.

- [ ] **Step 4: Commit, push, open the PR**

```powershell
git add crates/buffer/examples "docs/design/XSCode design document.md"
git commit -m "docs: record the P06 text buffer decisions and timings"
git push -u origin feat/p06-text-buffer
```

Open the PR with `gh pr create` (use the `writing-commits-and-prs` skill for the title and body). The body names: what the crate does, the VS Code tests that are ported and those that are not and why, the two VS Code bugs that are not copied, and the timings. Wait for CI (fmt, linux, windows, deny) to be green. Do not merge: ask the user.

---

## Done when

VS Code's text-buffer tests pass on Windows and Linux in CI, except those under "VS Code tests not ported".

## Not in this phase

- Drawing the text (P07)
- Cursors, typing rules, words and clipboard (P08)
- Reading and saving files, encodings, the unsaved marker (P09)
- Find and replace (P11)

## Self-review (2026-12-17)

1. **Spec coverage.** "Rope": Task 1. "Edit transactions": Task 2 (many edits at once), Task 5 (undo steps). "Undo and redo": Tasks 4 and 5. "VS Code's text-buffer tests pass": Tasks 1–5, minus the list above, each with its reason. "Open a 100 MB file without stalling": the buffer's part, Task 6 Step 1. Open question on `ropey`: Task 6 Step 2.
2. **Placeholders.** None in the steps. The `<…>` values in Task 6 Step 2 are measured in Task 6 Step 1.
3. **Names.** `TextBuffer::{from_raw, replace, apply_edits, apply_ops}`, `edits::Op`, `TextChange::delta`, `shift`, `compress`, `TextModel::{push_edits, push_eol, push_undo_stop, undo, redo}`: the same in every task; the code compiles after each one.
4. **Order.** Task 3 tests what Tasks 1 and 2 built. Task 4 needs `TextChange` from Task 2. Task 5 needs Tasks 2 and 4. Task 6 needs the finished crate.
