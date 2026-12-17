# P07 Text Rendering Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** The editor area draws a text buffer with line numbers in VS Code's font and layout, and a 10k-line file scrolls smoothly.

**Architecture:** The UI-free `editor` crate holds the rules: font settings, gutter layout, scroll position, scrollbar maths, and what a line looks like on screen. In `ui`, a new `EditorView` shapes and paints only the visible lines with GPUI. `app` takes a file path on the command line until P09 can open files.

**Tech stack:** Rust 1.100.1, GPUI 0.3.0, the `buffer` crate from P06. No new external crates.

**Design source:** `docs/design/XSCode design document.md`: P07 row ("Draw the buffer, scrolling, line numbers, font settings" / "A 10k-line file scrolls smoothly"), Workbench ("Same sizes and keybindings as VS Code"), Subsystem designs ("Only the `ui` crate depends on GPUI"), Rules for every phase ("phases that touch rendering, files or memory re-run the P04 benchmarks").

## Decisions made while planning

From the design document, VS Code's source and GPUI's source. None was put to the user separately, so change them in review.

| Question | Answer |
| --- | --- |
| Opening a file | `app.exe <file>` reads one UTF-8 file straight from disk. This skips the `Backend` trait until P09, which replaces it. Without it, P07 has nothing to show in the app. |
| Font settings | Family, size, weight, line height and ligatures, with VS Code's defaults and limits. They are set in code until `settings.json` comes in P10. |
| Letter spacing | Left out: no setting for it was found in GPUI's text API. |
| What "smoothly" means | Scrolling 10k lines for 10 s, at most 1 % of frames take longer than 1.5 screen refreshes. |
| Scrollbars | VS Code's sizes, colours, dragging and click-to-jump. They show while the mouse is over the editor, without VS Code's fade or scroll shadow. |
| Starting a drag | The content stays where it is. VS Code can jump a few lines there because it rounds the slider position. |
| Very long lines | Cut at 10,000 characters with `…`, where VS Code shows a "Show more" button. |
| Space left of the text | The glyph margin and folding column are reserved now, so text does not move when P16 fills them. |

## Amendments made while executing

- **Line numbers get room for 3 digits, not 5.** VS Code's editor defaults to 5, but its workbench sets `lineNumbersMinChars` to 3 for files (`textEditor.ts`), which the side-by-side check in Task 3 showed. `LayoutInput` has a `min_digits` field for it, so the ported tests keep their 5.
- **No frame limit for windows without focus.** GPUI draws those at 30 fps at most (`WindowOptions::inactive_frame_interval`), so the scroll test printed `NOT SMOOTH` whenever another window had the focus, and only then. The limit is now off for the app too: the wheel scrolls a window without focus as well, and an idle window draws nothing either way. Frames still follow the screen's refresh rate.
- **The app has its icon.** Asked for during execution. `crates/app/build.rs` draws `icons/xscode.svg` and `icons/xscode-dark.svg` into app.exe, and the window uses the one that shows on the taskbar's theme.
- **The caption buttons have Lucide's icons** instead of Windows' glyphs. Asked for during execution. They are drawn at 10 px with 1 px lines, on whole device pixels.
- **The app has its own dark theme** instead of VS Code's Dark Modern. Asked for during execution. `colors.rs` holds the whole palette; most of it waits for later phases.
- **From the code review:** a wheel set to "One screen at a time" scrolls one screen, long lines are read only as far as they are drawn, and arguments that start with one dash are not files.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `editor` stays UI-free and builds on Linux.
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Files that follow VS Code name the upstream file. Ported tests keep the MIT notice.
- Scroll positions are `f64`. 100 MB of text is about 27 million px high, where `f32` can no longer hold every pixel.
- Source files are LF. Use the Write tool, not `Set-Content`.
- Commits follow Conventional Commits, without tool attribution trailers, as in the existing history.
- `origin` is public. Benchmark configs and results stay in `D:\bench`.
- Commands are PowerShell 7 from `D:\repos\xscode`. On `could not open 'msvcrt.lib'`, enter the Visual Studio dev shell (`docs/reference/dev-environment.md`).
- Merging to `main` needs the user's go-ahead.

## Starting state (checked 2026-12-17)

| Need | State |
| --- | --- |
| `main` | Clean, level with `origin/main` at `4478679`. |
| `crates/editor` | Exists since P03 as an empty crate: one doc line in `src/lib.rs`, no dependencies. Already in `$uiFree`. |
| `crates/buffer` | Finished in P06. No crate depends on it yet. |
| `crates/ui` | `Shell` draws the empty workbench regions; the editor area has the debug selector `editor-area`. |
| `crates/app` | `parse_args` knows `--user-data-dir` and ignores everything else. |
| VS Code source | `.opensrc/vscode` at tag 1.150.0. |
| Code in this plan | **Not compiled yet.** It was checked by reading the GPUI 0.3.0 and VS Code 1.150.0 sources. Expect small compile fixes. If a design choice turns out wrong, stop and report. |

## File Map

| File | Change | Responsibility |
| --- | --- | --- |
| `crates/editor/src/options.rs` | Create | `EditorOptions`, `FontOptions` |
| `crates/editor/src/layout.rs` | Create | Widths of the gutter and text area |
| `crates/editor/src/display.rs` | Create | A line as drawn: tabs, control characters |
| `crates/editor/src/scroll.rs` | Create | Scroll position, visible lines, wheel steps |
| `crates/editor/src/scrollbar.rs` | Create | Slider size and position |
| `crates/editor/src/lib.rs` | Modify | Module list and exports |
| `crates/ui/src/editor_font.rs` | Create | Picks an installed font and measures it |
| `crates/ui/src/editor_view.rs` | Create | Draws the text and handles scrolling |
| `crates/ui/src/scroll_test.rs`, `crates/ui/examples/scroll.rs` | Create | Measure smoothness |
| `crates/ui/src/lib.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/colors.rs` | Modify | Options, the editor in the editor area, colours |
| `crates/app/src/main.rs` | Modify | The file argument |
| `Cargo.toml`, `crates/ui/Cargo.toml`, `Cargo.lock` | Modify | `ui` depends on `buffer` and `editor` |
| `docs/design/XSCode design document.md`, `docs/reference/benchmarks.md` | Modify | Results and how to measure scrolling |

---

### Task 1: Font settings, gutter layout and line text

**Files:**
- Create: `crates/editor/src/options.rs`, `crates/editor/src/layout.rs`, `crates/editor/src/display.rs`
- Modify: `crates/editor/src/lib.rs`
- Test: unit tests in the three new files

**Interfaces:**
- Consumes: the empty `editor` crate.
- Produces, from the crate root:
  - `EditorOptions { font: FontOptions, line_numbers: bool, tab_size: usize, scroll_beyond_last_line: bool }`, `Default`
  - `FontOptions { family: String, size: f32, weight: f32, line_height: f32, ligatures: bool }`, `Default`
  - `FontOptions::{families() -> Vec<String>, size_px() -> f32, weight_value() -> f32, line_height_px() -> f32}`
  - `LayoutInput`, `EditorLayout::compute(LayoutInput) -> EditorLayout`
  - `display_text(line: &str, tab_size: usize) -> String`

- [ ] **Step 1: Create the branch and commit this plan**

```powershell
git switch main
git pull --ff-only
git switch -c feat/p07-text-rendering
git add docs/plans/2026-12-17-p07-text-rendering.md
git commit -m "docs: plan P07 text rendering"
```

- [ ] **Step 2: Write the failing tests**

`crates/editor/src/lib.rs`:

```rust
//! Editor rules that need no window: settings, layout, scrolling and how a line is shown. Later
//! also cursors, selections, find and replace, and word wrap over a `buffer`.

mod display;
mod layout;
mod options;

pub use display::display_text;
pub use layout::{EditorLayout, LayoutInput};
pub use options::{EditorOptions, FontOptions};
```

End of `crates/editor/src/options.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn line_height(size: f32, line_height: f32) -> f32 {
        FontOptions { size, line_height, ..Default::default() }.line_height_px()
    }

    #[test]
    fn line_height_follows_the_font_size_unless_set() {
        assert_eq!(line_height(14.0, 0.0), 19.0);
        assert_eq!(line_height(12.0, 0.0), 16.0);
        assert_eq!(line_height(14.0, 1.5), 21.0, "below 8 it multiplies the font size");
        assert_eq!(line_height(14.0, 24.0), 24.0, "from 8 it is in pixels");
        assert_eq!(line_height(14.0, 0.1), 8.0, "never below 8 pixels");
        assert_eq!(line_height(14.0, 900.0), 150.0);
    }

    #[test]
    fn size_and_weight_stay_within_limits() {
        let font = |size, weight| FontOptions { size, weight, ..Default::default() };
        assert_eq!(font(0.0, 400.0).size_px(), 14.0);
        assert_eq!(font(2.0, 400.0).size_px(), 6.0);
        assert_eq!(font(500.0, 400.0).size_px(), 100.0);
        assert_eq!(font(14.0, 5000.0).weight_value(), 999.0);
    }

    #[test]
    fn families_end_with_the_defaults() {
        let families = |family: &str| {
            FontOptions { family: family.into(), ..Default::default() }.families()
        };
        assert_eq!(families("Consolas, 'Courier New', monospace"), ["Consolas", "Courier New"]);
        assert_eq!(
            families("\"Fira Code\", consolas"),
            ["Fira Code", "consolas", "Courier New"]
        );
        assert_eq!(families(""), ["Consolas", "Courier New"]);
    }
}
```

