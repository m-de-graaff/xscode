# P18 Sticky Scroll Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** Sticky scroll works as in VS Code: while the text scrolls, the first lines of the scopes the top of the view is in stay at the top, with their numbers and folding controls; a click goes to the line, Shift shows where its scope ends, the keys can go through the lines, and `editor.action.toggleStickyScroll` turns it off and on. In TypeScript and Rust files the lines that stick are those VS Code shows for the same file.

**Architecture:** `syntax` gives the outline of a text from its tree, shaped as VS Code's language extensions give it: TypeScript's navigation tree (`navigationBar.ts`, as VS Code's `documentSymbol.ts` converts it) for TypeScript, TSX and JavaScript, rust-analyzer's file structure for Rust, and the JSON language service's symbols for JSON. `editor` ports VS Code's sticky model (`stickyScrollElement.ts`, `stickyScrollModelProvider.ts`, `stickyScrollProvider.ts`): its scopes come from the outline, else the foldable ranges of the tree, else the indentation, in the order `editor.stickyScroll.defaultModel` gives; a `StickyJob` finds them from a snapshot of the text and tree on a background thread; `sticky_candidates` and `sticky_lines` port `getCandidateStickyLinesIntersecting` and `findScrollWidgetState`. `ui` starts the job a moment after the text changes, draws the widget over the top of the text (`stickyScrollWidget.ts`, `stickyScroll.css`), handles the mouse (`stickyScrollController.ts`), keeps the cursor clear of the sticky lines when it scrolls into view (`viewLines.ts`), and runs the commands (`stickyScrollActions.ts`).

**Tech stack:** Rust 1.100.1, GPUI 0.3.0, tree-sitter 0.27.3 with the grammars of P14 (`tree-sitter-rust` 0.24.2, `tree-sitter-typescript` 0.23.2, `tree-sitter-javascript` 0.25.0, `tree-sitter-json` 0.24.8), `jsonc-parser` 0.34.2 with its `cst` feature turned on (no new crate). VS Code's source 1.150.0 is in `.opensrc/vscode` (gitignored).

**Design source:** `docs/design/XSCode design document.md`: the P18 row ("Scope headers pinned while scrolling" / "Works in TypeScript and Rust"), and "Folding, brackets, indent guides, sticky scroll: all derived from the tree-sitter tree, with indentation-based fallbacks for languages without a grammar".

## Decisions made while planning

From the design document and VS Code's source. The first two were put to the user; the rest were not, so change them in review.

| Question | Answer |
| --- | --- |
| **Where the scopes come from** | The user chose outline queries. VS Code takes its outline from the language extensions (TypeScript's server, rust-analyzer), which this app does not have yet. Here `Snapshot::outline` walks the tree and makes the symbols those extensions make. When there is no outline, or it is empty, the scopes are the foldable ranges of the tree (P16), then those of the indentation, as in `stickyScrollModelProvider.ts`. `editor.stickyScroll.defaultModel` (`outlineModel`, `foldingProviderModel`, `indentationModel`) picks where to start, as in VS Code. |
| **What the mouse and keys do** | The user chose everything but Go to Definition: the sticky lines with their numbers, the last line pushed up by the end of its scope, a click to go to the line, Shift over a line to show the end of its scope and Shift+click to go there, the folding chevrons in the sticky gutter, sideways scrolling with the text (`editor.stickyScroll.scrollWithEditor`), `editor.action.toggleStickyScroll`, and `editor.action.focusStickyScroll` with Up, Down, Enter and Escape. Ctrl+click Go to Definition waits for language servers. |
| **TypeScript, TSX and JavaScript outline** | The items of TypeScript 6.0.3's `navigationBar.ts` (`addChildrenRecursively`): classes, interfaces, enums, modules, functions, methods, constructors (with their parameter properties), properties, accessors, signatures, variables (and the names in their patterns), object literal properties, assignments of functions and classes, and the callbacks of calls, named as the navtree names them (`<function>` and `<class>` only when they have children). As `documentSymbol.ts`, imports and other aliases are dropped, and a symbol's range is the item's span with its name as the selection. Not ported: the navtree's merging of declarations (one symbol per span gives the same sticky lines), ES5 class and `module.exports` assignments, JSDoc `@typedef`s. |
| **Rust outline** | rust-analyzer's `file_structure` with `exclude_locals` (its default): functions, structs, unions, enums, variants, traits, modules, `macro_rules!`, type aliases, record fields, consts (not `_`), statics, `impl` blocks named by their type, and `extern` blocks with an ABI. A symbol starts at its item, not at the attributes and comments before it: only the order of symbols on the same line could differ. |
| **JSON outline** | As `vscode-json-languageservice`'s `findDocumentSymbols2`: each property, named by its key, and each array item, named by its index, up to 5000 symbols. |
| **From symbols to sticky lines** | VS Code's `_stickyModelFromOutlineModel`: each symbol from the line of its name to the end of its range; a child of one line is left out; a child named on its parent's line gives way to its own children. |
| **When** | VS Code updates its model 50 ms after a change and its provider waits 300 ms more. Here the job starts 350 ms after the text stops changing, once the tree matches the text (`STICKY_DELAY`). Until the new scopes are there, the lines that stick stay as they were, as VS Code's widget keeps its state while the model's version is behind. A new language or new settings drop the scopes. A text too large to wrap (P12's limit) has none, as VS Code has none where `isTooLargeForTokenization`. |
| **Drawing** | As `stickyScrollWidget.ts`: each line's first row with its syntax and bracket colors, its number in `editorLineNumber.foreground` (`on`; every tenth line with `interval`; the distance from the cursor with `relative`; none with `off`), and the chevron of a range that starts there, shown as the gutter shows them (always, or while the mouse is over the sticky gutter). The widget is as wide as the editor less the vertical scrollbar, the last line moves up by the end of its scope (one pixel less when its range is folded, as VS Code adds 1), and it is hidden when no line sticks. At most `maxLineCount` lines (1–20, default 5), and no more than a quarter of the view. The chevrons sit where the gutter's do, centered in the decorations; VS Code puts its sticky chevron at their left edge. |
| **Colors** | `editorStickyScroll.background`, `editorStickyScrollGutter.background`, `editorStickyScrollHover.background`, `editorStickyScroll.border` and `editorStickyScroll.shadow` (and `scrollbar.shadow`, which the shadow defaults to), with VS Code's defaults added to `crates/theme/src/defaults.rs`. The palette has `EDITOR_STICKY_BACKGROUND` and `EDITOR_STICKY_GUTTER_BACKGROUND` (the editor's, as VS Code's default), `EDITOR_STICKY_HOVER` (`SURFACE_HOVER`), `EDITOR_STICKY_SHADOW` (`SURFACE_BASE`) and no border, as VS Code's dark theme has none. The shadow is `0 4px 2px -2px`; the line with the keyboard gets the workbench's focus outline, 1 px of `focusBorder` inside. |
| **The mouse** | A click acts when the button goes up on the part it went down on, as VS Code's `CLICK`. On the text it goes to the start of the token clicked (VS Code's `getEditorPositionFromNode` gives the start of the `span`; here the tokens are the syntax spans and the text between them), and after the text to column 1; on a number it does nothing; on a chevron it folds or unfolds the range and scrolls so the line stays where it is. Ctrl, Alt or the Windows key make it do nothing. Shift+click goes to the end of the scope, in the middle of the view if it was outside. Shift over a line shows the end of its scope in its place, until Shift goes up or the view scrolls. The wheel scrolls the text under the widget. The text under a hovered line gets `editorStickyScrollHover.background` and a pointing hand. |
| **The cursor clear of the sticky lines** | `_computeScrollTopToRevealRange`: a cursor that scrolls into view keeps `min(view lines / 2, maxLineCount)` lines above it while sticky scroll is on, and one fewer below it, plus the line VS Code always keeps below. The mouse reveals no more than it must. This changes P07's test of Page Down (`moving_the_cursor_scrolls_it_into_view`) as VS Code's behaviour changed when sticky scroll came. `getViewRangeWithCursorPadding`, which `editorScroll` uses with `revealCursor`, is not ported: no command here passes it. |
| **Keys** | `editor.action.focusStickyScroll` (no key; `config.editor.stickyScroll.enabled && stickyScrollVisible`) gives the keyboard to the last sticky line. Then `editor.action.selectNextStickyScrollLine` (Down), `selectPreviousStickyScrollLine` (Up), `goToFocusedStickyScrollLine` (Enter) and `editor.action.selectEditor` (Escape), each `when: stickyScrollFocused`, placed before the find widget's keys so its Escape still wins. While a sticky line has the keyboard, `inputFocus` and `textInputFocus` are off, so the text's keys do not apply and typing does nothing. The focused line stays focused while it sticks, else the last line is; with none sticking, the focus waits and the last line gets it when lines stick again (`_renderStickyScroll`). |
| **Toggle** | `editor.action.toggleStickyScroll` (no key in VS Code either; here run from `keybindings.json`, as there is no command palette yet) writes `"editor.stickyScroll.enabled"` into the user's `settings.json`, the rest of the file and its comments as they were, as VS Code's `setProperty` with a dotted key does, and the settings apply as when the file is saved. A file that does not parse, or an open `settings.json` with unsaved changes, is not written, with VS Code's messages. |
| **Settings** | `editor.stickyScroll.enabled` (default `true`), `.maxLineCount` (5, 1–20), `.defaultModel` (`outlineModel`), `.scrollWithEditor` (`true`), as dotted keys or one object, as `editor.find` is read. |

## VS Code tests ported

From VS Code 1.150.0's `src/vs/editor/contrib/stickyScroll/test/browser/stickyScroll.test.ts`, in `crates/editor/tests/sticky_scroll.rs`, with the outline of their `documentSymbolProviderForTestModel`:

- "Testing the function getCandidateStickyLinesIntersecting"
- "issue #157180: Render the correct line corresponding to the scope definition"
- "issue #156268 : Do not reveal sticky lines when they are in a folded region" (VS Code's hidden areas are made with folded ranges)
- "issue #159271 : render the correct widget state when the child scope starts on the same line as the parent scope"

Not ported:

- "issue #350683": it checks that the outline is asked for once per version by VS Code's outline service, which this app does not have.
- The navigation tree's own tests are TypeScript's (`navigationBar*` fourslash tests), not VS Code's. `crates/syntax/tests/outline.rs` checks the cases above for each language instead.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `syntax`, `editor` and `settings` stay UI-free and build on Linux.
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Licences: `cargo deny check bans licenses sources` must pass. Ported code keeps its source and licence in its module docs: VS Code "(MIT, Copyright (c) Microsoft Corporation)", TypeScript (Apache-2.0), rust-analyzer (MIT or Apache-2.0), `vscode-json-languageservice` (MIT), naming the file it follows. No GPL code or queries (Zed).
- Every color the UI draws comes from `crates/ui/src/colors.rs`. A missing color is added there, made from the palette's own, never picked in place.
- No test or check drives the user's mouse or keyboard (`SetCursorPos`, `mouse_event`, `keybd_event`, `SendInput`, `SetForegroundWindow`). Use GPUI's test window, or messages posted to a window.
- Every window a test, check or screenshot opens goes on the leftmost (laptop) screen, with no visible console window.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand. A new file is given whole. Where a file's diff is split between Step 1 and Step 3, apply the Step 1 part first.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, with no attribution or co-author trailers of any kind, as in the existing history.
- `origin` is public. Benchmark configs, results and the screenshots of Task 5 stay in `D:\bench`.
- Commands are PowerShell 7 from `D:\dev\xscode` (the repo moved there from `D:\repos\xscode`), in the Visual Studio dev shell (`docs/reference/dev-environment.md`): the grammars are C.
- Ask the user before merging the PR.

## Starting state (checked 2026-12-18)

| Need | State |
| --- | --- |
| `main` | At `04ac14d` (P17). Work on `feat/p18-sticky-scroll`. |
| `crates/syntax` | `Snapshot` (P16) gives a current tree with `language()` and `folds()`; `folds::lines_of` is private. There is no outline. |
| `crates/editor` | Folding (P16): `FoldJob::run` finds the ranges of the tree or the indentation; `FoldRegions` with `parent`; `fold_range_at`, `toggle_folds_at`, `hidden_ranges`. Brackets (P17). `Scroll`, `visible_lines`, `to_view`. No sticky scroll and no `editor.stickyScroll` settings. |
| `crates/ui` | `editor_folding::find_folds` and `editor_brackets::find_brackets` start their jobs from `render`; `paint_chevron`, `shows_expanded`. `scroll_to_reveal` keeps one line below the cursor. The themes `2026-dark` and `-light` already set the `editorStickyScroll.*` colors. |
| `.opensrc/vscode` | Was missing on this machine; cloned at the 1.150.0 tag (`c1c08d4bc39acf595a956a93846b9cd257d466af`) as `docs/reference/vscode.md` says. |
| `D:\bench` | Not on this machine: no pinned VS Code, no `p12.json`, no results. Task 5 sets up what it needs. |
| This plan | Its code was built and tested on a scratch branch (`wip/p18-plan`), one commit per task, and the blocks below were generated from those commits. Each task's Step 1 was run against the commit before it and failed as its Step 2 says. At the last commit 989 tests passed and clippy was clean. Tried in the app: the sticky lines of `crates/editor/src/sticky.rs`, nested and pushed up, from a screenshot. |

## File Map

| File | Responsibility |
| --- | --- |
| `crates/syntax/src/outline.rs` (new) | `Symbol`; `Snapshot::outline`: the outline of Rust, TypeScript, TSX, JavaScript and JSON |
| `crates/syntax/src/folds.rs`, `lib.rs` | `lines_of` for the outline; exports |
| `crates/editor/src/sticky.rs` (new) | `StickyRange`, `StickyElement` (from symbols or fold ranges), `StickyJob`, `StickyCandidate`, `StickyLines`; `Editor::sticky_*` |
| `crates/editor/src/options.rs`, `folding.rs`, `editor.rs`, `edit.rs`, `highlighting.rs`, `lib.rs` | `StickyScrollOptions`, `StickyModel`; `fold_ranges_of` shared with the job; the state, reset and marked stale; exports |
| `crates/settings/src/values.rs` | `editor.stickyScroll.*` |
| `crates/settings/src/json.rs`, `lib.rs`, `Cargo.toml`, `default_keybindings.json` | `set_setting`: one setting written, the rest kept; the four keys |
| `crates/theme/src/defaults.rs` | VS Code's defaults for the sticky scroll colors |
| `crates/ui/src/editor_sticky.rs` (new) | The job's schedule, the widget's geometry and painting, the mouse, Shift, the focus and its commands |
| `crates/ui/src/editor_view.rs`, `colors.rs`, `commands.rs`, `user_files.rs`, `lib.rs` | Drawing the widget over the text, its hitboxes and events, the cursor clear of it, the context keys; the colors; the toggle |

---

### Task 1: The outline of a text

**Files:**
- Create: `crates/syntax/src/outline.rs`
- Modify: `crates/syntax/src/folds.rs`, `crates/syntax/src/lib.rs`
- Test: `crates/syntax/tests/outline.rs`

**Interfaces:**
- Consumes: from P16, `Snapshot` (a current tree, `Send`) with `language()` and `folds::lines_of`; `Language`; `buffer::TextBuffer`.
- Produces, from `syntax`:
  - `struct Symbol { pub start: usize, pub end: usize, pub name: usize, pub children: Vec<Symbol> }`: lines from 1; `name` is the line of the symbol's name (its selection range), from `start` to `end`
  - `Snapshot::outline(&self, buffer: &TextBuffer) -> Vec<Symbol>`: the top symbols in order, each with its children

- [ ] **Step 1: Write the failing tests**

`crates/syntax/tests/outline.rs` (new):

```rust
//! The outline of each language with a grammar: the symbols VS Code's language extensions report,
//! whose names sticky scroll pins.

use buffer::{Eol, TextBuffer};
use syntax::{Language, Symbol, Syntax};

/// The symbols of a text, one per line, indented by depth: the line of the name, its text, and
/// the lines of the whole symbol.
fn outline(language: Language, lines: &[&str]) -> Vec<String> {
    let buffer = TextBuffer::new(&lines.join("\n"), Eol::Lf);
    let mut syntax = Syntax::new(language);
    let job = syntax.parse_job(&buffer).expect("a parse to run");
    syntax.parsed(job.run());
    let snapshot = syntax.snapshot().expect("a tree that matches the text");
    let mut described = Vec::new();
    describe(&snapshot.outline(&buffer), lines, 0, &mut described);
    described
}

fn describe(symbols: &[Symbol], lines: &[&str], depth: usize, out: &mut Vec<String>) {
    for symbol in symbols {
        out.push(format!(
            "{}{}: {} ({}-{})",
            "  ".repeat(depth),
            symbol.name,
            lines[symbol.name - 1].trim(),
            symbol.start,
            symbol.end
        ));
        describe(&symbol.children, lines, depth + 1, out);
    }
}

/// rust-analyzer's items, fields and variants, nested; items in function bodies too, but no
/// locals, no `const _` and no `extern` block without an ABI.
#[test]
fn rust_items() {
    let found = outline(
        Language::Rust,
        &[
            "use std::fmt;",
            "",
            "/// A point.",
            "#[derive(Debug)]",
            "pub struct Point {",
            "    x: i32,",
            "    y: i32,",
            "}",
            "",
            "impl fmt::Display for Point {",
            "    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {",
            "        let inner = |x: i32| {",
            "            fn helper() {}",
            "            x",
            "        };",
            "        write!(f, \"{}\", inner(self.x))",
            "    }",
            "}",
            "",
            "mod tests {",
            "    enum Shape {",
            "        Circle {",
            "            radius: f64,",
            "        },",
            "        Square(f64),",
            "    }",
            "    extern \"C\" {",
            "        fn abs(x: i32) -> i32;",
            "    }",
            "    extern {",
            "    }",
            "    const _: () = ();",
            "    const LIMIT: [u8; 2] = [",
            "        1, 2,",
            "    ];",
            "    macro_rules! twice {",
            "        ($e:expr) => { $e; $e };",
            "    }",
            "    trait Area {",
            "        fn area(&self) -> f64;",
            "    }",
            "}",
        ],
    );
    assert_eq!(
        found,
        [
            "5: pub struct Point { (5-8)",
            "  6: x: i32, (6-6)",
            "  7: y: i32, (7-7)",
            "10: impl fmt::Display for Point { (10-18)",
            "  11: fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { (11-17)",
            "    13: fn helper() {} (13-13)",
            "20: mod tests { (20-42)",
            "  21: enum Shape { (21-26)",
            "    22: Circle { (22-24)",
            "      23: radius: f64, (23-23)",
            "    25: Square(f64), (25-25)",
            "  27: extern \"C\" { (27-29)",
            "    28: fn abs(x: i32) -> i32; (28-28)",
            "  33: const LIMIT: [u8; 2] = [ (33-35)",
            "  36: macro_rules! twice { (36-38)",
            "  39: trait Area { (39-41)",
            "    40: fn area(&self) -> f64; (40-40)",
        ]
    );
}

/// TypeScript's navigation tree: declarations at any depth, members, parameter properties,
/// callbacks named by their call, and `export default`; imports and anonymous functions without
/// symbols inside are left out. A declaration starts at its decorators and `export`.
#[test]
fn typescript_navtree() {
    let found = outline(
        Language::TypeScript,
        &[
            "import { a } from './a';",
            "",
            "export interface Options {",
            "  name: string;",
            "  nested: {",
            "    deep: number;",
            "  };",
            "}",
            "",
            "@decorator",
            "export class Widget {",
            "  constructor(private readonly host: Host) {}",
            "",
            "  handle = (event: Event) => {",
            "    const local = {",
            "      key: 1,",
            "    };",
            "  };",
            "",
            "  render(): void {",
            "    items.forEach((item) => {",
            "      console.log(item);",
            "    });",
            "    [1].map(function () {",
            "      return 1;",
            "    });",
            "    setTimeout(() => {",
            "      const inner = 1;",
            "    });",
            "    (() => {",
            "      run();",
            "    })();",
            "  }",
            "}",
            "",
            "namespace Shapes.Round {",
            "  export enum Kind {",
            "    Circle,",
            "    Oval = 2,",
            "  }",
            "}",
            "",
            "export default {",
            "  start() {",
            "    return 0;",
            "  },",
            "};",
        ],
    );
    assert_eq!(
        found,
        [
            "3: export interface Options { (3-8)",
            "  4: name: string; (4-4)",
            "  5: nested: { (5-7)",
            "11: export class Widget { (10-34)",
            "  12: constructor(private readonly host: Host) {} (12-12)",
            "  12: constructor(private readonly host: Host) {} (12-12)",
            "  14: handle = (event: Event) => { (14-18)",
            "    15: const local = { (15-17)",
            "      16: key: 1, (16-16)",
            "  20: render(): void { (20-33)",
            "    21: items.forEach((item) => { (21-23)",
            "    24: [1].map(function () { (24-26)",
            "    27: setTimeout(() => { (27-29)",
            "      28: const inner = 1; (28-28)",
            "36: namespace Shapes.Round { (36-41)",
            "  37: export enum Kind { (37-40)",
            "    38: Circle, (38-38)",
            "    39: Oval = 2, (39-39)",
            "43: export default { (43-47)",
            "  44: start() { (44-46)",
        ]
    );
}

/// An anonymous function shows only for the symbols in it, as VS Code keeps `<function>` only
/// then. `export default function` is named `default`; `declare global` is a module.
#[test]
fn typescript_anonymous_functions() {
    let found = outline(
        Language::TypeScript,
        &[
            "const pick = flag ? () => {",
            "  const chosen = 1;",
            "} : null;",
            "const skip = flag ? () => {",
            "  run();",
            "} : null;",
            "export default function () {",
            "  return 1;",
            "}",
            "declare global {",
            "  interface Window {",
            "    app: App;",
            "  }",
            "}",
        ],
    );
    assert_eq!(
        found,
        [
            "1: const pick = flag ? () => { (1-3)",
            "  1: const pick = flag ? () => { (1-3)",
            "    2: const chosen = 1; (2-2)",
            "4: const skip = flag ? () => { (4-6)",
            "7: export default function () { (7-9)",
            "10: declare global { (10-14)",
            "  11: interface Window { (11-13)",
            "    12: app: App; (12-12)",
        ]
    );
}

/// TSX and JavaScript use the same tree: a component and the callbacks in it.
#[test]
fn tsx_and_javascript() {
    let lines = [
        "export function App() {",
        "  const rows = items.map((item) => {",
        "    return <Row key={item.id} />;",
        "  });",
        "  return <div onClick={() => {",
        "    go();",
        "  }}>{rows}</div>;",
        "}",
    ];
    let expected = [
        "1: export function App() { (1-8)",
        "  2: const rows = items.map((item) => { (2-4)",
        "    2: const rows = items.map((item) => { (2-4)",
    ];
    assert_eq!(outline(Language::Tsx, &lines), expected);
    assert_eq!(outline(Language::JavaScript, &lines), expected);
}

/// Each property with its key, each item of an array with its index, nested.
#[test]
fn json_properties_and_items() {
    let found = outline(
        Language::Json,
        &[
            "{",
            "  \"name\": \"x\",",
            "  \"scripts\": {",
            "    \"build\": \"tsc\"",
            "  },",
            "  \"list\": [",
            "    1,",
            "    {",
            "      \"a\": true",
            "    }",
            "  ]",
            "}",
        ],
    );
    assert_eq!(
        found,
        [
            "2: \"name\": \"x\", (2-2)",
            "3: \"scripts\": { (3-5)",
            "  4: \"build\": \"tsc\" (4-4)",
            "6: \"list\": [ (6-11)",
            "  7: 1, (7-7)",
            "  8: { (8-10)",
            "    9: \"a\": true (9-9)",
        ]
    );
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p syntax --test outline`
Expect: does not compile, "unresolved import `syntax::Symbol`" and "no method named `outline` found for struct `Snapshot`".

- [ ] **Step 3: Implement**

The walks follow their sources closely; each function names what it ports. Check a case against the source before changing it.

`crates/syntax/src/outline.rs` (new):

```rust
//! The outline of a text: its symbols, nested, as VS Code's language extensions report them as
//! document symbols. Sticky scroll pins the lines of their names. No language server runs here, so
//! the symbols come from the syntax tree, the way each of them finds its own:
//!
//! - TypeScript, TSX and JavaScript as TypeScript 6.0.3's `navtree` (`addChildrenRecursively` in
//!   `src/services/navigationBar.ts`, Apache-2.0, Copyright (c) Microsoft Corporation), without the
//!   entries VS Code 1.150.0's `extensions/typescript-language-features/src/languageFeatures/documentSymbol.ts`
//!   leaves out (MIT, Copyright (c) Microsoft Corporation).
//! - Rust as rust-analyzer's `file_structure` (`crates/ide/src/file_structure.rs`, MIT or
//!   Apache-2.0), without locals, as its `documentSymbol.search.excludeLocals` default has it.
//! - JSON as vscode-json-languageservice's `findDocumentSymbols2` (MIT, Copyright (c) Microsoft
//!   Corporation).

use buffer::TextBuffer;
use tree_sitter::Node;

use crate::Language;
use crate::folds::{Snapshot, lines_of};

/// A symbol of the outline. Lines are from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    /// The first and the last line of all of it: its `range`.
    pub start: usize,
    pub end: usize,
    /// The line its name starts on: its `selectionRange`.
    pub name: usize,
    /// In the order of the text.
    pub children: Vec<Symbol>,
}

/// The most symbols of a JSON text: the `json.maxItemsComputed` default.
const MAX_JSON_SYMBOLS: usize = 5000;

impl Snapshot {
    /// The symbols of the text the tree was parsed from.
    pub fn outline(&self, buffer: &TextBuffer) -> Vec<Symbol> {
        let root = self.tree.root_node();
        let mut symbols = Vec::new();
        match self.language {
            Language::Rust => rust_children(root, buffer, &mut symbols),
            Language::TypeScript | Language::Tsx | Language::JavaScript => {
                let mut items = Vec::new();
                Navtree { buffer }.children(root, &mut items);
                for item in items {
                    item.into_symbols(&mut symbols);
                }
            }
            Language::Json => {
                let mut left = MAX_JSON_SYMBOLS;
                if let Some(value) = root.named_child(0) {
                    json_children(value, &mut symbols, &mut left);
                }
            }
        }
        symbols
    }
}

fn symbol(node: Node, name: Node, children: Vec<Symbol>) -> Symbol {
    let (start, end) = lines_of(&node);
    Symbol {
        start,
        end,
        name: name.start_position().row + 1,
        children,
    }
}

fn named_children(node: Node) -> impl Iterator<Item = Node> {
    (0..node.named_child_count()).filter_map(move |index| node.named_child(index as u32))
}

// Rust: `structure_node`, met in a walk of the whole tree.

/// The node of a symbol's name: its `navigation_range`. `None` when the node is no symbol.
fn rust_name<'tree>(node: Node<'tree>, buffer: &TextBuffer) -> Option<Node<'tree>> {
    match node.kind() {
        "function_item"
        | "function_signature_item"
        | "struct_item"
        | "union_item"
        | "enum_item"
        | "enum_variant"
        | "trait_item"
        | "mod_item"
        | "macro_definition"
        | "type_item"
        | "field_declaration"
        | "static_item" => node.child_by_field_name("name"),
        // `const _` has no name in rust-analyzer's tree.
        "const_item" => node.child_by_field_name("name").filter(|name| {
            name.byte_range().len() != 1 || buffer.byte(name.start_byte()) != Some(b'_')
        }),
        "impl_item" => node.child_by_field_name("type"),
        // Only with an ABI: `extern "C" { }`.
        "foreign_mod_item" => named_children(node)
            .find(|child| child.kind() == "extern_modifier")
            .and_then(|modifier| named_children(modifier).find(|c| c.kind() == "string_literal")),
        _ => None,
    }
}

fn rust_children(node: Node, buffer: &TextBuffer, out: &mut Vec<Symbol>) {
    for child in named_children(node) {
        match rust_name(child, buffer) {
            Some(name) => {
                let mut children = Vec::new();
                rust_children(child, buffer, &mut children);
                out.push(symbol(child, name, children));
            }
            None => rust_children(child, buffer, out),
        }
    }
}

// JSON: `findDocumentSymbols2`.

fn json_children(value: Node, out: &mut Vec<Symbol>, left: &mut usize) {
    let entries: Vec<(Node, Node, Option<Node>)> = match value.kind() {
        // Each item, named by its index.
        "array" => named_children(value)
            .filter(|item| item.kind() != "comment")
            .map(|item| (item, item, Some(item)))
            .collect(),
        // Each property with a value, named by its key.
        "object" => named_children(value)
            .filter(|pair| pair.kind() == "pair")
            .filter_map(|pair| {
                let key = pair.child_by_field_name("key")?;
                Some((pair, key, pair.child_by_field_name("value")))
            })
            .filter(|(_, _, value)| value.is_some())
            .collect(),
        _ => Vec::new(),
    };
    for (node, name, value) in entries {
        if *left == 0 {
            return;
        }
        *left -= 1;
        let mut children = Vec::new();
        if let Some(value) = value {
            json_children(value, &mut children, left);
        }
        out.push(symbol(node, name, children));
    }
}

// TypeScript: `navtree`.

/// A node of the navigation tree. `named` is false for those VS Code leaves out: `<function>` and
/// `<class>`, which it keeps only for their children.
struct Item<'tree> {
    node: Node<'tree>,
    name: Option<Node<'tree>>,
    named: bool,
    children: Vec<Item<'tree>>,
}

impl Item<'_> {
    /// `convertNavTree`: an item without a name shows when one of its children does.
    fn into_symbols(self, out: &mut Vec<Symbol>) -> bool {
        let mut children = Vec::new();
        let mut shown = self.named;
        for child in self.children {
            shown |= child.into_symbols(&mut children);
        }
        if shown {
            // A name outside the range is not used.
            let name = self
                .name
                .filter(|name| {
                    name.start_byte() >= self.node.start_byte()
                        && name.end_byte() <= self.node.end_byte()
                })
                .unwrap_or(self.node);
            let mut symbol = symbol(self.node, name, children);
            symbol.start = first_line(self.node);
            out.push(symbol);
        }
        shown
    }
}

/// The first line of a declaration in TypeScript's tree, which holds its `export` and its
/// decorators.
fn first_line(node: Node) -> usize {
    let mut first = node;
    if let Some(export) = node
        .parent()
        .filter(|parent| parent.kind() == "export_statement")
    {
        first = export;
    }
    while let Some(decorator) = first
        .prev_named_sibling()
        .filter(|s| s.kind() == "decorator")
    {
        first = decorator;
    }
    first.start_position().row + 1
}

struct Navtree<'a> {
    buffer: &'a TextBuffer,
}

/// The nodes TypeScript makes a `FunctionExpression`, `ArrowFunction` or `ClassExpression` of.
fn is_function_or_class(node: &Node) -> bool {
    matches!(
        node.kind(),
        "arrow_function" | "function_expression" | "generator_function" | "class"
    )
}

/// `hasNavigationBarName`: a computed name counts when it is a name, a property access or a
/// literal.
fn has_name(node: &Node) -> bool {
    let Some(name) = node.child_by_field_name("name") else {
        return false;
    };
    if name.kind() != "computed_property_name" {
        return true;
    }
    name.named_child(0).is_some_and(|expression| {
        matches!(
            expression.kind(),
            "identifier" | "member_expression" | "number" | "string" | "template_string"
        )
    })
}

/// `skipOuterExpressions`: parentheses, `as`, `satisfies`, `!` and `<T>`.
fn skip_outer(mut node: Node) -> Node {
    while matches!(
        node.kind(),
        "parenthesized_expression"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression"
            | "type_assertion"
    ) {
        let Some(inner) = named_children(node).find(|child| {
            !matches!(child.kind(), "comment" | "type_arguments") && !child.kind().ends_with("type")
        }) else {
            break;
        };
        node = inner;
    }
    node
}

impl<'a> Navtree<'a> {
    fn text(&self, node: &Node) -> String {
        let mut text = String::new();
        for chunk in self.buffer.byte_chunks(node.byte_range()) {
            text.push_str(chunk);
        }
        text
    }

    /// Whether `getFunctionOrClassName` names a function or class expression, so that it is not
    /// `<function>` or `<class>`.
    fn function_named(&self, node: &Node) -> bool {
        if node.child_by_field_name("name").is_some() {
            return true;
        }
        let Some(parent) = node.parent() else {
            return false;
        };
        match parent.kind() {
            "variable_declarator" | "pair" => true,
            "assignment_expression" => true,
            // `export default`.
            "export_statement" => true,
            // A callback: `name(...)`, `a.b(...)`.
            "arguments" if node.kind() != "class" => parent
                .parent()
                .filter(|call| call.kind() == "call_expression")
                .and_then(|call| call.child_by_field_name("function"))
                // `getCalledExpressionName`: a name, or a property access, whose property names
                // it when what is before has no name.
                .is_some_and(|function| {
                    matches!(function.kind(), "identifier" | "member_expression")
                }),
            _ => false,
        }
    }

    /// `addChildrenRecursively` on each child.
    fn children(&self, node: Node<'a>, out: &mut Vec<Item<'a>>) {
        for child in named_children(node) {
            self.add(child, out);
        }
    }

    fn leaf(&self, node: Node<'a>, name: Option<Node<'a>>, out: &mut Vec<Item<'a>>) {
        out.push(Item {
            node,
            name,
            named: true,
            children: Vec::new(),
        });
    }

    /// `addNodeWithRecursiveChild`.
    fn with_child(
        &self,
        node: Node<'a>,
        name: Option<Node<'a>>,
        named: bool,
        child: Option<Node<'a>>,
        out: &mut Vec<Item<'a>>,
    ) {
        let mut children = Vec::new();
        if let Some(child) = child {
            self.add(child, &mut children);
        }
        out.push(Item {
            node,
            name,
            named,
            children,
        });
    }

    /// `addNodeWithRecursiveInitializer`: a function or class as the value adds its own parts,
    /// not itself.
    fn with_initializer(&self, node: Node<'a>, name: Option<Node<'a>>, out: &mut Vec<Item<'a>>) {
        let value = node.child_by_field_name("value");
        match value.filter(is_function_or_class) {
            Some(function) => {
                let mut children = Vec::new();
                self.children(function, &mut children);
                out.push(Item {
                    node,
                    name,
                    named: true,
                    children,
                });
            }
            None => self.with_child(node, name, true, value, out),
        }
    }

    fn add(&self, node: Node<'a>, out: &mut Vec<Item<'a>>) {
        let name = node.child_by_field_name("name");
        match node.kind() {
            "comment" => {}
            "method_definition" => {
                if self.text_of_name(&node).as_deref() == Some("constructor") {
                    // Parameter properties belong to the class, next to the constructor.
                    self.with_child(node, None, true, node.child_by_field_name("body"), out);
                    let parameters = node.child_by_field_name("parameters");
                    for parameter in parameters.into_iter().flat_map(named_children) {
                        let property = named_children(parameter).any(|child| {
                            matches!(
                                child.kind(),
                                "accessibility_modifier" | "override_modifier" | "readonly"
                            )
                        }) || self.text(&parameter).starts_with("readonly ");
                        if property {
                            let name = parameter.child_by_field_name("pattern");
                            self.leaf(parameter, name, out);
                        }
                    }
                } else if has_name(&node) {
                    self.with_child(node, name, true, node.child_by_field_name("body"), out);
                }
            }
            "method_signature" | "abstract_method_signature" | "property_signature" => {
                if has_name(&node) {
                    self.leaf(node, name, out);
                }
            }
            "public_field_definition" => {
                if has_name(&node) {
                    self.with_initializer(node, name, out);
                }
            }
            "shorthand_property_identifier" | "shorthand_property_identifier_pattern" => {
                self.leaf(node, Some(node), out);
            }
            "spread_element" => self.leaf(node, None, out),
            "variable_declarator" => match name {
                Some(pattern) if matches!(pattern.kind(), "object_pattern" | "array_pattern") => {
                    self.add(pattern, out);
                }
                _ => self.with_initializer(node, name, out),
            },
            "pair" => {
                let key = node.child_by_field_name("key");
                self.with_initializer(node, key, out);
            }
            // Binding elements with a default value.
            "object_assignment_pattern" | "assignment_pattern" => {
                let left = node.child_by_field_name("left");
                match left {
                    Some(pattern)
                        if matches!(pattern.kind(), "object_pattern" | "array_pattern") =>
                    {
                        self.add(pattern, out);
                    }
                    _ => {
                        let mut children = Vec::new();
                        if let Some(value) = node.child_by_field_name("right") {
                            self.add(value, &mut children);
                        }
                        out.push(Item {
                            node,
                            name: left,
                            named: true,
                            children,
                        });
                    }
                }
            }
            "pair_pattern" => match node.child_by_field_name("value") {
                Some(value) if value.kind() == "identifier" => self.leaf(node, Some(value), out),
                Some(value) => self.add(value, out),
                None => {}
            },
            "function_declaration" | "generator_function_declaration" | "function_signature" => {
                self.with_child(node, name, true, node.child_by_field_name("body"), out);
            }
            "arrow_function" | "function_expression" | "generator_function" => {
                let named = self.function_named(&node);
                self.with_child(node, name, named, node.child_by_field_name("body"), out);
            }
            "enum_declaration" => {
                let mut children = Vec::new();
                let members = node.child_by_field_name("body");
                for member in members.into_iter().flat_map(named_children) {
                    match member.kind() {
                        "comment" => {}
                        "enum_assignment" => {
                            let name = member.child_by_field_name("name");
                            if name.is_some_and(|name| name.kind() != "computed_property_name") {
                                self.leaf(member, name, &mut children);
                            }
                        }
                        "computed_property_name" => {}
                        _ => self.leaf(member, Some(member), &mut children),
                    }
                }
                out.push(Item {
                    node,
                    name,
                    named: true,
                    children,
                });
            }
            "class_declaration"
            | "abstract_class_declaration"
            | "class"
            | "interface_declaration" => {
                let named = node.kind() != "class" || self.function_named(&node);
                let mut children = Vec::new();
                if let Some(body) = node.child_by_field_name("body") {
                    self.children(body, &mut children);
                }
                out.push(Item {
                    node,
                    name,
                    named,
                    children,
                });
            }
            "module" | "internal_module" => {
                self.with_child(node, name, true, node.child_by_field_name("body"), out);
            }
            // `declare global { }`.
            "ambient_declaration" => {
                match named_children(node).find(|child| child.kind() == "statement_block") {
                    Some(body) => self.with_child(node, None, true, Some(body), out),
                    None => self.children(node, out),
                }
            }
            "export_statement" => self.export(node, out),
            "type_alias_declaration"
            | "index_signature"
            | "call_signature"
            | "construct_signature" => self.leaf(node, name, out),
            // Aliases, which VS Code leaves out.
            "import_statement" | "import_alias" | "export_clause" => {}
            _ => self.children(node, out),
        }
    }

    /// `export default ...` and `export = ...`: an anonymous function or class is a declaration
    /// named `default`; anything else an `ExportAssignment` of its own.
    fn export(&self, node: Node<'a>, out: &mut Vec<Item<'a>>) {
        let Some(value) = node.child_by_field_name("value") else {
            return self.children(node, out);
        };
        match value.kind() {
            "function_expression" | "generator_function" => {
                self.with_child(node, None, true, value.child_by_field_name("body"), out);
            }
            "class" => {
                let mut children = Vec::new();
                if let Some(body) = value.child_by_field_name("body") {
                    self.children(body, &mut children);
                }
                out.push(Item {
                    node,
                    name: value.child_by_field_name("name"),
                    named: true,
                    children,
                });
            }
            _ => {
                let expression = skip_outer(value);
                let child = match expression.kind() {
                    "object" | "call_expression" => Some(expression),
                    "arrow_function" => expression.child_by_field_name("body"),
                    _ => None,
                };
                match child {
                    Some(child) => self.with_child(node, None, true, Some(child), out),
                    None => self.leaf(node, None, out),
                }
            }
        }
    }

    fn text_of_name(&self, node: &Node) -> Option<String> {
        node.child_by_field_name("name")
            .map(|name| self.text(&name))
    }
}
```

`crates/syntax/src/folds.rs`:

```diff
diff --git a/crates/syntax/src/folds.rs b/crates/syntax/src/folds.rs
index 0720691..23798aa 100644
--- a/crates/syntax/src/folds.rs
+++ b/crates/syntax/src/folds.rs
@@ -107,7 +107,7 @@ const PAIR_ENDS: &[u8] = b"}])`>";
 
 /// The first and last line of a node, from 1. A node that ends at the start of a line, such as a
 /// line comment with its line break, ends on the line before.
-fn lines_of(node: &Node) -> (usize, usize) {
+pub(crate) fn lines_of(node: &Node) -> (usize, usize) {
     let (start, end) = (node.start_position(), node.end_position());
     let last = if end.column == 0 && end.row > start.row {
         end.row - 1
```

`crates/syntax/src/lib.rs`:

```diff
diff --git a/crates/syntax/src/lib.rs b/crates/syntax/src/lib.rs
index 28983bf..45a0526 100644
--- a/crates/syntax/src/lib.rs
+++ b/crates/syntax/src/lib.rs
@@ -4,6 +4,7 @@ mod brackets;
 mod folds;
 mod highlight;
 mod language;
+mod outline;
 mod scopes;
 mod syntax;
 
@@ -11,5 +12,6 @@ pub use brackets::{Bracket, BracketIds, BracketToken, Brackets};
 pub use folds::{Fold, FoldKind, Snapshot};
 pub use highlight::{MAX_LINE_CHARS, Span};
 pub use language::Language;
+pub use outline::Symbol;
 pub use scopes::Scope;
 pub use syntax::{ParseJob, Parsed, Syntax};
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p syntax`
Expect: all pass, among them the 5 tests of `outline`.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/syntax
git commit -m "feat(syntax): find a text's outline symbols as VS Code's language extensions do"
```

---

### Task 2: The scopes, and the lines that stick

**Files:**
- Create: `crates/editor/src/sticky.rs`
- Modify: `crates/editor/src/options.rs`, `folding.rs`, `editor.rs`, `edit.rs`, `highlighting.rs`, `lib.rs`; `crates/settings/src/values.rs`
- Test: `crates/editor/tests/sticky_scroll.rs`, and a test in `values.rs`

**Interfaces:**
- Consumes: Task 1's `Symbol` and `Snapshot::outline`; from P16, `FoldRange`, `FoldRegions`, `FoldMarkers`, `indent_ranges`, the fold job's sources (now `folding::fold_ranges_of`, `markers_of`), `hidden_ranges`; `Scroll`, `visible_lines`, `to_view`, `can_wrap`.
- Produces, from `editor`:
  - `EditorOptions::sticky_scroll: StickyScrollOptions { pub enabled: bool, pub max_line_count: usize, pub default_model: StickyModel, pub scroll_with_editor: bool }` (default `true`, 5, `Outline`, `true`); `enum StickyModel { Outline, FoldingProvider, Indentation }` (ordered)
  - `struct StickyRange { pub start: usize, pub end: usize }`; `struct StickyElement { pub range: Option<StickyRange>, pub children: Vec<StickyElement> }` with `StickyElement::from_outline(&[Symbol]) -> StickyElement` and `from_folds(&[FoldRange]) -> StickyElement`
  - `struct StickyCandidate { pub start: usize, pub end: usize, pub top: f64, pub height: f64 }`
  - `struct StickyLines { pub starts: Vec<usize>, pub ends: Vec<usize>, pub last_line_offset: f64 }` (`Default`, `PartialEq`): `ends` are the lines that end the scopes, as VS Code's `endLineNumbers`
  - `StickyJob` (`Send`) with `run(self) -> FoundSticky`
  - `Editor::sticky_stale(&self) -> bool`, `sticky_job(&mut self) -> Option<StickyJob>`, `sticky_found(&mut self, FoundSticky)`, `refresh_sticky(&mut self)` (for tests), `set_sticky_scopes(&mut self, StickyElement)`, `sticky_candidates(&self, start: usize, end: usize, line_height: f64) -> Vec<StickyCandidate>`, `sticky_lines(&self, &Scroll, line_height: f64) -> Option<StickyLines>` (`None` while the scopes are behind the text)
- Produces, from `settings`: `editor.stickyScroll.enabled`, `.maxLineCount`, `.defaultModel`, `.scrollWithEditor`, as dotted keys or one object.

- [ ] **Step 1: Write the failing tests**

The first four tests are VS Code's, with its line height of 19 and view of 500 px. The others check where the scopes come from, what sticks while they are found again, the push-up and the limits.

`crates/editor/tests/sticky_scroll.rs` (new):

```rust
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
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor --test sticky_scroll`
Expect: does not compile, "unresolved imports `editor::StickyCandidate`, `editor::StickyElement`, `editor::StickyModel`, `editor::StickyRange`, `editor::StickyScrollOptions`".

- [ ] **Step 3: Implement**

`fold_ranges_of` is `FoldJob::run`'s body, moved out so the sticky job finds ranges the same way. The scopes are found again after every edit, undo and tab size change, and dropped with the language and with changes of `enabled`, `defaultModel` or `folding.maximumRegions`. `values.rs` carries its own test, `sticky_scroll_settings_can_be_one_object`.

`crates/editor/src/options.rs`:

```diff
diff --git a/crates/editor/src/options.rs b/crates/editor/src/options.rs
index 0d6f599..d33454e 100644
--- a/crates/editor/src/options.rs
+++ b/crates/editor/src/options.rs
@@ -108,6 +108,8 @@ pub struct EditorOptions {
     pub bracket_pair_guides_horizontal: BracketGuides,
     /// `editor.guides.highlightActiveBracketPair`.
     pub highlight_active_bracket_pair: bool,
+    /// `editor.stickyScroll.*`.
+    pub sticky_scroll: StickyScrollOptions,
 }
 
 impl Default for EditorOptions {
@@ -148,10 +150,47 @@ impl Default for EditorOptions {
             bracket_pair_guides: BracketGuides::Off,
             bracket_pair_guides_horizontal: BracketGuides::Active,
             highlight_active_bracket_pair: true,
+            sticky_scroll: StickyScrollOptions::default(),
         }
     }
 }
 
+/// `editor.stickyScroll.*`.
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct StickyScrollOptions {
+    /// `enabled`.
+    pub enabled: bool,
+    /// `maxLineCount`: at most this many lines stick, from 1 to 20.
+    pub max_line_count: usize,
+    /// `defaultModel`.
+    pub default_model: StickyModel,
+    /// `scrollWithEditor`: the lines scroll sideways with the text.
+    pub scroll_with_editor: bool,
+}
+
+impl Default for StickyScrollOptions {
+    fn default() -> Self {
+        Self {
+            enabled: true,
+            max_line_count: 5,
+            default_model: StickyModel::Outline,
+            scroll_with_editor: true,
+        }
+    }
+}
+
+/// `editor.stickyScroll.defaultModel`: where the scopes come from first. Each falls back on the
+/// ones after it.
+#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
+pub enum StickyModel {
+    /// `outlineModel`: the symbols of the outline.
+    Outline,
+    /// `foldingProviderModel`: the foldable ranges of the syntax tree.
+    FoldingProvider,
+    /// `indentationModel`: the foldable ranges of the indentation.
+    Indentation,
+}
+
 /// `editor.foldingStrategy`: where the foldable ranges come from.
 #[derive(Debug, Clone, Copy, PartialEq, Eq)]
 pub enum FoldingStrategy {
```

`crates/editor/src/sticky.rs` (new):

```rust
//! Sticky scroll: the scopes the top of the view is in, whose first lines stay at the top. Follows
//! VS Code 1.150.0's `src/vs/editor/contrib/stickyScroll/browser/stickyScrollElement.ts`,
//! `stickyScrollModelProvider.ts`, `stickyScrollProvider.ts` and `findScrollWidgetState` in
//! `stickyScrollController.ts` (MIT, Copyright (c) Microsoft Corporation).
//!
//! The scopes come from the outline of the syntax tree, else from its foldable ranges, else from
//! the indentation, as `editor.stickyScroll.defaultModel` says. A [`StickyJob`] finds them away
//! from the main thread. While it runs after an edit, the lines that stick stay as they were, as
//! VS Code updates its widget only from a model of the text as it is.

use buffer::{Position, TextBuffer};
use syntax::{Snapshot, Symbol};

use crate::Editor;
use crate::fold_ranges::{FoldRange, FoldRegions};
use crate::folding::{fold_ranges_of, markers_of};
use crate::indent_folds::{FoldMarkers, indent_ranges};
use crate::options::StickyModel;
use crate::scroll::{Scroll, visible_lines};
use crate::view_lines::{Affinity, can_wrap};

/// `StickyRange`: from the line that sticks to the last line of its scope, from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StickyRange {
    pub start: usize,
    pub end: usize,
}

/// `StickyElement`: a scope and the scopes in it, ordered by their first line. The root has no
/// range.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StickyElement {
    pub range: Option<StickyRange>,
    pub children: Vec<StickyElement>,
}

/// Sorts by the first line, and the larger range first: `_comparator`.
fn by_range(a: &StickyRange, b: &StickyRange) -> std::cmp::Ordering {
    a.start.cmp(&b.start).then(b.end.cmp(&a.end))
}

impl StickyElement {
    /// `_stickyModelFromOutlineModel`: each symbol from the line of its name to its end. A symbol
    /// of one line is left out, and one named on the line of its parent gives way to its
    /// children.
    pub fn from_outline(symbols: &[Symbol]) -> Self {
        let mut sorted: Vec<&Symbol> = symbols.iter().collect();
        sorted.sort_by(|a, b| {
            let (a, b) = (
                StickyRange {
                    start: a.start,
                    end: a.end,
                },
                StickyRange {
                    start: b.start,
                    end: b.end,
                },
            );
            by_range(&a, &b)
        });
        let children = sorted
            .into_iter()
            .map(|symbol| from_symbol(symbol, symbol.name))
            .collect();
        Self {
            range: None,
            children,
        }
    }

    /// `_fromFoldingRegions`: each range from its first line to the line after it, where its
    /// closing bracket usually is. `ranges` nest and are ordered by their first line.
    pub fn from_folds(ranges: &[FoldRange]) -> Self {
        let regions = FoldRegions::new(ranges.to_vec());
        // The path of indexes from the root to each element, to reach its parent.
        let mut root = Self::default();
        let mut paths: Vec<Vec<usize>> = Vec::with_capacity(regions.len());
        for index in 0..regions.len() {
            let range = regions.get(index);
            let mut path = regions
                .parent(index)
                .map_or_else(Vec::new, |parent| paths[parent].clone());
            let mut parent = &mut root;
            for &step in &path {
                parent = &mut parent.children[step];
            }
            path.push(parent.children.len());
            parent.children.push(Self {
                range: Some(StickyRange {
                    start: range.start,
                    end: range.end + 1,
                }),
                children: Vec::new(),
            });
            paths.push(path);
        }
        root
    }
}

/// `_stickyModelFromOutlineElement`.
fn from_symbol(symbol: &Symbol, previous_start: usize) -> StickyElement {
    let mut children = Vec::new();
    for child in &symbol.children {
        if child.name == child.end {
            continue;
        }
        if child.name != previous_start {
            children.push(from_symbol(child, child.name));
        } else {
            for grandchild in &child.children {
                children.push(from_symbol(grandchild, child.name));
            }
        }
    }
    children.sort_by(
        |a: &StickyElement, b: &StickyElement| match (a.range, b.range) {
            (Some(a), Some(b)) => by_range(&a, &b),
            _ => std::cmp::Ordering::Equal,
        },
    );
    StickyElement {
        range: Some(StickyRange {
            start: symbol.name,
            end: symbol.end,
        }),
        children,
    }
}

/// `StickyLineCandidate`: a scope that can stick, from the line that sticks to the last line
/// before the end of its scope, and where it would be in the widget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StickyCandidate {
    pub start: usize,
    pub end: usize,
    pub top: f64,
    pub height: f64,
}

/// `StickyScrollWidgetState`: the lines that stick, the lines after their scopes, and how far
/// the last one is pushed up by the end of its scope (0 or less).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StickyLines {
    pub starts: Vec<usize>,
    pub ends: Vec<usize>,
    pub last_line_offset: f64,
}

/// VS Code's `binarySearch` in `arrays.ts`: the index of a match, or `-(insertion point) - 1`.
fn binary_search(lines: &[usize], key: usize) -> isize {
    let (mut low, mut high) = (0_isize, lines.len() as isize - 1);
    while low <= high {
        let mid = (low + high) / 2;
        match lines[mid as usize].cmp(&key) {
            std::cmp::Ordering::Less => low = mid + 1,
            std::cmp::Ordering::Greater => high = mid - 1,
            std::cmp::Ordering::Equal => return mid,
        }
    }
    -(low + 1)
}

/// `updateIndex`: the last child that starts at or before the key, or the first.
fn update_index(index: isize) -> usize {
    match index {
        -1 => 0,
        index if index < 0 => (-index - 2) as usize,
        index => index as usize,
    }
}

/// `getCandidateStickyLinesIntersectingFromStickyModel`.
fn candidates_in(
    element: &StickyElement,
    range: StickyRange,
    line_count: usize,
    line_height: f64,
    top: f64,
    last_start: Option<usize>,
    result: &mut Vec<StickyCandidate>,
) {
    if element.children.is_empty() {
        return;
    }
    let starts: Vec<usize> = element
        .children
        .iter()
        .filter_map(|child| child.range.map(|range| range.start))
        .collect();
    let lower = update_index(binary_search(&starts, range.start));
    let upper = update_index(binary_search(&starts, range.end));
    let mut last = last_start;
    for child in element.children.iter().take(upper + 1).skip(lower) {
        let Some(StickyRange { start, end }) = child.range else {
            continue;
        };
        let valid = start >= 1 && end <= line_count;
        if end > start + 1
            && range.start <= end + 1
            && start <= range.end + 1
            && Some(start) != last
            && valid
        {
            last = Some(start);
            result.push(StickyCandidate {
                start,
                end: end - 1,
                top,
                height: line_height,
            });
            candidates_in(
                child,
                range,
                line_count,
                line_height,
                top + line_height,
                Some(start),
                result,
            );
        }
    }
}

/// The sticky scroll state of an editor.
#[derive(Debug, Clone, Default)]
pub(crate) struct Sticky {
    /// The scopes, and the version of the text they were found in.
    scopes: Option<(StickyElement, u64)>,
    /// The text changed since the scopes were found.
    stale: bool,
    /// A job is running for this version of the text.
    running: Option<u64>,
    /// Goes up when the language or the settings change: the scopes of a job started before are
    /// not taken.
    generation: u64,
}

/// Finds the scopes of a snapshot of the text. Runs on any thread.
#[derive(Debug)]
pub struct StickyJob {
    buffer: TextBuffer,
    version: u64,
    syntax: Option<Snapshot>,
    model: StickyModel,
    tab_size: usize,
    markers: Option<FoldMarkers>,
    limit: usize,
    generation: u64,
}

/// The scopes a [`StickyJob`] found, for [`Editor::sticky_found`].
#[derive(Debug)]
pub struct FoundSticky {
    version: u64,
    generation: u64,
    scopes: StickyElement,
}

impl StickyJob {
    /// `StickyModelProvider.update`: the outline when it has symbols, else the ranges of the
    /// syntax tree, else those of the indentation, starting at the model the setting names.
    pub fn run(self) -> FoundSticky {
        let outline = match (&self.syntax, self.model) {
            (Some(snapshot), StickyModel::Outline) => Some(snapshot.outline(&self.buffer)),
            _ => None,
        };
        let scopes = match outline.filter(|symbols| !symbols.is_empty()) {
            Some(symbols) => StickyElement::from_outline(&symbols),
            None => {
                let syntax = self
                    .syntax
                    .as_ref()
                    .filter(|_| self.model <= StickyModel::FoldingProvider);
                let ranges = match syntax {
                    Some(snapshot) => fold_ranges_of(
                        &self.buffer,
                        Some(snapshot),
                        self.tab_size,
                        self.markers.as_ref(),
                        self.limit,
                    ),
                    None => indent_ranges(
                        &self.buffer,
                        self.tab_size,
                        false,
                        self.markers.as_ref(),
                        self.limit,
                    ),
                };
                StickyElement::from_folds(&ranges)
            }
        };
        FoundSticky {
            version: self.version,
            generation: self.generation,
            scopes,
        }
    }
}

impl Editor {
    /// Whether sticky scroll is on, and the text is small enough to color: VS Code has no sticky
    /// lines where it is `isTooLargeForTokenization`.
    fn sticky_on(&self) -> bool {
        self.options().sticky_scroll.enabled && can_wrap(self.buffer())
    }

    /// Whether the scopes need finding again and no job is running.
    pub fn sticky_stale(&self) -> bool {
        self.sticky_on() && self.sticky.stale && self.sticky.running.is_none()
    }

    /// A job that finds the scopes of the text as it is now, if they need finding and the syntax
    /// tree is up to date. Hand the result to [`Editor::sticky_found`].
    pub fn sticky_job(&mut self) -> Option<StickyJob> {
        if !self.sticky_stale() {
            return None;
        }
        let syntax = match &self.syntax {
            Some(syntax) => Some(syntax.snapshot()?),
            None => None,
        };
        let version = self.version();
        self.sticky.running = Some(version);
        Some(StickyJob {
            buffer: self.buffer().clone(),
            version,
            syntax,
            model: self.options().sticky_scroll.default_model,
            tab_size: self.tab_size(),
            markers: markers_of(self.language()),
            limit: self.options().folding_maximum_regions,
            generation: self.sticky.generation,
        })
    }

    /// Finds the scopes now, on this thread: for tests.
    pub fn refresh_sticky(&mut self) {
        if let Some(job) = self.sticky_job() {
            let found = job.run();
            self.sticky_found(found);
        }
    }

    /// Takes the scopes of a finished [`StickyJob`]. When the text changed meanwhile, they are
    /// still taken, and found again.
    pub fn sticky_found(&mut self, found: FoundSticky) {
        if found.generation != self.sticky.generation {
            return;
        }
        self.sticky.running = None;
        if found.version == self.version() {
            self.sticky.stale = false;
        }
        self.sticky.scopes = Some((found.scopes, found.version));
    }

    /// Uses these scopes for the text as it is now, as a job would have found them.
    pub fn set_sticky_scopes(&mut self, scopes: StickyElement) {
        self.sticky.scopes = Some((scopes, self.version()));
        self.sticky.stale = false;
        self.sticky.running = None;
    }

    /// The text changed: the scopes are found again.
    pub(crate) fn sticky_text_changed(&mut self) {
        self.sticky.stale = true;
    }

    /// The language or the settings changed: there are no scopes until they are found again.
    pub(crate) fn sticky_reset(&mut self) {
        self.sticky = Sticky {
            stale: true,
            generation: self.sticky.generation + 1,
            ..Sticky::default()
        };
    }

    /// `getCandidateStickyLinesIntersecting`: the scopes that can stick while lines `start` to
    /// `end` are in view, outer ones first, without those folding hides.
    pub fn sticky_candidates(
        &self,
        start: usize,
        end: usize,
        line_height: f64,
    ) -> Vec<StickyCandidate> {
        let Some((scopes, _)) = self.sticky.scopes.as_ref().filter(|_| self.sticky_on()) else {
            return Vec::new();
        };
        let mut result = Vec::new();
        let range = StickyRange { start, end };
        let line_count = self.buffer().line_count();
        candidates_in(
            scopes,
            range,
            line_count,
            line_height,
            0.0,
            None,
            &mut result,
        );
        // `filterHiddenRanges`.
        let hidden = self.view.hidden_ranges();
        result.retain(|candidate| {
            !hidden
                .iter()
                .any(|&(first, last)| candidate.start >= first && candidate.end <= last + 1)
        });
        result
    }

    /// The top of a line's first row in the content, and the bottom of its last: a hidden line
    /// counts as the end of the line above it, as in `getTopForLineNumber` and
    /// `getBottomForLineNumber`.
    fn line_top(&self, line: usize, line_height: f64) -> f64 {
        let row = self.to_view(Position::new(line, 1), Affinity::Right).row;
        (row - 1) as f64 * line_height
    }

    fn line_bottom(&self, line: usize, line_height: f64) -> f64 {
        let end = Position::new(line, self.buffer().line_max_column(line));
        let row = self.to_view(end, Affinity::Left).row;
        row as f64 * line_height
    }

    /// `findScrollWidgetState`: the lines that stick at this scroll position. `None` while the
    /// scopes are being found again after an edit: what sticks stays as it is until then.
    pub fn sticky_lines(&self, scroll: &Scroll, line_height: f64) -> Option<StickyLines> {
        let mut lines = StickyLines::default();
        let current = match &self.sticky.scopes {
            Some((_, version)) => *version == self.version(),
            None => true,
        };
        if !self.sticky_on() || self.sticky.scopes.is_none() {
            return Some(lines);
        }
        if !current {
            return None;
        }
        let view_height = scroll.size().view_height;
        // At most a quarter of the view: `_onDidResize`.
        let quarter = (view_height / line_height * 0.25).round() as usize;
        let max = quarter.min(self.options().sticky_scroll.max_line_count);
        let rows = visible_lines(scroll, line_height, self.view_row_count());
        if rows.is_empty() {
            return Some(lines);
        }
        // `getCompletelyVisibleViewRange`.
        let (mut first, mut last) = (rows.start, rows.end - 1);
        if first < last && ((first - 1) as f64 * line_height) < scroll.top() {
            first += 1;
        }
        if first < last && last as f64 * line_height > scroll.top() + view_height {
            last -= 1;
        }
        let (first, last) = (self.view_row(first).line, self.view_row(last).line);
        let top = scroll.top();
        for candidate in self.sticky_candidates(first, last, line_height) {
            let element_bottom = candidate.top + candidate.height;
            let start_top = self.line_top(candidate.start, line_height) - top;
            let end_bottom = self.line_bottom(candidate.end, line_height) - top;
            if candidate.top > start_top && candidate.top <= end_bottom {
                lines.starts.push(candidate.start);
                lines.ends.push(candidate.end + 1);
                if element_bottom > end_bottom {
                    lines.last_line_offset = end_bottom - element_bottom;
                }
            }
            if lines.starts.len() == max {
                break;
            }
        }
        Some(lines)
    }
}
```

`crates/editor/src/folding.rs`:

```diff
diff --git a/crates/editor/src/folding.rs b/crates/editor/src/folding.rs
index c00afb5..966ff7f 100644
--- a/crates/editor/src/folding.rs
+++ b/crates/editor/src/folding.rs
@@ -49,40 +49,19 @@ pub struct FoundFolds {
 }
 
 /// The markers of a language's regions. Text without a language has none.
-fn markers_of(language: Option<Language>) -> Option<FoldMarkers> {
+pub(crate) fn markers_of(language: Option<Language>) -> Option<FoldMarkers> {
     language.map(|_| FoldMarkers::slash_region())
 }
 
 impl FoldJob {
     pub fn run(self) -> FoundFolds {
-        let ranges = match &self.syntax {
-            Some(snapshot) => {
-                let mut raw: Vec<RawFold> = snapshot
-                    .folds(&self.buffer)
-                    .into_iter()
-                    .map(|fold| RawFold {
-                        start: fold.start,
-                        end: fold.end,
-                        kind: fold.kind.map(|kind| match kind {
-                            syntax::FoldKind::Comment => FoldKind::COMMENT,
-                            syntax::FoldKind::Imports => FoldKind::IMPORTS,
-                        }),
-                    })
-                    .collect();
-                // Regions between markers, as the language servers give them.
-                if let Some(markers) = &self.markers {
-                    raw.extend(region_ranges(&self.buffer, markers));
-                }
-                sanitize_ranges(&mut raw, self.limit)
-            }
-            None => indent_ranges(
-                &self.buffer,
-                self.tab_size,
-                false,
-                self.markers.as_ref(),
-                self.limit,
-            ),
-        };
+        let ranges = fold_ranges_of(
+            &self.buffer,
+            self.syntax.as_ref(),
+            self.tab_size,
+            self.markers.as_ref(),
+            self.limit,
+        );
         FoundFolds {
             version: self.version,
             generation: self.generation,
@@ -91,6 +70,39 @@ impl FoldJob {
     }
 }
 
+/// The foldable ranges of a text: from its syntax tree, or from its indentation without one. At
+/// most `limit`, the deepest left out first.
+pub(crate) fn fold_ranges_of(
+    buffer: &TextBuffer,
+    syntax: Option<&Snapshot>,
+    tab_size: usize,
+    markers: Option<&FoldMarkers>,
+    limit: usize,
+) -> Vec<FoldRange> {
+    match syntax {
+        Some(snapshot) => {
+            let mut raw: Vec<RawFold> = snapshot
+                .folds(buffer)
+                .into_iter()
+                .map(|fold| RawFold {
+                    start: fold.start,
+                    end: fold.end,
+                    kind: fold.kind.map(|kind| match kind {
+                        syntax::FoldKind::Comment => FoldKind::COMMENT,
+                        syntax::FoldKind::Imports => FoldKind::IMPORTS,
+                    }),
+                })
+                .collect();
+            // Regions between markers, as the language servers give them.
+            if let Some(markers) = markers {
+                raw.extend(region_ranges(buffer, markers));
+            }
+            sanitize_ranges(&mut raw, limit)
+        }
+        None => indent_ranges(buffer, tab_size, false, markers, limit),
+    }
+}
+
 /// From each start marker to its end marker, nested.
 fn region_ranges(buffer: &TextBuffer, markers: &FoldMarkers) -> Vec<RawFold> {
     let mut open = Vec::new();
```

`crates/editor/src/editor.rs`:

```diff
diff --git a/crates/editor/src/editor.rs b/crates/editor/src/editor.rs
index 63b7928..c1621a4 100644
--- a/crates/editor/src/editor.rs
+++ b/crates/editor/src/editor.rs
@@ -15,6 +15,7 @@ use crate::folding::Folding;
 use crate::guess::guess_indentation;
 use crate::multi_cursor::Occurrences;
 use crate::options::{WordWrap, WrappingStrategy};
+use crate::sticky::Sticky;
 use crate::view_lines::{Affinity, ViewLines, ViewPosition, ViewRow};
 use crate::wrap::{CharWidths, WrapOptions};
 
@@ -57,6 +58,8 @@ pub struct Editor {
     pub(crate) folding: Folding,
     /// The bracket pairs, from the syntax tree.
     pub(crate) brackets: BracketState,
+    /// The scopes whose first lines stick at the top.
+    pub(crate) sticky: Sticky,
 }
 
 impl Editor {
@@ -81,12 +84,14 @@ impl Editor {
             syntax: None,
             folding: Folding::default(),
             brackets: BracketState::default(),
+            sticky: Sticky::default(),
         }
         .with_folding()
     }
 
     fn with_folding(mut self) -> Self {
         self.folding_options_changed();
+        self.sticky_reset();
         self
     }
 
@@ -129,6 +134,15 @@ impl Editor {
             )
         };
         let refold = folding(&options) != folding(&self.settings);
+        let sticky = |options: &EditorOptions| {
+            let sticky = options.sticky_scroll;
+            (
+                sticky.enabled,
+                sticky.default_model,
+                options.folding_maximum_regions,
+            )
+        };
+        let restick = sticky(&options) != sticky(&self.settings);
         if options.find.loop_search != self.settings.find.loop_search {
             // As the find widget follows `editor.find.loop`.
             self.find.loop_search = options.find.loop_search;
@@ -137,7 +151,12 @@ impl Editor {
         if refold {
             self.folding_options_changed();
         }
+        if restick {
+            self.sticky_reset();
+        }
         if self.options.tab_size != tab_size {
+            // The indentation's scopes are measured in tabs.
+            self.sticky_text_changed();
             // The guides measure indentation in tabs.
             self.brackets_indentation_changed();
         }
```

`crates/editor/src/edit.rs`:

```diff
diff --git a/crates/editor/src/edit.rs b/crates/editor/src/edit.rs
index 305b0fd..1337027 100644
--- a/crates/editor/src/edit.rs
+++ b/crates/editor/src/edit.rs
@@ -192,6 +192,7 @@ impl Editor {
             self.set_cursors_after_edit(after);
             self.view.text_changed(self.model.buffer(), &pushed.edits);
             self.folds_text_changed(&old, &pushed.edits);
+            self.sticky_text_changed();
             self.syntax_edited(&pushed.edits);
             self.find_text_changed(&old, &pushed.edits);
             self.reveal_folded_cursors();
@@ -274,10 +275,12 @@ impl Editor {
             // The step's edits may count other line endings than the text has now.
             self.view.rebuild(self.model.buffer());
             self.folds_reset();
+            self.sticky_text_changed();
             self.syntax_reset();
         } else {
             self.view.text_changed(self.model.buffer(), &outcome.edits);
             self.folds_text_changed(old, &outcome.edits);
+            self.sticky_text_changed();
             self.syntax_edited(&outcome.edits);
             self.find_text_changed(old, &outcome.edits);
         }
```

`crates/editor/src/highlighting.rs`:

```diff
diff --git a/crates/editor/src/highlighting.rs b/crates/editor/src/highlighting.rs
index b7b8619..0a93a86 100644
--- a/crates/editor/src/highlighting.rs
+++ b/crates/editor/src/highlighting.rs
@@ -17,6 +17,7 @@ impl Editor {
         self.brackets_reset();
         // The ranges come from the tree now, or from the indentation.
         self.folding_options_changed();
+        self.sticky_reset();
     }
 
     /// The language the text is colored as.
```

`crates/editor/src/lib.rs`:

```diff
diff --git a/crates/editor/src/lib.rs b/crates/editor/src/lib.rs
index 3ab9455..990a6e4 100644
--- a/crates/editor/src/lib.rs
+++ b/crates/editor/src/lib.rs
@@ -29,6 +29,7 @@ mod replace;
 mod scroll;
 mod scrollbar;
 mod search;
+mod sticky;
 mod typing;
 mod view_lines;
 mod words;
@@ -58,7 +59,7 @@ pub use motion::Motion;
 pub use options::{
     AutoFindInSelection, EditorOptions, FindOptions, FoldingStrategy, FontOptions,
     HighlightActiveIndentation, LineNumbers, MatchBrackets, SeedSearchString, ShowFoldingControls,
-    WordWrap, WrappingStrategy,
+    StickyModel, StickyScrollOptions, WordWrap, WrappingStrategy,
 };
 pub use replace::{ReplacePattern, ReplacePiece, with_case_preserved};
 pub use scroll::{
@@ -69,6 +70,9 @@ pub use search::{
     FindMatch, SearchData, SearchParams, escape_regex, find_matches, find_next_match,
     find_previous_match, is_multiline_regex_source, is_valid_match,
 };
+pub use sticky::{
+    FoundSticky, StickyCandidate, StickyElement, StickyJob, StickyLines, StickyRange,
+};
 pub use view_lines::{Affinity, ViewPosition, ViewRow};
 pub use words::WordStop;
 pub use wrap::{
```

`crates/settings/src/values.rs`:

```diff
diff --git a/crates/settings/src/values.rs b/crates/settings/src/values.rs
index 27e6421..f27134b 100644
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -5,8 +5,8 @@
 use buffer::Eol;
 use editor::{
     AutoFindInSelection, BracketGuides, EditorOptions, FoldingStrategy, HighlightActiveIndentation,
-    LineNumbers, MatchBrackets, SeedSearchString, ShowFoldingControls, WordWrap, WrappingIndent,
-    WrappingStrategy,
+    LineNumbers, MatchBrackets, SeedSearchString, ShowFoldingControls, StickyModel, WordWrap,
+    WrappingIndent, WrappingStrategy,
 };
 use serde_json::{Map, Value};
 
@@ -103,9 +103,9 @@ impl Settings {
     }
 
     fn set(&mut self, name: &str, value: &Value) {
-        if let ("editor.find", Value::Object(object)) = (name, value) {
+        if let ("editor.find" | "editor.stickyScroll", Value::Object(object)) = (name, value) {
             for (key, value) in object {
-                self.set(&format!("editor.find.{key}"), value);
+                self.set(&format!("{name}.{key}"), value);
             }
             return;
         }
@@ -333,6 +333,24 @@ impl Settings {
             "editor.guides.highlightActiveBracketPair" => {
                 set(&mut editor.highlight_active_bracket_pair, flag(value));
             }
+            "editor.stickyScroll.enabled" => set(&mut editor.sticky_scroll.enabled, flag(value)),
+            // `clampedInt`: whole lines, from 1 to 20.
+            "editor.stickyScroll.maxLineCount" => set(
+                &mut editor.sticky_scroll.max_line_count,
+                number(value).map(|lines| lines.trunc().clamp(1.0, 20.0) as usize),
+            ),
+            "editor.stickyScroll.defaultModel" => {
+                let model = match value.as_str() {
+                    Some("outlineModel") => Some(StickyModel::Outline),
+                    Some("foldingProviderModel") => Some(StickyModel::FoldingProvider),
+                    Some("indentationModel") => Some(StickyModel::Indentation),
+                    _ => None,
+                };
+                set(&mut editor.sticky_scroll.default_model, model);
+            }
+            "editor.stickyScroll.scrollWithEditor" => {
+                set(&mut editor.sticky_scroll.scroll_with_editor, flag(value));
+            }
             _ => {}
         }
     }
@@ -399,7 +417,7 @@ fn ligatures(value: &Value) -> Option<bool> {
 
 #[cfg(test)]
 mod tests {
-    use editor::{FindOptions, FontOptions};
+    use editor::{FindOptions, FontOptions, StickyScrollOptions};
 
     use super::*;
 
@@ -451,6 +469,10 @@ mod tests {
             "editor.guides.bracketPairs": "active",
             "editor.guides.bracketPairsHorizontal": false,
             "editor.guides.highlightActiveBracketPair": false,
+            "editor.stickyScroll.enabled": false,
+            "editor.stickyScroll.maxLineCount": 7,
+            "editor.stickyScroll.defaultModel": "indentationModel",
+            "editor.stickyScroll.scrollWithEditor": false,
             "files.eol": "\n",
             "files.autoSave": "afterDelay",
             "files.autoSaveDelay": 500,
@@ -508,6 +530,12 @@ mod tests {
                 bracket_pair_guides: BracketGuides::Active,
                 bracket_pair_guides_horizontal: BracketGuides::Off,
                 highlight_active_bracket_pair: false,
+                sticky_scroll: StickyScrollOptions {
+                    enabled: false,
+                    max_line_count: 7,
+                    default_model: StickyModel::Indentation,
+                    scroll_with_editor: false,
+                },
             },
             eol: Eol::Lf,
             files: FileOptions {
@@ -571,6 +599,33 @@ mod tests {
         assert_eq!(find.auto_find_in_selection, AutoFindInSelection::Always);
     }
 
+    /// As one object too; the number of lines is whole, from 1 to 20.
+    #[test]
+    fn sticky_scroll_settings_can_be_one_object() {
+        let sticky = |text: &str| Settings::parse(text).unwrap().editor.sticky_scroll;
+        let text = r#"{
+            "editor.stickyScroll": { "maxLineCount": 3.7, "defaultModel": "foldingProviderModel" }
+        }"#;
+        assert_eq!(
+            sticky(text),
+            StickyScrollOptions {
+                max_line_count: 3,
+                default_model: StickyModel::FoldingProvider,
+                ..StickyScrollOptions::default()
+            }
+        );
+        assert_eq!(
+            sticky(r#"{ "editor.stickyScroll.maxLineCount": 50 }"#).max_line_count,
+            20
+        );
+        assert_eq!(
+            sticky(r#"{ "editor.stickyScroll.maxLineCount": 0 }"#).max_line_count,
+            1
+        );
+        let text = r#"{ "editor.stickyScroll.defaultModel": "symbols" }"#;
+        assert_eq!(sticky(text).default_model, StickyModel::Outline);
+    }
+
     #[test]
     fn auto_save_and_hot_exit_take_vs_codes_values() {
         let files = |text: &str| Settings::parse(text).unwrap().files;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p editor -p settings`
Expect: all pass, among them the 8 tests of `sticky_scroll` and `sticky_scroll_settings_can_be_one_object`.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/editor crates/settings
git commit -m "feat(editor): find the lines that stick at the top, as VS Code's sticky scroll does"
```

---

### Task 3: The sticky lines in the view

**Files:**
- Create: `crates/ui/src/editor_sticky.rs`
- Modify: `crates/theme/src/defaults.rs`, `crates/ui/src/colors.rs`, `crates/ui/src/editor_view.rs`, `crates/ui/src/lib.rs`
- Test: `crates/ui/src/editor_view.rs` (P07's reveal test), and the tests inside `editor_sticky.rs`

**Interfaces:**
- Consumes: Task 2's `Editor::sticky_stale`, `sticky_job`, `sticky_found`, `sticky_lines`, `StickyLines`, `StickyScrollOptions`; from P16, `fold_range_at`, `toggle_folds_at`, `Chevron`, `paint_chevron`, `shows_expanded`, `FOLD_DELAY`; from P17, `bracket_colors`; `shape_row`.
- Produces, in `ui`:
  - `colors.rs`: `EDITOR_STICKY_BACKGROUND`, `EDITOR_STICKY_GUTTER_BACKGROUND`, `EDITOR_STICKY_HOVER`, `EDITOR_STICKY_SHADOW`; `Colors` fields `sticky_bg`, `sticky_gutter_bg`, `sticky_hover`, `sticky_border`, `sticky_shadow`
  - `editor_sticky`: `STICKY_DELAY`, `StickyState` (`shown`, `show_end`, `press`, `task`, `frame`), `StickyFrame` with `target_at(Point<Pixels>, &Window) -> Option<StickyTarget>`, `StickyTarget { index, part: StickyPart }`, `enum StickyPart { Chevron, Number, Text }`, `Gutter`, `paint_sticky`; `EditorView::find_sticky`, `prepaint_sticky`, `click_sticky`, `show_sticky_end`, `sticky_modifiers`
  - `EditorView` fields `sticky: StickyState`, `pub(crate) focus`, `pub(crate) keep_top`; `editor_view::shape` is `pub(crate)`

- [ ] **Step 1: Write the failing test**

With sticky scroll on, a cursor revealed at the bottom keeps 4 lines and one more below it.

`crates/ui/src/editor_view.rs`, the test of P07 that reveals the cursor:

```diff
diff --git a/crates/ui/src/editor_view.rs b/crates/ui/src/editor_view.rs
index 4cbcf59..e0c90ec 100644
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -1548,12 +1640,13 @@ pub mod tests {
     fn moving_the_cursor_scrolls_it_into_view(cx: &mut TestAppContext) {
         let (view, cx) = open(&ten_thousand_lines(), cx);
         cx.simulate_keystrokes("pagedown");
-        // 25 whole lines in view, so line 24, with the line below it.
-        assert_eq!(scroll(&view, cx).top(), 0.0);
+        // 25 whole lines in view, so line 24, with the 4 lines below it that sticky scroll's 5
+        // lines above it come with, and one more.
+        assert_eq!(scroll(&view, cx).top(), 29.0 * 19.0 - 477.0);
         cx.simulate_keystrokes("down");
-        assert_eq!(scroll(&view, cx).top(), 26.0 * 19.0 - 477.0);
+        assert_eq!(scroll(&view, cx).top(), 30.0 * 19.0 - 477.0);
         cx.simulate_keystrokes("ctrl-end");
-        assert_eq!(scroll(&view, cx).top(), 10_001.0 * 19.0 - 477.0);
+        assert_eq!(scroll(&view, cx).top(), 10_005.0 * 19.0 - 477.0);
         cx.simulate_keystrokes("ctrl-home");
         assert_eq!(scroll(&view, cx).top(), 0.0);
         // All text is selected, and nothing scrolls.
```

- [ ] **Step 2: Run it, confirm it fails**

Run: `cargo test -p ui --lib moving_the_cursor_scrolls_it_into_view`
Expect: FAIL, `left: 0.0`, `right: 74.0`.

- [ ] **Step 3: Implement**

The theme defaults are VS Code's from `editorColors.ts` and `miscColors.ts`. `editor_sticky.rs` carries tests of its own: what sticks and when, a click, Shift+click, Shift over a line, the chevron, the cursor clear of the sticky lines, and the line numbers. Its hitboxes go in after the text's, so the text under the widget gets no clicks, and before the scrollbars'. The widget's hitbox blocks the mouse but not the wheel (`BlockMouseExceptScroll`). Shift is read from the editor's element (`on_modifiers_changed`), which is on the focus path; a window listener painted from the canvas gets no such events.

`crates/theme/src/defaults.rs`:

```diff
diff --git a/crates/theme/src/defaults.rs b/crates/theme/src/defaults.rs
index 16f6b73..e0dea1c 100644
--- a/crates/theme/src/defaults.rs
+++ b/crates/theme/src/defaults.rs
@@ -512,6 +512,28 @@ const DEFAULTS: &[(&str, [Fallback; 4])] = &[
         "editorBracketPairGuide.activeBackground6",
         [Hex(0x00000000); 4],
     ),
+    // Sticky scroll: `editorColors.ts` and `miscColors.ts`.
+    (
+        "scrollbar.shadow",
+        [Hex(0x000000ff), Hex(0xddddddff), Unset, Unset],
+    ),
+    (
+        "editorStickyScroll.background",
+        [Ref("editor.background"); 4],
+    ),
+    (
+        "editorStickyScrollGutter.background",
+        [Ref("editor.background"); 4],
+    ),
+    (
+        "editorStickyScrollHover.background",
+        [Hex(0x2a2d2eff), Hex(0xf0f0f0ff), Unset, Hex(0x0f4a851a)],
+    ),
+    (
+        "editorStickyScroll.border",
+        [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
+    ),
+    ("editorStickyScroll.shadow", [Ref("scrollbar.shadow"); 4]),
 ];
 
 /// The default of a color, `None` when it has none or is not known.
```

`crates/ui/src/colors.rs`:

```diff
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index f80413e..d1fcc10 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -164,6 +164,15 @@ pub const EDITOR_BRACKETS: [u32; 3] = [SYNTAX_TYPE, SYNTAX_CONSTANT, SYNTAX_FUNC
 /// A closing bracket that closes nothing, and the opening bracket of a pair without one: the
 /// palette's red at 80 %, as VS Code's.
 pub const EDITOR_BRACKET_UNEXPECTED: u32 = SYNTAX_INVALID << 8 | 0xcc;
+/// Behind the lines that stick at the top, and behind their numbers: the editor's own, as VS
+/// Code's default.
+pub const EDITOR_STICKY_BACKGROUND: u32 = EDITOR_BG;
+pub const EDITOR_STICKY_GUTTER_BACKGROUND: u32 = EDITOR_BG;
+/// Behind the sticky line under the mouse.
+pub const EDITOR_STICKY_HOVER: u32 = SURFACE_HOVER;
+/// The shadow below the sticky lines: the palette's darkest, as VS Code's dark default is black.
+/// No border, as in VS Code's dark and light themes.
+pub const EDITOR_STICKY_SHADOW: u32 = SURFACE_BASE;
 
 // ── Syntax highlighting (Graphite) ───────
 
@@ -421,6 +430,13 @@ pub struct Colors {
     /// is set.
     pub bracket_guides: [u32; 6],
     pub bracket_guides_active: [u32; 6],
+    /// The lines that stick at the top: behind them, behind their numbers, behind the one under
+    /// the mouse, the line below them and the shadow below that. A border of 0 is none.
+    pub sticky_bg: u32,
+    pub sticky_gutter_bg: u32,
+    pub sticky_hover: u32,
+    pub sticky_border: u32,
+    pub sticky_shadow: u32,
 
     /// The find widget.
     pub widget_bg: u32,
@@ -491,6 +507,11 @@ impl Colors {
             bracket_match_border: opaque(EDITOR_BRACKET_MATCH_BORDER),
             bracket_guides: guides(palette_brackets(), [0; 6], 0.3),
             bracket_guides_active: guides(palette_brackets(), [0; 6], 1.0),
+            sticky_bg: opaque(EDITOR_STICKY_BACKGROUND),
+            sticky_gutter_bg: opaque(EDITOR_STICKY_GUTTER_BACKGROUND),
+            sticky_hover: opaque(EDITOR_STICKY_HOVER),
+            sticky_border: 0,
+            sticky_shadow: opaque(EDITOR_STICKY_SHADOW),
             widget_bg: opaque(POPOVER_BG),
             widget_fg: opaque(TEXT_PRIMARY),
             widget_border: opaque(BORDER_DEFAULT),
@@ -587,6 +608,11 @@ impl Colors {
                 six("editorBracketPairGuide.activeBackground"),
                 1.0,
             ),
+            sticky_bg: color("editorStickyScroll.background"),
+            sticky_gutter_bg: color("editorStickyScrollGutter.background"),
+            sticky_hover: color("editorStickyScrollHover.background"),
+            sticky_border: color("editorStickyScroll.border"),
+            sticky_shadow: color("editorStickyScroll.shadow"),
             widget_bg: color("editorWidget.background"),
             widget_fg: color("editorWidget.foreground"),
             widget_border: color("editorWidget.border"),
```

`crates/ui/src/editor_sticky.rs` (new):

```rust
//! Sticky scroll in the view: the first lines of the scopes the top of the view is in stay at the
//! top, with their numbers and folding controls. A click goes to the line, Shift shows where its
//! scope ends, and the scopes are found again on a background thread a moment after the text
//! changes. Follows VS Code 1.150.0's
//! `src/vs/editor/contrib/stickyScroll/browser/{stickyScrollController.ts,stickyScrollWidget.ts,
//! stickyScroll.css}` (MIT, Copyright (c) Microsoft Corporation).

use std::rc::Rc;
use std::time::Duration;

use buffer::{Position, Selection};
use editor::{Affinity, LineNumbers, ShowFoldingControls, StickyLines, display_offset_from};
use gpui::{
    App, AppContext, Bounds, BoxShadow, ContentMask, Context, Corners, CursorStyle, Hitbox,
    HitboxBehavior, Modifiers, Pixels, Point, ShapedLine, Task, TextAlign, Window, fill, point, px,
    rgba, size,
};

use crate::active_theme::Theme;
use crate::colors::Colors;
use crate::editor_folding::{Chevron, paint_chevron, shows_expanded};
use crate::editor_view::{EditorView, Reveal, VERTICAL_SCROLLBAR_WIDTH, shape};

/// How long the text must stay the same before its scopes are found again: VS Code updates 50 ms
/// after a change, and its model provider waits 300 ms more.
pub const STICKY_DELAY: Duration = Duration::from_millis(350);

/// What sticks, between frames.
#[derive(Default)]
pub struct StickyState {
    /// The lines that stick, as found last: while the scopes of an edited text are found again,
    /// these stay.
    pub shown: StickyLines,
    /// `showEndForLine`: the sticky line that shows the end of its scope, while Shift is down
    /// over it.
    pub show_end: Option<usize>,
    /// The scroll position of the last frame: when it moves, the ends show no more.
    top: f64,
    /// The part of a sticky line the mouse went down on.
    pub press: Option<StickyTarget>,
    /// Finding the scopes again, after a moment, in the background.
    pub task: Option<Task<()>>,
    /// The sticky lines as last drawn, for the keys.
    pub frame: Option<Rc<StickyFrame>>,
}

/// A part of a sticky line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickyPart {
    Chevron,
    Number,
    Text,
}

/// A part of the sticky line at an index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StickyTarget {
    pub index: usize,
    pub part: StickyPart,
}

/// A sticky line as drawn.
pub struct StickyRow {
    pub line: usize,
    /// Its number and folding control.
    pub gutter: Bounds<Pixels>,
    /// Its text, from the edge of the gutter: hovered, it has another background.
    pub text: Hitbox,
    pub number: Option<(Point<Pixels>, ShapedLine)>,
    pub shaped: Option<(Point<Pixels>, ShapedLine)>,
    /// The chevron, and where clicks go to it.
    pub chevron: Option<(Chevron, Bounds<Pixels>)>,
    /// Where each token of the text starts, and its column: a click goes to the start of the
    /// token, as the `span` it is on in VS Code.
    pub tokens: Vec<(Pixels, usize)>,
    /// The right edge of the text.
    pub end: Pixels,
}

/// The sticky lines of one frame.
pub struct StickyFrame {
    pub bounds: Bounds<Pixels>,
    pub line_height: Pixels,
    pub numbers_width: Pixels,
    /// Blocks the mouse from the text below, but not the wheel.
    pub hitbox: Hitbox,
    /// The numbers and decorations: the chevrons show while the mouse is over them.
    pub gutter: Hitbox,
    pub controls: ShowFoldingControls,
    pub rows: Vec<StickyRow>,
}

/// Where the gutter of the editor puts its parts.
pub struct Gutter {
    pub numbers_left: Pixels,
    pub numbers_width: Pixels,
    pub chevron_x: Pixels,
    pub chevron_size: Pixels,
    pub controls: ShowFoldingControls,
}

/// `RenderedStickyLine`: the number of a sticky line. Unlike the gutter's, the cursor's line and
/// the last line show no number of their own with `interval`.
fn sticky_number(numbers: LineNumbers, line: usize, cursor: usize) -> Option<usize> {
    match numbers {
        LineNumbers::On => Some(line),
        LineNumbers::Interval if line.is_multiple_of(10) => Some(line),
        LineNumbers::Relative => Some(line.abs_diff(cursor)),
        LineNumbers::Interval | LineNumbers::Off => None,
    }
}

impl StickyFrame {
    /// The part of a sticky line at a point: the lines drawn last lie on top.
    pub fn target_at(&self, pointer: Point<Pixels>, window: &Window) -> Option<StickyTarget> {
        if !self.hitbox.is_hovered(window) {
            return None;
        }
        self.rows.iter().enumerate().rev().find_map(|(index, row)| {
            let part = if row
                .chevron
                .is_some_and(|(_, bounds)| bounds.contains(&pointer))
            {
                StickyPart::Chevron
            } else if row.text.bounds.contains(&pointer) {
                StickyPart::Text
            } else if row.gutter.contains(&pointer) {
                StickyPart::Number
            } else {
                return None;
            };
            Some(StickyTarget { index, part })
        })
    }

    /// `getEditorPositionFromNode`: the column of the token at `x`, or 1 after the text.
    fn column_at(&self, index: usize, x: Pixels) -> usize {
        let row = &self.rows[index];
        if x >= row.end {
            return 1;
        }
        row.tokens
            .iter()
            .rev()
            .find(|(left, _)| *left <= x)
            .map_or(1, |&(_, column)| column)
    }
}

impl EditorView {
    /// Finds the scopes again on a background thread, a moment after the last change, when they
    /// need it and the syntax tree is up to date.
    pub(crate) fn find_sticky(&mut self, cx: &mut Context<Self>) {
        if self.sticky.task.is_some() || !self.editor.sticky_stale() {
            return;
        }
        self.sticky.task = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(STICKY_DELAY).await;
            let Ok(Some(job)) = view.update(cx, |view, _| view.editor.sticky_job()) else {
                // The editor is gone, or the tree is not there yet: drawing asks again later.
                let _ = view.update(cx, |view, _| view.sticky.task = None);
                return;
            };
            let found = cx.background_spawn(async move { job.run() }).await;
            let _ = view.update(cx, |view, cx| {
                view.editor.sticky_found(found);
                view.sticky.task = None;
                // `onDidChangeStickyScroll`.
                view.sticky.show_end = None;
                cx.notify();
            });
        }));
    }

    /// The sticky lines to draw over the top of the text, if any stick. `bounds` is the editor,
    /// `content` its text.
    pub(crate) fn prepaint_sticky(
        &mut self,
        bounds: Bounds<Pixels>,
        content: Bounds<Pixels>,
        gutter: &Gutter,
        theme: &Theme,
        window: &mut Window,
    ) -> Option<StickyFrame> {
        let font = self.font.clone()?;
        let line_height = f64::from(font.line_height);
        if let Some(lines) = self.editor.sticky_lines(&self.scroll, line_height) {
            self.sticky.shown = lines;
        }
        if self.scroll.top() != self.sticky.top {
            self.sticky.top = self.scroll.top();
            self.sticky.show_end = None;
        }
        let shown = &self.sticky.shown;
        let mut lines = shown.starts.clone();
        if let Some(index) = self.sticky.show_end.filter(|&index| index < lines.len()) {
            lines[index] = shown.ends[index];
        }
        // `_findRenderingData`: lines past the end of an edited text are not drawn.
        let line_count = self.editor.buffer().line_count();
        if let Some(past) = lines.iter().position(|&line| line > line_count) {
            lines.truncate(past);
        }
        let offset = if lines.len() == shown.starts.len() {
            shown.last_line_offset
        } else {
            0.0
        };
        let height = lines.len() as f64 * line_height + offset;
        if lines.is_empty() || height <= 0.0 {
            return None;
        }
        let colors = theme.colors;
        let options = self.editor.options();
        let right = content.right() - px(VERTICAL_SCROLLBAR_WIDTH as f32);
        let widget = Bounds::from_corners(
            bounds.origin,
            point(right, bounds.top() + px(height as f32)),
        );
        let hitbox = window.insert_hitbox(widget, HitboxBehavior::BlockMouseExceptScroll);
        let gutter_bounds =
            Bounds::from_corners(widget.origin, point(content.left(), widget.bottom()));
        let gutter_hitbox = window.insert_hitbox(gutter_bounds, HitboxBehavior::Normal);
        let text_left = if options.sticky_scroll.scroll_with_editor {
            content.left() - px(self.scroll.left() as f32)
        } else {
            content.left()
        };
        let (numbers, tab_size) = (options.line_numbers, options.tab_size);
        let cursor = self.editor.primary().head.line;
        let mut rows = Vec::new();
        for (index, &line) in lines.iter().enumerate() {
            let fold = self
                .editor
                .fold_range_at(line)
                .filter(|_| gutter.controls != ShowFoldingControls::Never);
            let mut top = index as f64 * line_height;
            if index == lines.len() - 1 {
                top += offset
                    + if fold.is_some_and(|fold| fold.collapsed) {
                        1.0
                    } else {
                        0.0
                    };
            }
            let y = bounds.top() + px(top as f32);
            let row_height = px(font.line_height);
            let gutter_row = Bounds::new(
                point(bounds.left(), y),
                size(content.left() - bounds.left(), row_height),
            );
            let text = window.insert_hitbox(
                Bounds::from_corners(point(content.left(), y), point(right, y + row_height)),
                HitboxBehavior::Normal,
            );
            let number = sticky_number(numbers, line, cursor).map(|number| {
                let shaped = shape(number.to_string(), &font, colors.line_number, window);
                (
                    window.pixel_snap_point(point(gutter.numbers_left, y)),
                    shaped,
                )
            });
            let chevron = fold.map(|fold| {
                let center = point(gutter.chevron_x, y + row_height / 2.0);
                let hit_width = gutter.chevron_size * 0.625;
                let hit = Bounds::new(
                    point(center.x - hit_width / 2.0, y),
                    size(hit_width, row_height),
                );
                let chevron = Chevron {
                    center,
                    size: gutter.chevron_size,
                    collapsed: fold.collapsed,
                };
                (chevron, hit)
            });
            // The first row of the line, as `getViewLineRenderingData` gives it.
            let view_row = self.editor.view_row(
                self.editor
                    .to_view(Position::new(line, 1), Affinity::Right)
                    .row,
            );
            let spans = self.editor.shown_syntax_highlights(line..line + 1);
            let brackets = self.bracket_colors(line..line + 1, &colors);
            let shaped = self.shape_row(&view_row, &spans[0], &brackets[0], Some(theme), window);
            let origin = window.pixel_snap_point(point(text_left, y));
            let mut tokens = Vec::new();
            let mut end = origin.x;
            if let Some((text, shaped)) = &shaped {
                let x = |column| {
                    origin.x
                        + shaped.x_for_index(display_offset_from(
                            text,
                            tab_size,
                            view_row.start_visible,
                            column,
                        ))
                };
                // Text without a scope is a token of its own.
                let mut starts = vec![1];
                for span in &spans[0] {
                    starts.extend([span.chars.start + 1, span.chars.end + 1]);
                }
                starts.sort_unstable();
                starts.dedup();
                starts.retain(|&column| column < view_row.end_column);
                tokens = starts
                    .into_iter()
                    .map(|column| (x(column), column))
                    .collect();
                end = origin.x + shaped.width();
            }
            rows.push(StickyRow {
                line,
                gutter: gutter_row,
                text,
                number,
                shaped: shaped.map(|(_, shaped)| (origin, shaped)),
                chevron,
                tokens,
                end,
            });
        }
        Some(StickyFrame {
            bounds: widget,
            line_height: px(font.line_height),
            numbers_width: gutter.numbers_width,
            hitbox,
            gutter: gutter_hitbox,
            controls: gutter.controls,
            rows,
        })
    }

    /// The mouse went up on the part of a sticky line it went down on: Shift goes to the end of
    /// its scope, the chevron folds or unfolds it, and the text goes to the token clicked.
    pub(crate) fn click_sticky(
        &mut self,
        frame: &StickyFrame,
        target: StickyTarget,
        pointer: Point<Pixels>,
        modifiers: Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let index = target.index;
        if modifiers.shift {
            let Some(&end) = self.sticky.shown.ends.get(index) else {
                return;
            };
            return self.go_to(Position::new(end, 1), Reveal::LastInCenter, window, cx);
        }
        match target.part {
            StickyPart::Chevron => self.toggle_sticky_fold(index, frame.rows[index].line, cx),
            StickyPart::Text => {
                let column = frame.column_at(index, pointer.x);
                let at = Position::new(frame.rows[index].line, column);
                self.go_to(at, Reveal::All, window, cx);
            }
            StickyPart::Number => {}
        }
    }

    /// `_reveaInEditor`: puts the cursor there and gives the editor the focus.
    fn go_to(&mut self, at: Position, reveal: Reveal, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.set_selections(&[Selection::cursor(at)]);
        self.changed(reveal, cx);
        let focus = self.focus.clone();
        window.focus(&focus, cx);
    }

    /// `_toggleFoldingRegionForLine`: folds or unfolds the range of a sticky line, and scrolls so
    /// that it stays where it is.
    fn toggle_sticky_fold(&mut self, index: usize, line: usize, cx: &mut Context<Self>) {
        let (Some(range), Some(font)) = (self.editor.fold_range_at(line), self.font.as_ref())
        else {
            return;
        };
        let line_height = f64::from(font.line_height);
        self.editor.toggle_folds_at(&[line]);
        let target = if range.collapsed {
            range.start
        } else {
            range.end
        };
        let row = self
            .editor
            .to_view(Position::new(target, 1), Affinity::Right)
            .row;
        let top = (row - 1) as f64 * line_height - line_height * index as f64 + 1.0;
        self.keep_top = Some(top);
        self.changed(Reveal::Nothing, cx);
    }

    /// Shift went down or up: VS Code's `KEY_DOWN` and `KEY_UP` listeners.
    pub(crate) fn sticky_modifiers(
        &mut self,
        modifiers: Modifiers,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if !modifiers.shift {
            return self.show_sticky_end(None, cx);
        }
        let over = self
            .sticky
            .frame
            .as_ref()
            .and_then(|frame| frame.target_at(window.mouse_position(), window));
        if let Some(over) = over {
            self.show_sticky_end(Some(over.index), cx);
        }
    }

    /// `_onMouseMoveOrKeyDown`: with Shift down over a sticky line, it shows the end of its scope.
    /// Without, it shows its start again.
    pub(crate) fn show_sticky_end(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        if self.sticky.show_end != index {
            self.sticky.show_end = index;
            cx.notify();
        }
    }
}

/// Draws the sticky lines over the text.
pub(crate) fn paint_sticky(
    frame: &StickyFrame,
    colors: &Colors,
    window: &mut Window,
    cx: &mut App,
) {
    if colors.sticky_shadow & 0xff != 0 {
        // `box-shadow: 0 4px 2px -2px`.
        let shadow = BoxShadow {
            color: rgba(colors.sticky_shadow).into(),
            offset: point(px(0.0), px(4.0)),
            blur_radius: px(2.0),
            spread_radius: px(-2.0),
            inset: false,
        };
        window.paint_drop_shadows(frame.bounds, Corners::default(), &[shadow]);
    }
    let hovered = frame
        .target_at(window.mouse_position(), window)
        .filter(|target| target.part == StickyPart::Text)
        .map(|target| target.index);
    let expanded = shows_expanded(
        frame.controls,
        window.is_window_hovered() && frame.gutter.is_hovered(window),
    );
    window.with_content_mask(
        Some(ContentMask {
            bounds: frame.bounds,
        }),
        |window| {
            for (index, row) in frame.rows.iter().enumerate() {
                window.paint_quad(fill(row.gutter, rgba(colors.sticky_gutter_bg)));
                let background = if hovered == Some(index) {
                    colors.sticky_hover
                } else {
                    colors.sticky_bg
                };
                window.paint_quad(fill(row.text.bounds, rgba(background)));
                if let Some((origin, number)) = &row.number {
                    let width = Some(frame.numbers_width);
                    let _ = number.paint(
                        *origin,
                        frame.line_height,
                        TextAlign::Right,
                        width,
                        window,
                        cx,
                    );
                }
                if let Some((chevron, _)) = &row.chevron
                    && (chevron.collapsed || expanded)
                {
                    paint_chevron(chevron, colors.folding_control, window);
                }
                if let Some((origin, shaped)) = &row.shaped {
                    let mask = ContentMask {
                        bounds: row.text.bounds,
                    };
                    window.with_content_mask(Some(mask), |window| {
                        let _ = shaped.paint(
                            *origin,
                            frame.line_height,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    });
                }
            }
        },
    );
    if colors.sticky_border != 0 {
        let border = Bounds::new(
            point(frame.bounds.left(), frame.bounds.bottom()),
            size(frame.bounds.size.width, px(1.0)),
        );
        window.paint_quad(fill(border, rgba(colors.sticky_border)));
    }
    window.set_cursor_style(CursorStyle::Arrow, &frame.hitbox);
    for row in &frame.rows {
        window.set_cursor_style(CursorStyle::PointingHand, &row.text);
    }
}

#[cfg(test)]
mod tests {
    use editor::EditorOptions;
    use gpui::{Entity, MouseButton, MouseDownEvent, TestAppContext, VisualTestContext};

    use super::*;
    use crate::editor_folding::FOLD_DELAY;
    use crate::editor_view::tests::open;

    /// A block of 100 lines inside another, then a line after both: the indentation gives the
    /// scopes.
    fn blocks() -> String {
        let mut lines = vec!["outer {".to_string(), "    inner {".to_string()];
        lines.extend((3..=102).map(|n| format!("        line {n}")));
        lines.extend(["    }".to_string(), "}".to_string(), "after".to_string()]);
        lines.join("\n")
    }

    /// The scopes and the ranges are found a moment after the text is opened or changed.
    fn settle(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.executor().advance_clock(STICKY_DELAY.max(FOLD_DELAY));
        cx.run_until_parked();
    }

    fn shown(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Vec<usize> {
        cx.update(|_, cx| view.read(cx).sticky.shown.starts.clone())
    }

    fn top(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> f64 {
        cx.update(|_, cx| view.read(cx).scroll.top())
    }

    fn scroll_to_line(view: &Entity<EditorView>, line: usize, cx: &mut VisualTestContext) {
        view.update(cx, |view, cx| {
            let left = view.scroll.left();
            view.scroll.scroll_to(left, (line - 1) as f64 * 19.0);
            cx.notify();
        });
        cx.run_until_parked();
    }

    fn click(cx: &mut VisualTestContext, at: Point<Pixels>, modifiers: Modifiers) {
        cx.simulate_mouse_move(at, None, modifiers);
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers,
            click_count: 1,
            first_mouse: false,
        });
        cx.simulate_mouse_up(at, MouseButton::Left, modifiers);
    }

    /// The middle of sticky line `index` from 0, `x` px from the left of the editor. The text
    /// starts at 70 px.
    fn sticky(index: usize, x: f32) -> Point<Pixels> {
        point(px(x), px(index as f32 * 19.0 + 9.0))
    }

    fn cursor(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> (usize, usize) {
        let head = cx.update(|_, cx| view.read(cx).editor.primary().head);
        (head.line, head.column)
    }

    #[gpui::test]
    fn the_first_lines_of_the_scopes_stick_at_the_top(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        assert_eq!(shown(&view, cx), [] as [usize; 0]);
        scroll_to_line(&view, 50, cx);
        assert_eq!(shown(&view, cx), [1, 2]);
        // Turned off, nothing sticks.
        view.update(cx, |view, cx| {
            let mut options = view.editor.options().clone();
            options.sticky_scroll.enabled = false;
            view.set_options(options, cx);
        });
        cx.run_until_parked();
        assert_eq!(shown(&view, cx), [] as [usize; 0]);
    }

    #[gpui::test]
    fn what_sticks_stays_until_the_edited_text_has_its_scopes(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        scroll_to_line(&view, 50, cx);
        view.update(cx, |view, cx| {
            view.editor
                .set_selections(&[Selection::cursor(Position::new(1, 1))]);
            view.editor.type_text("x");
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.update(|_, cx| view.read(cx).editor.sticky_stale()));
        assert_eq!(shown(&view, cx), [1, 2]);
        settle(cx);
        assert!(!cx.update(|_, cx| view.read(cx).editor.sticky_stale()));
        assert_eq!(shown(&view, cx), [1, 2]);
    }

    #[gpui::test]
    fn a_click_on_a_sticky_line_goes_to_it(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        scroll_to_line(&view, 50, cx);
        // "    inner {": the word starts at column 5, 70 + 4 x 8.4 px.
        click(cx, sticky(1, 70.0 + 6.0 * 8.4), Modifiers::none());
        assert_eq!(cursor(&view, cx), (2, 1));
        // Line 2 comes into view with 5 lines above it, for the sticky lines: the top.
        assert_eq!(top(&view, cx), 0.0);
        assert_eq!(shown(&view, cx), [] as [usize; 0]);
    }

    #[gpui::test]
    fn shift_click_goes_to_the_end_of_the_scope(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        scroll_to_line(&view, 20, cx);
        click(cx, sticky(1, 100.0), Modifiers::shift());
        assert_eq!(cursor(&view, cx), (103, 1));
        // In the middle of the view.
        let middle = (102.0 * 19.0 + 103.0 * 19.0) / 2.0 - 477.0 / 2.0;
        assert_eq!(top(&view, cx), middle);
    }

    #[gpui::test]
    fn shift_over_a_sticky_line_shows_the_end_of_its_scope(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        scroll_to_line(&view, 50, cx);
        cx.simulate_mouse_move(sticky(0, 100.0), None, Modifiers::shift());
        assert_eq!(cx.update(|_, cx| view.read(cx).sticky.show_end), Some(0));
        cx.simulate_modifiers_change(Modifiers::none());
        assert_eq!(cx.update(|_, cx| view.read(cx).sticky.show_end), None);
    }

    #[gpui::test]
    fn the_chevron_of_a_sticky_line_folds_its_range(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        scroll_to_line(&view, 50, cx);
        // The chevron, in the decorations left of the text.
        click(cx, sticky(1, 58.0), Modifiers::none());
        let hidden = cx.update(|_, cx| view.read(cx).editor.hidden_ranges());
        // By indentation, the range ends before the line as indented as its first.
        assert_eq!(hidden, [(3, 102)]);
        // Line 2 stays second from the top: its top, one line up, and a pixel.
        assert_eq!(top(&view, cx), 1.0 * 19.0 - 19.0 + 1.0);
    }

    #[gpui::test]
    fn the_cursor_stays_clear_of_the_sticky_lines(cx: &mut TestAppContext) {
        let (view, cx) = open(&blocks(), cx);
        settle(cx);
        scroll_to_line(&view, 50, cx);
        view.update(cx, |view, cx| {
            view.editor
                .set_selections(&[Selection::cursor(Position::new(60, 1))]);
            view.changed(Reveal::All, cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("up up up up up up up up up up up");
        // Line 49 with the 5 lines above it in view.
        assert_eq!(top(&view, cx), 43.0 * 19.0);
        // Without sticky scroll, only the line itself.
        view.update(cx, |view, cx| {
            let options = EditorOptions {
                sticky_scroll: editor::StickyScrollOptions {
                    enabled: false,
                    ..Default::default()
                },
                ..view.editor.options().clone()
            };
            view.set_options(options, cx);
        });
        cx.simulate_keystrokes("up up up up up up");
        assert_eq!(top(&view, cx), 42.0 * 19.0);
    }

    #[test]
    fn sticky_numbers_count_from_the_cursor_when_relative() {
        assert_eq!(sticky_number(LineNumbers::On, 12, 40), Some(12));
        assert_eq!(sticky_number(LineNumbers::Relative, 12, 40), Some(28));
        assert_eq!(sticky_number(LineNumbers::Interval, 20, 20), Some(20));
        assert_eq!(sticky_number(LineNumbers::Interval, 12, 12), None);
        assert_eq!(sticky_number(LineNumbers::Off, 12, 40), None);
    }
}
```

`crates/ui/src/editor_view.rs`, the rest:

```diff
diff --git a/crates/ui/src/editor_view.rs b/crates/ui/src/editor_view.rs
index 4cbcf59..e0c90ec 100644
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -15,9 +15,10 @@ use editor::{
 use gpui::{
     App, Axis, BorderStyle, Bounds, ContentMask, Context, Corners, CursorStyle, DispatchPhase,
     Edges, ElementInputHandler, Entity, FocusHandle, Focusable, Hitbox, HitboxBehavior,
-    IntoElement, KeyContext, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad,
-    Pixels, Point, Render, ScrollDelta, ScrollEvent, ShapedLine, SharedString, Task, TextAlign,
-    TextRun, Window, canvas, div, fill, point, prelude::*, px, quad, rgba, size,
+    IntoElement, KeyContext, ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
+    MouseUpEvent, PaintQuad, Pixels, Point, Render, ScrollDelta, ScrollEvent, ShapedLine,
+    SharedString, Task, TextAlign, TextRun, Window, canvas, div, fill, point, prelude::*, px, quad,
+    rgba, size,
 };
 use syntax::{Scope, Span};
 
@@ -28,6 +29,7 @@ use crate::editor_font::EditorFont;
 use crate::editor_input::Composing;
 use crate::editor_mouse::Selecting;
 use crate::editor_shapes::{Strip, selection_quads};
+use crate::editor_sticky::{Gutter, StickyFrame, StickyState, paint_sticky};
 use crate::editor_syntax;
 use crate::find_widget::{self, FindFields};
 use crate::keymap::RunCommand;
@@ -113,8 +115,8 @@ pub struct EditorView {
     /// Scrolls when the text is drawn next: only then are its size and font known.
     reveal: Option<Reveal>,
     /// Where to scroll after the lines wrapped again, to keep the line at the top.
-    keep_top: Option<f64>,
-    focus: FocusHandle,
+    pub(crate) keep_top: Option<f64>,
+    pub(crate) focus: FocusHandle,
     /// Whether keys go to this editor: it has the focus, and its window is the active one.
     focused: bool,
     /// The same, or its find widget has it: VS Code's `hasWidgetFocus`.
@@ -133,6 +135,8 @@ pub struct EditorView {
     pub(crate) folding: Option<Task<()>>,
     /// The folding control or "⋯" the mouse went down on.
     pub(crate) fold_press: Option<FoldTarget>,
+    /// The lines that stick at the top.
+    pub(crate) sticky: StickyState,
 }
 
 /// Everything one frame paints.
@@ -171,6 +175,8 @@ struct Frame {
     margin: Hitbox,
     numbers_area: Hitbox,
     text: Hitbox,
+    /// The lines that stick at the top, over the text.
+    sticky: Option<Rc<StickyFrame>>,
     bars: Vec<Bar>,
 }
 
@@ -199,6 +205,7 @@ impl EditorView {
             bracketing: None,
             folding: None,
             fold_press: None,
+            sticky: StickyState::default(),
         }
     }
 
@@ -311,6 +318,7 @@ impl EditorView {
                 HitboxBehavior::Normal,
             ),
             text: window.insert_hitbox(content, HitboxBehavior::Normal),
+            sticky: None,
             bars: Vec::new(),
         };
         let mut strips = vec![Vec::new(); selections.len()];
@@ -613,6 +621,17 @@ impl EditorView {
         };
         // Again, now that the width of these lines is known.
         self.resize(&layout, view_height, &font, row_count);
+        let gutter = Gutter {
+            numbers_left,
+            numbers_width: frame.numbers_width,
+            chevron_x,
+            chevron_size,
+            controls,
+        };
+        frame.sticky = self
+            .prepaint_sticky(bounds, content, &gutter, theme, window)
+            .map(Rc::new);
+        self.sticky.frame = frame.sticky.clone();
         frame.bars = self.bars(content, window);
         frame
     }
@@ -826,13 +845,19 @@ impl EditorView {
         };
         let Some(font) = &self.font else { return };
         let (line_height, size) = (f64::from(font.line_height), self.scroll.size());
-        // One line more, so that the cursor does not stick to the bottom edge.
-        let below = match reveal {
-            Reveal::Minimal | Reveal::MinimalVertical => 0,
-            _ => 1,
+        // Room for the sticky lines above, as many lines less one below, and one line more so
+        // that the cursor does not stick to the bottom edge. The mouse reveals no more than it
+        // must.
+        let minimal = matches!(reveal, Reveal::Minimal | Reveal::MinimalVertical);
+        let sticky = &self.editor.options().sticky_scroll;
+        let context = if minimal || !sticky.enabled {
+            0.0
+        } else {
+            (size.view_height / line_height / 2.0).min(sticky.max_line_count as f64)
         };
-        let start = (first.row - 1) as f64 * line_height;
-        let end = (last.row + below) as f64 * line_height;
+        let below = if minimal { 0.0 } else { 1.0 };
+        let start = (first.row - 1) as f64 * line_height - context * line_height;
+        let end = last.row as f64 * line_height + ((context - 1.0).max(0.0) + below) * line_height;
         let (mut left, mut top) = (self.scroll.left(), self.scroll.top());
         let in_view = start >= top && end <= top + size.view_height;
         if reveal == Reveal::LastInCenter && !in_view {
@@ -1019,7 +1044,7 @@ fn cursor_bounds(
 }
 
 /// GPUI keeps the result for the next frame, so a line that stays in view is shaped once.
-fn shape(text: String, font: &EditorFont, color: u32, window: &Window) -> ShapedLine {
+pub(crate) fn shape(text: String, font: &EditorFont, color: u32, window: &Window) -> ShapedLine {
     let run = font.run(text.len(), color);
     shape_runs(text, font, &[run], window)
 }
@@ -1143,6 +1168,9 @@ fn paint(
             }
         },
     );
+    if let Some(sticky) = &frame.sticky {
+        paint_sticky(sticky, &colors, window, cx);
+    }
     window.handle_input(&focus, ElementInputHandler::new(bounds, view.clone()), cx);
     paint_scrollbars(view, &frame, window, cx);
     handle_mouse(view, frame, window);
@@ -1189,9 +1217,13 @@ fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
         numbers_area,
         margin,
         fold_targets,
+        sticky,
         ..
     } = frame;
     let fold_targets = Rc::new(fold_targets);
+    if let Some(sticky) = sticky {
+        handle_sticky_mouse(view, sticky, window);
+    }
 
     let (target, area) = (view.clone(), editor.clone());
     window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
@@ -1292,6 +1324,60 @@ fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
     });
 }
 
+/// Clicks on the sticky lines, and Shift over them.
+fn handle_sticky_mouse(view: &Entity<EditorView>, sticky: Rc<StickyFrame>, window: &mut Window) {
+    let (target, frame) = (view.clone(), sticky.clone());
+    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
+        if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
+            return;
+        }
+        let pressed = frame.target_at(event.position, window);
+        if pressed.is_some() {
+            target.update(cx, |view, _| view.sticky.press = pressed);
+        }
+    });
+
+    let (target, frame) = (view.clone(), sticky.clone());
+    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
+        if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
+            return;
+        }
+        let released = frame.target_at(event.position, window);
+        target.update(cx, |view, cx| {
+            let pressed = view.sticky.press.take();
+            if let Some(released) = released.filter(|released| pressed == Some(*released)) {
+                view.click_sticky(
+                    &frame,
+                    released,
+                    event.position,
+                    event.modifiers,
+                    window,
+                    cx,
+                );
+            }
+        });
+    });
+
+    let (target, frame) = (view.clone(), sticky.clone());
+    let before = sticky.target_at(window.mouse_position(), window);
+    let gutter_before = sticky.gutter.is_hovered(window);
+    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
+        if phase != DispatchPhase::Bubble {
+            return;
+        }
+        let now = frame.target_at(event.position, window);
+        if event.modifiers.shift
+            && let Some(now) = now
+        {
+            target.update(cx, |view, cx| view.show_sticky_end(Some(now.index), cx));
+        }
+        // The hovered line has another background, and the chevrons show over the gutter.
+        if now != before || frame.gutter.is_hovered(window) != gutter_before {
+            cx.notify(target.entity_id());
+        }
+    });
+}
+
 impl Focusable for EditorView {
     fn focus_handle(&self, _cx: &App) -> FocusHandle {
         self.focus.clone()
@@ -1312,6 +1398,7 @@ impl Render for EditorView {
         self.parse(cx);
         self.find_brackets(cx);
         self.find_folds(cx);
+        self.find_sticky(cx);
         let (view, painted): (Entity<Self>, Entity<Self>) = (cx.entity(), cx.entity());
         div()
             .debug_selector(|| "editor".into())
@@ -1319,6 +1406,11 @@ impl Render for EditorView {
             // This also takes the focus when the mouse goes down here.
             .track_focus(&self.focus)
             .on_key_down(find_widget::on_key_down(cx))
+            .on_modifiers_changed(
+                cx.listener(|view, event: &ModifiersChangedEvent, window, cx| {
+                    view.sticky_modifiers(event.modifiers, window, cx);
+                }),
+            )
             .on_action(cx.listener(|view, command: &RunCommand, window, cx| {
                 if !view.run(&command.id, &command.args, window, cx) {
                     // Perhaps one for the window.
```

`crates/ui/src/lib.rs`:

```diff
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index 282dde2..5a71bc3 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -9,6 +9,7 @@ mod editor_font;
 mod editor_input;
 mod editor_mouse;
 mod editor_shapes;
+mod editor_sticky;
 mod editor_syntax;
 mod editor_view;
 mod files;
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test --workspace`
Expect: all pass, among them the 8 tests of `editor_sticky`.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/theme crates/ui
git commit -m "feat(ui): pin the lines that stick at the top of the editor, as VS Code's sticky scroll widget does"
```

---

### Task 4: The toggle, and the keys

**Files:**
- Modify: `crates/settings/Cargo.toml`, `crates/settings/src/json.rs`, `lib.rs`, `default_keybindings.json`; `crates/ui/src/user_files.rs`, `editor_sticky.rs`, `commands.rs`, `editor_view.rs`
- Test: `crates/ui/src/user_files/tests.rs`, the tests in `editor_sticky.rs`, `commands.rs` and `json.rs`

**Interfaces:**
- Consumes: Task 3's `StickyState`, `StickyFrame`, `go_to` (private to `editor_sticky`), `sticky.frame`; `Shell::reload_user_files`, `Document::is_dirty`, `ask`.
- Produces:
  - `settings::set_setting(text: &str, key: &str, value: bool) -> Result<String, String>`
  - `Shell::toggle_sticky_scroll(&mut self, &mut Window, &mut Context<Shell>)`, the command `editor.action.toggleStickyScroll`
  - `editor_sticky::STICKY_COMMANDS: [&str; 5]` and `EditorView::run_sticky(&mut self, id: &str, &mut Window, &mut Context<Self>) -> bool`; `StickyState::new(FocusHandle)`, its fields `focus`, `focused`, `focused_index`; `StickyFrame::focused`; `EditorView::sticky_visible`, `check_sticky_focus`
  - The context keys `stickyScrollFocused` and `stickyScrollVisible`; the keys Down, Up, Enter and Escape

- [ ] **Step 1: Write the failing tests**

`crates/ui/src/user_files/tests.rs`:

```diff
diff --git a/crates/ui/src/user_files/tests.rs b/crates/ui/src/user_files/tests.rs
index b738941..11c80b3 100644
--- a/crates/ui/src/user_files/tests.rs
+++ b/crates/ui/src/user_files/tests.rs
@@ -238,3 +238,63 @@ fn a_theme_that_cannot_be_read_is_reported_and_the_old_one_stays(cx: &mut TestAp
     cx.simulate_prompt_answer("OK");
     assert_eq!(theme_id(cx), "Dark+");
 }
+
+fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
+    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
+    cx.run_until_parked();
+}
+
+#[gpui::test]
+fn toggling_sticky_scroll_writes_the_setting(cx: &mut TestAppContext) {
+    let (dir, shell, cx) = start(
+        cx,
+        Some("{\n    // mine\n    \"editor.tabSize\": 2\n}"),
+        None,
+    );
+    run(&shell, "editor.action.toggleStickyScroll", cx);
+    let written = fs::read_to_string(path(&dir, SETTINGS)).unwrap();
+    assert_eq!(
+        written,
+        "{\n    // mine\n    \"editor.tabSize\": 2,\n    \"editor.stickyScroll.enabled\": false\n}"
+    );
+    assert!(!options(&shell, cx).sticky_scroll.enabled);
+    assert_eq!(options(&shell, cx).tab_size, 2);
+    run(&shell, "editor.action.toggleStickyScroll", cx);
+    assert!(options(&shell, cx).sticky_scroll.enabled);
+}
+
+#[gpui::test]
+fn toggling_without_a_settings_file_makes_one(cx: &mut TestAppContext) {
+    let (dir, shell, cx) = start(cx, None, None);
+    run(&shell, "editor.action.toggleStickyScroll", cx);
+    let written = fs::read_to_string(path(&dir, SETTINGS)).unwrap();
+    assert!(
+        written.contains("\"editor.stickyScroll.enabled\": false"),
+        "{written}"
+    );
+    assert!(!options(&shell, cx).sticky_scroll.enabled);
+}
+
+#[gpui::test]
+fn settings_with_a_mistake_or_unsaved_changes_are_not_written(cx: &mut TestAppContext) {
+    let (dir, shell, cx) = start(cx, Some(r#"{ "editor.tabSize": 2 }"#), None);
+    cx.simulate_keystrokes("ctrl-,");
+    cx.run_until_parked();
+    cx.simulate_keystrokes("ctrl-end x");
+    run(&shell, "editor.action.toggleStickyScroll", cx);
+    let (message, _) = cx.pending_prompt().unwrap();
+    assert!(message.contains("unsaved changes"), "{message}");
+    cx.simulate_prompt_answer("OK");
+    assert_eq!(
+        fs::read_to_string(path(&dir, SETTINGS)).unwrap(),
+        r#"{ "editor.tabSize": 2 }"#
+    );
+    write(&dir, SETTINGS, "{ \"a\": ");
+    shell.update(cx, |shell, _| shell.document = None);
+    run(&shell, "editor.action.toggleStickyScroll", cx);
+    let (message, _) = cx.pending_prompt().unwrap();
+    assert!(
+        message.starts_with("Unable to write into user settings"),
+        "{message}"
+    );
+}
```

`crates/ui/src/editor_sticky.rs`, its tests:

```diff
diff --git a/crates/ui/src/editor_sticky.rs b/crates/ui/src/editor_sticky.rs
index 8b16d52..e4ada79 100644
--- a/crates/ui/src/editor_sticky.rs
+++ b/crates/ui/src/editor_sticky.rs
@@ -691,6 +838,65 @@ mod tests {
         assert_eq!(top(&view, cx), 42.0 * 19.0);
     }
 
+    fn run(view: &Entity<EditorView>, id: &str, cx: &mut VisualTestContext) {
+        cx.update(|window, cx| {
+            view.update(cx, |view, cx| {
+                view.run(id, &settings::Value::Null, window, cx)
+            });
+        });
+        cx.run_until_parked();
+    }
+
+    fn focused_index(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Option<usize> {
+        cx.update(|_, cx| {
+            let sticky = &view.read(cx).sticky;
+            sticky.focused_index.filter(|_| sticky.focused)
+        })
+    }
+
+    #[gpui::test]
+    fn the_keys_go_through_the_sticky_lines(cx: &mut TestAppContext) {
+        let (view, cx) = open(&blocks(), cx);
+        settle(cx);
+        // Nothing sticks: nothing takes the keyboard.
+        run(&view, "editor.action.focusStickyScroll", cx);
+        assert_eq!(focused_index(&view, cx), None);
+        scroll_to_line(&view, 50, cx);
+        run(&view, "editor.action.focusStickyScroll", cx);
+        assert_eq!(focused_index(&view, cx), Some(1));
+        // Up and Down go through them, and typing does nothing.
+        cx.simulate_keystrokes("down up up up x");
+        assert_eq!(focused_index(&view, cx), Some(0));
+        assert!(!cx.update(|_, cx| view.read(cx).editor.buffer().text().starts_with('x')));
+        cx.simulate_keystrokes("down enter");
+        assert_eq!(cursor(&view, cx), (2, 1));
+        assert_eq!(focused_index(&view, cx), None);
+        assert!(cx.update(|_, cx| view.read(cx).focused()));
+        // Escape gives the keyboard back to the text, where it was.
+        scroll_to_line(&view, 50, cx);
+        run(&view, "editor.action.focusStickyScroll", cx);
+        cx.simulate_keystrokes("escape");
+        assert_eq!(focused_index(&view, cx), None);
+        assert!(cx.update(|_, cx| view.read(cx).focused()));
+        assert_eq!(cursor(&view, cx), (2, 1));
+    }
+
+    #[gpui::test]
+    fn the_focused_line_stays_while_it_sticks(cx: &mut TestAppContext) {
+        let (view, cx) = open(&blocks(), cx);
+        settle(cx);
+        scroll_to_line(&view, 50, cx);
+        run(&view, "editor.action.focusStickyScroll", cx);
+        cx.simulate_keystrokes("up");
+        scroll_to_line(&view, 60, cx);
+        assert_eq!(focused_index(&view, cx), Some(0));
+        // Past both scopes nothing sticks, and back the last line has the keyboard.
+        scroll_to_line(&view, 105, cx);
+        assert_eq!(focused_index(&view, cx), None);
+        scroll_to_line(&view, 50, cx);
+        assert_eq!(focused_index(&view, cx), Some(1));
+    }
+
     #[test]
     fn sticky_numbers_count_from_the_cursor_when_relative() {
         assert_eq!(sticky_number(LineNumbers::On, 12, 40), Some(12));
```

`crates/ui/src/commands.rs`, its tests:

```diff
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index e8cd40a..bb7e5a7 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -464,7 +468,8 @@ mod tests {
             let find_command = crate::find_widget::FIND_COMMANDS
                 .iter()
                 .any(|(known, _)| *known == id);
-            assert!(find(id).is_some() || find_command, "{id}");
+            let sticky_command = crate::editor_sticky::STICKY_COMMANDS.contains(&id);
+            assert!(find(id).is_some() || find_command || sticky_command, "{id}");
         }
         assert!(find("cursorNowhere").is_none());
     }
@@ -472,7 +477,13 @@ mod tests {
     #[test]
     fn every_id_is_there_once() {
         let find_ids = crate::find_widget::FIND_COMMANDS.iter().map(|(id, _)| *id);
-        let mut ids: Vec<&str> = COMMANDS.iter().map(|(id, _)| *id).chain(find_ids).collect();
+        let sticky_ids = crate::editor_sticky::STICKY_COMMANDS;
+        let mut ids: Vec<&str> = COMMANDS
+            .iter()
+            .map(|(id, _)| *id)
+            .chain(find_ids)
+            .chain(sticky_ids)
+            .collect();
         let count = ids.len();
         ids.sort_unstable();
         ids.dedup();
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui --lib`
Expect: does not compile, "cannot find value `STICKY_COMMANDS` in module `crate::editor_sticky`" and "no field `focused_index`". With only the `user_files` tests, the two toggle tests fail: the command does not exist, so `settings.json` is not written.

- [ ] **Step 3: Implement**

`json.rs` carries its own test, `a_setting_is_changed_or_added_and_the_rest_stays`. An empty `settings.json` gets an object first. The sticky focus is a focus handle of its own on an empty element inside the editor's, so the editor's key context and commands still apply while it has the keyboard, and the text's input handler does not.

`crates/settings/Cargo.toml`:

```diff
diff --git a/crates/settings/Cargo.toml b/crates/settings/Cargo.toml
index eab50e4..c8d18e1 100644
--- a/crates/settings/Cargo.toml
+++ b/crates/settings/Cargo.toml
@@ -11,5 +11,5 @@ workspace = true
 [dependencies]
 buffer.workspace = true
 editor.workspace = true
-jsonc-parser = { version = "0.34.2", features = ["serde"] }
+jsonc-parser = { version = "0.34.2", features = ["cst", "serde"] }
 serde_json = "1.0.157"
```

`crates/settings/src/json.rs`:

```diff
diff --git a/crates/settings/src/json.rs b/crates/settings/src/json.rs
index 2443883..e92f2ca 100644
--- a/crates/settings/src/json.rs
+++ b/crates/settings/src/json.rs
@@ -1,12 +1,43 @@
 //! JSON with comments, as VS Code reads its own files: a comma too many or too few is fine.
 
+use jsonc_parser::cst::CstRootNode;
 use jsonc_parser::{ParseOptions, parse_to_serde_value};
 use serde_json::Value;
 
+/// What VS Code says when a settings file it must write to does not parse.
+const UNWRITABLE: &str = "Unable to write into user settings. Please open the user settings to \
+                          correct errors/warnings in it and try again.";
+
 /// The value in a text, or `None` when there is only white space and comments. The error is for
 /// the user and names the line.
 pub(crate) fn parse(text: &str) -> Result<Option<Value>, String> {
-    let options = ParseOptions {
+    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
+    parse_to_serde_value(text, &options()).map_err(|err| err.to_string())
+}
+
+/// A settings text with one setting changed, or added at the end, as VS Code's `setProperty`
+/// writes it: the rest, comments too, stays as it is.
+pub fn set_setting(text: &str, key: &str, value: bool) -> Result<String, String> {
+    let (bom, text) = match text.strip_prefix('\u{feff}') {
+        Some(text) => ("\u{feff}", text),
+        None => ("", text),
+    };
+    let root = CstRootNode::parse(text, &options()).map_err(|_| UNWRITABLE.to_string())?;
+    let object = match root.value() {
+        None => root.object_value_or_set(),
+        Some(value) => value.as_object().ok_or(UNWRITABLE)?,
+    };
+    match object.get(key) {
+        Some(property) => property.set_value(value.into()),
+        None => {
+            object.append(key, value.into());
+        }
+    }
+    Ok(format!("{bom}{root}"))
+}
+
+fn options() -> ParseOptions {
+    ParseOptions {
         allow_comments: true,
         allow_trailing_commas: true,
         allow_missing_commas: true,
@@ -17,9 +48,7 @@ pub(crate) fn parse(text: &str) -> Result<Option<Value>, String> {
         allow_bare_decimal_point_numbers: false,
         allow_non_finite_numbers: false,
         allow_extended_string_escapes: false,
-    };
-    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
-    parse_to_serde_value(text, &options).map_err(|err| err.to_string())
+    }
 }
 
 #[cfg(test)]
@@ -41,6 +70,23 @@ mod tests {
         assert_eq!(parse(" // nothing\n"), Ok(None));
     }
 
+    #[test]
+    fn a_setting_is_changed_or_added_and_the_rest_stays() {
+        let key = "editor.stickyScroll.enabled";
+        let text = "{\n    // mine\n    \"a\": 1\n}";
+        let added = "{\n    // mine\n    \"a\": 1,\n    \"editor.stickyScroll.enabled\": false\n}";
+        assert_eq!(set_setting(text, key, false).as_deref(), Ok(added));
+        let changed = added.replace("false", "true");
+        assert_eq!(
+            set_setting(added, key, true).as_deref(),
+            Ok(changed.as_str())
+        );
+        let empty = set_setting("", key, false).unwrap();
+        assert_eq!(parse(&empty), Ok(Some(json!({ key: false }))));
+        assert!(set_setting("[1]", key, false).is_err());
+        assert!(set_setting("{ \"a\": ", key, false).is_err());
+    }
+
     #[test]
     fn an_error_names_the_line() {
         let error = parse("{\n  \"a\": \n}").unwrap_err();
```

`crates/settings/src/lib.rs`:

```diff
diff --git a/crates/settings/src/lib.rs b/crates/settings/src/lib.rs
index 3da3481..c13db27 100644
--- a/crates/settings/src/lib.rs
+++ b/crates/settings/src/lib.rs
@@ -9,6 +9,7 @@ mod values;
 mod when;
 
 pub use chord::{Chord, parse_chords};
+pub use json::set_setting;
 pub use keybindings::{Rule, default_rules, user_rules};
 pub use resolver::{Resolution, Resolver};
 pub use serde_json::Value;
```

`crates/settings/src/default_keybindings.json`:

```diff
diff --git a/crates/settings/src/default_keybindings.json b/crates/settings/src/default_keybindings.json
index f5cdfc7..6b6abf3 100644
--- a/crates/settings/src/default_keybindings.json
+++ b/crates/settings/src/default_keybindings.json
@@ -107,6 +107,10 @@
     { "key": "ctrl+k ctrl+=", "command": "editor.unfoldAllExcept", "when": "editorTextFocus && foldingEnabled" },
     { "key": "ctrl+k ctrl+9", "command": "editor.unfoldAllMarkerRegions", "when": "editorTextFocus && foldingEnabled" },
     { "key": "ctrl+k ctrl+]", "command": "editor.unfoldRecursively", "when": "editorTextFocus && foldingEnabled" },
+    { "key": "down", "command": "editor.action.selectNextStickyScrollLine", "when": "stickyScrollFocused" },
+    { "key": "up", "command": "editor.action.selectPreviousStickyScrollLine", "when": "stickyScrollFocused" },
+    { "key": "enter", "command": "editor.action.goToFocusedStickyScrollLine", "when": "stickyScrollFocused" },
+    { "key": "escape", "command": "editor.action.selectEditor", "when": "stickyScrollFocused" },
     { "key": "shift+escape", "command": "closeFindWidget", "when": "editorFocus && findWidgetVisible" },
     { "key": "escape", "command": "closeFindWidget", "when": "editorFocus && findWidgetVisible" },
     { "key": "ctrl+alt+enter", "command": "editor.action.replaceAll", "when": "editorFocus && findWidgetVisible" },
```

`crates/ui/src/user_files.rs`:

```diff
diff --git a/crates/ui/src/user_files.rs b/crates/ui/src/user_files.rs
index 873073e..5b7270b 100644
--- a/crates/ui/src/user_files.rs
+++ b/crates/ui/src/user_files.rs
@@ -9,7 +9,7 @@ use std::io::{self, Write};
 use std::path::{Path, PathBuf};
 
 use gpui::{Context, Window, prelude::*};
-use settings::{AutoSave, Settings, user_rules};
+use settings::{AutoSave, Settings, set_setting, user_rules};
 
 use crate::active_theme;
 use crate::files::{ask, open};
@@ -157,6 +157,55 @@ impl Shell {
         }
     }
 
+    /// `editor.action.toggleStickyScroll`: turns sticky scroll on or off in the user's settings.
+    /// A sticky line with the keyboard gives it back to the text.
+    pub fn toggle_sticky_scroll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        let enabled = !self.settings.editor.sticky_scroll.enabled;
+        if let Some(doc) = &self.document {
+            let view = doc.view.read(cx);
+            if view.sticky.focused {
+                let focus = view.focus.clone();
+                window.focus(&focus, cx);
+            }
+        }
+        self.set_user_setting("editor.stickyScroll.enabled", enabled, window, cx);
+    }
+
+    /// `updateValue` in the user's settings: writes the file and applies it. An open
+    /// `settings.json` with changes that are not saved stays as it is, as in VS Code.
+    fn set_user_setting(
+        &mut self,
+        key: &'static str,
+        value: bool,
+        window: &Window,
+        cx: &mut Context<Self>,
+    ) {
+        let Some(files) = &self.user_files else {
+            return;
+        };
+        let path = files.folder.join(SETTINGS);
+        let open = self
+            .document
+            .as_ref()
+            .filter(|doc| doc.path.as_ref() == Some(&path));
+        if open.is_some_and(|doc| doc.is_dirty(cx)) {
+            let message = "Unable to write into user settings because the file has unsaved \
+                           changes. Please save the user settings file first and then try again.";
+            self.start(window, cx, async move |_, cx| {
+                ask(cx, message, None, &["OK"]).await;
+            });
+            return;
+        }
+        self.start(window, cx, async move |shell, cx| {
+            let written = cx.background_spawn(async move { write_setting(&path, key, value) });
+            if let Err(error) = written.await {
+                ask(cx, &error, None, &["OK"]).await;
+                return;
+            }
+            let _ = shell.update_in(cx, |shell, window, cx| shell.reload_user_files(window, cx));
+        });
+    }
+
     /// `workbench.action.openSettingsJson`
     pub fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
         self.open_user_file(SETTINGS, NEW_SETTINGS, window, cx);
@@ -192,6 +241,20 @@ impl Shell {
     }
 }
 
+/// Changes one setting in the file, or makes the file with it.
+fn write_setting(path: &Path, key: &str, value: bool) -> Result<(), String> {
+    let text = match fs::read(path) {
+        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
+        Err(err) if err.kind() == io::ErrorKind::NotFound => String::new(),
+        Err(err) => return Err(err.to_string()),
+    };
+    let text = set_setting(&text, key, value)?;
+    if let Some(folder) = path.parent() {
+        fs::create_dir_all(folder).map_err(|err| err.to_string())?;
+    }
+    fs::write(path, text).map_err(|err| err.to_string())
+}
+
 /// Writes a new file. One that exists stays as it is.
 fn create(path: &Path, content: &str) -> io::Result<()> {
     if let Some(folder) = path.parent() {
```

`crates/ui/src/editor_sticky.rs`, the rest:

```diff
diff --git a/crates/ui/src/editor_sticky.rs b/crates/ui/src/editor_sticky.rs
index 8b16d52..e4ada79 100644
--- a/crates/ui/src/editor_sticky.rs
+++ b/crates/ui/src/editor_sticky.rs
@@ -1,9 +1,9 @@
 //! Sticky scroll in the view: the first lines of the scopes the top of the view is in stay at the
 //! top, with their numbers and folding controls. A click goes to the line, Shift shows where its
-//! scope ends, and the scopes are found again on a background thread a moment after the text
-//! changes. Follows VS Code 1.150.0's
+//! scope ends, the keys can go through them, and the scopes are found again on a background
+//! thread a moment after the text changes. Follows VS Code 1.150.0's
 //! `src/vs/editor/contrib/stickyScroll/browser/{stickyScrollController.ts,stickyScrollWidget.ts,
-//! stickyScroll.css}` (MIT, Copyright (c) Microsoft Corporation).
+//! stickyScroll.css,stickyScrollActions.ts}` (MIT, Copyright (c) Microsoft Corporation).
 
 use std::rc::Rc;
 use std::time::Duration;
@@ -11,9 +11,9 @@ use std::time::Duration;
 use buffer::{Position, Selection};
 use editor::{Affinity, LineNumbers, ShowFoldingControls, StickyLines, display_offset_from};
 use gpui::{
-    App, AppContext, Bounds, BoxShadow, ContentMask, Context, Corners, CursorStyle, Hitbox,
-    HitboxBehavior, Modifiers, Pixels, Point, ShapedLine, Task, TextAlign, Window, fill, point, px,
-    rgba, size,
+    App, AppContext, BorderStyle, Bounds, BoxShadow, ContentMask, Context, Corners, CursorStyle,
+    Edges, FocusHandle, Hitbox, HitboxBehavior, Modifiers, Pixels, Point, ShapedLine, Task,
+    TextAlign, Window, fill, point, px, quad, rgba, size,
 };
 
 use crate::active_theme::Theme;
@@ -25,8 +25,16 @@ use crate::editor_view::{EditorView, Reveal, VERTICAL_SCROLLBAR_WIDTH, shape};
 /// after a change, and its model provider waits 300 ms more.
 pub const STICKY_DELAY: Duration = Duration::from_millis(350);
 
+/// The commands of the sticky lines, which `EditorView::run_sticky` runs.
+pub const STICKY_COMMANDS: [&str; 5] = [
+    "editor.action.focusStickyScroll",
+    "editor.action.selectNextStickyScrollLine",
+    "editor.action.selectPreviousStickyScrollLine",
+    "editor.action.goToFocusedStickyScrollLine",
+    "editor.action.selectEditor",
+];
+
 /// What sticks, between frames.
-#[derive(Default)]
 pub struct StickyState {
     /// The lines that stick, as found last: while the scopes of an edited text are found again,
     /// these stay.
@@ -42,6 +50,58 @@ pub struct StickyState {
     pub task: Option<Task<()>>,
     /// The sticky lines as last drawn, for the keys.
     pub frame: Option<Rc<StickyFrame>>,
+    /// Has the keyboard after `editor.action.focusStickyScroll`, until the focus goes elsewhere.
+    pub focus: FocusHandle,
+    /// Whether it has: `stickyScrollFocused`.
+    pub focused: bool,
+    /// The line that has, while there are sticky lines: `_focusedStickyElementIndex`.
+    pub focused_index: Option<usize>,
+}
+
+impl StickyState {
+    pub fn new(focus: FocusHandle) -> Self {
+        Self {
+            shown: StickyLines::default(),
+            show_end: None,
+            top: 0.0,
+            press: None,
+            task: None,
+            frame: None,
+            focus,
+            focused: false,
+            focused_index: None,
+        }
+    }
+
+    /// The lines drawn: the end of a scope in place of the line Shift is over.
+    fn drawn(&self) -> Vec<usize> {
+        let mut lines = self.shown.starts.clone();
+        if let Some(index) = self.show_end.filter(|&index| index < lines.len()) {
+            lines[index] = self.shown.ends[index];
+        }
+        lines
+    }
+
+    /// `_renderStickyScroll` with the focus: the focused line stays focused while it sticks, or
+    /// else the last one is.
+    fn update(&mut self, lines: StickyLines) {
+        let before = self.drawn();
+        let focused_line = self
+            .focused_index
+            .and_then(|index| before.get(index).copied());
+        self.shown = lines;
+        if !self.focused {
+            return;
+        }
+        let count = self.shown.starts.len();
+        self.focused_index = if count == 0 {
+            None
+        } else if focused_line.is_some_and(|line| self.drawn().contains(&line)) {
+            self.focused_index
+        } else {
+            Some(count - 1)
+        };
+    }
 }
 
 /// A part of a sticky line.
@@ -88,6 +148,8 @@ pub struct StickyFrame {
     pub gutter: Hitbox,
     pub controls: ShowFoldingControls,
     pub rows: Vec<StickyRow>,
+    /// The line with the keyboard, outlined.
+    pub focused: Option<usize>,
 }
 
 /// Where the gutter of the editor puts its parts.
@@ -184,18 +246,15 @@ impl EditorView {
     ) -> Option<StickyFrame> {
         let font = self.font.clone()?;
         let line_height = f64::from(font.line_height);
-        if let Some(lines) = self.editor.sticky_lines(&self.scroll, line_height) {
-            self.sticky.shown = lines;
-        }
         if self.scroll.top() != self.sticky.top {
             self.sticky.top = self.scroll.top();
             self.sticky.show_end = None;
         }
-        let shown = &self.sticky.shown;
-        let mut lines = shown.starts.clone();
-        if let Some(index) = self.sticky.show_end.filter(|&index| index < lines.len()) {
-            lines[index] = shown.ends[index];
+        if let Some(lines) = self.editor.sticky_lines(&self.scroll, line_height) {
+            self.sticky.update(lines);
         }
+        let shown = &self.sticky.shown;
+        let mut lines = self.sticky.drawn();
         // `_findRenderingData`: lines past the end of an edited text are not drawn.
         let line_count = self.editor.buffer().line_count();
         if let Some(past) = lines.iter().position(|&line| line > line_count) {
@@ -329,6 +388,7 @@ impl EditorView {
             gutter: gutter_hitbox,
             controls: gutter.controls,
             rows,
+            focused: self.sticky.focused_index.filter(|_| self.sticky.focused),
         })
     }
 
@@ -366,6 +426,8 @@ impl EditorView {
 
     /// `_reveaInEditor`: puts the cursor there and gives the editor the focus.
     fn go_to(&mut self, at: Position, reveal: Reveal, window: &mut Window, cx: &mut Context<Self>) {
+        self.sticky.focused = false;
+        self.sticky.focused_index = None;
         self.editor.set_selections(&[Selection::cursor(at)]);
         self.changed(reveal, cx);
         let focus = self.focus.clone();
@@ -395,6 +457,79 @@ impl EditorView {
         self.changed(Reveal::Nothing, cx);
     }
 
+    /// The sticky lines can have the keyboard: `stickyScrollVisible`.
+    pub(crate) fn sticky_visible(&self) -> bool {
+        self.sticky.frame.is_some()
+    }
+
+    /// Runs a command of the sticky lines. Returns false when it is not one.
+    pub(crate) fn run_sticky(
+        &mut self,
+        id: &str,
+        window: &mut Window,
+        cx: &mut Context<Self>,
+    ) -> bool {
+        if !STICKY_COMMANDS.contains(&id) {
+            return false;
+        }
+        let focused = self.sticky.focused;
+        match id {
+            // `config.editor.stickyScroll.enabled && stickyScrollVisible`.
+            "editor.action.focusStickyScroll" => {
+                if self.editor.options().sticky_scroll.enabled && self.sticky_visible() {
+                    self.focus_sticky(window, cx);
+                }
+            }
+            "editor.action.selectNextStickyScrollLine" if focused => self.move_sticky_focus(1, cx),
+            "editor.action.selectPreviousStickyScrollLine" if focused => {
+                self.move_sticky_focus(-1, cx);
+            }
+            "editor.action.goToFocusedStickyScrollLine" if focused => {
+                let lines = self.sticky.drawn();
+                if let Some(&line) = self.sticky.focused_index.and_then(|index| lines.get(index)) {
+                    self.go_to(Position::new(line, 1), Reveal::All, window, cx);
+                }
+            }
+            "editor.action.selectEditor" if focused => {
+                let focus = self.focus.clone();
+                window.focus(&focus, cx);
+            }
+            _ => return false,
+        }
+        true
+    }
+
+    /// `focus`: the last sticky line has the keyboard.
+    fn focus_sticky(&mut self, window: &mut Window, cx: &mut Context<Self>) {
+        if self.sticky.focused {
+            return;
+        }
+        self.sticky.focused = true;
+        self.sticky.focused_index = self.sticky.drawn().len().checked_sub(1);
+        let focus = self.sticky.focus.clone();
+        window.focus(&focus, cx);
+        cx.notify();
+    }
+
+    /// `focusNext` and `focusPrevious`.
+    fn move_sticky_focus(&mut self, by: isize, cx: &mut Context<Self>) {
+        let count = self.sticky.drawn().len();
+        if let Some(index) = self.sticky.focused_index
+            && let Some(next) = index.checked_add_signed(by).filter(|&next| next < count)
+        {
+            self.sticky.focused_index = Some(next);
+            cx.notify();
+        }
+    }
+
+    /// The focus went elsewhere: `_disposeFocusStickyScrollStore`.
+    pub(crate) fn check_sticky_focus(&mut self, window: &Window) {
+        if self.sticky.focused && !self.sticky.focus.is_focused(window) {
+            self.sticky.focused = false;
+            self.sticky.focused_index = None;
+        }
+    }
+
     /// Shift went down or up: VS Code's `KEY_DOWN` and `KEY_UP` listeners.
     pub(crate) fn sticky_modifiers(
         &mut self,
@@ -495,6 +630,18 @@ pub(crate) fn paint_sticky(
                         );
                     });
                 }
+                // The outline of a focused element in the workbench: 1 px, inside.
+                if frame.focused == Some(index) {
+                    let outline = quad(
+                        row.text.bounds,
+                        Corners::default(),
+                        rgba(0),
+                        Edges::all(px(1.0)),
+                        rgba(colors.focus_border),
+                        BorderStyle::Solid,
+                    );
+                    window.paint_quad(outline);
+                }
             }
         },
     );
```

`crates/ui/src/commands.rs`, the rest:

```diff
diff --git a/crates/ui/src/commands.rs b/crates/ui/src/commands.rs
index e8cd40a..bb7e5a7 100644
--- a/crates/ui/src/commands.rs
+++ b/crates/ui/src/commands.rs
@@ -268,6 +268,10 @@ const COMMANDS: &[(&str, Command)] = &[
         "editor.foldLevel7",
         Edit(|e| e.fold_level(7), Reveal::LastInCenter),
     ),
+    (
+        "editor.action.toggleStickyScroll",
+        Command::Window(Shell::toggle_sticky_scroll),
+    ),
     (
         "workbench.action.files.newUntitledFile",
         Command::Window(Shell::new_file),
@@ -328,7 +332,7 @@ impl EditorView {
             // Alt+F4 has to work always, as in every window.
             return id != "workbench.action.closeWindow";
         }
-        if self.run_find(id, args, window, cx) {
+        if self.run_sticky(id, window, cx) || self.run_find(id, args, window, cx) {
             return true;
         }
         match find(id) {
```

`crates/ui/src/editor_view.rs`:

```diff
diff --git a/crates/ui/src/editor_view.rs b/crates/ui/src/editor_view.rs
index e0c90ec..88fb225 100644
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -205,7 +205,7 @@ impl EditorView {
             bracketing: None,
             folding: None,
             fold_press: None,
-            sticky: StickyState::default(),
+            sticky: StickyState::new(cx.focus_handle()),
         }
     }
 
@@ -757,8 +757,16 @@ impl EditorView {
     /// The editor has the focus also when its find widget has it; its text only when it has.
     fn key_context(&self, window: &Window) -> KeyContext {
         let mut context = KeyContext::default();
-        for key in ["editorFocus", "inputFocus", "textInputFocus"] {
-            context.add(key);
+        context.add("editorFocus");
+        // A sticky line is no input.
+        if self.sticky.focused {
+            context.add("stickyScrollFocused");
+        } else {
+            context.add("inputFocus");
+            context.add("textInputFocus");
+        }
+        if self.sticky_visible() {
+            context.add("stickyScrollVisible");
         }
         if self.focus.is_focused(window) {
             context.add("editorTextFocus");
@@ -1395,6 +1403,7 @@ impl Render for EditorView {
             self.restart_blink(cx);
         }
         self.widget_focused = self.focus.contains_focused(window, cx) && window.is_window_active();
+        self.check_sticky_focus(window);
         self.parse(cx);
         self.find_brackets(cx);
         self.find_folds(cx);
@@ -1429,6 +1438,8 @@ impl Render for EditorView {
                 .size_full(),
             )
             .children(find_widget::find_widget(self, window, cx))
+            // What has the keyboard while a sticky line has it.
+            .child(div().track_focus(&self.sticky.focus))
     }
 }
 
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test --workspace`
Expect: all pass, among them the 3 new tests of `user_files`, the 2 new of `editor_sticky` and the new one of `json`.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/settings crates/ui
git commit -m "feat(ui): toggle sticky scroll and go through its lines with the keys, as VS Code does"
```

---

### Task 5: Review, check against VS Code, measure, update the documents, open the PR

**Files:**
- Modify: `README.md`, `docs/design/XSCode design document.md`, this plan ("Changes made while building")

**Interfaces:**
- Consumes: the app from Task 4; the `bench` program from P04; VS Code 1.150.0 in `D:\bench\vscode-1.150.0`.
- Produces: the comparison with VS Code, the measured P18 row, and the PR.

- [ ] **Step 1: Review**

Run `/code-review` on `main..HEAD` with this plan as the intent. Fix what holds up, each with a test that fails first, and record it under "Changes made while building". Check a finding against VS Code's source (or TypeScript's, or rust-analyzer's) before acting on it.

- [ ] **Step 2: The "done when": the sticky lines against VS Code's**

If `D:\bench\vscode-1.150.0\Code.exe` is missing (it is on this machine), download and unpack the pinned release as the first block of `scripts/bench-vscode.ps1` does (`https://update.code.visualstudio.com/1.150.0/win32-x64-archive/stable`); the rest of that script, the WSL profiles, is not needed here. Install rust-analyzer for the comparison only:

```powershell
$code = 'D:\bench\vscode-1.150.0\bin\code.cmd'
& $code --extensions-dir D:\bench\p18\extensions --install-extension rust-lang.rust-analyzer
```

Copy two files to `D:\bench\p18\`: `crates/editor/src/sticky.rs` as `sample.rs` and VS Code's `src/vs/editor/contrib/stickyScroll/browser/stickyScrollController.ts` as `sample.ts`. Make `D:\bench\p18\Cargo.toml` a package with `sample.rs` as its `lib` path, so rust-analyzer loads it. Give both apps the same settings: `"workbench.colorTheme": "Dark Modern"`, `"editor.wordWrap": "off"`, `"window.restoreWindows": "none"`, `"workbench.startupEditor": "none"`, `"workbench.welcomePage.experimentalOnboarding": false`. For VS Code, put them in `D:\bench\p18\vscode-profile\User\settings.json` and start it with `Code.exe --user-data-dir D:\bench\p18\vscode-profile --extensions-dir D:\bench\p18\extensions --new-window D:\bench\p18 <file>`; wait until rust-analyzer has loaded the package. For xscode, use `--user-data-dir D:\bench\p18\xscode-profile`.

For each file, with both windows on the leftmost screen and of the same size: place each window with `SetWindowPos`, scroll it by posting `WM_MOUSEWHEEL` to it (one notch is 50 px in both apps), and capture it with `PrintWindow` (`PW_RENDERFULLCONTENT`) from a hidden PowerShell process. Neither needs the mouse, the keyboard or the foreground. Do this at 10, 20, 40, 80 and 160 notches from the top, and save the images as `D:\bench\p18\<file>-<notches>-vscode.png` and `-xscode.png`. If VS Code does not scroll from a posted message, open it with `--goto <file>:<line>` at the line xscode has at the top instead. Compare the numbers of the sticky lines, and where the last one is pushed up. Every difference is a bug unless it is one of the decisions above; fix each with a test that fails first, and record it.

- [ ] **Step 3: Measure startup and idle use**

If `D:\bench\p18.json` is missing, write it:

```json
{
  "scenarios": [
    {
      "name": "xscode-app",
      "exe": "D:\\dev\\xscode\\target\\release\\app.exe",
      "args": ["--user-data-dir", "D:\\bench\\profiles\\xscode\\user-data", "D:\\dev\\xscode\\crates\\editor\\src\\sticky.rs"],
      "title": "sticky.rs"
    }
  ]
}
```

Then:

```powershell
cargo build --release -p app -p bench
$bench = 'D:\dev\xscode\target\release\bench.exe'
& $bench startup --config D:\bench\p18.json --scenario xscode-app --out D:\bench\results\p18.jsonl
& $bench idle --config D:\bench\p18.json --scenario xscode-app --out D:\bench\results\p18.jsonl
& $bench report D:\bench\results\p18.jsonl
```

Expect: memory ≤ 279 MiB, idle CPU ≤ 0.59 %, startup ≤ 3860 ms. P17 had 608 ms, 63 MiB and 0.13 % (with `p12.json`, which no longer exists; say so with the numbers). The idle runs take about 21 minutes; leave the machine alone. If one is over its target, stop and report.

- [ ] **Step 4: Update the documents**

In the design document, below the "Our app, P17" row, with the measured values:

```markdown
| Our app, P18 (sticky scroll, a Rust file) | <startup median> (<min>–<max>) | – | <idle MiB> | <peak MiB> | – | <idle CPU %> | – |
```

In the design document's "Syntax and looks" section, after the "Brackets, as built in P17" bullet, add:

```markdown
- **Sticky scroll, as built in P18:** the scopes come from the outline of the tree, made as TypeScript's navigation tree, rust-analyzer's file structure and the JSON language service make theirs, else from the foldable ranges of the tree, else from the indentation, as `editor.stickyScroll.defaultModel` orders them; found on a background thread a moment after each change; VS Code's model, widget, mouse, keys and toggle, ported. Go to Definition from a sticky line waits for language servers.
```

In `README.md`:

- Under **Works today**, add at the end:

```markdown
- Sticky scroll as in VS Code: the lines of the scopes you are in stay at the top, from the outline in Rust, TypeScript, JavaScript and JSON, and from folding or indentation elsewhere
```

- Replace "**Next:** sticky scroll." with "**Next:** icon themes."
- In the performance table, put the new startup, memory and CPU.
- In the roadmap, set M2 to "In progress: 5 of 6 phases done".

- [ ] **Step 5: Final checks**

Run, all must pass: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check bans licenses sources`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`, `cargo build -p app; pwsh -NoProfile -File scripts/check-window-restore.ps1; pwsh -NoProfile -File scripts/check-hot-exit.ps1`.

- [ ] **Step 6: Commit, push, open the PR**

```powershell
git add README.md docs
git commit -m "docs: record the P18 sticky scroll decisions and measurements"
git push -u origin feat/p18-sticky-scroll
```

Open the PR with `gh pr create`, using the `writing-commits-and-prs` skill: what changed, the decisions above, the comparison with VS Code, and the measurements. No co-author or attribution lines in the commits. Wait for CI (fmt, linux, windows, deny, advisories). Merge only with the user's go-ahead: squash-merge with the title "P18: sticky scroll (#<number>)", then delete the branch locally and on `origin`, delete `wip/p18-plan`, and pull `main`.

---

## Done when

- In TypeScript and Rust files, at each scroll position of Task 5 Step 2, the same lines stick as in VS Code 1.150.0 (with rust-analyzer for Rust), pushed up the same way.
- VS Code's sticky scroll tests pass as ported (`crates/editor/tests/sticky_scroll.rs`), and the outline of each language is as its source makes it (`crates/syntax/tests/outline.rs`).
- A click, Shift+click, Shift over a line, the chevrons, `editor.action.focusStickyScroll` with its keys, and `editor.action.toggleStickyScroll` work as in VS Code (`crates/ui/src/editor_sticky.rs`, `crates/ui/src/user_files/tests.rs`).
- Idle CPU, memory and startup stay within the targets.

## Not in this phase

- **Go to Definition** from a sticky line (Ctrl+click): needs language servers.
- **The sticky scroll context menu** and the View menu's "Sticky Scroll" entry: there are no context menus or menu bar yet. The toggle runs from `keybindings.json` until the command palette comes.
- **Outlines from language servers**, and the parts of TypeScript's navigation tree not ported (merged declarations, ES5 classes, JSDoc `@typedef`s).
- **Sticky scroll in other views** (VS Code's tree and terminal sticky scroll) and the peek view's colors: there are none of those views yet.
- **`getViewRangeWithCursorPadding`:** no command here passes `revealCursor` to `editorScroll`.

## Changes made while building

- **Branch.** Tasks 1–4 were not applied again from the blocks: `feat/p18-sticky-scroll` was made from `wip/p18-plan`, whose four commits the blocks were generated from, with the same messages. The suite passed there before Task 5 started.
- **Review (Task 5 Step 1).** `/code-review` (high) on `main..HEAD` found five things. Four held up and were fixed, each with a test that failed first:
  - A JSON text starting with a comment, as `keybindings.json` does, had no outline: the comment is a named child of the root, and was taken for the value. The first child that is not a comment is the value now (`json_after_a_leading_comment`).
  - The outline's walks (TypeScript's navtree, rust-analyzer's structure, JSON's symbols) recursed once per tree level, so a generated file with a long `a + b + ...` chain overflowed the stack of GPUI's background thread and ended the app. They stop at depth 256 (`MAX_DEPTH`), which a debug build walks within std's 2 MiB thread stack; no written code nests that deep (`a_very_deep_tree_does_not_overflow_the_stack`). Not ported from anywhere: TypeScript's and rust-analyzer's own walks recurse too.
  - A tab size change while a sticky job ran: the job came back with the same text version and was taken as current. A change of tab size now also drops the running job, as a change of settings does, but what sticks stays until the scopes are found again (`a_tab_size_change_during_a_job_finds_the_scopes_again`).
  - `editor.action.toggleStickyScroll` with `settings.json` open and saved wrote the file behind the open document, which still showed the old text and would have put it back on the next save. As VS Code's `ConfigurationEditing` edits the open model and saves it, the change now goes into the open document as one edit, and it is saved (`toggling_with_the_settings_file_open_changes_it_there`).
  - Not changed: with a view under two lines tall, `round(lines / 4)` is 0 and no line limit applies. VS Code's `findScrollWidgetState` does the same (`startLineNumbers.length === maxNumberStickyLines` with `_maxStickyLines = Math.round(theoreticalLines * .25)`).
- **Comparison with VS Code (Task 5 Step 2).** VS Code also got `"security.workspace.trust.enabled": false` (in Restricted Mode rust-analyzer does not start), `"editor.codeLens": false` (rust-analyzer's lenses add rows, which moves the scroll), and the chat turned off. A window placed over VS Code stops it painting and scrolling, so each app was captured with the other closed. At 10, 20, 40, 80 and 160 notches, in `sample.rs` and `sample.ts`, the same lines stuck as in VS Code 1.150.0 (with rust-analyzer 0.3.3154), pushed up the same way, before and after the fixes.
- **Measurements (Task 5 Step 3).** With `D:\bench\p18.json` (a new profile, `crates/editor/src/sticky.rs` open), as `p12.json`, which P17 used, is not on this machine: startup 126 ms (114–150), idle memory 51 MiB (peak 51), idle CPU 0.25 % of a core, all within the targets. Not comparable with P17's 608 ms, 63 MiB and 0.13 %, which were measured with another config on another checkout. The CPU differed by run: 47 ms in the first five minutes, 765 and 781 ms in the next two.

## Self-review (2026-12-18)

1. **Spec coverage.** "Scope headers pinned while scrolling": Task 2 finds which lines stick (VS Code's model and its four tests), Task 3 draws them over the text and handles the mouse, Task 4 adds the toggle and the keys. "Works in TypeScript and Rust": Task 1's outline for both (and TSX, JavaScript, JSON), checked against VS Code on the same files in Task 5 Step 2. "Derived from the tree-sitter tree, with indentation-based fallbacks": Task 1 walks the tree; Task 2 falls back on the tree's foldable ranges and then the indentation (`scopes_come_from_the_outline_then_the_folds_then_the_indentation`). Both interaction choices of the user: Tasks 3 and 4, each part with a test.
2. **Placeholders.** Only the `<…>` values in Task 5 Step 4, which are measured in Step 3, and the PR number.
3. **Names.** The code blocks were generated from the four task commits on `wip/p18-plan`. Each commit was built, linted and tested: at the last one, 989 tests passed and clippy was clean with `-D warnings`. `cargo deny` and the GPUI boundary check run in Task 5 Step 5. The Interfaces blocks were checked against the commits; `go_to` is made in Task 3 and used by Task 4's `goToFocusedStickyScrollLine`, and Task 4 adds the focus to `StickyState`, which Task 3 makes.
4. **Order.** Each task needs only the tasks before it. Task 2 uses Task 1's outline. Task 3 uses Task 2's lines and job. Task 4 uses Task 3's widget and its frame.