End of `crates/editor/src/layout.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    /// VS Code's `editorLayoutProvider.test.ts`, "EditorLayoutProvider" 1, 2 and 5 to 8 (MIT,
    /// Copyright (c) Microsoft Corporation), for the values this layout has.
    #[test]
    fn matches_vs_code() {
        // Width, line numbers, lines, digit width; then numbers width, text left, text width.
        let cases = [
            (1000.0, false, 9, 10.0, 0.0, 10.0, 990.0),
            (900.0, false, 9, 10.0, 0.0, 10.0, 890.0),
            (900.0, true, 9, 10.0, 50.0, 60.0, 840.0),
            (900.0, true, 99_999, 10.0, 50.0, 60.0, 840.0),
            (900.0, true, 999_999, 10.0, 60.0, 70.0, 830.0),
            (900.0, true, 999_999, 5.0, 30.0, 40.0, 860.0),
            (900.0, true, 999_999, 5.05, 30.0, 40.0, 860.0),
        ];
        for (width, line_numbers, line_count, digit_width, numbers, left, text) in cases {
            let layout = EditorLayout::compute(LayoutInput {
                width,
                glyph_margin_width: 0.0,
                line_numbers,
                line_count,
                digit_width,
                decorations_width: 10.0,
            });
            assert_eq!(layout.line_numbers_width, numbers);
            assert_eq!(layout.content_left, left);
            assert_eq!(layout.content_width, text);
        }
    }

    #[test]
    fn the_glyph_margin_moves_the_rest_right() {
        let layout = EditorLayout::compute(LayoutInput {
            width: 852.0,
            glyph_margin_width: 19.0,
            line_numbers: true,
            line_count: 10_000,
            digit_width: 8.4,
            decorations_width: EditorLayout::DECORATIONS_WIDTH,
        });
        assert_eq!(layout.line_numbers_left, 19.0);
        assert_eq!(layout.content_left, 87.0);
        assert_eq!(layout.content_width, 765.0);
    }

    #[test]
    fn a_narrow_editor_has_no_negative_width() {
        let layout = EditorLayout::compute(LayoutInput {
            width: 20.0,
            glyph_margin_width: 19.0,
            line_numbers: true,
            line_count: 1,
            digit_width: 8.0,
            decorations_width: 26.0,
        });
        assert_eq!(layout.content_width, 0.0);
    }
}
```

End of `crates/editor/src/display.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_reach_the_next_tab_stop() {
        assert_eq!(display_text("\tx", 4), "    x");
        assert_eq!(display_text("ab\tx", 4), "ab  x");
        assert_eq!(display_text("abcd\tx", 4), "abcd    x");
        assert_eq!(display_text("a\tx", 2), "a x");
    }

    #[test]
    fn wide_characters_count_as_two_columns_before_a_tab() {
        assert_eq!(display_text("漢\tx", 4), "漢  x");
        assert_eq!(display_text("📚\tx", 4), "📚  x");
    }

    #[test]
    fn control_characters_are_visible() {
        assert_eq!(display_text("a\0b\u{1b}\u{7f}", 4), "a\u{2400}b\u{241b}\u{2421}");
        assert_eq!(display_text("a\u{2028}b\u{feff}", 4), "a\u{fffd}b\u{fffd}");
        // Text that hides what the code does by reversing its direction.
        assert_eq!(display_text("a\u{202e}b", 4), "a[U+202E]b");
    }

    #[test]
    fn a_very_long_line_is_cut() {
        assert_eq!(display_text(&"x".repeat(10_000), 4).chars().count(), 10_000);
        let cut = display_text(&"x".repeat(10_001), 4);
        assert_eq!(cut.chars().count(), 10_001);
        assert!(cut.ends_with("x…"));
    }
}
```

- [ ] **Step 3: Run them, confirm they fail**

Run: `cargo test -p editor`
Expect: compile errors, `FontOptions`, `EditorLayout` and `display_text` not found.

- [ ] **Step 4: Implement**

Top of `crates/editor/src/options.rs`:

```rust
//! Editor settings, with VS Code 1.150.0's defaults and limits. Follows
//! `src/vs/editor/common/config/fontInfo.ts` and `editorOptions.ts`. They are read from
//! `settings.json` from P10 on.

const DEFAULT_FAMILIES: [&str; 2] = ["Consolas", "Courier New"];
const DEFAULT_FONT_SIZE: f32 = 14.0;
const GOLDEN_LINE_HEIGHT_RATIO: f32 = 1.35;
const MINIMUM_LINE_HEIGHT: f32 = 8.0;

#[derive(Debug, Clone, PartialEq)]
pub struct EditorOptions {
    pub font: FontOptions,
    /// `editor.lineNumbers`: on or off. Relative and interval need a cursor (P08).
    pub line_numbers: bool,
    pub tab_size: usize,
    pub scroll_beyond_last_line: bool,
}

impl Default for EditorOptions {
    fn default() -> Self {
        Self {
            font: FontOptions::default(),
            line_numbers: true,
            tab_size: 4,
            scroll_beyond_last_line: true,
        }
    }
}

/// The font settings as written by the user. The methods apply VS Code's limits.
#[derive(Debug, Clone, PartialEq)]
pub struct FontOptions {
    /// A list as in CSS: `'Fira Code', Consolas, monospace`.
    pub family: String,
    pub size: f32,
    pub weight: f32,
    /// 0: from the font size. Below 8: times the font size. Otherwise in pixels.
    pub line_height: f32,
    pub ligatures: bool,
}

impl Default for FontOptions {
    fn default() -> Self {
        Self {
            family: "Consolas, 'Courier New', monospace".into(),
            size: DEFAULT_FONT_SIZE,
            weight: 400.0,
            line_height: 0.0,
            ligatures: false,
        }
    }
}

impl FontOptions {
    /// The families to try, in order, ending with the defaults. `monospace` is dropped: it is a
    /// CSS keyword, not a Windows font.
    pub fn families(&self) -> Vec<String> {
        let named = self
            .family
            .split(',')
            .map(|name| name.trim().trim_matches(['"', '\'']))
            .filter(|name| !name.is_empty() && !name.eq_ignore_ascii_case("monospace"));
        let mut families: Vec<String> = Vec::new();
        for name in named.chain(DEFAULT_FAMILIES) {
            if !families.iter().any(|known| known.eq_ignore_ascii_case(name)) {
                families.push(name.to_owned());
            }
        }
        families
    }

    pub fn size_px(&self) -> f32 {
        if self.size == 0.0 {
            return DEFAULT_FONT_SIZE;
        }
        self.size.clamp(6.0, 100.0)
    }

    /// VS Code allows 1000; DirectWrite stops at 999.
    pub fn weight_value(&self) -> f32 {
        self.weight.clamp(1.0, 999.0)
    }

    pub fn line_height_px(&self) -> f32 {
        let set = self.line_height.clamp(0.0, 150.0);
        let height = if set == 0.0 {
            GOLDEN_LINE_HEIGHT_RATIO * self.size_px()
        } else if set < MINIMUM_LINE_HEIGHT {
            set * self.size_px()
        } else {
            set
        };
        height.round().max(MINIMUM_LINE_HEIGHT)
    }
}
```

Top of `crates/editor/src/layout.rs`:

```rust
//! Where the line numbers and the text go. Follows `EditorLayoutInfoComputer.computeLayout` in
//! VS Code 1.150.0's `src/vs/editor/common/config/editorOptions.ts`, without the minimap.

const LINE_NUMBERS_MIN_CHARS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutInput {
    pub width: f32,
    /// The line height, or 0 without a glyph margin.
    pub glyph_margin_width: f32,
    pub line_numbers: bool,
    pub line_count: usize,
    /// The width of the widest digit.
    pub digit_width: f32,
    pub decorations_width: f32,
}

/// Left to right: glyph margin, line numbers, decorations, text. In pixels from the left edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditorLayout {
    pub line_numbers_left: f32,
    pub line_numbers_width: f32,
    pub content_left: f32,
    pub content_width: f32,
}

impl EditorLayout {
    /// `lineDecorationsWidth` (10) and the folding controls (16).
    pub const DECORATIONS_WIDTH: f32 = 26.0;

    pub fn compute(input: LayoutInput) -> Self {
        let line_numbers_width = if input.line_numbers {
            let digits = input.line_count.max(1).ilog10() as usize + 1;
            (digits.max(LINE_NUMBERS_MIN_CHARS) as f32 * input.digit_width).round()
        } else {
            0.0
        };
        let content_left = input.glyph_margin_width + line_numbers_width + input.decorations_width;
        Self {
            line_numbers_left: input.glyph_margin_width,
            line_numbers_width,
            content_left,
            content_width: (input.width - content_left).max(0.0),
        }
    }
}
```

Top of `crates/editor/src/display.rs`:

```rust
//! A line as it is drawn. Follows the character loop in VS Code 1.150.0's
//! `src/vs/editor/common/viewLayout/viewLineRenderer.ts`.

use std::fmt::Write;

/// `editor.stopRenderingLineAfter`.
const MAX_CHARS: usize = 10_000;

/// The text to draw for a line: tabs as spaces, control characters visible, and cut with `…` when
/// it is very long. The result has no line breaks or control characters.
pub fn display_text(line: &str, tab_size: usize) -> String {
    let tab_size = tab_size.max(1);
    let mut text = String::with_capacity(line.len());
    let mut column = 0;
    for (index, c) in line.chars().enumerate() {
        if index == MAX_CHARS {
            text.push('…');
            break;
        }
        column += match c {
            '\t' => {
                let width = tab_size - column % tab_size;
                text.extend(std::iter::repeat_n(' ', width));
                width
            }
            '\0'..='\u{1f}' => {
                // Unicode has a picture for each of these, in the same order.
                text.push(char::from_u32(0x2400 + c as u32).unwrap_or('\u{fffd}'));
                1
            }
            '\u{7f}' => {
                text.push('\u{2421}');
                1
            }
            '\u{85}' | '\u{2028}' | '\u{2029}' | '\u{feff}' => {
                text.push('\u{fffd}');
                1
            }
            '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
            | '\u{200e}'..='\u{200f}'
            | '\u{61c}' => {
                // Writing to a String cannot fail.
                let _ = write!(text, "[U+{:04X}]", c as u32);
                8
            }
            _ => {
                text.push(c);
                if is_wide(c) { 2 } else { 1 }
            }
        };
    }
    text
}

/// VS Code's `isFullWidthCharacter`, plus characters that take two UTF-16 units there.
fn is_wide(c: char) -> bool {
    c.len_utf16() == 2
        || matches!(
            c,
            '\u{2e80}'..='\u{d7af}'
                | '\u{f900}'..='\u{faff}'
                | '\u{ff01}'..='\u{ff5e}'
                | '\u{ffe0}'..='\u{ffe6}'
        )
}
```

- [ ] **Step 5: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo test -p editor`, `cargo clippy -p editor --all-targets -- -D warnings`
Expect: 10 tests pass, no warnings.

- [ ] **Step 6: Commit**

```powershell
git add crates/editor
git commit -m "feat(editor): add font settings, gutter layout and line text as in VS Code"
```

---

### Task 2: Scroll position and scrollbars

**Files:**
- Create: `crates/editor/src/scroll.rs`, `crates/editor/src/scrollbar.rs`
- Modify: `crates/editor/src/lib.rs`
- Test: unit tests in both new files

**Interfaces:**
- Consumes: nothing from Task 1.
- Produces, from the crate root:
  - `ScrollSize { view_width, view_height, content_width, content_height: f64 }`, `Default`
  - `Scroll`, `Default`; `left()`, `top() -> f64`; `size() -> ScrollSize`; `set_size(ScrollSize)`; `scroll_to(left, top) -> bool`; `scroll_by(dx, dy) -> bool`
  - `visible_lines(&Scroll, line_height: f64, line_count: usize) -> Range<usize>`; lines start at 1, end excluded
  - `wheel_scroll(dx: f64, dy: f64, fast: bool) -> (f64, f64)`, `WHEEL_LINE: f64`
  - `Scrollbar::new(view, content, position, opposite: f64) -> Option<Scrollbar>`; `slider_size()`, `slider_position()`, `position_for_click(offset)`, `distance_for_drag(delta) -> f64`

- [ ] **Step 1: Write the failing tests**

Replace the module list in `crates/editor/src/lib.rs`:

```rust
mod display;
mod layout;
mod options;
mod scroll;
mod scrollbar;

pub use display::display_text;
pub use layout::{EditorLayout, LayoutInput};
pub use options::{EditorOptions, FontOptions};
pub use scroll::{Scroll, ScrollSize, WHEEL_LINE, visible_lines, wheel_scroll};
pub use scrollbar::Scrollbar;
```

End of `crates/editor/src/scroll.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn scroll(content_width: f64, content_height: f64) -> Scroll {
        let mut scroll = Scroll::default();
        scroll.set_size(ScrollSize {
            view_width: 100.0,
            view_height: 50.0,
            content_width,
            content_height,
        });
        scroll
    }

    #[test]
    fn stays_within_the_content() {
        let mut scroll = scroll(300.0, 1000.0);
        assert!(scroll.scroll_by(-5.0, 20.0));
        assert_eq!((scroll.left(), scroll.top()), (0.0, 20.0));
        assert!(scroll.scroll_to(1e12, 1e12));
        assert_eq!((scroll.left(), scroll.top()), (200.0, 950.0));
        assert!(!scroll.scroll_by(1.0, 1.0), "already at the end");
    }

    #[test]
    fn shrinking_content_moves_the_position_back() {
        let mut scroll = scroll(300.0, 1000.0);
        scroll.scroll_to(200.0, 950.0);
        scroll.set_size(ScrollSize { content_width: 50.0, content_height: 500.0, ..scroll.size() });
        assert_eq!((scroll.left(), scroll.top()), (0.0, 450.0));
    }

    #[test]
    fn visible_lines_include_partly_visible_ones() {
        let mut scroll = scroll(100.0, 1000.0);
        assert_eq!(visible_lines(&scroll, 10.0, 100), 1..6);
        scroll.scroll_to(0.0, 5.0);
        assert_eq!(visible_lines(&scroll, 10.0, 100), 1..7);
        scroll.scroll_to(0.0, 10.0);
        assert_eq!(visible_lines(&scroll, 10.0, 100), 2..7);
        assert_eq!(visible_lines(&scroll, 10.0, 3), 2..4, "stops at the last line");
    }

    #[test]
    fn every_pixel_counts_in_a_huge_file() {
        let mut scroll = scroll(100.0, 27_000_000.0);
        scroll.scroll_to(0.0, 20_000_001.0);
        assert_eq!(scroll.top(), 20_000_001.0);
    }

    #[test]
    fn the_wheel_moves_along_one_axis() {
        assert_eq!(wheel_scroll(1.0, -30.0, false), (0.0, 30.0));
        assert_eq!(wheel_scroll(-30.0, 1.0, false), (30.0, 0.0));
        assert_eq!(wheel_scroll(0.0, -30.0, true), (0.0, 150.0));
    }
}
```

End of `crates/editor/src/scrollbar.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    /// VS Code's `scrollbarState.test.ts`, "inflates slider size" (MIT, Copyright (c) Microsoft
    /// Corporation).
    #[test]
    fn inflates_slider_size() {
        let bar = Scrollbar::new(339.0, 42423.0, 32787.0, 0.0).unwrap();
        assert_eq!(bar.slider_size(), 20.0);
        assert_eq!(bar.slider_position(), 249.0);
        assert_eq!(bar.position_for_click(259.0), 32849.0);

        let bar = Scrollbar::new(339.0, 42423.0, 32849.0, 0.0).unwrap();
        assert_eq!(bar.slider_position(), 249.0);
    }

    #[test]
    fn is_not_needed_when_everything_fits() {
        assert_eq!(Scrollbar::new(100.0, 100.0, 0.0, 0.0), None);
        assert_eq!(Scrollbar::new(0.0, 0.0, 0.0, 0.0), None);
        assert_eq!(Scrollbar::new(15.0, 900.0, 0.0, 0.0), None, "no room for a slider");
    }

    #[test]
    fn dragging_over_the_whole_track_scrolls_to_the_end() {
        let bar = Scrollbar::new(200.0, 1000.0, 0.0, 14.0).unwrap();
        let track = 200.0 - 14.0 - bar.slider_size();
        assert!((bar.distance_for_drag(track) - 800.0).abs() < 1e-6);
        assert_eq!(bar.distance_for_drag(0.0), 0.0);
    }
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p editor`
Expect: compile errors, `Scroll` and `Scrollbar` not found.

- [ ] **Step 3: Implement**

Top of `crates/editor/src/scroll.rs`:

```rust
//! The scroll position. Follows VS Code 1.150.0's `src/vs/base/common/scrollable.ts`,
//! `src/vs/editor/common/viewLayout/viewLayout.ts` and the wheel handling in
//! `src/vs/base/browser/ui/scrollbar/scrollableElement.ts`.

use std::ops::Range;

/// Pixels per line of wheel movement. VS Code scrolls 50 px per notch, and a notch is 3 lines
/// unless the user changed that in Windows.
pub const WHEEL_LINE: f64 = 50.0 / 3.0;

/// `editor.fastScrollSensitivity`.
const FAST_SCROLL: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollSize {
    pub view_width: f64,
    pub view_height: f64,
    pub content_width: f64,
    pub content_height: f64,
}

/// How far the content is scrolled, in pixels. `f64`, because `f32` skips pixels in a file of
/// about a million lines.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Scroll {
    size: ScrollSize,
    left: f64,
    top: f64,
}

impl Scroll {
    pub fn left(&self) -> f64 {
        self.left
    }

    pub fn top(&self) -> f64 {
        self.top
    }

    pub fn size(&self) -> ScrollSize {
        self.size
    }

    /// Keeps the position, unless it is now past the end.
    pub fn set_size(&mut self, size: ScrollSize) {
        self.size = size;
        self.scroll_to(self.left, self.top);
    }

    /// Moves to the nearest position that exists. Returns whether anything moved.
    pub fn scroll_to(&mut self, left: f64, top: f64) -> bool {
        let before = (self.left, self.top);
        let size = self.size;
        self.left = left.min(size.content_width - size.view_width).max(0.0);
        self.top = top.min(size.content_height - size.view_height).max(0.0);
        before != (self.left, self.top)
    }

    pub fn scroll_by(&mut self, dx: f64, dy: f64) -> bool {
        self.scroll_to(self.left + dx, self.top + dy)
    }
}

/// The lines at least partly in view. Lines start at 1; the end is not included.
pub fn visible_lines(scroll: &Scroll, line_height: f64, line_count: usize) -> Range<usize> {
    let first = (scroll.top / line_height).floor() as usize + 1;
    let last = ((scroll.top + scroll.size.view_height) / line_height).ceil() as usize;
    first..last.min(line_count) + 1
}

/// How far to scroll for a wheel or touchpad movement in pixels: only along the axis that moved
/// most, and faster with Alt held.
pub fn wheel_scroll(dx: f64, dy: f64, fast: bool) -> (f64, f64) {
    let speed = if fast { -FAST_SCROLL } else { -1.0 };
    if dy.abs() >= dx.abs() {
        (0.0, dy * speed)
    } else {
        (dx * speed, 0.0)
    }
}
```

Top of `crates/editor/src/scrollbar.rs`:

```rust
//! The size and position of a scrollbar's slider. Follows VS Code 1.150.0's
//! `src/vs/base/browser/ui/scrollbar/scrollbarState.ts`, without arrows.

/// Small enough for long files, large enough to grab.
const MINIMUM_SLIDER_SIZE: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scrollbar {
    slider_size: f64,
    slider_position: f64,
    /// Slider pixels per content pixel.
    ratio: f64,
}

impl Scrollbar {
    /// `opposite` is the space the other scrollbar takes at the end of the track. `None` when
    /// everything fits, or when there is no room for a slider.
    pub fn new(view: f64, content: f64, position: f64, opposite: f64) -> Option<Self> {
        let track = (view - opposite).max(0.0);
        if content <= view || track <= MINIMUM_SLIDER_SIZE {
            return None;
        }
        let slider_size = (view * track / content).floor().max(MINIMUM_SLIDER_SIZE);
        let ratio = (track - slider_size) / (content - view);
        Some(Self {
            slider_size,
            slider_position: (position * ratio).round(),
            ratio,
        })
    }

    pub fn slider_size(&self) -> f64 {
        self.slider_size
    }

    pub fn slider_position(&self) -> f64 {
        self.slider_position
    }

    /// The scroll position that centres the slider at `offset` on the track.
    pub fn position_for_click(&self, offset: f64) -> f64 {
        ((offset - self.slider_size / 2.0) / self.ratio).round()
    }

    /// How far the content moves when the slider moves by `delta`. VS Code computes this from the
    /// rounded slider position, so there the content jumps a little when a drag starts.
    pub fn distance_for_drag(&self, delta: f64) -> f64 {
        delta / self.ratio
    }
}
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo test -p editor`, `cargo clippy -p editor --all-targets -- -D warnings`
Expect: 18 tests pass, no warnings.

- [ ] **Step 5: Commit**

```powershell
git add crates/editor
git commit -m "feat(editor): add the scroll position and scrollbar sizes"
```

---

### Task 3: Draw a file with line numbers

**Files:**
- Create: `crates/ui/src/editor_font.rs`, `crates/ui/src/editor_view.rs`
- Modify: `Cargo.toml`, `crates/ui/Cargo.toml`, `crates/ui/src/lib.rs`, `crates/ui/src/shell.rs`, `crates/ui/src/colors.rs`, `crates/app/src/main.rs`, `Cargo.lock`
- Test: unit tests in `editor_font.rs`, `editor_view.rs`, `shell.rs` and `main.rs`

**Interfaces:**
- Consumes: everything from Tasks 1 and 2; `buffer::{Eol, TextBuffer, TextModel}`.
- Produces:
  - `EditorFont { font: Font, size: Pixels, line_height: f32, digit_width: f32, char_width: f32 }`, `EditorFont::resolve(&FontOptions, &Window)`
  - `EditorView::new(TextBuffer, EditorOptions)`, a GPUI view; private `prepaint(bounds, window) -> Frame` and `paint(bounds, frame, window, cx)`
  - `Shell::new(Option<Entity<EditorView>>, &mut Window, &mut Context<Shell>)`
  - `ui::RunOptions { user_data_dir: Option<PathBuf>, text: Option<String>, editor: EditorOptions }`, and `ui::{EditorOptions, FontOptions}`

- [ ] **Step 1: Add the local crates**

In the root `Cargo.toml`, above `ui = { path = "crates/ui" }`:

```toml
buffer = { path = "crates/buffer" }
editor = { path = "crates/editor" }
```

In `crates/ui/Cargo.toml`, at the top of `[dependencies]`:

```toml
buffer.workspace = true
editor.workspace = true
```

- [ ] **Step 2: Write the failing tests**

Add to the module list in `crates/ui/src/lib.rs`: `mod editor_font;` and `mod editor_view;`.

End of `crates/ui/src/editor_font.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn the_first_installed_family_is_used() {
        let wanted = names(&["Fira Code", "consolas", "Courier New"]);
        let installed = names(&["Arial", "Consolas", "Courier New"]);
        assert_eq!(
            pick_families(&wanted, &installed),
            ("Consolas".to_owned(), names(&["Courier New"]))
        );
    }

    #[test]
    fn without_a_font_list_the_wanted_families_are_tried() {
        let wanted = names(&["Fira Code", "Consolas"]);
        assert_eq!(
            pick_families(&wanted, &[]),
            ("Fira Code".to_owned(), names(&["Consolas"]))
        );
    }
}
```

End of `crates/ui/src/editor_view.rs`:

```rust
#[cfg(test)]
mod tests {
    use buffer::Eol;
    use gpui::{TestAppContext, VisualTestContext, size};

    use super::*;

    /// An editor of 852 x 477 px. GPUI's test font is 0.6 em wide, so 8.4 px at 14 px.
    fn open<'a>(
        text: &str,
        cx: &'a mut TestAppContext,
    ) -> (Entity<EditorView>, &'a mut VisualTestContext) {
        let buffer = TextBuffer::new(text, Eol::Lf);
        let (view, cx) =
            cx.add_window_view(|_, _| EditorView::new(buffer, EditorOptions::default()));
        cx.simulate_resize(size(px(852.0), px(477.0)));
        cx.run_until_parked();
        (view, cx)
    }

    fn ten_thousand_lines() -> String {
        let lines: Vec<String> = (1..=10_000).map(|n| format!("line {n}")).collect();
        lines.join("\n")
    }

    fn scroll(view: &Entity<EditorView>, cx: &mut VisualTestContext) -> Scroll {
        cx.update(|_, cx| view.read(cx).scroll)
    }

    #[gpui::test]
    fn content_is_as_high_as_its_lines(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        let size = scroll(&view, cx).size();
        assert_eq!(size.view_height, 477.0);
        // 852 - glyph margin 19 - numbers 5 x 8.4 = 42 - decorations 26.
        assert_eq!(size.view_width, 765.0);
        // The last line can scroll up to the top.
        assert_eq!(size.content_height, 10_000.0 * 19.0 + 477.0 - 19.0);
    }

    #[gpui::test]
    fn content_is_as_wide_as_the_widest_line_seen(cx: &mut TestAppContext) {
        let (view, cx) = open(&"x".repeat(200), cx);
        let width = scroll(&view, cx).size().content_width;
        // 200 characters, 4 more, and the vertical scrollbar.
        assert!((width - (204.0 * 8.4 + 14.0)).abs() < 0.1, "{width}");
    }

    #[gpui::test]
    fn an_empty_file_opens(cx: &mut TestAppContext) {
        let (view, cx) = open("", cx);
        assert_eq!(scroll(&view, cx).size().content_height, 477.0);
    }
}
```

In `crates/ui/src/shell.rs`, replace `cx.add_window_view(Shell::new)` in the three tests with `cx.add_window_view(|window, cx| Shell::new(None, window, cx))`, and add:

```rust
    #[gpui::test]
    fn the_editor_fills_the_editor_area(cx: &mut TestAppContext) {
        let (_shell, cx) = cx.add_window_view(|window, cx| {
            let buffer = buffer::TextBuffer::new("hello", buffer::Eol::Lf);
            let editor = cx.new(|_| EditorView::new(buffer, Default::default()));
            Shell::new(Some(editor), window, cx)
        });
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();

        assert_eq!(bounds(cx, "editor"), bounds(cx, "editor-area"));
    }
```

Replace the tests in `crates/app/src/main.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Args {
        parse_args(args.iter().map(OsString::from))
    }

    #[test]
    fn no_arguments_use_the_default_folder() {
        assert_eq!(parse(&[]), Args::default());
    }

    #[test]
    fn user_data_dir_is_taken_from_the_next_argument() {
        let args = parse(&["--user-data-dir", r"D:\bench\profiles\xscode", "main.rs"]);
        assert_eq!(
            args.user_data_dir,
            Some(PathBuf::from(r"D:\bench\profiles\xscode"))
        );
        assert_eq!(args.file, Some(PathBuf::from("main.rs")));
    }

    #[test]
    fn a_trailing_flag_without_a_value_is_ignored() {
        assert_eq!(parse(&["--user-data-dir"]).user_data_dir, None);
    }

    #[test]
    fn unknown_flags_are_not_files() {
        assert_eq!(parse(&["--wait"]).file, None);
    }

    #[test]
    fn a_missing_file_gives_no_text() {
        assert_eq!(read_text(std::path::Path::new("no-such-file.txt")), None);
    }
}
```

- [ ] **Step 3: Run them, confirm they fail**

Run: `cargo test -p ui -p app`
Expect: compile errors, `pick_families`, `EditorView` and `Args` not found.

- [ ] **Step 4: Implement the font**

Append to `crates/ui/src/colors.rs`:

```rust

pub const EDITOR_FG: u32 = 0xcccccc; // editor.foreground
pub const LINE_NUMBER_FG: u32 = 0x6e7681; // editorLineNumber.foreground
```

Top of `crates/ui/src/editor_font.rs`:

```rust
//! The editor's font: which installed family is used, and how wide its characters are. Follows
//! VS Code 1.150.0's `src/vs/editor/browser/config/fontMeasurements.ts`.

use std::sync::Arc;

use editor::FontOptions;
use gpui::{Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Pixels, TextRun, Window, px, rgb};

#[derive(Clone)]
pub struct EditorFont {
    pub font: Font,
    pub size: Pixels,
    pub line_height: f32,
    /// The width of the widest digit.
    pub digit_width: f32,
    /// The width of a typical character.
    pub char_width: f32,
}

impl EditorFont {
    pub fn resolve(options: &FontOptions, window: &Window) -> Self {
        let text_system = window.text_system();
        let (family, fallbacks) =
            pick_families(&options.families(), &text_system.all_font_names());
        let ligatures = u32::from(options.ligatures);
        let font = Font {
            family: family.into(),
            features: FontFeatures(Arc::new(vec![
                ("liga".into(), ligatures),
                ("calt".into(), ligatures),
            ])),
            fallbacks: Some(FontFallbacks::from_fonts(fallbacks)),
            weight: FontWeight(options.weight_value()),
            style: FontStyle::Normal,
        };
        let size = px(options.size_px());
        let id = text_system.resolve_font(&font);
        let width = |c| text_system.layout_width(id, size, c).as_f32();
        Self {
            digit_width: ('0'..='9').map(width).fold(0.0, f32::max),
            char_width: width('n'),
            line_height: options.line_height_px(),
            font,
            size,
        }
    }

    /// The style for `len` bytes of text in a 0xRRGGBB colour.
    pub fn run(&self, len: usize, color: u32) -> TextRun {
        TextRun {
            len,
            font: self.font.clone(),
            color: rgb(color).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }
}

/// The first wanted family that is installed, and the other installed ones as fallbacks. GPUI
/// would replace a missing family with a proportional font. `installed` can be empty, when the
/// text system has no list.
fn pick_families(wanted: &[String], installed: &[String]) -> (String, Vec<String>) {
    let mut families: Vec<String> = if installed.is_empty() {
        wanted.to_vec()
    } else {
        wanted
            .iter()
            .filter_map(|name| installed.iter().find(|i| i.eq_ignore_ascii_case(name)))
            .cloned()
            .collect()
    };
    if families.is_empty() {
        families.push("Consolas".to_owned());
    }
    let first = families.remove(0);
    (first, families)
}
```

- [ ] **Step 5: Implement the view**

Top of `crates/ui/src/editor_view.rs`:

```rust
//! Draws a text buffer: only the lines in view, with line numbers. Follows VS Code 1.150.0's
//! `src/vs/editor/browser/viewParts/{viewLines,lineNumbers}` and
//! `src/vs/editor/common/viewLayout/viewLayout.ts`.

use buffer::{TextBuffer, TextModel};
use editor::{
    EditorLayout, EditorOptions, LayoutInput, Scroll, ScrollSize, display_text, visible_lines,
};
use gpui::{
    App, Bounds, ContentMask, Context, Entity, IntoElement, Pixels, Point, Render, ShapedLine,
    SharedString, TextAlign, Window, canvas, div, point, prelude::*, px, size,
};

use crate::colors;
use crate::editor_font::EditorFont;

const VERTICAL_SCROLLBAR_WIDTH: f64 = 14.0;
const HORIZONTAL_SCROLLBAR_HEIGHT: f64 = 12.0;
/// `editor.scrollBeyondLastColumn`.
const SCROLL_BEYOND_LAST_COLUMN: f64 = 4.0;

pub struct EditorView {
    model: TextModel,
    options: EditorOptions,
    /// Measured when first drawn.
    font: Option<EditorFont>,
    scroll: Scroll,
    /// The widest line drawn so far. Measuring every line of a large file would take too long.
    max_line_width: f64,
}

/// Everything one frame paints.
struct Frame {
    line_height: Pixels,
    content: Bounds<Pixels>,
    lines: Vec<(Point<Pixels>, ShapedLine)>,
    numbers: Vec<(Point<Pixels>, ShapedLine)>,
    numbers_width: Pixels,
}

impl EditorView {
    pub fn new(buffer: TextBuffer, options: EditorOptions) -> Self {
        Self {
            model: TextModel::new(buffer),
            options,
            font: None,
            scroll: Scroll::default(),
            max_line_width: 0.0,
        }
    }

    fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window) -> Frame {
        let font = self
            .font
            .get_or_insert_with(|| EditorFont::resolve(&self.options.font, window))
            .clone();
        // Cheap: a clone shares the text.
        let buffer = self.model.buffer().clone();
        let layout = EditorLayout::compute(LayoutInput {
            width: bounds.size.width.as_f32(),
            glyph_margin_width: font.line_height,
            line_numbers: self.options.line_numbers,
            line_count: buffer.line_count(),
            digit_width: font.digit_width,
            decorations_width: EditorLayout::DECORATIONS_WIDTH,
        });
        let view_height = f64::from(bounds.size.height.as_f32());
        self.resize(&layout, view_height, &font, buffer.line_count());

        let line_height = f64::from(font.line_height);
        let text_left = bounds.left() + px(layout.content_left - self.scroll.left() as f32);
        let numbers_left = bounds.left() + px(layout.line_numbers_left);
        let mut lines = Vec::new();
        let mut numbers = Vec::new();
        for line in visible_lines(&self.scroll, line_height, buffer.line_count()) {
            // Subtract as f64: both numbers can be too large for f32, the result is not.
            let y = bounds.top() + px(((line - 1) as f64 * line_height - self.scroll.top()) as f32);
            if self.options.line_numbers {
                let number = shape(line.to_string(), &font, colors::LINE_NUMBER_FG, window);
                numbers.push((window.pixel_snap_point(point(numbers_left, y)), number));
            }
            let text = display_text(&buffer.line(line), self.options.tab_size);
            if !text.is_empty() {
                let text = shape(text, &font, colors::EDITOR_FG, window);
                self.max_line_width = self.max_line_width.max(f64::from(text.width().as_f32()));
                lines.push((window.pixel_snap_point(point(text_left, y)), text));
            }
        }
        // Again, now that the width of these lines is known.
        self.resize(&layout, view_height, &font, buffer.line_count());

        Frame {
            line_height: px(font.line_height),
            content: Bounds::new(
                point(bounds.left() + px(layout.content_left), bounds.top()),
                size(px(layout.content_width), bounds.size.height),
            ),
            lines,
            numbers,
            numbers_width: px(layout.line_numbers_width),
        }
    }

    fn resize(
        &mut self,
        layout: &EditorLayout,
        view_height: f64,
        font: &EditorFont,
        line_count: usize,
    ) {
        let line_height = f64::from(font.line_height);
        let view_width = f64::from(layout.content_width);
        let content_width = self.max_line_width
            + SCROLL_BEYOND_LAST_COLUMN * f64::from(font.char_width)
            + VERTICAL_SCROLLBAR_WIDTH;
        let below_last_line = if self.options.scroll_beyond_last_line {
            (view_height - line_height).max(0.0)
        } else if content_width > view_width {
            HORIZONTAL_SCROLLBAR_HEIGHT
        } else {
            0.0
        };
        self.scroll.set_size(ScrollSize {
            view_width,
            view_height,
            content_width,
            content_height: line_count as f64 * line_height + below_last_line,
        });
    }
}

/// GPUI keeps the result for the next frame, so a line that stays in view is shaped once.
fn shape(text: String, font: &EditorFont, color: u32, window: &Window) -> ShapedLine {
    let text = SharedString::from(text);
    let run = font.run(text.len(), color);
    window.text_system().shape_line(text, font.size, &[run], None)
}

fn paint(bounds: Bounds<Pixels>, frame: Frame, window: &mut Window, cx: &mut App) {
    // Painting a line only fails when a glyph cannot be drawn; the rest is still worth showing.
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for (origin, number) in &frame.numbers {
            let width = Some(frame.numbers_width);
            let _ = number.paint(*origin, frame.line_height, TextAlign::Right, width, window, cx);
        }
    });
    window.with_content_mask(Some(ContentMask { bounds: frame.content }), |window| {
        for (origin, line) in &frame.lines {
            let _ = line.paint(*origin, frame.line_height, TextAlign::Left, None, window, cx);
        }
    });
}

impl Render for EditorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view: Entity<Self> = cx.entity();
        div().debug_selector(|| "editor".into()).size_full().child(
            canvas(
                move |bounds, window, cx| view.update(cx, |view, _| view.prepaint(bounds, window)),
                paint,
            )
            .size_full(),
        )
    }
}
```

- [ ] **Step 6: Wire it into the shell, `run` and the app**

In `crates/ui/src/shell.rs`, add `Entity` to the `gpui` imports and `use crate::editor_view::EditorView;`, then:

```rust
pub struct Shell {
    /// `None` when no file is open.
    editor: Option<Entity<EditorView>>,
}

impl Shell {
    pub fn new(
        editor: Option<Entity<EditorView>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
```

Keep the two observers and return `Self { editor }`. End the `editor_area` element with:

```rust
            .bg(rgb(colors::EDITOR_BG))
            .children(self.editor.clone());
```

In `crates/ui/src/lib.rs`, add the imports and replace `RunOptions`:

```rust
use buffer::{Eol, TextBuffer};
pub use editor::{EditorOptions, FontOptions};

use crate::editor_view::EditorView;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunOptions {
    /// Where state is kept. `None` means `state::default_user_data_dir()`.
    pub user_data_dir: Option<PathBuf>,
    /// The text to show. `None` leaves the editor area empty.
    pub text: Option<String>,
    pub editor: EditorOptions,
}
```

Start `run` with the first block, and replace `cx.new(|cx| Shell::new(window, cx))` with the second:

```rust
    let RunOptions { user_data_dir, text, editor } = options;
    let store = open_store(user_data_dir).map(Rc::new);
```

```rust
                let editor = text.map(|text| {
                    // As in VS Code on Windows, text without line breaks gets CRLF.
                    let buffer = TextBuffer::new(&text, Eol::CrLf);
                    cx.new(|_| EditorView::new(buffer, editor))
                });
                cx.new(|cx| Shell::new(editor, window, cx))
```

In `crates/app/src/main.rs`, replace `main` and `parse_args`:

```rust
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, PartialEq)]
struct Args {
    user_data_dir: Option<PathBuf>,
    file: Option<PathBuf>,
}

fn main() {
    let args = parse_args(std::env::args_os().skip(1));
    ui::run(ui::RunOptions {
        user_data_dir: args.user_data_dir,
        text: args.file.as_deref().and_then(read_text),
        ..Default::default()
    });
}

/// `--user-data-dir <dir>` keeps state in `<dir>` instead of `%LOCALAPPDATA%\xscode`, as in
/// VS Code. The first argument that is not a flag is the file to show.
fn parse_args(args: impl IntoIterator<Item = OsString>) -> Args {
    let mut parsed = Args::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--user-data-dir" {
            parsed.user_data_dir = args.next().map(PathBuf::from);
        } else if parsed.file.is_none() && !arg.to_string_lossy().starts_with("--") {
            parsed.file = Some(PathBuf::from(arg));
        }
    }
    parsed
}

/// Stand-in until P09 opens files through the `Backend` trait: UTF-8 only, read before the window
/// opens.
fn read_text(path: &Path) -> Option<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(err) => {
            eprintln!("could not read {}: {err}", path.display());
            None
        }
    }
}
```

- [ ] **Step 7: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo test -p ui -p app`, `cargo clippy --workspace --all-targets -- -D warnings`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`
Expect: all pass, and the boundary check prints OK.

- [ ] **Step 8: Look at it**

Run: `cargo run -p app -- crates/ui/src/shell.rs`, with VS Code 1.150.0 showing the same file next to it (default settings, minimap off).

- The font, line height and left edge of the text match. VS Code's syntax colours are expected to differ.
- Line numbers are right-aligned and grey.
- Text is sharp, also on a display with another scale.
- Without a file argument, the editor area is empty as before.

- [ ] **Step 9: Commit**

```powershell
git add Cargo.toml Cargo.lock crates/ui crates/app
git commit -m "feat(ui): draw a file with line numbers in the editor area"
```

---

### Task 4: Wheel, touchpad and scrollbars

**Files:**
- Modify: `crates/ui/src/editor_view.rs`, `crates/ui/src/colors.rs`
- Test: unit tests in `editor_view.rs`

**Interfaces:**
- Consumes: `EditorView`, `Frame`, `prepaint`, `paint` from Task 3; `Scrollbar`, `wheel_scroll`, `WHEEL_LINE` from Task 2.
- Produces: `EditorView::scroll_by(&mut self, dx: f64, dy: f64, cx: &mut Context<Self>) -> bool`, used by Task 5.

- [ ] **Step 1: Write the failing tests**

Add to the tests in `editor_view.rs`, with `use gpui::{Modifiers, MouseButton, ScrollDelta, ScrollEvent};`:

```rust
    fn wheel(cx: &mut VisualTestContext, x: f32, y: f32, modifiers: Modifiers) {
        cx.simulate_event(ScrollEvent {
            position: point(px(400.0), px(200.0)),
            delta: ScrollDelta::Lines(point(x, y)),
            modifiers,
            ..Default::default()
        });
    }

    fn close_to(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1.0, "{actual}, expected {expected}");
    }

    #[gpui::test]
    fn one_wheel_notch_scrolls_50_pixels(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        wheel(cx, 0.0, -3.0, Modifiers::default());
        close_to(scroll(&view, cx).top(), 50.0);
        wheel(cx, 0.0, -3.0, Modifiers { alt: true, ..Default::default() });
        close_to(scroll(&view, cx).top(), 300.0);
        wheel(cx, 0.0, 1000.0, Modifiers::default());
        assert_eq!(scroll(&view, cx).top(), 0.0);
    }

    #[gpui::test]
    fn scrolling_stops_with_the_last_line_at_the_top(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        wheel(cx, 0.0, -1e9, Modifiers::default());
        assert_eq!(scroll(&view, cx).top(), 9_999.0 * 19.0);
    }

    #[gpui::test]
    fn long_lines_scroll_sideways(cx: &mut TestAppContext) {
        let (view, cx) = open(&"x".repeat(200), cx);
        wheel(cx, -3.0, 0.0, Modifiers::default());
        close_to(scroll(&view, cx).left(), 50.0);
    }

    #[gpui::test]
    fn dragging_the_slider_scrolls(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        let none = Modifiers::default();
        let left = MouseButton::Left;
        cx.simulate_mouse_move(point(px(845.0), px(5.0)), None, none);
        cx.simulate_mouse_down(point(px(845.0), px(5.0)), left, none);
        assert_eq!(scroll(&view, cx).top(), 0.0, "no jump when the drag starts");
        // The slider is 20 px, so 457 px of track cover 189981 px of text.
        cx.simulate_mouse_move(point(px(845.0), px(105.0)), left, none);
        close_to(scroll(&view, cx).top(), 100.0 * 189_981.0 / 457.0);
        // Far to the side, as with Windows scrollbars, it goes back.
        cx.simulate_mouse_move(point(px(600.0), px(105.0)), left, none);
        assert_eq!(scroll(&view, cx).top(), 0.0);
        cx.simulate_mouse_up(point(px(600.0), px(105.0)), left, none);
        cx.simulate_mouse_move(point(px(845.0), px(205.0)), None, none);
        assert_eq!(scroll(&view, cx).top(), 0.0, "the drag has ended");
    }

    #[gpui::test]
    fn clicking_the_track_jumps_there(cx: &mut TestAppContext) {
        let (view, cx) = open(&ten_thousand_lines(), cx);
        let at = point(px(845.0), px(238.5));
        cx.simulate_mouse_move(at, None, Modifiers::default());
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        close_to(scroll(&view, cx).top(), 189_981.0 / 2.0);
    }
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p ui editor_view`
Expect: the five new tests FAIL, because the position stays 0.

- [ ] **Step 3: Implement**

Append to `crates/ui/src/colors.rs`:

```rust

// 0xRRGGBBAA for gpui::rgba; from `src/vs/platform/theme/common/colors/miscColors.ts`.
pub const SCROLLBAR_SLIDER: u32 = 0x79797966; // scrollbarSlider.background
pub const SCROLLBAR_SLIDER_HOVER: u32 = 0x646464b3; // scrollbarSlider.hoverBackground
pub const SCROLLBAR_SLIDER_ACTIVE: u32 = 0xbfbfbf66; // scrollbarSlider.activeBackground
```

In `editor_view.rs`, add `Scrollbar`, `WHEEL_LINE` and `wheel_scroll` to the `editor` imports. Add these to the `gpui` imports: `Axis, CursorStyle, DispatchPhase, Hitbox, HitboxBehavior, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ScrollDelta, ScrollEvent, fill, rgba`. Then add:

```rust
/// Dragging this far from the scrollbar puts the content back, as Windows scrollbars do.
const DRAG_RESET_DISTANCE: f64 = 140.0;

/// A slider being dragged.
struct Drag {
    axis: Axis,
    scrollbar: Scrollbar,
    /// Where the mouse went down, and the scroll position then.
    pointer: Point<Pixels>,
    start: f64,
}

/// A scrollbar as drawn in one frame.
#[derive(Clone)]
struct Bar {
    axis: Axis,
    scrollbar: Scrollbar,
    track: Hitbox,
    slider: Hitbox,
}

/// `point` along an axis, and across it.
fn along(point: Point<Pixels>, axis: Axis) -> (f64, f64) {
    let (x, y) = (f64::from(point.x.as_f32()), f64::from(point.y.as_f32()));
    match axis {
        Axis::Horizontal => (x, y),
        Axis::Vertical => (y, x),
    }
}
```

Add `drag: Option<Drag>` to `EditorView` (`None` in `new`), and `editor: Hitbox`, `text: Hitbox`, `bars: Vec<Bar>` to `Frame`. Add these methods to `impl EditorView`:

```rust
    /// Scrolls by pixels. Returns whether anything moved.
    pub fn scroll_by(&mut self, dx: f64, dy: f64, cx: &mut Context<Self>) -> bool {
        let moved = self.scroll.scroll_by(dx, dy);
        if moved {
            cx.notify();
        }
        moved
    }

    fn position(&self, axis: Axis) -> f64 {
        match axis {
            Axis::Horizontal => self.scroll.left(),
            Axis::Vertical => self.scroll.top(),
        }
    }

    fn set_position(&mut self, axis: Axis, position: f64, cx: &mut Context<Self>) {
        let moved = match axis {
            Axis::Horizontal => self.scroll.scroll_to(position, self.scroll.top()),
            Axis::Vertical => self.scroll.scroll_to(self.scroll.left(), position),
        };
        if moved {
            cx.notify();
        }
    }

    /// The mouse went down on a scrollbar. Outside the slider, the content jumps there first.
    fn start_drag(&mut self, bar: &Bar, pointer: Point<Pixels>, cx: &mut Context<Self>) {
        if !bar.slider.bounds.contains(&pointer) {
            let offset = along(pointer, bar.axis).0 - along(bar.track.bounds.origin, bar.axis).0;
            self.set_position(bar.axis, bar.scrollbar.position_for_click(offset), cx);
        }
        self.drag = Some(Drag {
            axis: bar.axis,
            scrollbar: bar.scrollbar,
            pointer,
            start: self.position(bar.axis),
        });
        cx.notify();
    }

    fn drag_to(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else { return };
        if !event.dragging() {
            return self.end_drag(cx);
        }
        let (from, from_across) = along(drag.pointer, drag.axis);
        let (to, to_across) = along(event.position, drag.axis);
        let distance = if (to_across - from_across).abs() > DRAG_RESET_DISTANCE {
            0.0
        } else {
            drag.scrollbar.distance_for_drag(to - from)
        };
        let (axis, position) = (drag.axis, drag.start + distance);
        self.set_position(axis, position, cx);
    }

    fn end_drag(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            cx.notify();
        }
    }

    /// The scrollbars that are needed, over the right and bottom edges of the text.
    fn bars(&self, content: Bounds<Pixels>, window: &mut Window) -> Vec<Bar> {
        let size_px = self.scroll.size();
        let vertical =
            Scrollbar::new(size_px.view_height, size_px.content_height, self.scroll.top(), 0.0);
        let horizontal = Scrollbar::new(
            size_px.view_width,
            size_px.content_width,
            self.scroll.left(),
            VERTICAL_SCROLLBAR_WIDTH,
        );
        let mut bars = Vec::new();
        if let Some(scrollbar) = vertical {
            let width = px(VERTICAL_SCROLLBAR_WIDTH as f32);
            let left = content.right() - width;
            let track = Bounds::new(point(left, content.top()), size(width, content.size.height));
            let slider = Bounds::new(
                point(left, content.top() + px(scrollbar.slider_position() as f32)),
                size(width, px(scrollbar.slider_size() as f32)),
            );
            bars.push(Bar {
                axis: Axis::Vertical,
                scrollbar,
                track: window.insert_hitbox(track, HitboxBehavior::Normal),
                slider: window.insert_hitbox(slider, HitboxBehavior::Normal),
            });
        }
        if let Some(scrollbar) = horizontal {
            let height = px(HORIZONTAL_SCROLLBAR_HEIGHT as f32);
            let top = content.bottom() - height;
            let width = content.size.width - px(VERTICAL_SCROLLBAR_WIDTH as f32);
            let track = Bounds::new(point(content.left(), top), size(width, height));
            let slider = Bounds::new(
                point(content.left() + px(scrollbar.slider_position() as f32), top),
                size(px(scrollbar.slider_size() as f32), height),
            );
            bars.push(Bar {
                axis: Axis::Horizontal,
                scrollbar,
                track: window.insert_hitbox(track, HitboxBehavior::Normal),
                slider: window.insert_hitbox(slider, HitboxBehavior::Normal),
            });
        }
        bars
    }
```

At the end of `prepaint`, replace the `Frame { … }` expression:

```rust
        let content = Bounds::new(
            point(bounds.left() + px(layout.content_left), bounds.top()),
            size(px(layout.content_width), bounds.size.height),
        );
        Frame {
            line_height: px(font.line_height),
            content,
            lines,
            numbers,
            numbers_width: px(layout.line_numbers_width),
            // Order matters: later hitboxes lie on top.
            editor: window.insert_hitbox(bounds, HitboxBehavior::Normal),
            text: window.insert_hitbox(content, HitboxBehavior::Normal),
            bars: self.bars(content, window),
        }
```

Change `paint` to take the view first, `fn paint(view: &Entity<EditorView>, bounds: …)`, and add at its end:

```rust
    paint_scrollbars(view, &frame, window, cx);
    handle_mouse(view, frame, window);
```

Add the two functions:

```rust
fn paint_scrollbars(view: &Entity<EditorView>, frame: &Frame, window: &mut Window, cx: &App) {
    window.set_cursor_style(CursorStyle::IBeam, &frame.text);
    let dragged = view.read(cx).drag.as_ref().map(|drag| drag.axis);
    let mouse_over = window.is_window_hovered() && frame.editor.is_hovered(window);
    for bar in &frame.bars {
        window.set_cursor_style(CursorStyle::Arrow, &bar.track);
        let color = if dragged == Some(bar.axis) {
            colors::SCROLLBAR_SLIDER_ACTIVE
        } else if !mouse_over {
            continue;
        } else if bar.slider.is_hovered(window) {
            colors::SCROLLBAR_SLIDER_HOVER
        } else {
            colors::SCROLLBAR_SLIDER
        };
        window.paint_quad(fill(bar.slider.bounds, rgba(color)));
    }
}

fn handle_mouse(view: &Entity<EditorView>, frame: Frame, window: &mut Window) {
    let Frame { editor, bars, .. } = frame;

    let (target, area) = (view.clone(), editor.clone());
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || !area.should_handle_scroll(window) {
            return;
        }
        let (dx, dy) = match event.delta {
            ScrollDelta::Pixels(delta) => {
                (f64::from(delta.x.as_f32()), f64::from(delta.y.as_f32()))
            }
            ScrollDelta::Lines(delta) => {
                (f64::from(delta.x) * WHEEL_LINE, f64::from(delta.y) * WHEEL_LINE)
            }
        };
        let (dx, dy) = wheel_scroll(dx, dy, event.modifiers.alt);
        target.update(cx, |view, cx| view.scroll_by(dx, dy, cx));
        cx.stop_propagation();
    });

    let (target, pressable) = (view.clone(), bars.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
            return;
        }
        if let Some(bar) = pressable.iter().find(|bar| bar.track.is_hovered(window)) {
            target.update(cx, |view, cx| view.start_drag(bar, event.position, cx));
            cx.stop_propagation();
        }
    });

    let target = view.clone();
    // Redraw only when the mouse enters or leaves something that looks different for it.
    let watched: Vec<Hitbox> = std::iter::once(editor)
        .chain(bars.into_iter().map(|bar| bar.slider))
        .collect();
    let before: Vec<bool> = watched.iter().map(|hitbox| hitbox.is_hovered(window)).collect();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        target.update(cx, |view, cx| view.drag_to(event, cx));
        let changed = watched
            .iter()
            .zip(&before)
            .any(|(hitbox, before)| hitbox.is_hovered(window) != *before);
        if changed {
            cx.notify(target.entity_id());
        }
    });

    let target = view.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
            target.update(cx, |view, cx| view.end_drag(cx));
        }
    });
}
```

In `render`, clone the view for the two closures:

```rust
        let (view, painted): (Entity<Self>, Entity<Self>) = (cx.entity(), cx.entity());
        div().debug_selector(|| "editor".into()).size_full().child(
            canvas(
                move |bounds, window, cx| view.update(cx, |view, _| view.prepaint(bounds, window)),
                move |bounds, frame, window, cx| paint(&painted, bounds, frame, window, cx),
            )
            .size_full(),
        )
```

- [ ] **Step 4: Run the tests, confirm they pass**

Run: `cargo fmt --all`, `cargo test -p ui`, `cargo clippy --workspace --all-targets -- -D warnings`
Expect: all pass.

- [ ] **Step 5: Try it**

Run: `cargo run --release -p app -- crates/buffer/src/text_buffer/piece_tree_tests.rs`, next to VS Code.

- One wheel notch moves as far as in VS Code. Shift+wheel goes sideways, Alt+wheel is five times faster.
- Two fingers on the touchpad scroll evenly and coast after letting go.
- The scrollbars show over the editor and disappear when the mouse leaves the window.
- Dragging keeps working outside the window and ends on release there.

- [ ] **Step 6: Commit**

```powershell
git add crates/ui
git commit -m "feat(ui): scroll the editor with the wheel, touchpad and scrollbars"
```

---

### Task 5: Measure smoothness, record the results, open the PR

**Files:**
- Create: `crates/ui/src/scroll_test.rs`, `crates/ui/examples/scroll.rs`
- Modify: `crates/ui/src/lib.rs`, `docs/reference/benchmarks.md`, `docs/design/XSCode design document.md`
- Test: unit tests in `scroll_test.rs`

**Interfaces:**
- Consumes: `EditorView::scroll_by` from Task 4, `RunOptions` from Task 3.
- Produces: `RunOptions::scroll_test: Option<Duration>`; `scroll_test::start(Entity<EditorView>, Duration, &Window)`.

- [ ] **Step 1: Write the failing test**

Add `mod scroll_test;` to `crates/ui/src/lib.rs`. End of `crates/ui/src/scroll_test.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_over_one_and_a_half_refreshes_are_late() {
        let ms = Duration::from_millis;
        let mut intervals = vec![ms(10); 98];
        intervals.extend([ms(15), ms(16)]);
        let report = Report::new(intervals, Some(ms(10))).unwrap();
        assert_eq!(report.frames, 100);
        assert_eq!(report.median, ms(10));
        assert_eq!(report.worst, ms(16));
        assert_eq!(report.late, 1);
        assert!(report.is_smooth());
    }

    #[test]
    fn more_than_one_percent_late_is_not_smooth() {
        let ms = Duration::from_millis;
        let mut intervals = vec![ms(10); 98];
        intervals.extend([ms(30), ms(30)]);
        assert!(!Report::new(intervals, None).unwrap().is_smooth());
    }

    #[test]
    fn no_frames_give_no_report() {
        assert!(Report::new(Vec::new(), None).is_none());
    }
}
```

- [ ] **Step 2: Run it, confirm it fails**

Run: `cargo test -p ui scroll_test`
Expect: compile error, `Report` not found.

- [ ] **Step 3: Implement**

Top of `crates/ui/src/scroll_test.rs`:

```rust
//! Scrolls the editor a fixed distance every frame and reports how evenly the frames came:
//! `cargo run --release -p ui --example scroll`.

use std::time::{Duration, Instant};

use gpui::{App, Entity, Window};

use crate::editor_view::EditorView;

/// Three lines per frame: a fast flick of the wheel, with new lines to shape in every frame.
const STEP: f64 = 57.0;
/// Opening the window and drawing each glyph for the first time are not scrolling.
const WARM_UP_FRAMES: usize = 60;

struct Run {
    view: Entity<EditorView>,
    duration: Duration,
    step: f64,
    warm_up: usize,
    started: Instant,
    last: Instant,
    intervals: Vec<Duration>,
}

/// Scrolls up and down for `duration`, prints the report and quits the app.
pub fn start(view: Entity<EditorView>, duration: Duration, window: &Window) {
    let now = Instant::now();
    let run = Run {
        view,
        duration,
        step: STEP,
        warm_up: WARM_UP_FRAMES,
        started: now,
        last: now,
        intervals: Vec::new(),
    };
    window.on_next_frame(move |window, cx| run.frame(window, cx));
}

impl Run {
    fn frame(mut self, window: &mut Window, cx: &mut App) {
        let now = Instant::now();
        if self.warm_up > 0 {
            self.warm_up -= 1;
            self.started = now;
        } else {
            self.intervals.push(now - self.last);
        }
        self.last = now;
        if now - self.started >= self.duration {
            match Report::new(self.intervals, window.refresh_interval(cx)) {
                Some(report) => report.print(),
                None => println!("no frames were drawn"),
            }
            cx.quit();
            return;
        }
        let step = self.step;
        if !self.view.update(cx, |view, cx| view.scroll_by(0.0, step, cx)) {
            self.step = -step;
        }
        window.on_next_frame(move |window, cx| self.frame(window, cx));
    }
}

struct Report {
    frames: usize,
    refresh: Duration,
    median: Duration,
    p99: Duration,
    worst: Duration,
    late: usize,
}

impl Report {
    /// Without a known refresh interval, the median stands in for it.
    fn new(mut intervals: Vec<Duration>, refresh: Option<Duration>) -> Option<Self> {
        intervals.sort_unstable();
        let frames = intervals.len();
        let worst = *intervals.last()?;
        let median = intervals[frames / 2];
        let refresh = refresh.unwrap_or(median);
        Some(Self {
            frames,
            refresh,
            median,
            p99: intervals[(frames * 99 / 100).min(frames - 1)],
            worst,
            late: intervals.iter().filter(|i| **i > refresh * 3 / 2).count(),
        })
    }

    fn is_smooth(&self) -> bool {
        self.late * 100 <= self.frames
    }

    fn print(&self) {
        println!(
            "{} frames, refresh {:.1?}: median {:.1?}, p99 {:.1?}, worst {:.1?}, {} late: {}",
            self.frames,
            self.refresh,
            self.median,
            self.p99,
            self.worst,
            self.late,
            if self.is_smooth() { "smooth" } else { "NOT SMOOTH" }
        );
    }
}
```

In `crates/ui/src/lib.rs`, add `use std::time::Duration;`, add the field to `RunOptions` and to the destructuring in `run`, and start the test after the editor is created:

```rust
    /// Scroll the text for this long, print how even the frames were, and quit.
    pub scroll_test: Option<Duration>,
```

```rust
                if let (Some(duration), Some(editor)) = (scroll_test, &editor) {
                    scroll_test::start(editor.clone(), duration, window);
                }
```

`crates/ui/examples/scroll.rs`:

```rust
//! Scrolls 10,000 lines for 10 seconds and prints how even the frames were. Keep the window in
//! view: `cargo run --release -p ui --example scroll`.

use std::time::Duration;

fn main() {
    let lines: Vec<String> = (1..=10_000)
        .map(|n| {
            let indent = "\t".repeat(n % 5);
            let code = format!("let value_{n} = compute(&items[{n}], \"entry {n}\");");
            // Different lengths, and a blank line now and then, as in real code.
            match n % 7 {
                0 => String::new(),
                1 => format!("{indent}{code} // {code}"),
                _ => format!("{indent}{code}"),
            }
        })
        .collect();
    ui::run(ui::RunOptions {
        // Not the real one: a test must not move the app's window.
        user_data_dir: Some(std::env::temp_dir().join("xscode-scroll-test")),
        text: Some(lines.join("\n")),
        scroll_test: Some(Duration::from_secs(10)),
        ..Default::default()
    });
}
```

- [ ] **Step 4: Run the tests, then measure**

Run: `cargo fmt --all`, `cargo test -p ui`, then three times, with the window maximized after the first run: `cargo run --release -p ui --example scroll`
Expect: `smooth` every time.

If it prints `NOT SMOOTH`, do not loosen the limit. Use `systematic-debugging` to find what takes the time, and report the numbers if it is inside GPUI.

- [ ] **Step 5: Measure startup and idle use with a file open**

Copy `D:\bench\p04.json` to `D:\bench\p07.json`. In its `xscode-app` scenario, append to `args` the source file that the VS Code scenario for this repo opens. Then:

```powershell
cargo build --release -p app -p bench
$bench = 'D:\repos\xscode\target\release\bench.exe'
& $bench startup --config D:\bench\p07.json --scenario xscode-app --out D:\bench\results\p07.jsonl
& $bench idle --config D:\bench\p07.json --scenario xscode-app --out D:\bench\results\p07.jsonl
& $bench report D:\bench\results\p07.jsonl
```

Expect, as targets for this repo: memory ≤ 279 MiB, idle CPU ≤ 0.59 %, startup ≤ 3860 ms. The idle runs take about 20 minutes; leave the machine alone. If a target is missed, stop and report.

- [ ] **Step 6: Update the documents**

In the design document, below the "Our app, P05" row, with the measured medians:

```markdown
| Our app, P07 (one file open) | <startup median> (<min>–<max>) | – | <idle MiB> | <peak MiB> | – | <idle CPU %> | – |
```

In its `### Editor core` list, after **Large files**:

```markdown
- **Drawing:** only the lines in view are shaped and painted. Scroll positions are `f64`, because `f32` skips pixels in files of about a million lines. P07 scrolled 10,000 lines with a median frame of <median> ms and <late> of <frames> frames late.
```

In `docs/reference/benchmarks.md`, at the end:

````markdown
## Scrolling

```powershell
cargo run --release -p ui --example scroll
```

Scrolls 10,000 lines for 10 seconds and prints the time between frames. A frame is late when it
takes more than 1.5 screen refreshes; up to 1 % late counts as smooth. Keep the window in view:
Windows draws no frames for a hidden window.
````

In the same file, change "for the `xscode-app` scenario" to "for the `xscode-app` scenario with a source file as its last argument (since P07)".

- [ ] **Step 7: Final checks**

Run, all must pass: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check bans licenses sources`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`, `cargo build -p app; pwsh -NoProfile -File scripts/check-window-restore.ps1`.

- [ ] **Step 8: Commit, push, open the PR**

```powershell
git add crates/ui docs
git commit -m "feat(ui): measure how smoothly the editor scrolls, and record the P07 results"
git push -u origin feat/p07-text-rendering
```

Open the PR with `gh pr create`, using the `writing-commits-and-prs` skill. Name the temporary file argument, the differences from VS Code under "Decisions made while planning", and the measurements. Wait for CI (fmt, linux, windows, deny). Do not merge: ask the user.

---

## Done when

- A 10k-line file scrolls smoothly by the limit above, and by eye with wheel, touchpad and scrollbar.
- Text, line numbers and spacing match VS Code on the same file, apart from syntax colours.

## Not in this phase

- Cursor, selection, current-line highlight and relative line numbers (P08)
- Opening and saving files, encodings (P09)
- `settings.json` (P10)
- Word wrap and 100 MB files (P12)
- Colours per token (P14)

## Self-review (2026-12-17)

1. **Spec coverage.** "Draw the buffer" and "line numbers": Task 3. "Scrolling": Tasks 2 and 4. "Font settings": Tasks 1 and 3. "A 10k-line file scrolls smoothly": Task 5. The benchmark re-run that every rendering phase needs: Task 5.
2. **Placeholders.** Only the `<…>` values in Task 5 Step 6, which are measured in Steps 4 and 5.
3. **Order.** Tasks 1 and 2 are independent. Task 3 needs both, Task 4 needs 3, Task 5 needs 4.
