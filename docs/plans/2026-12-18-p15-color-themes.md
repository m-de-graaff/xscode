# P15 Color Themes Implementation Plan

> **To execute:** use the `executing-plans` skill. Steps use `- [ ]` for tracking.

**Goal:** The editor and the window take their colors from a VS Code color theme, chosen with `workbench.colorTheme` from VS Code's ten built-in themes or from the `.vsix` files and extension folders in `<user data>/extensions`. The default is VS Code's own default, Dark 2026, and a Rust, TypeScript, JavaScript or JSON file looks as it does in VS Code.

**Architecture:** A new `theme` crate reads a theme file as VS Code does (JSON with comments, `include` chains, `colors`, `tokenColors`, VS Code's default for each workbench color the theme leaves out) and matches TextMate scopes with a port of vscode-textmate's `theme.ts` (a trie of rules, the deepest scope and then the closest parents winning). The `syntax` crate stops handing out its own `Highlight` kinds: each span now carries a `Scope`, a TextMate scope name plus an enclosing context (`meta.block`, `meta.object.member` …), worked out from the grammar's capture name, the text of keywords and operators, and patterns of our own before and after the grammar's query. The `ui` crate keeps the theme in use as a GPUI global (`active_theme`): `Colors` (the workbench colors it draws with) and the style of each `(Language, Scope)`, worked out once.

**Tech stack:** Rust 1.100.1, GPUI 0.3.0, `jsonc-parser` 0.34.2 (MIT; already used by `settings`), `serde_json` 1.0.157, `zip` 9.10.0 with only `deflate-flate2-zlib-rs` (MIT; pulls `flate2` and `zlib-rs`, MIT or Apache-2.0 and Zlib). VS Code's source 1.150.0 is in `.opensrc/vscode` (gitignored); vscode-textmate's `theme.ts` and its tests in `.opensrc/vscode-textmate`.

**Design source:** `docs/design/XSCode design document.md`: P15 row ("Load VS Code themes from `.vsix`; tree-sitter to TextMate scope mapping" / "My current theme looks the same as in VS Code"), and "Syntax and looks" ("Themes: load VS Code color themes … directly from `.vsix` files … tree-sitter captures are mapped to TextMate scopes").

## Decisions made while planning

From the design document, VS Code's source and a comparison with VS Code's own colorize test results. None was put to the user separately, so change them in review.

| Question | Answer |
| --- | --- |
| **"My current theme"** | The user's `settings.json` sets no `workbench.colorTheme`, so it is VS Code 1.150's default, Dark 2026 (`2026-dark.json`, which includes Dark Modern, Dark+ and Dark (Visual Studio)). That is the default here too. |
| **"Looks the same"** | Measured, not eyeballed: VS Code's colorize tests (`extensions/vscode-colorize-tests`) list the color VS Code gives each token of ten Rust, TypeScript, TSX, JavaScript, JSX and JSON files in every built-in theme. `crates/theme/tests/colorize.rs` colors the same files and counts the chars (not white space) with the same color, in Dark 2026, Dark+ and Light+. Measured while planning: Rust 91.7 %, TypeScript 98.2 %, TSX 100 %, JavaScript 99.2 %, JSX 94.9 %, JSON 97.6 % (Dark 2026). The test asserts a minimum a little below each. What is left are the TextMate grammars' own quirks: Rust's grammar on invalid code (`fn foo<A,B> -> C`), byte-string escapes, `_`; JSON's `\u` escapes; a few JSX braces. |
| Built-in themes | The ten themes of VS Code's `theme-defaults` extension, copied unchanged into `crates/theme/themes/` with VS Code's licence, and built into the binary (`include_str!`, 122 KB). Their ids (`settings_id`) and labels are VS Code's; the old ids VS Code migrates (`Default Dark+`, `Visual Studio Dark`, `VS Code Dark` …) are migrated the same way. A theme that is not there is Dark 2026, as in VS Code, without a message. |
| Extension themes | `.vsix` files and unpacked extension folders in `<user data>/extensions`, next to `User`: the `contributes.themes` of their `package.json`, with `%key%` labels from `package.nls.json`. A `.vsix` is a zip with the extension under `extension/`. Nothing is installed or unpacked. Reading the folder happens only when the setting names a theme that is not the one in use. Open VSX downloads are later (P55 reads all declarative contributions). |
| Theme files | As VS Code's `colorThemeData.ts`: JSON with comments and trailing commas; `include` first, then the file's own `colors` and `tokenColors` over it (at most 8 deep); a color set to `"default"` takes back the included one; `tokenColors` given as a path to a `.tmTheme` is not supported (no built-in theme does it). A theme that cannot be read is reported in a message box, and the theme in use stays. |
| Workbench colors | `Colors` in `ui` has the 50 or so colors drawn so far (title bar, activity bar, side bar, panel, status bar, editor, cursor, selection, current line, line numbers, find matches, scrollbar, find widget, inputs, toggles). A color a theme leaves out has VS Code's default from its color registry, for the theme's kind (dark, light, high contrast dark, high contrast light), copied into `defaults.rs`. The status bar uses the `statusBar.noFolder*` colors: there are no folders yet. The caption buttons' close hover stays Windows' red. |
| Token colors | A port of vscode-textmate's `theme.ts` (MIT): rules sorted by scope, then parent scopes, then their order; a trie by the dotted parts of the scope; the match with the deepest scope wins, then the one whose parent scopes are closest. A token's style is merged over the scope path from the outside in, as `StyleAttributes` are in vscode-textmate's `StateStack`. The first rule without a scope is the default: `editor.foreground` and `editor.background` when the theme's own rule has none. |
| Captures to scopes | Each span has a `Scope { context, name }`, and its scope path is `[source.<lang>, context.<lang>, name.<lang>]`. `name` is from the capture name (`function.method` → `entity.name.function`, `type.builtin` → `storage.type.numeric` …) and, for keywords, operators, brackets and a few others, the text of the node (`if` → `keyword.control.conditional`, `let` → `storage.type`, `=` → `keyword.operator.assignment.equal` …), as the TextMate grammars VS Code uses (`rust.tmLanguage.json`, `TypeScript.tmLanguage.json`, `JSON.tmLanguage.json`) name them. Patterns of our own, in `scopes.rs`, go before the grammar's query (a fallback, such as every Rust identifier is `variable.other`) and after it (what the query does not capture: Rust's operators and paths, object keys, JSX tags). A capture `@tm.x` sets the scope `x`; `@context.x` sets the context `x`, painted as a layer under the names. No grammar's query is changed and none is copied from Zed. |
| Bold, italic, underline | From the theme's `fontStyle`, on the shaped text runs. A bold or italic monospace font keeps the same advance, so mouse hit-testing shapes rows without styles. |
| Switching | `workbench.colorTheme` is read with the rest of `settings.json`; changing it redraws every window at once. |
| Not in this phase | Semantic tokens (from language servers, M5); `editor.tokenColorCustomizations` and `workbench.colorCustomizations`; icon themes (P19); the theme picker (Ctrl+K Ctrl+T, with the command palette in M3); `window.autoDetectColorScheme`. |

## VS Code tests ported

- `vscode-textmate/src/tests/themes.test.ts`: the matching tests (`Theme matching`: "gives higher priority to deeper matches", "gives higher priority to parent matches 1" and "2", "can match", "Microsoft/vscode#23460") and the default rule. Its parsing tests check vscode-textmate's internal `ParsedThemeRule` list and are covered by the matching tests.
- `vscode-colorize-tests`: its ten files for the languages we have, with VS Code's colors, as `crates/theme/tests/colorize/`.

## Global Constraints

- Rust `1.100.1`, edition 2024, GPUI `0.3.0`. Do not change the pins.
- Only `ui` depends on GPUI. `theme` and `syntax` stay UI-free and build on Linux.
- Workspace lints apply: no `unsafe`, `dbg!`, `todo!` or `unimplemented!`. Clippy runs with `-D warnings`.
- Licences: `cargo deny check bans licenses sources` must pass. Ported VS Code and vscode-textmate code keeps "(MIT, Copyright (c) Microsoft Corporation)" in its module docs, and names the file it follows. No GPL code or queries (Zed).
- Source files are LF. Use the Write tool, not `Set-Content`.
- Blocks marked `diff` are Git patches against the state after the previous step. Save one outside the repo and run `git apply <file>`, or make the same change by hand. `Cargo.lock` is not shown: cargo adds the new crates to it, and it goes in the commit of the task that adds them.
- Run `cargo fmt --all` before every commit.
- Commits follow Conventional Commits, without tool attribution trailers, as in the existing history.
- `origin` is public. Benchmark configs and results stay in `D:\bench`.
- Commands are PowerShell 7 from `D:\repos\xscode`, in the Visual Studio dev shell (`docs/reference/dev-environment.md`): the grammars are C.
- The user allowed opening and merging the PR once CI passes (2026-12-18).

## Starting state (checked 2026-12-18)

| Need | State |
| --- | --- |
| `main` | Clean, level with `origin/main` at `5edb383` (P14). |
| `crates/theme` | An empty crate in the workspace: a doc comment, no dependencies, not in the workspace dependencies. |
| `crates/syntax` | `Highlight` (18 kinds) and `Span { chars, highlight }`; `Language::highlights()` is the grammar's query, plus JSON's key pattern again (`JSON_KEYS`). |
| `crates/ui` | `colors.rs` is a list of constants of XSCode's own dark palette, `SYNTAX_*` included; `editor_syntax::color(Highlight)` picks one. |
| `crates/settings` | `Settings { editor, eol, files }`; `workbench.colorTheme` is the example of an unknown setting in a test. |
| `.opensrc/vscode` | VS Code 1.150.0's source, with `extensions/theme-defaults/themes` and `extensions/vscode-colorize-tests/test`. |

## File Map

| File | Responsibility |
| --- | --- |
| `crates/theme/src/color.rs` (new) | `Color`: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, transparency |
| `crates/theme/src/json.rs` (new) | JSON with comments, as `settings` reads it |
| `crates/theme/src/token_theme.rs` (new) | `TokenTheme`, `FontStyle`, `Match`, `Style`: vscode-textmate's matching |
| `crates/theme/src/defaults.rs` (new) | VS Code's default of each workbench color used, per kind of theme |
| `crates/theme/src/color_theme.rs` (new) | `ColorTheme`, `ThemeKind`: a theme file with its includes |
| `crates/theme/src/extensions.rs` (new) | `ThemeEntry`, `built_in_themes`, `extension_themes`, `find`, `DEFAULT_THEME` |
| `crates/theme/themes/` (new) | VS Code's ten built-in themes and its licence |
| `crates/theme/tests/token_theme.rs`, `themes.rs` (new) | Matching; loading built-in, folder and `.vsix` themes |
| `crates/syntax/src/scopes.rs` (new) | `Scope`, the patterns of our own, capture names and text to TextMate scopes |
| `crates/syntax/src/highlight.rs`, `language.rs`, `lib.rs` | Spans carry a `Scope`; `Language::scope_name`, `Language::scopes` |
| `crates/theme/tests/colorize.rs`, `colorize/` (new) | The "done when": VS Code's colorize files, against VS Code's colors |
| `crates/ui/src/active_theme.rs` (new) | `Theme`, `TokenStyle`, the theme in use as a GPUI global, `use_theme` |
| `crates/ui/src/colors.rs` | `Colors`: the workbench colors of a theme |
| `crates/ui/src/editor_view.rs`, `editor_syntax.rs`, `editor_font.rs`, `editor_mouse.rs`, `text_field.rs`, `find_widget.rs`, `shell.rs`, `title_bar.rs`, `lib.rs` | Drawn in the theme's colors and token styles |
| `crates/settings/src/values.rs`, `crates/ui/src/user_files.rs` | `workbench.colorTheme` |

---

### Task 1: The theme crate

**Files:**
- Create: `crates/theme/src/color.rs`, `json.rs`, `token_theme.rs`, `defaults.rs`, `color_theme.rs`, `extensions.rs`; `crates/theme/themes/` (ten `.json` files and `LICENSE.txt`, copied)
- Modify: `crates/theme/Cargo.toml`, `crates/theme/src/lib.rs`, `Cargo.lock`
- Test: `crates/theme/tests/token_theme.rs`, `crates/theme/tests/themes.rs` (new); unit tests in `color.rs`

**Interfaces:**
- Consumes: nothing of this phase.
- Produces, from `theme`:
  - `Color(pub u32)` (0xRRGGBBAA) with `parse(&str) -> Option<Color>`, `transparent(self, f32) -> Color` and `alpha(self) -> u8`
  - `FontStyle(pub u8)` with `ITALIC`, `BOLD`, `UNDERLINE`, `STRIKETHROUGH` and `italic()`, `bold()`, `underline()`, `strikethrough()`
  - `Match { font_style: Option<FontStyle>, foreground: Option<Color>, background: Option<Color> }`, `Style { font_style: FontStyle, foreground: Color, background: Color }`
  - `TokenTheme::new(&[serde_json::Value]) -> TokenTheme`, and on it `defaults() -> Style`, `matches(&[&str]) -> Option<Match>`, `style(&[&str]) -> Style` (the path from the outside in); it is `Clone`
  - `ThemeKind { Dark, Light, HighContrastDark, HighContrastLight }`
  - `ColorTheme { label: String, settings_id: String, kind: ThemeKind, tokens: TokenTheme, .. }` with `color(&self, id) -> Option<Color>` (the theme's, or VS Code's default), `defines(&self, id) -> bool`
  - `ThemeEntry { label, settings_id, kind, .. }` with `load(&self) -> Result<ColorTheme, String>`; `built_in_themes() -> Vec<ThemeEntry>`, `extension_themes(&Path) -> Vec<ThemeEntry>`, `find(&[ThemeEntry], setting: &str) -> Option<&ThemeEntry>`, `DEFAULT_THEME: &str` (`"Dark 2026"`)

- [ ] **Step 1: Copy VS Code's themes, write the failing tests**

```powershell
New-Item -ItemType Directory -Force crates/theme/themes | Out-Null
Copy-Item .opensrc/vscode/extensions/theme-defaults/themes/*.json crates/theme/themes/
Copy-Item .opensrc/vscode/LICENSE.txt crates/theme/themes/LICENSE.txt
```

Expect ten files: `2026-dark.json`, `2026-light.json`, `dark_modern.json`, `dark_plus.json`, `dark_vs.json`, `hc_black.json`, `hc_light.json`, `light_modern.json`, `light_plus.json`, `light_vs.json`, unchanged.

`crates/theme/tests/themes.rs` (new):

```rust
//! Loading themes: VS Code's own, with the files they include, and those of extensions.

use std::fs;
use std::io::Write;
use std::path::Path;

use theme::{Color, ColorTheme, DEFAULT_THEME, ThemeKind, built_in_themes, extension_themes, find};

fn built_in(name: &str) -> ColorTheme {
    find(&built_in_themes(), name).unwrap().load().unwrap()
}

#[test]
fn every_built_in_theme_loads() {
    let themes = built_in_themes();
    assert_eq!(themes.len(), 10);
    for entry in &themes {
        let theme = entry.load().unwrap();
        assert!(
            theme.color("editor.background").is_some(),
            "{}",
            entry.label
        );
    }
}

#[test]
fn dark_2026_is_the_default_and_has_its_colors() {
    let theme = built_in(DEFAULT_THEME);
    assert_eq!(theme.label, "Dark 2026");
    assert_eq!(theme.kind, ThemeKind::Dark);
    assert_eq!(theme.color("editor.background"), Color::parse("#121314"));
    assert_eq!(theme.color("editor.foreground"), Color::parse("#BBBEBF"));
    // Plain text has the editor's colors.
    assert_eq!(theme.tokens.defaults().foreground, Color(0xbbbebfff));
    let keyword = theme.tokens.style(&["source.rust", "keyword.other.rust"]);
    assert_eq!(keyword.foreground, Color(0xff7b72ff));
}

#[test]
fn an_included_theme_comes_first() {
    // Dark 2026 includes Dark Modern, which includes Dark+, which includes Dark (Visual Studio).
    let theme = built_in("Dark 2026");
    // Dark+'s rule, which Dark 2026 does not change.
    let namespace = theme
        .tokens
        .style(&["source.rust", "entity.name.namespace.rust"]);
    assert_eq!(namespace.foreground, Color(0x4ec9b0ff));
    // Dark Modern's color, which Dark 2026 sets again.
    assert_eq!(theme.color("statusBar.background"), Color::parse("#191A1B"));
}

#[test]
fn colors_a_theme_does_not_set_have_vs_codes_defaults() {
    let theme = built_in("Visual Studio Dark");
    // Not in the theme: the dark default.
    assert!(!theme.defines("editor.lineHighlightBorder"));
    assert_eq!(
        theme.color("editor.lineHighlightBorder"),
        Color::parse("#282828")
    );
    assert_eq!(theme.color("editor.lineHighlightBackground"), None);
    // A default made from another color.
    let focus = theme.color("focusBorder").unwrap();
    assert!(!theme.defines("inputOption.activeBackground"));
    assert_eq!(
        theme.color("inputOption.activeBackground"),
        Some(focus.transparent(0.4))
    );
    let light = built_in("Visual Studio Light");
    assert_eq!(
        light.color("titleBar.activeBackground"),
        Color::parse("#DDDDDD")
    );
}

#[test]
fn old_names_of_the_built_in_themes_still_work() {
    let themes = built_in_themes();
    assert_eq!(find(&themes, "Default Dark+").unwrap().label, "Dark+");
    assert_eq!(find(&themes, "VS Code Dark").unwrap().label, "Dark 2026");
    assert!(find(&themes, "Monokai").is_none());
}

const MANIFEST: &str = r#"{
    "name": "night",
    "contributes": {
        "themes": [
            { "label": "%night%", "uiTheme": "vs-dark", "path": "./themes/night.json" },
            { "id": "Day Light", "label": "Day", "uiTheme": "vs", "path": "./themes/day.json" },
            { "label": "Broken", "uiTheme": "nonsense", "path": "./themes/day.json" }
        ]
    }
}"#;

const NIGHT: &str = r##"{
    // Comments and a comma too many, as VS Code allows.
    "include": "./base.json",
    "colors": { "editor.background": "#000010", "editor.foreground": "default", },
    "tokenColors": [{ "scope": "keyword", "settings": { "foreground": "#ff0000" } }],
}"##;

const BASE: &str = r##"{
    "colors": { "editor.foreground": "#eeeeee", "sideBar.background": "#101010" },
    "tokenColors": [{ "scope": "keyword", "settings": { "foreground": "#00ff00", "fontStyle": "bold" } }]
}"##;

const DAY: &str = r##"{ "colors": { "editor.background": "#fffff0" } }"##;

fn write_extension(folder: &Path) {
    fs::create_dir_all(folder.join("themes")).unwrap();
    fs::write(folder.join("package.json"), MANIFEST).unwrap();
    fs::write(
        folder.join("package.nls.json"),
        r#"{ "night": "Night Sky" }"#,
    )
    .unwrap();
    fs::write(folder.join("themes/night.json"), NIGHT).unwrap();
    fs::write(folder.join("themes/base.json"), BASE).unwrap();
    fs::write(folder.join("themes/day.json"), DAY).unwrap();
}

fn write_vsix(file: &Path) {
    let mut zip = zip::ZipWriter::new(fs::File::create(file).unwrap());
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (path, text) in [
        ("extension/package.json", MANIFEST),
        ("extension/package.nls.json", r#"{ "night": "Night Sky" }"#),
        ("extension/themes/night.json", NIGHT),
        ("extension/themes/base.json", BASE),
        ("extension/themes/day.json", DAY),
    ] {
        zip.start_file(path, options).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

#[track_caller]
fn assert_night_and_day(folder: &Path) {
    let themes = extension_themes(folder);
    let labels: Vec<&str> = themes.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels, ["Night Sky", "Day"]);
    // Without an id, the label is the setting's name.
    let night = find(&themes, "Night Sky").unwrap().load().unwrap();
    assert_eq!(night.kind, ThemeKind::Dark);
    assert_eq!(night.color("editor.background"), Color::parse("#000010"));
    // `default` takes back what the included file set.
    assert_eq!(night.color("editor.foreground"), Color::parse("#BBBBBB"));
    assert_eq!(night.color("sideBar.background"), Color::parse("#101010"));
    // The later rule sets the color; the style of the earlier one stays.
    let keyword = night.tokens.style(&["source.rust", "keyword.control.rust"]);
    assert_eq!(keyword.foreground, Color(0xff0000ff));
    assert!(keyword.font_style.bold());
    let day = find(&themes, "Day Light").unwrap().load().unwrap();
    assert_eq!(day.kind, ThemeKind::Light);
    assert_eq!(day.color("editor.background"), Color::parse("#fffff0"));
}

#[test]
fn themes_of_an_extension_folder_load() {
    let dir = tempfile::tempdir().unwrap();
    write_extension(&dir.path().join("someone.night-1.0.0"));
    assert_night_and_day(dir.path());
}

#[test]
fn themes_of_a_vsix_load() {
    let dir = tempfile::tempdir().unwrap();
    write_vsix(&dir.path().join("night-1.0.0.vsix"));
    assert_night_and_day(dir.path());
}

#[test]
fn what_is_not_an_extension_is_left_out() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("notes.txt"), "hello").unwrap();
    fs::write(dir.path().join("broken.vsix"), "not a zip").unwrap();
    fs::create_dir(dir.path().join("empty")).unwrap();
    assert!(extension_themes(dir.path()).is_empty());
    assert!(extension_themes(&dir.path().join("missing")).is_empty());
}

#[test]
fn a_theme_that_cannot_be_read_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("night");
    write_extension(&folder);
    fs::write(folder.join("themes/base.json"), "[1, 2]").unwrap();
    let themes = extension_themes(dir.path());
    let error = find(&themes, "Night Sky").unwrap().load().unwrap_err();
    assert!(error.contains("base.json"), "{error}");
}
```

`crates/theme/tests/token_theme.rs` (new):

```rust
//! Ported from vscode-textmate's `src/tests/themes.test.ts` (MIT, Copyright (c) Microsoft
//! Corporation), at the version VS Code 1.150.0 uses: the tests of theme matching.

use serde_json::{Value, json};
use theme::{Color, FontStyle, Match, TokenTheme};

fn theme(rules: Value) -> TokenTheme {
    TokenTheme::new(rules.as_array().unwrap())
}

fn hex(text: &str) -> Option<Color> {
    Color::parse(text)
}

fn foreground(theme: &TokenTheme, path: &[&str]) -> Option<Color> {
    theme.matches(path).and_then(|found| found.foreground)
}

#[test]
fn deeper_matches_win() {
    let theme = theme(json!([
        { "settings": { "foreground": "#100000", "background": "#200000" } },
        { "scope": "punctuation.definition.string.begin.html", "settings": { "foreground": "#300000" } },
        { "scope": "meta.tag punctuation.definition.string", "settings": { "foreground": "#400000" } },
    ]));
    assert_eq!(
        foreground(&theme, &["punctuation.definition.string.begin.html"]),
        hex("#300000")
    );
}

#[test]
fn parent_matches_win_1() {
    let theme = theme(json!([
        { "settings": { "foreground": "#100000", "background": "#200000" } },
        { "scope": "c a", "settings": { "foreground": "#300000" } },
        { "scope": "d a.b", "settings": { "foreground": "#400000" } },
        { "scope": "a", "settings": { "foreground": "#500000" } },
    ]));
    assert_eq!(foreground(&theme, &["d", "a.b"]), hex("#400000"));
}

#[test]
fn parent_matches_win_2() {
    let theme = theme(json!([
        { "settings": { "foreground": "#100000", "background": "#200000" } },
        { "scope": "meta.tag entity", "settings": { "foreground": "#300000" } },
        { "scope": "meta.selector.css entity.name.tag", "settings": { "foreground": "#400000" } },
        { "scope": "entity", "settings": { "foreground": "#500000" } },
    ]));
    let path = [
        "text.html.cshtml",
        "meta.tag.structure.any.html",
        "entity.name.tag.structure.any.html",
    ];
    assert_eq!(foreground(&theme, &path), hex("#300000"));
}

#[test]
fn matching_can_match() {
    let theme = theme(json!([
        { "settings": { "foreground": "#F8F8F2", "background": "#272822" } },
        { "scope": "source, something", "settings": { "background": "#100000" } },
        { "scope": ["bar", "baz"], "settings": { "background": "#200000" } },
        { "scope": "source.css selector bar", "settings": { "fontStyle": "bold" } },
        { "scope": "constant", "settings": { "fontStyle": "italic", "foreground": "#300000" } },
        { "scope": "constant.numeric", "settings": { "foreground": "#400000" } },
        { "scope": "constant.numeric.hex", "settings": { "fontStyle": "bold" } },
        { "scope": "constant.numeric.oct", "settings": { "fontStyle": "bold italic underline" } },
        { "scope": "constant.numeric.dec", "settings": { "fontStyle": "", "foreground": "#500000" } },
        { "scope": "storage.object.bar", "settings": { "fontStyle": "", "foreground": "#600000" } },
    ]));
    let style = |bits: u8| Some(FontStyle(bits));
    let (italic, bold, underline) = (FontStyle::ITALIC, FontStyle::BOLD, FontStyle::UNDERLINE);
    let set = |font_style, foreground: Option<&str>, background: Option<&str>| {
        Some(Match {
            font_style,
            foreground: foreground.and_then(hex),
            background: background.and_then(hex),
        })
    };
    let cases: &[(&[&str], Option<Match>)] = &[
        (&["source"], set(None, None, Some("#100000"))),
        (&["source.ts"], set(None, None, Some("#100000"))),
        (&["source.tss"], set(None, None, Some("#100000"))),
        (&["something"], set(None, None, Some("#100000"))),
        (&["something.ts"], set(None, None, Some("#100000"))),
        (&["something.tss"], set(None, None, Some("#100000"))),
        (&["baz"], set(None, None, Some("#200000"))),
        (&["baz.ts"], set(None, None, Some("#200000"))),
        (&["baz.tss"], set(None, None, Some("#200000"))),
        (&["constant"], set(style(italic), Some("#300000"), None)),
        (
            &["constant.string"],
            set(style(italic), Some("#300000"), None),
        ),
        (&["constant.hex"], set(style(italic), Some("#300000"), None)),
        (
            &["constant.numeric"],
            set(style(italic), Some("#400000"), None),
        ),
        (
            &["constant.numeric.baz"],
            set(style(italic), Some("#400000"), None),
        ),
        (
            &["constant.numeric.hex"],
            set(style(bold), Some("#400000"), None),
        ),
        (
            &["constant.numeric.hex.baz"],
            set(style(bold), Some("#400000"), None),
        ),
        (
            &["constant.numeric.oct"],
            set(style(italic | bold | underline), Some("#400000"), None),
        ),
        (
            &["constant.numeric.oct.baz"],
            set(style(italic | bold | underline), Some("#400000"), None),
        ),
        (
            &["constant.numeric.dec"],
            set(style(0), Some("#500000"), None),
        ),
        (
            &["constant.numeric.dec.baz"],
            set(style(0), Some("#500000"), None),
        ),
        (
            &["storage.object.bar"],
            set(style(0), Some("#600000"), None),
        ),
        (
            &["storage.object.bar.baz"],
            set(style(0), Some("#600000"), None),
        ),
        (&["storage.object.bart"], set(None, None, None)),
        (&["storage.object"], set(None, None, None)),
        (&["storage"], set(None, None, None)),
        (&[""], set(None, None, None)),
        (&["bazz"], set(None, None, None)),
        (&["asdfg"], set(None, None, None)),
        (&["bar"], set(None, None, Some("#200000"))),
        (
            &["source.css", "selector", "bar"],
            set(style(bold), None, Some("#200000")),
        ),
    ];
    for (path, expected) in cases {
        assert_eq!(theme.matches(path), *expected, "{path:?}");
    }
}

#[test]
fn issue_23460_the_deepest_parent_decides() {
    let theme = theme(json!([
        { "settings": { "foreground": "#aec2e0", "background": "#14191f" } },
        {
            "name": "JSON String",
            "scope": "meta.structure.dictionary.json string.quoted.double.json",
            "settings": { "foreground": "#FF410D" }
        },
        {
            "scope": "meta.structure.dictionary.json string.quoted.double.json",
            "settings": { "foreground": "#ffffff" }
        },
        {
            "scope": "meta.structure.dictionary.value.json string.quoted.double.json",
            "settings": { "foreground": "#FF410D" }
        },
    ]));
    let path = [
        "source.json",
        "meta.structure.dictionary.json",
        "meta.structure.dictionary.value.json",
        "string.quoted.double.json",
    ];
    assert_eq!(foreground(&theme, &path), hex("#FF410D"));
}

#[test]
fn the_first_rule_without_a_scope_is_the_default() {
    let theme = theme(json!([
        { "settings": { "foreground": "#F8F8F2", "background": "#272822" } },
        { "scope": "constant", "settings": { "foreground": "#300000" } },
    ]));
    assert_eq!(theme.defaults().foreground, Color(0xf8f8f2ff));
    assert_eq!(theme.defaults().background, Color(0x272822ff));
    // A token gets its scopes' colors over the defaults.
    let style = theme.style(&["source.ts", "constant.numeric.ts"]);
    assert_eq!(style.foreground, Color(0x300000ff));
    assert_eq!(style.background, Color(0x272822ff));
}

#[test]
fn issue_38_rules_with_invalid_colors_set_no_color() {
    let theme = theme(json!([
        { "settings": { "foreground": "#F8F8F2", "background": "#272822" } },
        { "scope": "constant", "settings": { "foreground": "red", "fontStyle": "bold" } },
        { "scope": "string", "settings": { "foreground": "#12345" } },
    ]));
    assert_eq!(
        theme.matches(&["constant"]),
        Some(Match {
            font_style: Some(FontStyle(FontStyle::BOLD)),
            foreground: None,
            background: None,
        })
    );
    assert_eq!(foreground(&theme, &["string"]), None);
}

#[test]
fn a_child_combinator_needs_the_direct_parent() {
    let theme = theme(json!([
        { "settings": { "foreground": "#100000" } },
        { "scope": "a > b", "settings": { "foreground": "#200000" } },
    ]));
    assert_eq!(foreground(&theme, &["a", "b"]), hex("#200000"));
    assert_eq!(foreground(&theme, &["a", "c", "b"]), None);
}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p theme`
Expect: a build error, `unresolved imports theme::Color, theme::FontStyle …`.

- [ ] **Step 3: Implement**

`crates/theme/Cargo.toml`:

```diff
diff --git a/crates/theme/Cargo.toml b/crates/theme/Cargo.toml
index d45ffb8..c480fe9 100644
--- a/crates/theme/Cargo.toml
+++ b/crates/theme/Cargo.toml
@@ -9,3 +9,9 @@ publish.workspace = true
 workspace = true
 
 [dependencies]
+jsonc-parser = { version = "0.34.2", features = ["serde"] }
+serde_json = "1.0.157"
+zip = { version = "9.10.0", default-features = false, features = ["deflate-flate2-zlib-rs"] }
+
+[dev-dependencies]
+tempfile = "3.27.0"
```

`crates/theme/src/color.rs` (new):

```rust
//! A color as themes write it.

/// 0xRRGGBBAA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color(pub u32);

impl Color {
    pub const TRANSPARENT: Color = Color(0);

    /// `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`, as VS Code's `Color.fromHex` reads them.
    pub fn parse(text: &str) -> Option<Color> {
        let hex = text.strip_prefix('#')?;
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let digits: Vec<u32> = hex.chars().filter_map(|c| c.to_digit(16)).collect();
        let value = match digits.len() {
            3 | 4 => {
                let alpha = digits.get(3).copied().unwrap_or(15);
                [digits[0], digits[1], digits[2], alpha]
                    .iter()
                    .fold(0, |value, digit| (value << 8) | (digit * 17))
            }
            6 => (u32::from_str_radix(hex, 16).ok()? << 8) | 0xff,
            8 => u32::from_str_radix(hex, 16).ok()?,
            _ => return None,
        };
        Some(Color(value))
    }

    /// The same color, `factor` times as opaque: VS Code's `transparent`.
    pub fn transparent(self, factor: f32) -> Color {
        let alpha = (self.0 & 0xff) as f32 * factor;
        Color((self.0 & 0xffff_ff00) | alpha.round().clamp(0.0, 255.0) as u32)
    }

    pub fn alpha(self) -> u8 {
        (self.0 & 0xff) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_forms_of_hex_are_read() {
        assert_eq!(Color::parse("#ABC"), Some(Color(0xaabbccff)));
        assert_eq!(Color::parse("#abc8"), Some(Color(0xaabbcc88)));
        assert_eq!(Color::parse("#276782"), Some(Color(0x276782ff)));
        assert_eq!(Color::parse("#276782dd"), Some(Color(0x276782dd)));
        for bad in ["276782", "#27678", "#2767822", "#gggggg", "", "#"] {
            assert_eq!(Color::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn transparent_scales_the_alpha() {
        assert_eq!(Color(0x3c3c3cff).transparent(0.6), Color(0x3c3c3c99));
        assert_eq!(Color(0x79797966).transparent(0.5), Color(0x79797933));
    }
}
```

`crates/theme/src/color_theme.rs` (new):

```rust
//! A color theme: the workbench colors and the token colors. Follows `_loadColorTheme` and
//! `tokenColors` in VS Code 1.150.0's `src/vs/workbench/services/themes/common/colorThemeData.ts`.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::defaults;
use crate::{Color, TokenTheme};

/// The base a theme builds on: VS Code's `uiTheme`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeKind {
    /// `vs-dark`
    Dark,
    /// `vs`
    Light,
    /// `hc-black`
    HighContrastDark,
    /// `hc-light`
    HighContrastLight,
}

impl ThemeKind {
    pub fn from_ui_theme(ui_theme: &str) -> Option<ThemeKind> {
        match ui_theme {
            "vs-dark" => Some(ThemeKind::Dark),
            "vs" => Some(ThemeKind::Light),
            "hc-black" => Some(ThemeKind::HighContrastDark),
            "hc-light" => Some(ThemeKind::HighContrastLight),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ColorTheme {
    /// The name shown to the user.
    pub label: String,
    /// The name `workbench.colorTheme` gives it: its id, or its label when it has none.
    pub settings_id: String,
    pub kind: ThemeKind,
    colors: HashMap<String, Color>,
    pub tokens: TokenTheme,
}

impl ColorTheme {
    /// Reads a theme file of an extension, and the files it includes. `read` gives the text of a
    /// file of the extension by its path in it, such as `themes/dark.json`.
    pub fn load(
        label: &str,
        settings_id: &str,
        kind: ThemeKind,
        path: &str,
        read: &dyn Fn(&str) -> Result<String, String>,
    ) -> Result<ColorTheme, String> {
        let mut colors = HashMap::new();
        let mut rules = Vec::new();
        load_file(path, read, &mut colors, &mut rules, 0)?;
        let mut theme = ColorTheme {
            label: label.to_owned(),
            settings_id: settings_id.to_owned(),
            kind,
            colors,
            tokens: TokenTheme::new(&[]),
        };
        // The default rule comes first, from the editor's colors. Other rules need a scope.
        let hex = |color: Option<Color>| color.map(|Color(value)| format!("#{value:08x}"));
        let mut token_rules = vec![json!({
            "settings": {
                "foreground": hex(theme.color("editor.foreground")),
                "background": hex(theme.color("editor.background")),
            }
        })];
        token_rules.extend(rules.into_iter().filter(|rule| {
            let scoped = match rule.get("scope") {
                Some(Value::String(scope)) => !scope.is_empty(),
                Some(Value::Array(_)) => true,
                _ => false,
            };
            scoped && rule.get("settings").is_some_and(Value::is_object)
        }));
        theme.tokens = TokenTheme::new(&token_rules);
        Ok(theme)
    }

    /// A workbench color, such as `editor.background`: the theme's, or VS Code's default.
    /// `None` for no color, which is not drawn.
    pub fn color(&self, id: &str) -> Option<Color> {
        self.color_at(id, 0)
    }

    fn color_at(&self, id: &str, depth: usize) -> Option<Color> {
        if let Some(color) = self.colors.get(id) {
            return Some(*color);
        }
        // Defaults refer to other colors, a few deep.
        if depth > 8 {
            return None;
        }
        defaults::default(id, self.kind)?.resolve(|other| self.color_at(other, depth + 1))
    }

    /// Whether the theme sets a color itself.
    pub fn defines(&self, id: &str) -> bool {
        self.colors.contains_key(id)
    }

    /// The ids of the workbench colors this app draws.
    pub fn known_colors() -> impl Iterator<Item = &'static str> {
        defaults::ids()
    }
}

/// Reads one theme file into `colors` and `rules`, after the file it includes.
fn load_file(
    path: &str,
    read: &dyn Fn(&str) -> Result<String, String>,
    colors: &mut HashMap<String, Color>,
    rules: &mut Vec<Value>,
    depth: usize,
) -> Result<(), String> {
    if depth > 8 {
        return Err(format!("'{path}' includes too many files."));
    }
    let text = read(path)?;
    let Some(Value::Object(theme)) =
        crate::json::parse(&text).map_err(|error| format!("Problems parsing '{path}': {error}"))?
    else {
        return Err(format!("'{path}' is not a theme: an object was expected."));
    };
    if let Some(Value::String(include)) = theme.get("include") {
        load_file(&join(path, include), read, colors, rules, depth + 1)?;
    }
    if let Some(Value::Object(theme_colors)) = theme.get("colors") {
        for (id, value) in theme_colors {
            match value.as_str() {
                // A theme can turn a color of the theme it includes back to the default.
                Some("default") => {
                    colors.remove(id);
                }
                Some(text) => {
                    if let Some(color) = Color::parse(text) {
                        colors.insert(id.clone(), color);
                    }
                }
                None => {}
            }
        }
    }
    if let Some(Value::Array(token_colors)) = theme.get("tokenColors") {
        rules.extend(token_colors.iter().cloned());
    }
    Ok(())
}

/// A path next to another file: `join("themes/a.json", "./b.json")` is `themes/b.json`.
pub(crate) fn join(file: &str, relative: &str) -> String {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}
```

`crates/theme/src/defaults.rs` (new):

```rust
//! What a workbench color is when a theme does not set it: the defaults VS Code 1.150.0 registers
//! in `src/vs/platform/theme/common/colors/*.ts`, `src/vs/editor/common/core/editorColorRegistry.ts`
//! and `src/vs/workbench/common/theme.ts`, for the colors this app draws.

use crate::{Color, ThemeKind};

/// How a default is made.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Fallback {
    /// No color: nothing is drawn.
    Unset,
    Hex(u32),
    /// Another color.
    Ref(&'static str),
    /// Another color, more transparent.
    Transparent(&'static str, f32),
}

use Fallback::{Hex, Ref, Transparent, Unset};

/// Each color with its default for dark, light, high contrast dark and high contrast light
/// themes.
const DEFAULTS: &[(&str, [Fallback; 4])] = &[
    // Base colors.
    (
        "foreground",
        [
            Hex(0xccccccff),
            Hex(0x616161ff),
            Hex(0xffffffff),
            Hex(0x292929ff),
        ],
    ),
    (
        "disabledForeground",
        [
            Hex(0xcccccc80),
            Hex(0x61616180),
            Hex(0xa5a5a5ff),
            Hex(0x7f7f7fff),
        ],
    ),
    (
        "errorForeground",
        [
            Hex(0xf48771ff),
            Hex(0xa1260dff),
            Hex(0xf48771ff),
            Hex(0xb5200dff),
        ],
    ),
    (
        "icon.foreground",
        [
            Hex(0xc5c5c5ff),
            Hex(0x424242ff),
            Hex(0xffffffff),
            Hex(0x292929ff),
        ],
    ),
    (
        "focusBorder",
        [
            Hex(0x007fd4ff),
            Hex(0x0090f1ff),
            Hex(0xf38518ff),
            Hex(0x006bbdff),
        ],
    ),
    (
        "contrastBorder",
        [Unset, Unset, Hex(0x6fc3dfff), Hex(0x0f4a85ff)],
    ),
    (
        "contrastActiveBorder",
        [Unset, Unset, Ref("focusBorder"), Ref("focusBorder")],
    ),
    // Inputs.
    (
        "input.background",
        [
            Hex(0x3c3c3cff),
            Hex(0xffffffff),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    ("input.foreground", [Ref("foreground"); 4]),
    (
        "input.border",
        [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
    ),
    (
        "input.placeholderForeground",
        [
            Transparent("foreground", 0.5),
            Transparent("foreground", 0.5),
            Transparent("foreground", 0.7),
            Transparent("foreground", 0.7),
        ],
    ),
    (
        "inputOption.activeBorder",
        [
            Hex(0x007accff),
            Hex(0x007accff),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    (
        "inputOption.activeBackground",
        [
            Transparent("focusBorder", 0.4),
            Transparent("focusBorder", 0.2),
            Hex(0x00000000),
            Hex(0x00000000),
        ],
    ),
    (
        "inputOption.activeForeground",
        [
            Hex(0xffffffff),
            Hex(0x000000ff),
            Ref("foreground"),
            Ref("foreground"),
        ],
    ),
    (
        "inputOption.hoverBackground",
        [Hex(0x5a5d5e80), Hex(0xb8b8b850), Unset, Unset],
    ),
    (
        "inputValidation.errorBorder",
        [
            Hex(0xbe1100ff),
            Hex(0xbe1100ff),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    (
        "toolbar.hoverBackground",
        [Hex(0x5a5d5e50), Hex(0xb8b8b850), Unset, Unset],
    ),
    // Scroll bars.
    (
        "scrollbarSlider.background",
        [
            Hex(0x79797966),
            Hex(0x64646466),
            Transparent("contrastBorder", 0.6),
            Transparent("contrastBorder", 0.4),
        ],
    ),
    (
        "scrollbarSlider.hoverBackground",
        [
            Hex(0x646464b3),
            Hex(0x646464b3),
            Transparent("contrastBorder", 0.8),
            Transparent("contrastBorder", 0.8),
        ],
    ),
    (
        "scrollbarSlider.activeBackground",
        [
            Hex(0xbfbfbf66),
            Hex(0x00000099),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    // The editor.
    (
        "editor.background",
        [
            Hex(0x1e1e1eff),
            Hex(0xffffffff),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    (
        "editor.foreground",
        [
            Hex(0xbbbbbbff),
            Hex(0x333333ff),
            Hex(0xffffffff),
            Ref("foreground"),
        ],
    ),
    (
        "editor.selectionBackground",
        [
            Hex(0x264f78ff),
            Hex(0xadd6ffff),
            Hex(0xf3f518ff),
            Hex(0x0f4a85ff),
        ],
    ),
    (
        "editor.inactiveSelectionBackground",
        [
            Transparent("editor.selectionBackground", 0.5),
            Transparent("editor.selectionBackground", 0.5),
            Transparent("editor.selectionBackground", 0.7),
            Transparent("editor.selectionBackground", 0.5),
        ],
    ),
    ("editor.lineHighlightBackground", [Unset; 4]),
    (
        "editor.lineHighlightBorder",
        [
            Hex(0x282828ff),
            Hex(0xeeeeeeff),
            Hex(0xf38518ff),
            Ref("contrastBorder"),
        ],
    ),
    (
        "editorCursor.foreground",
        [
            Hex(0xaeafadff),
            Hex(0x000000ff),
            Hex(0xffffffff),
            Hex(0x0f4a85ff),
        ],
    ),
    (
        "editorLineNumber.foreground",
        [
            Hex(0x858585ff),
            Hex(0x237893ff),
            Hex(0xffffffff),
            Hex(0x292929ff),
        ],
    ),
    (
        "editorLineNumber.activeForeground",
        [Ref("editorActiveLineNumber.foreground"); 4],
    ),
    (
        "editorActiveLineNumber.foreground",
        [
            Hex(0xc6c6c6ff),
            Hex(0x0b216fff),
            Ref("contrastActiveBorder"),
            Ref("contrastActiveBorder"),
        ],
    ),
    (
        "editor.findRangeHighlightBackground",
        [Hex(0x3a3d4166), Hex(0xb4b4b44d), Unset, Unset],
    ),
    (
        "editor.rangeHighlightBackground",
        [Hex(0xffffff0b), Hex(0xfdff0033), Unset, Unset],
    ),
    (
        "editor.findMatchBackground",
        [Hex(0x515c6aff), Hex(0xa8ac94ff), Unset, Unset],
    ),
    (
        "editor.findMatchHighlightBackground",
        [Hex(0xea5c0055), Hex(0xea5c0055), Unset, Unset],
    ),
    (
        "editor.findMatchBorder",
        [
            Unset,
            Unset,
            Ref("contrastActiveBorder"),
            Ref("contrastActiveBorder"),
        ],
    ),
    // Widgets: find.
    (
        "editorWidget.background",
        [
            Hex(0x252526ff),
            Hex(0xf3f3f3ff),
            Hex(0x0c141fff),
            Hex(0xffffffff),
        ],
    ),
    ("editorWidget.foreground", [Ref("foreground"); 4]),
    (
        "editorWidget.border",
        [
            Transparent("editorWidget.foreground", 0.2),
            Transparent("editorWidget.foreground", 0.2),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    // The workbench.
    (
        "titleBar.activeBackground",
        [
            Hex(0x3c3c3cff),
            Hex(0xddddddff),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    (
        "titleBar.activeForeground",
        [
            Hex(0xccccccff),
            Hex(0x333333ff),
            Hex(0xffffffff),
            Hex(0x292929ff),
        ],
    ),
    (
        "titleBar.inactiveBackground",
        [
            Transparent("titleBar.activeBackground", 0.6),
            Transparent("titleBar.activeBackground", 0.6),
            Unset,
            Unset,
        ],
    ),
    (
        "titleBar.inactiveForeground",
        [
            Transparent("titleBar.activeForeground", 0.6),
            Transparent("titleBar.activeForeground", 0.6),
            Unset,
            Hex(0x292929ff),
        ],
    ),
    (
        "titleBar.border",
        [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
    ),
    (
        "activityBar.background",
        [
            Hex(0x333333ff),
            Hex(0x2c2c2cff),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    (
        "activityBar.border",
        [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
    ),
    (
        "sideBar.background",
        [
            Hex(0x252526ff),
            Hex(0xf3f3f3ff),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    (
        "sideBar.border",
        [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
    ),
    ("panel.background", [Ref("editor.background"); 4]),
    (
        "panel.border",
        [
            Hex(0x80808059),
            Hex(0x80808059),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    (
        "statusBar.noFolderBackground",
        [Hex(0x68217aff), Hex(0x68217aff), Unset, Unset],
    ),
    (
        "statusBar.border",
        [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
    ),
    ("statusBar.noFolderBorder", [Ref("statusBar.border"); 4]),
];

/// The default of a color, `None` when it has none or is not known.
pub(crate) fn default(id: &str, kind: ThemeKind) -> Option<Fallback> {
    let index = match kind {
        ThemeKind::Dark => 0,
        ThemeKind::Light => 1,
        ThemeKind::HighContrastDark => 2,
        ThemeKind::HighContrastLight => 3,
    };
    DEFAULTS
        .iter()
        .find(|(name, _)| *name == id)
        .map(|(_, defaults)| defaults[index])
}

/// The ids of all colors with a default.
pub(crate) fn ids() -> impl Iterator<Item = &'static str> {
    DEFAULTS.iter().map(|(id, _)| *id)
}

impl Fallback {
    pub(crate) fn resolve(self, color: impl Fn(&str) -> Option<Color>) -> Option<Color> {
        match self {
            Unset => None,
            Hex(value) => Some(Color(value)),
            Ref(id) => color(id),
            Transparent(id, factor) => color(id).map(|color| color.transparent(factor)),
        }
    }
}
```

`crates/theme/src/extensions.rs` (new):

```rust
//! Where themes come from: VS Code's own themes, which are built in, and the `contributes.themes`
//! of extensions, as `.vsix` files or as unpacked folders. Follows `ThemeRegistry` and
//! `ColorThemeData.fromExtensionTheme` in VS Code 1.150.0's
//! `src/vs/workbench/services/themes/common/themeExtensionPoints.ts` and `colorThemeData.ts`.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::color_theme::join;
use crate::{ColorTheme, ThemeKind};

/// `workbench.colorTheme`'s default.
pub const DEFAULT_THEME: &str = "Dark 2026";

/// VS Code's `theme-defaults` extension, built in: id, label, kind and file.
const BUILT_IN: &[(&str, &str, ThemeKind, &str)] = &[
    (
        "Light 2026",
        "Light 2026",
        ThemeKind::Light,
        "2026-light.json",
    ),
    ("Dark 2026", "Dark 2026", ThemeKind::Dark, "2026-dark.json"),
    ("Dark+", "Dark+", ThemeKind::Dark, "dark_plus.json"),
    (
        "Dark Modern",
        "Dark Modern",
        ThemeKind::Dark,
        "dark_modern.json",
    ),
    ("Light+", "Light+", ThemeKind::Light, "light_plus.json"),
    (
        "Light Modern",
        "Light Modern",
        ThemeKind::Light,
        "light_modern.json",
    ),
    (
        "Visual Studio Dark",
        "Dark (Visual Studio)",
        ThemeKind::Dark,
        "dark_vs.json",
    ),
    (
        "Visual Studio Light",
        "Light (Visual Studio)",
        ThemeKind::Light,
        "light_vs.json",
    ),
    (
        "Default High Contrast",
        "Dark High Contrast",
        ThemeKind::HighContrastDark,
        "hc_black.json",
    ),
    (
        "Default High Contrast Light",
        "Light High Contrast",
        ThemeKind::HighContrastLight,
        "hc_light.json",
    ),
];

/// The files of the built-in themes, by name.
fn built_in_file(name: &str) -> Option<&'static str> {
    Some(match name {
        "2026-dark.json" => include_str!("../themes/2026-dark.json"),
        "2026-light.json" => include_str!("../themes/2026-light.json"),
        "dark_modern.json" => include_str!("../themes/dark_modern.json"),
        "dark_plus.json" => include_str!("../themes/dark_plus.json"),
        "dark_vs.json" => include_str!("../themes/dark_vs.json"),
        "light_modern.json" => include_str!("../themes/light_modern.json"),
        "light_plus.json" => include_str!("../themes/light_plus.json"),
        "light_vs.json" => include_str!("../themes/light_vs.json"),
        "hc_black.json" => include_str!("../themes/hc_black.json"),
        "hc_light.json" => include_str!("../themes/hc_light.json"),
        _ => return None,
    })
}

/// Where the files of an extension are.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Source {
    BuiltIn,
    Folder(PathBuf),
    /// Its files are under `extension/` in the zip.
    Vsix(PathBuf),
}

impl Source {
    /// A file of the extension by its path in it.
    fn read(&self, path: &str) -> Result<String, String> {
        match self {
            Source::BuiltIn => built_in_file(path)
                .map(str::to_owned)
                .ok_or_else(|| format!("'{path}' is not a built-in theme.")),
            Source::Folder(folder) => std::fs::read_to_string(folder.join(path))
                .map_err(|error| format!("Could not read '{path}': {error}")),
            Source::Vsix(file) => read_vsix(file, &format!("extension/{path}")),
        }
    }
}

fn read_vsix(file: &Path, path: &str) -> Result<String, String> {
    let error = |error: &dyn std::fmt::Display| format!("Could not read '{path}': {error}");
    let file = File::open(file).map_err(|e| error(&e))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| error(&e))?;
    let mut entry = zip.by_name(path).map_err(|e| error(&e))?;
    let mut text = String::new();
    entry.read_to_string(&mut text).map_err(|e| error(&e))?;
    Ok(text)
}

/// A theme that can be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeEntry {
    pub label: String,
    /// What `workbench.colorTheme` names it by.
    pub settings_id: String,
    pub kind: ThemeKind,
    source: Source,
    /// The theme file, in the extension.
    path: String,
}

impl ThemeEntry {
    pub fn load(&self) -> Result<ColorTheme, String> {
        let read = |path: &str| self.source.read(path);
        ColorTheme::load(&self.label, &self.settings_id, self.kind, &self.path, &read)
    }
}

/// VS Code's own themes.
pub fn built_in_themes() -> Vec<ThemeEntry> {
    BUILT_IN
        .iter()
        .map(|&(id, label, kind, file)| ThemeEntry {
            label: label.to_owned(),
            settings_id: id.to_owned(),
            kind,
            source: Source::BuiltIn,
            path: file.to_owned(),
        })
        .collect()
}

/// The themes of the extensions in a folder: `.vsix` files, and folders with a `package.json`,
/// as VS Code keeps them. What cannot be read is left out.
pub fn extension_themes(folder: &Path) -> Vec<ThemeEntry> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    let mut themes = Vec::new();
    for path in paths {
        let source = if path.is_dir() {
            Source::Folder(path)
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("vsix"))
        {
            Source::Vsix(path)
        } else {
            continue;
        };
        if let Ok(manifest) = source.read("package.json") {
            themes.extend(contributed_themes(&source, &manifest));
        }
    }
    themes
}

/// `contributes.themes` of a `package.json`. A label like `%name%` is looked up in
/// `package.nls.json`.
fn contributed_themes(source: &Source, manifest: &str) -> Vec<ThemeEntry> {
    let Ok(Some(manifest)) = crate::json::parse(manifest) else {
        return Vec::new();
    };
    let Some(Value::Array(themes)) = manifest.pointer("/contributes/themes") else {
        return Vec::new();
    };
    let nls = source
        .read("package.nls.json")
        .ok()
        .and_then(|text| crate::json::parse(&text).ok().flatten());
    let localized = |text: &str| -> String {
        let key = text.strip_prefix('%').and_then(|t| t.strip_suffix('%'));
        key.and_then(|key| nls.as_ref()?.get(key)?.as_str().map(str::to_owned))
            .unwrap_or_else(|| text.to_owned())
    };
    themes
        .iter()
        .filter_map(|theme| {
            let path = theme.get("path")?.as_str()?;
            let kind = ThemeKind::from_ui_theme(theme.get("uiTheme")?.as_str()?)?;
            let label = theme
                .get("label")
                .and_then(Value::as_str)
                .map(localized)
                .unwrap_or_else(|| path.to_owned());
            let id = theme.get("id").and_then(Value::as_str);
            Some(ThemeEntry {
                settings_id: id.map(str::to_owned).unwrap_or_else(|| label.clone()),
                label,
                kind,
                source: source.clone(),
                path: join("package.json", path),
            })
        })
        .collect()
}

/// `migrateThemeSettingsId`: older names of the built-in themes.
fn migrate(settings_id: &str) -> &str {
    match settings_id {
        "Default Dark Modern" => "Dark Modern",
        "Default Light Modern" => "Light Modern",
        "Default Dark+" => "Dark+",
        "Default Light+" => "Light+",
        "Experimental Dark" | "VS Code Dark" => "Dark 2026",
        "Experimental Light" | "VS Code Light" => "Light 2026",
        other => other,
    }
}

/// The theme `workbench.colorTheme` names.
pub fn find<'a>(themes: &'a [ThemeEntry], setting: &str) -> Option<&'a ThemeEntry> {
    let setting = migrate(setting);
    themes.iter().find(|theme| theme.settings_id == setting)
}
```

`crates/theme/src/json.rs` (new):

```rust
//! JSON with comments and extra commas, as VS Code reads theme files.

use jsonc_parser::{ParseOptions, parse_to_serde_value};
use serde_json::Value;

/// The value in a text, or `None` when it has only white space and comments.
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

`crates/theme/src/lib.rs`:

```diff
diff --git a/crates/theme/src/lib.rs b/crates/theme/src/lib.rs
index e0c1477..358d54f 100644
--- a/crates/theme/src/lib.rs
+++ b/crates/theme/src/lib.rs
@@ -1 +1,14 @@
-//! VS Code color themes and icon themes.
+//! VS Code color themes: the workbench colors and the colors of TextMate scopes, from VS Code's
+//! own themes and from extensions.
+
+mod color;
+mod color_theme;
+mod defaults;
+mod extensions;
+mod json;
+mod token_theme;
+
+pub use color::Color;
+pub use color_theme::{ColorTheme, ThemeKind};
+pub use extensions::{DEFAULT_THEME, ThemeEntry, built_in_themes, extension_themes, find};
+pub use token_theme::{FontStyle, Match, Style, TokenTheme};
```

`crates/theme/src/token_theme.rs` (new):

```rust
//! The colors of TextMate scopes. A port of vscode-textmate's `src/theme.ts` (MIT, Copyright (c)
//! Microsoft Corporation), at the version VS Code 1.150.0 uses: rules are sorted, folded into a
//! trie by the parts of their scope, and the most specific rule for a scope path wins.

use std::cmp::Ordering;
use std::collections::HashMap;

use serde_json::Value;

use crate::Color;

/// Italic, bold, underline and strikethrough, as bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct FontStyle(pub u8);

impl FontStyle {
    pub const ITALIC: u8 = 1;
    pub const BOLD: u8 = 2;
    pub const UNDERLINE: u8 = 4;
    pub const STRIKETHROUGH: u8 = 8;

    pub fn italic(self) -> bool {
        self.0 & Self::ITALIC != 0
    }
    pub fn bold(self) -> bool {
        self.0 & Self::BOLD != 0
    }
    pub fn underline(self) -> bool {
        self.0 & Self::UNDERLINE != 0
    }
    pub fn strikethrough(self) -> bool {
        self.0 & Self::STRIKETHROUGH != 0
    }

    /// `"italic bold"` and the like. Other words are left out.
    fn parse(text: &str) -> FontStyle {
        let mut style = 0;
        for word in text.split(' ') {
            style |= match word {
                "italic" => Self::ITALIC,
                "bold" => Self::BOLD,
                "underline" => Self::UNDERLINE,
                "strikethrough" => Self::STRIKETHROUGH,
                _ => 0,
            };
        }
        FontStyle(style)
    }
}

/// What a rule sets. `None` is not set: an outer scope's value stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Match {
    pub font_style: Option<FontStyle>,
    pub foreground: Option<Color>,
    pub background: Option<Color>,
}

/// How a token looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub foreground: Color,
    pub background: Color,
    pub font_style: FontStyle,
}

#[derive(Debug, Clone)]
struct ParsedRule {
    scope: String,
    /// The deepest first.
    parent_scopes: Option<Vec<String>>,
    index: usize,
    font_style: Option<FontStyle>,
    foreground: Option<Color>,
    background: Option<Color>,
}

#[derive(Debug, Clone)]
struct Rule {
    scope_depth: usize,
    /// The deepest first.
    parent_scopes: Vec<String>,
    font_style: Option<FontStyle>,
    foreground: Option<Color>,
    background: Option<Color>,
}

impl Rule {
    fn accept_overwrite(&mut self, depth: usize, other: &Match) {
        self.scope_depth = self.scope_depth.max(depth);
        if other.font_style.is_some() {
            self.font_style = other.font_style;
        }
        if other.foreground.is_some() {
            self.foreground = other.foreground;
        }
        if other.background.is_some() {
            self.background = other.background;
        }
    }

    fn as_match(&self) -> Match {
        Match {
            font_style: self.font_style,
            foreground: self.foreground,
            background: self.background,
        }
    }
}

#[derive(Debug, Clone)]
struct TrieElement {
    main: Rule,
    with_parents: Vec<Rule>,
    children: HashMap<String, TrieElement>,
}

impl TrieElement {
    fn new(main: Rule, with_parents: Vec<Rule>) -> Self {
        Self {
            main,
            with_parents,
            children: HashMap::new(),
        }
    }

    /// The rules for a scope, the most specific first.
    fn matches(&self, scope: &str) -> Vec<&Rule> {
        if !scope.is_empty() {
            let (head, tail) = scope.split_once('.').unwrap_or((scope, ""));
            if let Some(child) = self.children.get(head) {
                return child.matches(tail);
            }
        }
        let mut rules: Vec<&Rule> = self.with_parents.iter().collect();
        rules.push(&self.main);
        rules.sort_by(|a, b| by_specificity(a, b));
        rules
    }

    fn insert(&mut self, depth: usize, scope: &str, parents: Option<&[String]>, set: &Match) {
        if scope.is_empty() {
            self.insert_here(depth, parents, set);
            return;
        }
        let (head, tail) = scope.split_once('.').unwrap_or((scope, ""));
        let child = self
            .children
            .entry(head.to_owned())
            .or_insert_with(|| TrieElement::new(self.main.clone(), self.with_parents.clone()));
        child.insert(depth + 1, tail, parents, set);
    }

    fn insert_here(&mut self, depth: usize, parents: Option<&[String]>, set: &Match) {
        let Some(parents) = parents else {
            self.main.accept_overwrite(depth, set);
            return;
        };
        if let Some(rule) = self
            .with_parents
            .iter_mut()
            .find(|rule| rule.parent_scopes == parents)
        {
            rule.accept_overwrite(depth, set);
            return;
        }
        // A new rule starts from the main one.
        self.with_parents.push(Rule {
            scope_depth: depth,
            parent_scopes: parents.to_vec(),
            font_style: set.font_style.or(self.main.font_style),
            foreground: set.foreground.or(self.main.foreground),
            background: set.background.or(self.main.background),
        });
    }
}

/// `_cmpBySpecificity`: deeper scopes first, then longer parent scopes, then more of them.
fn by_specificity(a: &Rule, b: &Rule) -> Ordering {
    if a.scope_depth != b.scope_depth {
        return b.scope_depth.cmp(&a.scope_depth);
    }
    let (mut ai, mut bi) = (0, 0);
    loop {
        // Child combinators do not count.
        if a.parent_scopes.get(ai).is_some_and(|scope| scope == ">") {
            ai += 1;
        }
        if b.parent_scopes.get(bi).is_some_and(|scope| scope == ">") {
            bi += 1;
        }
        let (Some(a_scope), Some(b_scope)) = (a.parent_scopes.get(ai), b.parent_scopes.get(bi))
        else {
            break;
        };
        // JavaScript compares lengths in UTF-16 units.
        let a_len = a_scope.encode_utf16().count();
        let b_len = b_scope.encode_utf16().count();
        if a_len != b_len {
            return b_len.cmp(&a_len);
        }
        ai += 1;
        bi += 1;
    }
    b.parent_scopes.len().cmp(&a.parent_scopes.len())
}

/// `strArrCmp`: none first, then shorter, then by each scope.
fn cmp_parents(a: &Option<Vec<String>>, b: &Option<Vec<String>>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(a), Some(b)) if a.len() == b.len() => a.cmp(b),
        (Some(a), Some(b)) => a.len().cmp(&b.len()),
    }
}

/// `_matchesScope`: the same scope, or one under it.
fn matches_scope(scope: &str, pattern: &str) -> bool {
    scope == pattern
        || scope
            .strip_prefix(pattern)
            .is_some_and(|rest| rest.starts_with('.'))
}

/// `_scopePathMatchesParentScopes`. `path` is the outer scopes, the deepest last.
fn path_matches_parents(path: &[&str], parents: &[String]) -> bool {
    let mut path = path;
    let mut index = 0;
    while index < parents.len() {
        let mut pattern = parents[index].as_str();
        let mut must_match = false;
        if pattern == ">" {
            if index == parents.len() - 1 {
                return false;
            }
            index += 1;
            pattern = parents[index].as_str();
            must_match = true;
        }
        loop {
            let Some((last, rest)) = path.split_last() else {
                return false;
            };
            if matches_scope(last, pattern) {
                path = rest;
                break;
            }
            if must_match {
                return false;
            }
            path = rest;
        }
        index += 1;
    }
    true
}

/// The token colors of a theme.
#[derive(Debug, Clone)]
pub struct TokenTheme {
    defaults: Style,
    root: TrieElement,
}

impl TokenTheme {
    /// `parseTheme` and `resolveParsedThemeRules`, from the rules of a theme's `tokenColors`.
    pub fn new(rules: &[Value]) -> TokenTheme {
        let mut parsed = parse_rules(rules);
        parsed.sort_by(|a, b| {
            a.scope
                .encode_utf16()
                .cmp(b.scope.encode_utf16())
                .then_with(|| cmp_parents(&a.parent_scopes, &b.parent_scopes))
                .then(a.index.cmp(&b.index))
        });
        let mut defaults = Style {
            foreground: Color(0x000000ff),
            background: Color(0xffffffff),
            font_style: FontStyle(0),
        };
        let mut rest = parsed.as_slice();
        while let Some((first, others)) = rest.split_first() {
            if !first.scope.is_empty() {
                break;
            }
            if let Some(style) = first.font_style {
                defaults.font_style = style;
            }
            if let Some(color) = first.foreground {
                defaults.foreground = color;
            }
            if let Some(color) = first.background {
                defaults.background = color;
            }
            rest = others;
        }
        let empty = Rule {
            scope_depth: 0,
            parent_scopes: Vec::new(),
            font_style: None,
            foreground: None,
            background: None,
        };
        let mut root = TrieElement::new(empty, Vec::new());
        for rule in rest {
            let set = Match {
                font_style: rule.font_style,
                foreground: rule.foreground,
                background: rule.background,
            };
            root.insert(0, &rule.scope, rule.parent_scopes.as_deref(), &set);
        }
        TokenTheme { defaults, root }
    }

    /// The colors of text without a scope.
    pub fn defaults(&self) -> Style {
        self.defaults
    }

    /// `Theme.match`: what the rules set for the last scope of a path, the outer scopes first.
    /// `None` when no rule fits.
    pub fn matches(&self, path: &[&str]) -> Option<Match> {
        let Some((scope, parents)) = path.split_last() else {
            return Some(Match {
                font_style: Some(self.defaults.font_style),
                foreground: Some(self.defaults.foreground),
                background: Some(self.defaults.background),
            });
        };
        self.root
            .matches(scope)
            .into_iter()
            .find(|rule| path_matches_parents(parents, &rule.parent_scopes))
            .map(Rule::as_match)
    }

    /// How a token with these scopes looks, the outer first: each scope's match over the outer
    /// ones, as vscode-textmate does when it pushes a scope.
    pub fn style(&self, path: &[&str]) -> Style {
        let mut style = self.defaults;
        for end in 1..=path.len() {
            if let Some(set) = self.matches(&path[..end]) {
                if let Some(font_style) = set.font_style {
                    style.font_style = font_style;
                }
                if let Some(color) = set.foreground {
                    style.foreground = color;
                }
                if let Some(color) = set.background {
                    style.background = color;
                }
            }
        }
        style
    }
}

/// `parseTheme`: one rule per scope selector of each entry.
fn parse_rules(rules: &[Value]) -> Vec<ParsedRule> {
    let mut parsed = Vec::new();
    for (index, entry) in rules.iter().enumerate() {
        let Some(settings) = entry.get("settings").filter(|s| s.is_object()) else {
            continue;
        };
        let scopes: Vec<String> = match entry.get("scope") {
            Some(Value::String(scope)) => scope
                .trim_matches(',')
                .split(',')
                .map(str::to_owned)
                .collect(),
            Some(Value::Array(scopes)) => scopes
                .iter()
                .filter_map(|scope| scope.as_str().map(str::to_owned))
                .collect(),
            _ => vec![String::new()],
        };
        let font_style = settings
            .get("fontStyle")
            .and_then(Value::as_str)
            .map(FontStyle::parse);
        let color = |name: &str| {
            settings
                .get(name)
                .and_then(Value::as_str)
                .filter(|text| valid_hex(text))
                .and_then(Color::parse)
        };
        let foreground = color("foreground");
        let background = color("background");
        for scope in scopes {
            let segments: Vec<&str> = scope.trim().split(' ').collect();
            let (last, parents) = segments.split_last().unwrap_or((&"", &[]));
            let parent_scopes = (!parents.is_empty())
                .then(|| parents.iter().rev().map(|s| (*s).to_owned()).collect());
            parsed.push(ParsedRule {
                scope: (*last).to_owned(),
                parent_scopes,
                index,
                font_style,
                foreground,
                background,
            });
        }
    }
    parsed
}

/// `isValidHexColor`: `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
fn valid_hex(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|hex| {
        matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
    })
}
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p theme`
Expect: all pass (2 unit tests, 9 in `themes.rs`, 8 in `token_theme.rs`).

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check bans licenses sources
git add Cargo.lock crates/theme
git commit -m "feat(theme): load VS Code color themes and match TextMate scopes"
```

---

### Task 2: TextMate scopes, and the editor and window in the theme's colors

One task, as `Highlight` goes away in `syntax` and the `ui` crate, which colored by it, has to move with it to build.

**Files:**
- Create: `crates/syntax/src/scopes.rs`, `crates/ui/src/active_theme.rs`, `crates/theme/tests/colorize/` (twenty files, generated)
- Modify: `Cargo.toml`, `crates/theme/Cargo.toml`, `crates/syntax/src/highlight.rs`, `language.rs`, `lib.rs`; `crates/ui/Cargo.toml`, `crates/ui/src/colors.rs`, `editor_font.rs`, `editor_mouse.rs`, `editor_syntax.rs`, `editor_view.rs`, `find_widget.rs`, `lib.rs`, `shell.rs`, `text_field.rs`, `title_bar.rs`
- Test: `crates/theme/tests/colorize.rs` (new), `crates/syntax/tests/syntax.rs`, `crates/editor/tests/highlighting.rs`, `crates/ui/src/editor_syntax/tests.rs`

**Interfaces:**
- Consumes: `theme`'s `ColorTheme`, `TokenTheme`, `Color`, `built_in_themes`, `find`, `DEFAULT_THEME` (Task 1).
- Produces:
  - from `syntax`: `Scope { context: Option<&'static str>, name: Option<&'static str> }` (`Copy`, `Hash`, `Default`); `Span { chars: Range<usize>, scope: Scope }`; `Language::scope_name(self) -> &'static str` (`source.rust`, `source.ts`, `source.tsx`, `source.js`, `source.json`) and `Language::scopes(self, Scope) -> Vec<String>` (the scope path). `Highlight` is gone.
  - from `ui`'s `active_theme`: `TokenStyle { color: u32, italic, bold, underline, strikethrough }`; `Theme { colors: Colors, .. }` with `new(&ColorTheme)`, `plain()`, `style(Language, Scope) -> TokenStyle`; `active(&App) -> Rc<Theme>` (Dark 2026 when none is set), `colors(&App) -> Colors`, `install(&mut App)`
  - from `ui`'s `colors`: `Colors` (`Copy`, fields of 0xRRGGBBAA) with `Colors::new(&ColorTheme)`

- [ ] **Step 1: Generate the colorize files, write the failing tests**

Save as `fixtures.py` outside the repo:

```python
"""Copies VS Code's colorize test files, with the color of each token in Dark 2026, Dark+ and
Light+. Usage: python fixtures.py <vscode> <out>"""
import json, os, shutil, sys

vscode, out = sys.argv[1], sys.argv[2]
test = os.path.join(vscode, 'extensions', 'vscode-colorize-tests', 'test')
files = ['test.rs', 'test-6611.rs', 'test-166781.rs', 'test.ts', 'test-keywords.ts',
         'test-strings.ts', 'test-brackets.tsx', 'test.js', 'test.jsx', 'test.json']
os.makedirs(out, exist_ok=True)
for name in files:
    shutil.copyfile(os.path.join(test, 'colorize-fixtures', name), os.path.join(out, name))
    results = os.path.join(test, 'colorize-results', name.replace('.', '_') + '.json')
    tokens = json.load(open(results, encoding='utf-8'))
    rows = []
    for token in tokens:
        colors = [token['r'][theme].split(': ')[1] for theme in ('2026-dark', 'dark_plus', 'light_plus')]
        rows.append(json.dumps([token['c'], *colors], ensure_ascii=False))
    with open(os.path.join(out, name + '.json'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('[\n' + ',\n'.join(rows) + '\n]\n')
```

Run: `python <path>/fixtures.py .opensrc/vscode crates/theme/tests/colorize`
Expect: twenty files, each fixture and its `.json`; the first line of `test.rs.json` after `[` is `["use", "#FF7B72", "#569CD6", "#0000FF"],`.

`crates/editor/tests/highlighting.rs`:

```diff
diff --git a/crates/editor/tests/highlighting.rs b/crates/editor/tests/highlighting.rs
index 0292457..740f970 100644
--- a/crates/editor/tests/highlighting.rs
+++ b/crates/editor/tests/highlighting.rs
@@ -5,7 +5,7 @@ mod common;
 use buffer::{Eol, TextBuffer};
 use common::{cur, open};
 use editor::{Editor, EditorOptions};
-use syntax::{Highlight, Language};
+use syntax::Language;
 
 fn parse(editor: &mut Editor) {
     while let Some(job) = editor.parse_job() {
@@ -27,9 +27,10 @@ fn assert_up_to_date(editor: &Editor) {
     );
 }
 
-fn first_highlight(editor: &Editor, line: usize) -> Option<Highlight> {
+/// The scope of the first part of a line.
+fn first_scope(editor: &Editor, line: usize) -> Option<&'static str> {
     let spans = editor.syntax_highlights(line..line + 1);
-    spans[0].first().map(|span| span.highlight)
+    spans[0].first().and_then(|span| span.scope.name)
 }
 
 #[test]
@@ -40,7 +41,7 @@ fn typing_and_undo_keep_the_colors_right() {
     editor.set_selections(&[cur(2, 5)]);
     editor.type_text("// note\n    let s = \"x\";\n    ");
     parse(&mut editor);
-    assert_eq!(first_highlight(&editor, 2), Some(Highlight::Comment));
+    assert_eq!(first_scope(&editor, 2), Some("comment.line.double-slash"));
     assert_up_to_date(&editor);
     editor.undo();
     parse(&mut editor);
@@ -58,7 +59,7 @@ fn a_change_of_line_endings_parses_again() {
     editor.set_eol(Eol::CrLf);
     assert!(!editor.is_parsed());
     parse(&mut editor);
-    assert_eq!(first_highlight(&editor, 2), Some(Highlight::Comment));
+    assert_eq!(first_scope(&editor, 2), Some("comment.line.double-slash"));
     assert_up_to_date(&editor);
     editor.undo();
     parse(&mut editor);
```

`crates/syntax/tests/syntax.rs`:

```diff
diff --git a/crates/syntax/tests/syntax.rs b/crates/syntax/tests/syntax.rs
index 8276aa3..762685c 100644
--- a/crates/syntax/tests/syntax.rs
+++ b/crates/syntax/tests/syntax.rs
@@ -3,7 +3,7 @@
 use std::path::Path;
 
 use buffer::{Edit, Eol, Range, TextBuffer, TextChange};
-use syntax::{Highlight, Language, MAX_LINE_CHARS, Span, Syntax};
+use syntax::{Language, MAX_LINE_CHARS, Scope, Span, Syntax};
 
 fn parsed(language: Language, buffer: &TextBuffer) -> Syntax {
     let mut syntax = Syntax::new(language);
@@ -29,14 +29,16 @@ fn insert(line: usize, column: usize, text: &str) -> Edit {
     Edit::new(Range::new(line, column, line, column), text)
 }
 
-/// What a line looks like: each span as `text:highlight`.
+/// What a line is: each span as `text:scope`, or `text:context scope`.
 fn looks(buffer: &TextBuffer, syntax: &Syntax, line: usize) -> Vec<String> {
     let text: Vec<char> = buffer.line(line).chars().collect();
     syntax.highlights(buffer, line..line + 1)[0]
         .iter()
-        .map(|Span { chars, highlight }| {
+        .map(|Span { chars, scope }| {
             let part: String = text[chars.clone()].iter().collect();
-            format!("{part}:{highlight:?}")
+            let Scope { context, name } = scope;
+            let scope: Vec<&str> = [*context, *name].into_iter().flatten().collect();
+            format!("{part}:{}", scope.join(" "))
         })
         .collect()
 }
@@ -94,77 +96,149 @@ fn files_get_vs_codes_languages() {
 }
 
 #[test]
-fn capture_names_become_highlights() {
-    let cases = [
-        ("keyword", Some(Highlight::Keyword)),
-        ("keyword.control.return", Some(Highlight::Keyword)),
-        ("function.method", Some(Highlight::Function)),
-        ("function.macro", Some(Highlight::Macro)),
-        ("string.special.key", Some(Highlight::Property)),
-        ("string.special", Some(Highlight::String)),
-        ("comment.documentation", Some(Highlight::Comment)),
-        ("variable.builtin", Some(Highlight::Keyword)),
-        ("variable.parameter", Some(Highlight::Parameter)),
-        ("type.builtin", Some(Highlight::Type)),
-        ("constant.builtin", Some(Highlight::Constant)),
-        ("punctuation.bracket", Some(Highlight::Punctuation)),
-        ("keywords", None),
-        ("embedded", None),
-    ];
-    for (name, highlight) in cases {
-        assert_eq!(Highlight::from_capture(name), highlight, "{name}");
-    }
-}
-
-#[test]
-fn rust_is_highlighted() {
+fn rust_gets_the_scopes_of_vs_codes_grammar() {
     let buffer = TextBuffer::new(RUST, Eol::Lf);
     let syntax = parsed(Language::Rust, &buffer);
-    assert_eq!(looks(&buffer, &syntax, 1), ["/// Adds.:Comment"]);
+    assert_eq!(
+        looks(&buffer, &syntax, 1),
+        ["/// Adds.:comment.line.documentation"]
+    );
     assert_eq!(
         looks(&buffer, &syntax, 2),
         [
-            "fn:Keyword",
-            "add:Function",
-            "(:Punctuation",
-            "a:Parameter",
-            "::Punctuation",
-            "u32:Type",
-            ",:Punctuation",
-            "b:Parameter",
-            "::Punctuation",
-            "u32:Type",
-            "):Punctuation",
-            // The query has no capture for `->`.
-            "u32:Type",
-            "{:Punctuation",
+            "fn:keyword.other.fn",
+            "add:entity.name.function",
+            "(:punctuation.brackets.round",
+            "a:variable.other",
+            "::keyword.operator.key-value",
+            "u32:storage.type.numeric",
+            ",:punctuation.comma",
+            "b:variable.other",
+            "::keyword.operator.key-value",
+            "u32:storage.type.numeric",
+            "):punctuation.brackets.round",
+            "->:keyword.operator.arrow.skinny",
+            "u32:storage.type.numeric",
+            "{:punctuation.brackets.curly",
         ]
     );
     assert_eq!(
         looks(&buffer, &syntax, 3),
         [
-            "let:Keyword",
-            "\"sum:String",
-            "\\n:Escape",
-            "\":String",
-            ";:Punctuation",
+            "let:storage.type",
+            "s:variable.other",
+            "=:keyword.operator.assignment.equal",
+            "\"sum:string.quoted.double",
+            "\\n:constant.character.escape",
+            "\":string.quoted.double",
+            ";:punctuation.semi",
+        ]
+    );
+    assert_eq!(
+        looks(&buffer, &syntax, 4),
+        [
+            "a:variable.other",
+            "+:keyword.operator.math",
+            "b:variable.other",
+            "// done:comment.line.double-slash",
         ]
     );
-    // Rust's query has few operators: not `=`, `->` or `+`.
-    assert_eq!(looks(&buffer, &syntax, 4), ["// done:Comment"]);
 }
 
 #[test]
-fn json_keys_are_properties() {
+fn keywords_get_scopes_by_their_text() {
+    let buffer = TextBuffer::new("if a { return; } let mut b = c as u8;", Eol::Lf);
+    let syntax = parsed(Language::Rust, &buffer);
+    assert_eq!(
+        looks(&buffer, &syntax, 1),
+        [
+            "if:keyword.control",
+            "a:variable.other",
+            "{:punctuation.brackets.curly",
+            "return:keyword.control",
+            ";:punctuation.semi",
+            "}:punctuation.brackets.curly",
+            "let:storage.type",
+            "mut:storage.modifier.mut",
+            "b:variable.other",
+            "=:keyword.operator.assignment.equal",
+            "c:variable.other",
+            "as:keyword.other",
+            "u8:storage.type.numeric",
+            ";:punctuation.semi",
+        ]
+    );
+    let buffer = TextBuffer::new(
+        "export class A { constructor() { if (a) return this; } }",
+        Eol::Lf,
+    );
+    let syntax = parsed(Language::TypeScript, &buffer);
+    assert_eq!(
+        looks(&buffer, &syntax, 1),
+        [
+            "export:keyword.control.export",
+            "class:storage.type.class",
+            "A:entity.name.type",
+            "{:punctuation.definition.block",
+            "constructor:storage.type",
+            "():meta.brace.round",
+            "{:meta.block punctuation.definition.block",
+            " :meta.block",
+            "if:meta.block keyword.control.conditional",
+            " :meta.block",
+            "(:meta.block meta.brace.round",
+            "a:meta.block variable.other.readwrite",
+            "):meta.block meta.brace.round",
+            " :meta.block",
+            "return:meta.block keyword.control.flow",
+            " :meta.block",
+            "this:meta.block variable.language.this",
+            ";:meta.block punctuation.terminator.statement",
+            " :meta.block",
+            "}:meta.block punctuation.definition.block",
+            "}:punctuation.definition.block",
+        ]
+    );
+}
+
+#[test]
+fn json_keys_are_property_names() {
     let buffer = TextBuffer::new("{\"a\": 1, \"b\": \"c\"}", Eol::Lf);
     let syntax = parsed(Language::Json, &buffer);
     assert_eq!(
         looks(&buffer, &syntax, 1),
         [
-            "\"a\":Property",
-            "1:Number",
-            "\"b\":Property",
-            "\"c\":String",
+            "\"a\":support.type.property-name",
+            "1:constant.numeric",
+            "\"b\":support.type.property-name",
+            "\"c\":string.quoted.double",
+        ]
+    );
+}
+
+#[test]
+fn punctuation_in_a_block_gets_the_block_as_its_context() {
+    let buffer = TextBuffer::new("f(a);\nfunction g() {\n  h(b);\n}", Eol::Lf);
+    let syntax = parsed(Language::JavaScript, &buffer);
+    assert_eq!(
+        looks(&buffer, &syntax, 1),
+        [
+            "f:entity.name.function",
+            "(:meta.brace.round",
+            "a:variable.other.readwrite",
+            "):meta.brace.round",
+            ";:punctuation.terminator.statement",
+        ]
+    );
+    assert_eq!(
+        looks(&buffer, &syntax, 3),
+        [
+            "  :meta.block",
+            "h:meta.block entity.name.function",
+            "(:meta.block meta.brace.round",
+            "b:meta.block variable.other.readwrite",
+            "):meta.block meta.brace.round",
+            ";:meta.block punctuation.terminator.statement",
         ]
     );
 }
@@ -173,8 +247,11 @@ fn json_keys_are_properties() {
 fn a_string_over_lines_is_highlighted_on_each() {
     let buffer = TextBuffer::new("let s = `a\nb\nc`;", Eol::Lf);
     let syntax = parsed(Language::TypeScript, &buffer);
-    assert_eq!(looks(&buffer, &syntax, 2), ["b:String"]);
-    assert_eq!(looks(&buffer, &syntax, 3), ["c`:String", ";:Punctuation"]);
+    assert_eq!(looks(&buffer, &syntax, 2), ["b:string.template"]);
+    assert_eq!(
+        looks(&buffer, &syntax, 3),
+        ["c`:string.template", ";:punctuation.terminator.statement"]
+    );
 }
 
 #[test]
@@ -234,10 +311,10 @@ fn edits_while_a_parse_runs_go_to_its_tree() {
     assert!(syntax.parse_job(&buffer).is_none());
     edit(&mut syntax, &mut buffer, &[insert(1, 1, "\n\n")]);
     // The old tree moved with the text: the keyword is on line 5 now.
-    assert_eq!(looks(&buffer, &syntax, 5)[0], "fn:Keyword");
+    assert_eq!(looks(&buffer, &syntax, 5)[0], "fn:keyword.other.fn");
     syntax.parsed(job.run());
     assert!(!syntax.is_parsed());
-    assert_eq!(looks(&buffer, &syntax, 5)[0], "fn:Keyword");
+    assert_eq!(looks(&buffer, &syntax, 5)[0], "fn:keyword.other.fn");
     parse(&mut syntax, &buffer);
     assert_same_as_fresh(&syntax, &buffer);
 }
```

`crates/theme/tests/colorize.rs` (new):

```rust
//! The colors of VS Code's colorize test files, against the colors VS Code 1.150.0 gives them.
//! The files in `colorize/` are from `extensions/vscode-colorize-tests/test` (MIT, Copyright (c)
//! Microsoft Corporation): each `.json` lists the tokens of a file with their colors in Dark 2026,
//! Dark+ and Light+.

use std::path::Path;

use buffer::{Eol, TextBuffer};
use syntax::{Language, Syntax};
use theme::{Color, ColorTheme, built_in_themes, find};

const FILES: &[&str] = &[
    "test.rs",
    "test-6611.rs",
    "test-166781.rs",
    "test.ts",
    "test-keywords.ts",
    "test-strings.ts",
    "test-brackets.tsx",
    "test.js",
    "test.jsx",
    "test.json",
];

/// The themes of the expected colors, in their order in the `.json` files.
const THEMES: &[&str] = &["Dark 2026", "Dark+", "Light+"];

fn theme(name: &str) -> ColorTheme {
    find(&built_in_themes(), name).unwrap().load().unwrap()
}

fn hex(color: Color) -> String {
    if color.alpha() == 0xff {
        format!("#{:06X}", color.0 >> 8)
    } else {
        format!("#{:08X}", color.0)
    }
}

/// Our color of each char of each line.
fn our_colors(path: &str, text: &str, theme: &ColorTheme) -> Vec<Vec<String>> {
    let language = Language::for_path(Path::new(path)).unwrap();
    let buffer = TextBuffer::exact(text, Eol::Lf);
    let mut syntax = Syntax::new(language);
    let job = syntax.parse_job(&buffer).unwrap();
    syntax.parsed(job.run());
    let lines = buffer.line_count();
    syntax
        .highlights(&buffer, 1..lines + 1)
        .iter()
        .enumerate()
        .map(|(index, spans)| {
            let len = buffer.line_len(index + 1);
            let mut colors = vec![hex(theme.tokens.defaults().foreground); len];
            for span in spans {
                let scopes = language.scopes(span.scope);
                let path: Vec<&str> = scopes.iter().map(String::as_str).collect();
                let style = theme.tokens.style(&path);
                for color in &mut colors[span.chars.clone()] {
                    *color = hex(style.foreground);
                }
            }
            colors
        })
        .collect()
}

/// VS Code's color of each char that is not white space, with ours: (line, char, text, theirs,
/// ours).
fn compare(file: &str, theme_index: usize) -> Vec<(usize, usize, char, String, String)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/colorize");
    let text = std::fs::read_to_string(folder.join(file)).unwrap();
    let expected: Vec<Vec<String>> = serde_json::from_str(
        &std::fs::read_to_string(folder.join(format!("{file}.json"))).unwrap(),
    )
    .unwrap();
    let theme = theme(THEMES[theme_index]);
    let ours = our_colors(file, &text, &theme);
    let lines: Vec<Vec<char>> = text.lines().map(|line| line.chars().collect()).collect();
    let (mut line, mut column) = (0, 0);
    let mut result = Vec::new();
    for token in &expected {
        for c in token[0].chars() {
            while column >= lines[line].len() {
                line += 1;
                column = 0;
            }
            assert_eq!(lines[line][column], c, "{file} {line} {column}");
            if !c.is_whitespace() {
                let theirs = token[1 + theme_index].clone();
                result.push((line + 1, column, c, theirs, ours[line][column].clone()));
            }
            column += 1;
        }
    }
    result
}

/// The share of chars with VS Code's color, per language and theme.
fn agreement(extension: &str, theme_index: usize) -> f64 {
    let (mut same, mut all) = (0, 0);
    for file in FILES.iter().filter(|file| file.ends_with(extension)) {
        for (_, _, _, theirs, ours) in compare(file, theme_index) {
            all += 1;
            same += usize::from(theirs == ours);
        }
    }
    same as f64 / all as f64
}

/// The least share of chars with VS Code's colors, per language: what is left are VS Code's
/// grammars' own quirks, such as `fn foo<A,B> -> C` without parameters.
const MINIMUMS: &[(&str, f64)] = &[
    (".rs", 0.91),
    (".ts", 0.97),
    (".tsx", 0.99),
    (".js", 0.98),
    (".jsx", 0.94),
    (".json", 0.97),
];

#[test]
fn colors_are_mostly_vs_codes() {
    for (index, theme) in THEMES.iter().enumerate() {
        for &(extension, minimum) in MINIMUMS {
            let agreement = agreement(extension, index);
            eprintln!("{theme:10} {extension:6} {:.1} %", agreement * 100.0);
            assert!(agreement >= minimum, "{theme} {extension}: {agreement}");
        }
    }
}

/// `COLORIZE_FILE=test.rs cargo test -p theme --test colorize differences -- --ignored` lists
/// each char whose color differs, in the theme `COLORIZE_THEME` (0 for Dark 2026).
#[test]
#[ignore = "a tool, not a test"]
fn differences() {
    let file = std::env::var("COLORIZE_FILE").expect("COLORIZE_FILE");
    let theme_index = std::env::var("COLORIZE_THEME").map_or(0, |t| t.parse().unwrap());
    for (line, column, c, theirs, ours) in compare(&file, theme_index) {
        if theirs != ours {
            eprintln!("{line}:{column} {c:?} vs code {theirs} ours {ours}");
        }
    }
}
```

`crates/ui/src/editor_syntax/tests.rs`:

```diff
diff --git a/crates/ui/src/editor_syntax/tests.rs b/crates/ui/src/editor_syntax/tests.rs
index 2636f77..c52e615 100644
--- a/crates/ui/src/editor_syntax/tests.rs
+++ b/crates/ui/src/editor_syntax/tests.rs
@@ -4,11 +4,11 @@ use std::sync::Arc;
 use backend::LocalBackend;
 use editor::ViewRow;
 use gpui::TestAppContext;
-use syntax::{Highlight, Language, Span};
+use syntax::{Language, Scope, Span};
 use tempfile::tempdir;
 
-use super::colored;
-use crate::colors::{EDITOR_FG, SYNTAX_COMMENT, SYNTAX_KEYWORD};
+use super::scoped;
+use crate::active_theme;
 use crate::shell::Shell;
 
 fn row(start_column: usize, end_column: usize, indent: usize) -> ViewRow {
@@ -22,10 +22,15 @@ fn row(start_column: usize, end_column: usize, indent: usize) -> ViewRow {
     }
 }
 
+const KEYWORD: Scope = Scope {
+    context: None,
+    name: Some("keyword.control"),
+};
+
 fn keyword(chars: std::ops::Range<usize>) -> Span {
     Span {
         chars,
-        highlight: Highlight::Keyword,
+        scope: KEYWORD,
     }
 }
 
@@ -33,8 +38,8 @@ fn keyword(chars: std::ops::Range<usize>) -> Span {
 fn a_row_gets_the_colors_of_its_parts() {
     let spans = [keyword(0..3)];
     assert_eq!(
-        colored(&row(1, 6, 0), "let x", 5, &spans, 4),
-        [(3, SYNTAX_KEYWORD), (2, EDITOR_FG)]
+        scoped(&row(1, 6, 0), "let x", 5, &spans, 4),
+        [(3, Some(KEYWORD)), (2, None)]
     );
 }
 
@@ -42,8 +47,8 @@ fn a_row_gets_the_colors_of_its_parts() {
 fn tabs_are_drawn_as_spaces_in_the_color_of_their_part() {
     let spans = [keyword(1..3)];
     assert_eq!(
-        colored(&row(1, 4, 0), "\tfn", 6, &spans, 4),
-        [(4, EDITOR_FG), (2, SYNTAX_KEYWORD)]
+        scoped(&row(1, 4, 0), "\tfn", 6, &spans, 4),
+        [(4, None), (2, Some(KEYWORD))]
     );
 }
 
@@ -52,8 +57,8 @@ fn a_wrapped_row_gets_the_colors_of_its_part_of_the_line() {
     // "abcd efgh" wraps after "abcd ", the second row indented by two.
     let spans = [keyword(0..7)];
     assert_eq!(
-        colored(&row(6, 10, 2), "  efgh", 6, &spans, 4),
-        [(2, EDITOR_FG), (2, SYNTAX_KEYWORD), (2, EDITOR_FG)]
+        scoped(&row(6, 10, 2), "  efgh", 6, &spans, 4),
+        [(2, None), (2, Some(KEYWORD)), (2, None)]
     );
 }
 
@@ -75,15 +80,21 @@ fn a_rust_file_is_colored_and_stays_colored_while_typing(cx: &mut TestAppContext
             assert_eq!(editor.language(), Some(Language::Rust));
             assert!(editor.is_parsed());
             let spans = editor.syntax_highlights(line..line + 1);
-            spans[0].first().map(|span| span.highlight)
+            spans[0].first().and_then(|span| span.scope.name)
         })
     };
-    assert_eq!(first(cx, 1), Some(Highlight::Keyword));
+    assert_eq!(first(cx, 1), Some("keyword.other.fn"));
     cx.simulate_keystrokes("down");
     cx.simulate_input("// a note\n");
     cx.run_until_parked();
-    assert_eq!(first(cx, 2), Some(Highlight::Comment));
-    assert_eq!(super::color(Highlight::Comment), SYNTAX_COMMENT);
+    assert_eq!(first(cx, 2), Some("comment.line.double-slash"));
+    // Dark 2026 colors comments #8b949e.
+    let comment = Scope {
+        context: None,
+        name: Some("comment.line.double-slash"),
+    };
+    let style = cx.update(|_, cx| active_theme::active(cx).style(Language::Rust, comment));
+    assert_eq!(style.color, 0x8b949eff);
 }
 
 #[gpui::test]
@@ -110,7 +121,7 @@ fn a_long_row_with_many_parts_is_colored_quickly() {
     let text = "a,".repeat(5_000);
     let spans: Vec<Span> = (0..5_000).map(|i| keyword(2 * i..2 * i + 1)).collect();
     let start = std::time::Instant::now();
-    let runs = colored(&row(1, 10_001, 0), &text, text.len(), &spans, 4);
+    let runs = scoped(&row(1, 10_001, 0), &text, text.len(), &spans, 4);
     assert!(start.elapsed() < std::time::Duration::from_millis(500));
     assert_eq!(runs.len(), 10_000);
     assert_eq!(runs.iter().map(|(len, _)| len).sum::<usize>(), text.len());
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p syntax --test syntax`
Expect: a build error, `unresolved import syntax::Scope`.

- [ ] **Step 3: Implement**

`Cargo.toml`:

```diff
diff --git a/Cargo.toml b/Cargo.toml
index 0a1efcf..456ccc4 100644
--- a/Cargo.toml
+++ b/Cargo.toml
@@ -23,6 +23,7 @@ settings = { path = "crates/settings" }
 ui = { path = "crates/ui" }
 state = { path = "crates/state" }
 syntax = { path = "crates/syntax" }
+theme = { path = "crates/theme" }
 
 # GPUI's Windows backend, patched: idle windows get no vsync ticks (P05). What changed, and when
 # to drop it: vendor/gpui_platform_windows/PATCHES.md.
```

`crates/syntax/src/highlight.rs`:

```diff
diff --git a/crates/syntax/src/highlight.rs b/crates/syntax/src/highlight.rs
index 39c8c94..26630bd 100644
--- a/crates/syntax/src/highlight.rs
+++ b/crates/syntax/src/highlight.rs
@@ -7,87 +7,23 @@ use streaming_iterator::StreamingIterator;
 use tree_sitter::{Node, QueryCursor, TextProvider, Tree};
 
 use crate::Language;
+use crate::scopes::{Captured, MAX_WORD, Scope, captured, needs_text};
 
 /// `editor.maxTokenizationLineLength` (default 20000): VS Code does not color the rest of a longer
 /// line.
 pub const MAX_LINE_CHARS: usize = 20_000;
 
-/// What a part of the text is. The names follow tree-sitter's capture names.
-#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
-pub enum Highlight {
-    Keyword,
-    String,
-    Escape,
-    Comment,
-    Number,
-    Constant,
-    Type,
-    Function,
-    Macro,
-    Variable,
-    Parameter,
-    Property,
-    Attribute,
-    Label,
-    Namespace,
-    Tag,
-    Operator,
-    Punctuation,
-}
-
-impl Highlight {
-    /// The highlight of a capture name, by its longest known prefix: `function.method.call` is a
-    /// function. `None` for names without one, such as `embedded`.
-    pub fn from_capture(name: &str) -> Option<Highlight> {
-        const NAMES: &[(&str, Highlight)] = &[
-            ("keyword", Highlight::Keyword),
-            ("string.special.key", Highlight::Property),
-            ("string.escape", Highlight::Escape),
-            ("string", Highlight::String),
-            ("escape", Highlight::Escape),
-            ("comment", Highlight::Comment),
-            ("number", Highlight::Number),
-            ("constant.numeric", Highlight::Number),
-            ("constant", Highlight::Constant),
-            ("boolean", Highlight::Constant),
-            ("type", Highlight::Type),
-            ("constructor", Highlight::Type),
-            ("function.macro", Highlight::Macro),
-            ("function", Highlight::Function),
-            ("method", Highlight::Function),
-            ("variable.parameter", Highlight::Parameter),
-            // `self` and `this` look like keywords, as in VS Code.
-            ("variable.builtin", Highlight::Keyword),
-            ("variable", Highlight::Variable),
-            ("property", Highlight::Property),
-            ("attribute", Highlight::Attribute),
-            ("label", Highlight::Label),
-            ("module", Highlight::Namespace),
-            ("namespace", Highlight::Namespace),
-            ("tag", Highlight::Tag),
-            ("operator", Highlight::Operator),
-            ("punctuation", Highlight::Punctuation),
-        ];
-        NAMES
-            .iter()
-            .filter(|(prefix, _)| {
-                name == *prefix
-                    || name
-                        .strip_prefix(prefix)
-                        .is_some_and(|rest| rest.starts_with('.'))
-            })
-            .max_by_key(|(prefix, _)| prefix.len())
-            .map(|(_, highlight)| *highlight)
-    }
-}
-
-/// A part of a line with a highlight. Offsets count chars from the start of the line, from 0.
+/// A part of a line and its TextMate scope, which a color theme gives a color. Offsets count
+/// chars from the start of the line, from 0.
 #[derive(Debug, Clone, PartialEq, Eq)]
 pub struct Span {
     pub chars: Range<usize>,
-    pub highlight: Highlight,
+    pub scope: Scope,
 }
 
+/// A capture of a node: its bytes, its pattern and what it is.
+type Capture = (usize, usize, usize, Option<&'static str>);
+
 /// The highlights of `lines` (from 1, the end not included), one list per line, in order.
 pub(crate) fn highlights(
     tree: &Tree,
@@ -110,10 +46,12 @@ pub(crate) fn highlights(
             start..start + len
         })
         .collect();
-    // (start, end, pattern, highlight) of each capture of a node. Lines in a row go in one query,
-    // up to the end of a line that is cut off: a minified file is one very long line.
-    let mut captures = Vec::new();
+    // The captures of names, and of contexts. Lines in a row go in one query, up to the end of a
+    // line that is cut off: a minified file is one very long line.
+    let mut named: Vec<Capture> = Vec::new();
+    let mut contexts: Vec<Capture> = Vec::new();
     let mut cursor = QueryCursor::new();
+    let mut word = String::new();
     let mut from = 0;
     for (index, part) in parts.iter().enumerate() {
         let cut = buffer.line_len(lines.start + index) > MAX_LINE_CHARS;
@@ -125,61 +63,94 @@ pub(crate) fn highlights(
         while let Some((found, index)) = found.next() {
             let capture = found.captures()[*index];
             let range = capture.node.byte_range();
-            let highlight = Highlight::from_capture(names[capture.index as usize]);
-            captures.push((range.start, range.end, found.pattern_index, highlight));
+            let name = names[capture.index as usize];
+            word.clear();
+            if needs_text(name) {
+                if range.len() <= MAX_WORD {
+                    word.extend(buffer.byte_chunks(range.clone()));
+                } else {
+                    // The start is enough for a long node, such as a string or a comment.
+                    let text = buffer.text_from_byte(range.start);
+                    word.push_str(&text[..text.floor_char_boundary(MAX_WORD)]);
+                }
+            }
+            let pattern = found.pattern_index;
+            match captured(language, name, &word) {
+                Some(Captured::Context(scope)) => {
+                    contexts.push((range.start, range.end, pattern, Some(scope)))
+                }
+                Some(Captured::Name(scope)) => {
+                    named.push((range.start, range.end, pattern, Some(scope)))
+                }
+                None => named.push((range.start, range.end, pattern, None)),
+            }
         }
         from = index + 1;
     }
-    // Outer nodes first, so inner ones are painted over them. For one node the last pattern
-    // wins, as in tree-sitter's own highlighter.
-    captures.sort_by_key(|&(start, end, pattern, _)| (start, std::cmp::Reverse(end), pattern));
-    captures.dedup_by(|later, earlier| {
-        let same = later.0 == earlier.0 && later.1 == earlier.1;
-        if same {
-            *earlier = *later;
-        }
-        same
-    });
-
-    let mut paint: Vec<Vec<Option<Highlight>>> =
-        parts.iter().map(|part| vec![None; part.len()]).collect();
-    for &(start, end, _, highlight) in &captures {
-        // Only the lines the capture is on.
-        let first = buffer.byte_to_line(start).max(lines.start);
-        let last = buffer
-            .byte_to_line(end.saturating_sub(1).max(start))
-            .min(lines.end - 1);
-        for line in first..=last {
-            let index = line - lines.start;
-            let part = &parts[index];
-            if end <= part.start || start >= part.end {
-                continue;
+    let paint_layer = |captures: &mut Vec<Capture>| {
+        // Outer nodes first, so inner ones are painted over them. For one node the last pattern
+        // wins, as in tree-sitter's own highlighter.
+        captures.sort_by_key(|&(start, end, pattern, _)| (start, std::cmp::Reverse(end), pattern));
+        captures.dedup_by(|later, earlier| {
+            let same = later.0 == earlier.0 && later.1 == earlier.1;
+            if same {
+                *earlier = *later;
+            }
+            same
+        });
+        let mut paint: Vec<Vec<Option<&'static str>>> =
+            parts.iter().map(|part| vec![None; part.len()]).collect();
+        for &(start, end, _, scope) in captures.iter() {
+            // Only the lines the capture is on.
+            let first = buffer.byte_to_line(start).max(lines.start);
+            let last = buffer
+                .byte_to_line(end.saturating_sub(1).max(start))
+                .min(lines.end - 1);
+            for line in first..=last {
+                let index = line - lines.start;
+                let part = &parts[index];
+                if end <= part.start || start >= part.end {
+                    continue;
+                }
+                let from = start.max(part.start) - part.start;
+                let to = end.min(part.end) - part.start;
+                paint[index][from..to].fill(scope);
             }
-            let from = start.max(part.start) - part.start;
-            let to = end.min(part.end) - part.start;
-            paint[index][from..to].fill(highlight);
         }
-    }
+        paint
+    };
+    let names = paint_layer(&mut named);
+    let contexts = paint_layer(&mut contexts);
     lines
-        .zip(paint)
-        .map(|(line, paint)| spans(&buffer.line_prefix(line, MAX_LINE_CHARS), &paint))
+        .zip(names.into_iter().zip(contexts))
+        .map(|(line, (names, contexts))| {
+            spans(&buffer.line_prefix(line, MAX_LINE_CHARS), &names, &contexts)
+        })
         .collect()
 }
 
 /// The painted bytes of a line as spans of chars.
-fn spans(text: &str, paint: &[Option<Highlight>]) -> Vec<Span> {
+fn spans(
+    text: &str,
+    names: &[Option<&'static str>],
+    contexts: &[Option<&'static str>],
+) -> Vec<Span> {
     let mut spans: Vec<Span> = Vec::new();
     for (index, (byte, _)) in text.char_indices().enumerate() {
-        let Some(highlight) = paint[byte] else {
-            continue;
+        let scope = Scope {
+            context: contexts[byte],
+            name: names[byte],
         };
+        if scope == Scope::default() {
+            continue;
+        }
         match spans.last_mut() {
-            Some(last) if last.chars.end == index && last.highlight == highlight => {
+            Some(last) if last.chars.end == index && last.scope == scope => {
                 last.chars.end += 1;
             }
             _ => spans.push(Span {
                 chars: index..index + 1,
-                highlight,
+                scope,
             }),
         }
     }
```

`crates/syntax/src/language.rs`:

```diff
diff --git a/crates/syntax/src/language.rs b/crates/syntax/src/language.rs
index a8dd84e..6afe775 100644
--- a/crates/syntax/src/language.rs
+++ b/crates/syntax/src/language.rs
@@ -7,9 +7,9 @@ use std::sync::OnceLock;
 
 use tree_sitter::Query;
 
-/// The pattern of JSON's keys, again after the rest of its query.
-const JSON_KEYS: &str = "(pair key: (_) @string.special.key)";
+use crate::scopes::{self, Scope};
 
+/// The pattern of JSON's keys, again after the rest of its query.
 /// A language with a grammar.
 #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
 pub enum Language {
@@ -66,6 +66,37 @@ impl Language {
         }
     }
 
+    /// The scope VS Code's grammar gives the whole file, which a color theme can name.
+    pub fn scope_name(self) -> &'static str {
+        match self {
+            Language::Rust => "source.rust",
+            Language::TypeScript => "source.ts",
+            Language::Tsx => "source.tsx",
+            Language::JavaScript => "source.js",
+            Language::Json => "source.json",
+        }
+    }
+
+    /// The scopes of a span, the outer first, as a color theme matches them: the file's, the
+    /// context and its own, each with the language at the end, as in `keyword.control.rust`.
+    pub fn scopes(self, scope: Scope) -> Vec<String> {
+        let language = match self {
+            Language::Rust => "rust",
+            Language::TypeScript => "ts",
+            Language::Tsx => "tsx",
+            Language::JavaScript => "js",
+            Language::Json => "json",
+        };
+        let mut scopes = vec![self.scope_name().to_owned()];
+        scopes.extend(
+            [scope.context, scope.name]
+                .into_iter()
+                .flatten()
+                .map(|scope| format!("{scope}.{language}")),
+        );
+        scopes
+    }
+
     pub(crate) fn grammar(self) -> tree_sitter::Language {
         match self {
             Language::Rust => tree_sitter_rust::LANGUAGE.into(),
@@ -76,8 +107,9 @@ impl Language {
         }
     }
 
-    /// The highlight query that comes with the grammar. TypeScript's adds to JavaScript's, as
-    /// the grammar says; a later pattern wins over an earlier one for the same node.
+    /// The highlight query that comes with the grammar, between our own patterns: see
+    /// [`crate::scopes`]. TypeScript's adds to JavaScript's, as the grammar says; a later pattern
+    /// wins over an earlier one for the same node.
     pub(crate) fn highlights(self) -> &'static Query {
         static QUERIES: [OnceLock<Query>; 5] = [const { OnceLock::new() }; 5];
         let index = Language::ALL.iter().position(|l| *l == self).unwrap_or(0);
@@ -85,15 +117,14 @@ impl Language {
             let js = tree_sitter_javascript::HIGHLIGHT_QUERY;
             let jsx = tree_sitter_javascript::JSX_HIGHLIGHT_QUERY;
             let ts = tree_sitter_typescript::HIGHLIGHTS_QUERY;
-            let source = match self {
+            let grammar = match self {
                 Language::Rust => tree_sitter_rust::HIGHLIGHTS_QUERY.to_owned(),
                 Language::TypeScript => [js, ts].join("\n"),
                 Language::Tsx => [js, jsx, ts].join("\n"),
                 Language::JavaScript => [js, jsx].join("\n"),
-                // Its key pattern comes before `(string) @string`, which would win over it: keys
-                // look different from strings in VS Code.
-                Language::Json => [tree_sitter_json::HIGHLIGHTS_QUERY, JSON_KEYS].join("\n"),
+                Language::Json => tree_sitter_json::HIGHLIGHTS_QUERY.to_owned(),
             };
+            let source = [scopes::before(self), &grammar, &scopes::after(self)].join("\n");
             // The queries come with the grammars, and a test compiles each.
             Query::new(&self.grammar(), &source).expect("the highlight query of a grammar")
         })
```

`crates/syntax/src/lib.rs`:

```diff
diff --git a/crates/syntax/src/lib.rs b/crates/syntax/src/lib.rs
index 4e6e94f..47d7a41 100644
--- a/crates/syntax/src/lib.rs
+++ b/crates/syntax/src/lib.rs
@@ -2,8 +2,10 @@
 
 mod highlight;
 mod language;
+mod scopes;
 mod syntax;
 
-pub use highlight::{Highlight, MAX_LINE_CHARS, Span};
+pub use highlight::{MAX_LINE_CHARS, Span};
 pub use language::Language;
+pub use scopes::Scope;
 pub use syntax::{ParseJob, Parsed, Syntax};
```

`crates/syntax/src/scopes.rs` (new):

```rust
//! The TextMate scope of a capture, which color themes know. The scopes are those VS Code
//! 1.150.0's grammars give the same text: `extensions/rust/syntaxes/rust.tmLanguage.json`,
//! `extensions/typescript-basics/syntaxes/TypeScript.tmLanguage.json` and
//! `extensions/json/syntaxes/JSON.tmLanguage.json`. They leave out the language's own last part,
//! as in `keyword.control` for `keyword.control.rust`: see [`Language::scopes`].
//!
//! The grammars' queries name what a node is. Some colors also depend on where it is: VS Code
//! colors punctuation in a block, keys of an object and the names of components in their own
//! way. Our own patterns, before and after the grammar's, capture those. A capture
//! `@tm.<scope>` is that scope, and `@context.<scope>` is a scope around what is in it, such as
//! `meta.block`.

use crate::Language;

/// The longest node whose text can change its scope, in bytes: keywords, operators and
/// punctuation.
pub(crate) const MAX_WORD: usize = 16;

/// What a part of the text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Scope {
    /// The scope around it, such as `meta.block`.
    pub context: Option<&'static str>,
    /// Its own scope, such as `keyword.control`.
    pub name: Option<&'static str>,
}

/// A capture's part in the scope of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Captured {
    Name(&'static str),
    Context(&'static str),
}

/// Patterns that go before the grammar's: what they capture, the grammar's patterns name
/// better.
pub(crate) fn before(language: Language) -> &'static str {
    match language {
        Language::Rust => RUST_BEFORE,
        Language::TypeScript | Language::Tsx | Language::JavaScript => "",
        Language::Json => "",
    }
}

/// Patterns that go after the grammar's, and win over them for the same node.
pub(crate) fn after(language: Language) -> String {
    match language {
        Language::Rust => RUST_AFTER.to_owned(),
        Language::TypeScript => [SCRIPT_AFTER, TS_AFTER].join("\n"),
        Language::Tsx => [SCRIPT_AFTER, TS_AFTER, JSX_AFTER].join("\n"),
        Language::JavaScript => [SCRIPT_AFTER, JS_AFTER, JSX_AFTER].join("\n"),
        // Keys look different from strings.
        Language::Json => "(pair key: (_) @string.special.key)".to_owned(),
    }
}

const RUST_BEFORE: &str = r#"
(identifier) @tm.variable.other
(binary_expression operator: ["+" "-" "*" "/" "%"] @tm.keyword.operator.math)
(binary_expression operator: ["==" "!=" "<" ">" "<=" ">="] @tm.keyword.operator.comparison)
(binary_expression operator: ["&&" "||"] @tm.keyword.operator.logical)
(binary_expression operator: ["&" "|" "^" "<<" ">>"] @tm.keyword.operator.bitwise)
(compound_assignment_expr operator: _ @tm.keyword.operator.assignment)
(assignment_expression "=" @tm.keyword.operator.assignment.equal)
(let_declaration "=" @tm.keyword.operator.assignment.equal)
(const_item "=" @tm.keyword.operator.assignment.equal)
(static_item "=" @tm.keyword.operator.assignment.equal)
(unary_expression "!" @tm.keyword.operator.logical)
(unary_expression "-" @tm.keyword.operator.math)
(unary_expression "*" @tm.keyword.operator.dereference)
(range_expression [".." "..="] @tm.keyword.operator.range)
(try_expression "?" @tm.keyword.operator.question)
"->" @tm.keyword.operator.arrow.skinny
"=>" @tm.keyword.operator.arrow.fat
"#;

const RUST_AFTER: &str = r#"
(function_signature_item name: (identifier) @tm.entity.name.function)
(scoped_identifier path: (identifier) @tm.entity.name.namespace)
(scoped_type_identifier path: (identifier) @tm.entity.name.namespace)
(scoped_use_list path: (identifier) @tm.entity.name.namespace)
(use_declaration argument: (scoped_identifier name: (identifier) @tm.meta.use))
(reference_expression "&" @tm.keyword.operator.borrow.and)
(reference_type "&" @tm.keyword.operator.borrow.and)
"#;

/// TypeScript, TypeScript JSX and JavaScript.
const SCRIPT_AFTER: &str = r#"
(statement_block) @context.meta.block
(object) @context.meta.object.member
(template_substitution) @context.meta.embedded.expression
(pair key: (property_identifier) @tm.meta.object-literal.key)
(pair ":" @tm.meta.object-literal.key)
(pair
  key: (property_identifier) @tm.entity.name.function
  value: [(function_expression) (arrow_function)])
(member_expression object: (identifier) @tm.variable.other.object)
(variable_declaration (variable_declarator name: (identifier) @tm.variable.other.readwrite))
(lexical_declaration "let" (variable_declarator name: (identifier) @tm.variable.other.readwrite))
(lexical_declaration "const" (variable_declarator name: (identifier) @tm.variable.other.constant))
(arrow_function parameter: (identifier) @tm.variable.parameter)
(call_expression function: (identifier) @tm.entity.name.function)
(import_clause (identifier) @tm.variable.other.readwrite.alias)
(import_specifier name: (identifier) @tm.variable.other.readwrite.alias)
"#;

const TS_AFTER: &str = r#"
(public_field_definition name: (property_identifier) @tm.variable.object.property)
(property_signature name: (property_identifier) @tm.variable.object.property)
(type_annotation ":" @tm.keyword.operator.type.annotation)
(required_parameter pattern: (identifier) @tm.variable.parameter)
(optional_parameter pattern: (identifier) @tm.variable.parameter)
"#;

const JS_AFTER: &str = r#"
(field_definition property: (property_identifier) @tm.variable.object.property)
(formal_parameters (identifier) @tm.variable.parameter)
"#;

const JSX_AFTER: &str = r#"
(jsx_text) @context.meta.jsx.children
(jsx_opening_element ["<" ">"] @tm.punctuation.definition.tag)
(jsx_closing_element ["</" ">"] @tm.punctuation.definition.tag)
(jsx_self_closing_element ["<" "/>"] @tm.punctuation.definition.tag)
((jsx_opening_element name: (identifier) @tm.support.class.component)
  (#match? @tm.support.class.component "^[A-Z]"))
((jsx_closing_element name: (identifier) @tm.support.class.component)
  (#match? @tm.support.class.component "^[A-Z]"))
((jsx_self_closing_element name: (identifier) @tm.support.class.component)
  (#match? @tm.support.class.component "^[A-Z]"))
"#;

/// What a capture of a node with this text is. The text is the start of a longer node.
pub(crate) fn captured(language: Language, capture: &'static str, text: &str) -> Option<Captured> {
    if let Some(scope) = capture.strip_prefix("tm.") {
        return Some(Captured::Name(scope));
    }
    if let Some(scope) = capture.strip_prefix("context.") {
        return Some(Captured::Context(scope));
    }
    let name = match language {
        Language::Rust => rust(capture, text),
        Language::TypeScript | Language::Tsx | Language::JavaScript => script(capture, text),
        Language::Json => json(capture),
    };
    name.map(Captured::Name)
}

/// Whether the scope of a capture depends on the text of its node.
pub(crate) fn needs_text(capture: &str) -> bool {
    matches!(
        capture,
        "keyword"
            | "operator"
            | "punctuation.delimiter"
            | "punctuation.bracket"
            | "constant.builtin"
            | "variable.builtin"
            | "function.method"
            | "type.builtin"
            | "string"
            | "comment"
    )
}

fn rust(capture: &str, text: &str) -> Option<&'static str> {
    Some(match capture {
        "keyword" => match text {
            "await" | "break" | "continue" | "do" | "else" | "for" | "if" | "loop" | "match"
            | "return" | "try" | "while" | "yield" => "keyword.control",
            "extern" | "let" | "macro" | "mod" | "type" | "enum" | "trait" | "struct" => {
                "storage.type"
            }
            "const" | "static" | "abstract" => "storage.modifier",
            "pub" => "storage.modifier.visibility",
            "fn" => "keyword.other.fn",
            "crate" => "keyword.other.crate",
            "mut" => "storage.modifier.mut",
            "self" => "variable.language.self",
            "super" => "variable.language.super",
            "bool" | "char" | "str" => "storage.type.primitive",
            _ => "keyword.other",
        },
        "comment.documentation" => "comment.line.documentation",
        "comment" if text.starts_with("/*") => "comment.block",
        "comment" => "comment.line.double-slash",
        "string" if text.starts_with('\'') => "string.quoted.single.char",
        "string" => "string.quoted.double",
        "escape" => "constant.character.escape",
        "constant.builtin" => match text {
            "true" | "false" => "constant.language.bool",
            _ => "constant.numeric.decimal",
        },
        "constant" => "constant.other.caps",
        "type.builtin" => match text {
            "bool" | "char" | "str" => "storage.type.primitive",
            _ => "storage.type.numeric",
        },
        "type" | "constructor" => "entity.name.type",
        "function" | "function.method" => "entity.name.function",
        "function.macro" => "entity.name.function.macro",
        "variable.builtin" => "variable.language.self",
        "variable.parameter" | "property" => "variable.other",
        "attribute" => "meta.attribute",
        "label" => "entity.name.type.lifetime",
        "operator" => match text {
            "&" => "keyword.operator.borrow.and",
            "*" => "keyword.operator.dereference",
            "=" => "keyword.operator.assignment.equal",
            "->" => "keyword.operator.arrow.skinny",
            "=>" => "keyword.operator.arrow.fat",
            "?" => "keyword.operator.question",
            ".." | "..=" => "keyword.operator.range",
            _ => "keyword.operator",
        },
        "punctuation.delimiter" => match text {
            "::" => "keyword.operator.namespace",
            "." => "keyword.operator.access.dot",
            ":" => "keyword.operator.key-value",
            "," => "punctuation.comma",
            ";" => "punctuation.semi",
            _ => return None,
        },
        "punctuation.bracket" => match text {
            "(" | ")" => "punctuation.brackets.round",
            "[" | "]" => "punctuation.brackets.square",
            "{" | "}" => "punctuation.brackets.curly",
            "<" | ">" => "punctuation.brackets.angle",
            _ => return None,
        },
        _ => return None,
    })
}

/// TypeScript, TypeScript JSX and JavaScript, which VS Code's TypeScript grammar colors alike.
fn script(capture: &str, text: &str) -> Option<&'static str> {
    Some(match capture {
        "keyword" => match text {
            "return" | "await" | "yield" => "keyword.control.flow",
            "for" | "while" | "do" | "break" | "continue" | "goto" => "keyword.control.loop",
            "if" | "else" => "keyword.control.conditional",
            "switch" | "case" | "default" => "keyword.control.switch",
            "try" | "catch" | "finally" | "throw" => "keyword.control.trycatch",
            "import" => "keyword.control.import",
            "export" => "keyword.control.export",
            "from" => "keyword.control.from",
            "as" => "keyword.control.as",
            "satisfies" => "keyword.control.satisfies",
            "with" => "keyword.control.with",
            "var" | "let" | "const" => "storage.type",
            "class" => "storage.type.class",
            "interface" => "storage.type.interface",
            "type" => "storage.type.type",
            "enum" => "storage.type.enum",
            "namespace" | "module" => "storage.type.namespace",
            "function" => "storage.type.function",
            "get" | "set" | "accessor" => "storage.type.property",
            "async" => "storage.modifier.async",
            "public" | "private" | "protected" | "static" | "readonly" | "abstract" | "declare"
            | "extends" | "implements" | "override" | "out" => "storage.modifier",
            "new" => "keyword.operator.new",
            "typeof" => "keyword.operator.expression.typeof",
            "instanceof" => "keyword.operator.expression.instanceof",
            "in" => "keyword.operator.expression.in",
            "of" => "keyword.operator.expression.of",
            "keyof" => "keyword.operator.expression.keyof",
            "delete" => "keyword.operator.expression.delete",
            "void" => "keyword.operator.expression.void",
            "infer" => "keyword.operator.expression.infer",
            "is" => "keyword.operator.expression.is",
            "debugger" => "keyword.other.debugger",
            _ => "keyword.control",
        },
        "comment" if text.starts_with("//") => "comment.line.double-slash",
        "comment" => "comment.block",
        "string" if text.starts_with('`') => "string.template",
        "string" if text.starts_with('"') => "string.quoted.double",
        "string" => "string.quoted.single",
        "string.special" => "string.regexp",
        "escape" | "string.escape" => "constant.character.escape",
        "number" => "constant.numeric.decimal",
        "constant.builtin" => match text {
            "true" => "constant.language.boolean.true",
            "false" => "constant.language.boolean.false",
            "null" => "constant.language.null",
            "undefined" => "constant.language.undefined",
            _ => "constant.language",
        },
        "constant" => "variable.other.constant",
        "type.builtin" => "support.type.primitive",
        "type" => "entity.name.type",
        "constructor" => "entity.name.type",
        "function.method" if text == "constructor" => "storage.type",
        "function" | "function.method" | "function.builtin" => "entity.name.function",
        "variable.builtin" => match text {
            "super" => "variable.language.super",
            _ => "variable.language.this",
        },
        "variable.parameter" => "variable.parameter",
        "variable" => "variable.other.readwrite",
        "property" => "variable.other.property",
        "attribute" => "entity.other.attribute-name",
        "tag" => "entity.name.tag",
        "embedded" => "meta.embedded.line",
        "operator" => match text {
            "=>" => "storage.type.function.arrow",
            "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "**=" | "&&=" | "||=" | "??=" | "<<="
            | ">>=" | ">>>=" | "&=" | "|=" | "^=" => "keyword.operator.assignment",
            "==" | "!=" | "===" | "!==" | "<" | ">" | "<=" | ">=" => "keyword.operator.relational",
            "&&" | "||" | "!" | "??" => "keyword.operator.logical",
            "++" | "--" => "keyword.operator.increment",
            "..." => "keyword.operator.spread",
            "?" | ":" => "keyword.operator.ternary",
            _ => "keyword.operator.arithmetic",
        },
        "punctuation.delimiter" => match text {
            "." | "?." => "punctuation.accessor",
            ";" => "punctuation.terminator.statement",
            "," => "punctuation.separator.comma",
            ":" => "keyword.operator.type.annotation",
            _ => return None,
        },
        "punctuation.bracket" => match text {
            "(" | ")" => "meta.brace.round",
            "[" | "]" => "meta.brace.square",
            "{" | "}" => "punctuation.definition.block",
            "<" | ">" => "punctuation.definition.typeparameters",
            _ => return None,
        },
        "punctuation.special" => "punctuation.definition.template-expression",
        _ => return None,
    })
}

fn json(capture: &str) -> Option<&'static str> {
    Some(match capture {
        "string.special.key" => "support.type.property-name",
        "string" => "string.quoted.double",
        "escape" => "constant.character.escape",
        "number" => "constant.numeric",
        "constant.builtin" => "constant.language",
        "comment" => "comment.line.double-slash",
        _ => return None,
    })
}
```

`crates/theme/Cargo.toml`:

```diff
diff --git a/crates/theme/Cargo.toml b/crates/theme/Cargo.toml
index c480fe9..0400c97 100644
--- a/crates/theme/Cargo.toml
+++ b/crates/theme/Cargo.toml
@@ -14,4 +14,6 @@ serde_json = "1.0.157"
 zip = { version = "9.10.0", default-features = false, features = ["deflate-flate2-zlib-rs"] }
 
 [dev-dependencies]
+buffer.workspace = true
+syntax.workspace = true
 tempfile = "3.27.0"
```

`crates/ui/Cargo.toml`:

```diff
diff --git a/crates/ui/Cargo.toml b/crates/ui/Cargo.toml
index e9e8036..5f2e2ad 100644
--- a/crates/ui/Cargo.toml
+++ b/crates/ui/Cargo.toml
@@ -18,6 +18,7 @@ gpui_platform.workspace = true
 settings.workspace = true
 state.workspace = true
 syntax.workspace = true
+theme.workspace = true
 raw-window-handle = "0.6.2"
 windows-sys = { version = "0.101.0", features = [
     "Win32_Foundation",
```

`crates/ui/src/active_theme.rs` (new):

```rust
//! The color theme of the app.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{App, Global};
use syntax::{Language, Scope};
use theme::{ColorTheme, DEFAULT_THEME, TokenTheme, built_in_themes, find};

use crate::colors::Colors;

/// How a part of the text looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TokenStyle {
    /// 0xRRGGBBAA
    pub color: u32,
    pub italic: bool,
    pub bold: bool,
    pub underline: bool,
    pub strikethrough: bool,
}

pub struct Theme {
    pub colors: Colors,
    tokens: TokenTheme,
    /// The style of each scope seen, worked out once.
    styles: RefCell<HashMap<(Language, Scope), TokenStyle>>,
}

impl Theme {
    pub fn new(theme: &ColorTheme) -> Theme {
        Theme {
            colors: Colors::new(theme),
            tokens: theme.tokens.clone(),
            styles: RefCell::new(HashMap::new()),
        }
    }

    /// Text without a scope.
    pub fn plain(&self) -> TokenStyle {
        self.style_of(&[])
    }

    /// A part of the text of a language.
    pub fn style(&self, language: Language, scope: Scope) -> TokenStyle {
        if let Some(style) = self.styles.borrow().get(&(language, scope)) {
            return *style;
        }
        let scopes = language.scopes(scope);
        let path: Vec<&str> = scopes.iter().map(String::as_str).collect();
        let style = self.style_of(&path);
        self.styles.borrow_mut().insert((language, scope), style);
        style
    }

    fn style_of(&self, path: &[&str]) -> TokenStyle {
        let style = self.tokens.style(path);
        TokenStyle {
            color: style.foreground.0,
            italic: style.font_style.italic(),
            bold: style.font_style.bold(),
            underline: style.font_style.underline(),
            strikethrough: style.font_style.strikethrough(),
        }
    }
}

struct ActiveTheme(Rc<Theme>);

impl Global for ActiveTheme {}

thread_local! {
    /// The default theme, read once.
    static DEFAULT: Rc<Theme> = {
        let theme = find(&built_in_themes(), DEFAULT_THEME)
            .and_then(|entry| entry.load().ok())
            .expect("the built-in default theme loads");
        Rc::new(Theme::new(&theme))
    };
}

/// The theme in use: the default one until another is set.
pub fn active(cx: &App) -> Rc<Theme> {
    match cx.try_global::<ActiveTheme>() {
        Some(theme) => theme.0.clone(),
        None => DEFAULT.with(Rc::clone),
    }
}

/// The colors of the theme in use.
pub fn colors(cx: &App) -> Colors {
    active(cx).colors
}

/// Starts with the default theme, before anything is drawn.
pub fn install(cx: &mut App) {
    cx.set_global(ActiveTheme(DEFAULT.with(Rc::clone)));
}
```

`crates/ui/src/colors.rs`:

```diff
diff --git a/crates/ui/src/colors.rs b/crates/ui/src/colors.rs
index 7645f98..bb13647 100644
--- a/crates/ui/src/colors.rs
+++ b/crates/ui/src/colors.rs
@@ -1,244 +1,147 @@
-//! XSCode's dark theme. Fixed until color themes load in P15.
-//!
-//! Values are 0xRRGGBB for `gpui::rgb`, or 0xRRGGBBAA for `gpui::rgba`.
-// The whole palette is here from the start; later phases use the rest.
-#![allow(dead_code)]
-
-// ── Window chrome ────────────────────────
-
-pub const TITLE_BAR_BG: u32 = 0x0b0b0f;
-pub const ACTIVITY_BAR_BG: u32 = 0x0b0b0f;
-pub const SIDE_BAR_BG: u32 = 0x0f0f15;
-pub const EDITOR_BG: u32 = 0x0d0d12;
-pub const PANEL_BG: u32 = 0x101016;
-pub const STATUS_BAR_BG: u32 = 0x0b0b0f;
-pub const BORDER: u32 = 0x23232b;
-
-pub const TITLE_BAR_INACTIVE_BG: u32 = 0x0d0d12;
-pub const TITLE_BAR_FG: u32 = 0xe4e4e7;
-pub const TITLE_BAR_INACTIVE_FG: u32 = 0x85858f;
-
-// ── Surfaces ─────────────────────────────
-
-pub const SURFACE_BASE: u32 = 0x09090b;
-pub const SURFACE_ELEVATED: u32 = 0x16161e;
-pub const SURFACE_HOVER: u32 = 0x1c1c25;
-pub const SURFACE_SELECTED: u32 = 0x23232e;
-pub const SURFACE_PRESSED: u32 = 0x2b2b38;
-
-pub const POPOVER_BG: u32 = 0x16161e;
-pub const MODAL_BG: u32 = 0x16161e;
-pub const TOOLTIP_BG: u32 = 0x23232e;
-pub const MODAL_OVERLAY: u32 = 0x00000080;
-
-// ── Borders ──────────────────────────────
-
-pub const BORDER_SUBTLE: u32 = 0x19191f;
-pub const BORDER_DEFAULT: u32 = 0x23232b;
-pub const BORDER_STRONG: u32 = 0x35353f;
-pub const BORDER_HOVER: u32 = 0x454550;
-pub const BORDER_FOCUS: u32 = 0x71717a;
-pub const BORDER_ACTIVE: u32 = 0xa78bfa;
-
-// ── Typography ───────────────────────────
-
-pub const TEXT_HEADING: u32 = 0xfafafa;
-pub const TEXT_PRIMARY: u32 = 0xe4e4e7;
-pub const TEXT_SECONDARY: u32 = 0xa1a1aa;
-pub const TEXT_MUTED: u32 = 0x85858f;
-pub const TEXT_DISABLED: u32 = 0x52525b;
-pub const TEXT_INVERSE: u32 = 0x09090b;
-pub const TEXT_LINK: u32 = 0x93b9f5;
-
-// ── Icons ────────────────────────────────
-
-pub const ICON_DEFAULT: u32 = 0xa1a1aa;
-pub const ICON_HOVER: u32 = 0xe4e4e7;
-pub const ICON_ACTIVE: u32 = 0xfafafa;
-pub const ICON_MUTED: u32 = 0x85858f;
-pub const ICON_DISABLED: u32 = 0x52525b;
-
-// ── Brand ────────────────────────────────
-
-pub const ACCENT: u32 = 0xfafafa;
-pub const ACCENT_HOVER: u32 = 0xe4e4e7;
-pub const ACCENT_PRESSED: u32 = 0xd4d4d8;
-pub const ACCENT_FG: u32 = 0x09090b;
-
-// ── AI ───────────────────────────────────
-
-pub const AI_ACCENT: u32 = 0xa78bfa;
-pub const AI_ACCENT_HOVER: u32 = 0xb9a3fc;
-pub const AI_ACCENT_PRESSED: u32 = 0x8b5cf6;
-pub const AI_FG: u32 = 0xddd6fe;
-pub const AI_SURFACE: u32 = 0x211b30;
-pub const AI_BORDER: u32 = 0x3d3158;
-pub const AI_SELECTION: u32 = 0xa78bfa26;
-pub const AI_FOCUS_RING: u32 = 0xa78bfa40;
-pub const AI_GENERATING: u32 = 0xc4b5fd;
-
-// ── Semantic ─────────────────────────────
-
-pub const SUCCESS: u32 = 0x4ade80;
-pub const SUCCESS_BG: u32 = 0x12251b;
-pub const SUCCESS_BORDER: u32 = 0x234532;
-
-pub const WARNING: u32 = 0xfbbf24;
-pub const WARNING_BG: u32 = 0x292213;
-pub const WARNING_BORDER: u32 = 0x493a1d;
-
-pub const ERROR: u32 = 0xf87171;
-pub const ERROR_BG: u32 = 0x2c191d;
-pub const ERROR_BORDER: u32 = 0x50282e;
-
-pub const INFO: u32 = 0x60a5fa;
-pub const INFO_BG: u32 = 0x152133;
-pub const INFO_BORDER: u32 = 0x263e60;
-
-// ── Buttons ──────────────────────────────
-
-pub const BUTTON_PRIMARY_BG: u32 = 0xfafafa;
-pub const BUTTON_PRIMARY_FG: u32 = 0x09090b;
-pub const BUTTON_PRIMARY_HOVER: u32 = 0xe4e4e7;
-pub const BUTTON_PRIMARY_PRESSED: u32 = 0xd4d4d8;
-
-pub const BUTTON_SECONDARY_BG: u32 = 0x16161e;
-pub const BUTTON_SECONDARY_FG: u32 = 0xe4e4e7;
-pub const BUTTON_SECONDARY_HOVER: u32 = 0x23232e;
-pub const BUTTON_SECONDARY_BORDER: u32 = 0x35353f;
-
-pub const BUTTON_GHOST_HOVER: u32 = 0xffffff0a;
-pub const BUTTON_GHOST_PRESSED: u32 = 0xffffff14;
-
-// ── Inputs ───────────────────────────────
-
-pub const INPUT_BG: u32 = 0x101016;
-pub const INPUT_FG: u32 = 0xe4e4e7;
-pub const INPUT_PLACEHOLDER: u32 = 0x85858f;
-pub const INPUT_BORDER: u32 = 0x35353f;
-pub const INPUT_FOCUS_BORDER: u32 = 0x71717a;
-pub const INPUT_DISABLED_BG: u32 = 0x0f0f15;
-
-// ── Tabs ─────────────────────────────────
-
-pub const TAB_ACTIVE_BG: u32 = 0x16161e;
-pub const TAB_ACTIVE_FG: u32 = 0xfafafa;
-pub const TAB_INACTIVE_BG: u32 = 0x0d0d12;
-pub const TAB_INACTIVE_FG: u32 = 0xa1a1aa;
-pub const TAB_HOVER_BG: u32 = 0x1c1c25;
-pub const TAB_ACTIVE_BORDER: u32 = 0xa78bfa;
-
-// ── Editor ───────────────────────────────
-
-pub const EDITOR_FG: u32 = 0xe4e4e7;
-pub const EDITOR_CURSOR: u32 = 0xfafafa;
-pub const EDITOR_LINE_NUMBER: u32 = 0x737380;
-pub const EDITOR_LINE_NUMBER_ACTIVE: u32 = 0xe4e4e7;
-pub const EDITOR_CURRENT_LINE: u32 = 0xffffff08;
-pub const EDITOR_SELECTION: u32 = 0xa78bfa33;
-pub const EDITOR_SELECTION_INACTIVE: u32 = 0xffffff14;
-pub const EDITOR_INDENT_GUIDE: u32 = 0x23232b;
-pub const EDITOR_INDENT_GUIDE_ACTIVE: u32 = 0x454550;
-pub const EDITOR_WHITESPACE: u32 = 0x35353f;
-pub const EDITOR_RULER: u32 = 0x23232b;
-pub const EDITOR_SEARCH_MATCH: u32 = 0xfbbf2433;
-pub const EDITOR_SEARCH_MATCH_ACTIVE: u32 = 0xfbbf2466;
-pub const EDITOR_BRACKET_MATCH: u32 = 0xa78bfa26;
-pub const EDITOR_GHOST_TEXT: u32 = 0x85858f;
-pub const EDITOR_BREAKPOINT: u32 = 0xf87171;
-
-// ── Syntax highlighting ──────────────────
-
-pub const SYNTAX_KEYWORD: u32 = 0xc4b5fd;
-pub const SYNTAX_STRING: u32 = 0xa7d7a0;
-pub const SYNTAX_FUNCTION: u32 = 0x93b9f5;
-pub const SYNTAX_TYPE: u32 = 0xf0d399;
-pub const SYNTAX_NUMBER: u32 = 0xf5b78e;
-pub const SYNTAX_CONSTANT: u32 = 0xe8b4f8;
-pub const SYNTAX_BOOLEAN: u32 = 0xe8b4f8;
-pub const SYNTAX_OPERATOR: u32 = 0x89ddff;
-pub const SYNTAX_COMMENT: u32 = 0x737380;
-pub const SYNTAX_VARIABLE: u32 = 0xe4e4e7;
-pub const SYNTAX_PARAMETER: u32 = 0xe8b4f8;
-pub const SYNTAX_PROPERTY: u32 = 0x93b9f5;
-pub const SYNTAX_NAMESPACE: u32 = 0xf0d399;
-pub const SYNTAX_PUNCTUATION: u32 = 0xa1a1aa;
-pub const SYNTAX_MACRO: u32 = 0xc4b5fd;
-pub const SYNTAX_ESCAPE: u32 = 0xf5b78e;
-pub const SYNTAX_ATTRIBUTE: u32 = 0xf0d399;
-pub const SYNTAX_TAG: u32 = 0x93b9f5;
-pub const SYNTAX_INVALID: u32 = 0xf87171;
-
-// ── Git and diff ─────────────────────────
-
-pub const GIT_ADDED: u32 = 0x4ade80;
-pub const GIT_MODIFIED: u32 = 0xfbbf24;
-pub const GIT_DELETED: u32 = 0xf87171;
-pub const GIT_RENAMED: u32 = 0x60a5fa;
-pub const GIT_UNTRACKED: u32 = 0x34d399;
-pub const GIT_IGNORED: u32 = 0x52525b;
-pub const GIT_CONFLICT: u32 = 0xfb923c;
-
-pub const DIFF_ADDED_BG: u32 = 0x4ade8014;
-pub const DIFF_ADDED_INLINE: u32 = 0x4ade8033;
-pub const DIFF_DELETED_BG: u32 = 0xf8717114;
-pub const DIFF_DELETED_INLINE: u32 = 0xf8717133;
-
-// ── Environment ──────────────────────────
-
-pub const ENV_CONNECTED: u32 = 0x34d399;
-pub const ENV_CONNECTING: u32 = 0xfbbf24;
-pub const ENV_DISCONNECTED: u32 = 0xf87171;
-pub const ENV_LOCAL: u32 = 0xa1a1aa;
-pub const ENV_WSL: u32 = 0xe4e4e7;
-pub const ENV_SSH: u32 = 0x60a5fa;
-pub const ENV_CONTAINER: u32 = 0x89ddff;
-
-// ── Integrated browser ───────────────────
-
-pub const BROWSER_TOOLBAR_BG: u32 = 0x0f0f15;
-pub const BROWSER_ADDRESS_BG: u32 = 0x16161e;
-pub const BROWSER_VIEWPORT_BG: u32 = 0x0d0d12;
-pub const BROWSER_SECURE: u32 = 0x34d399;
-pub const BROWSER_AI_CONTROL: u32 = 0xa78bfa;
-pub const BROWSER_AI_OUTLINE: u32 = 0xa78bfa80;
-
-// ── Scrollbars ───────────────────────────
-
-pub const SCROLLBAR_TRACK: u32 = 0x00000000;
-pub const SCROLLBAR_THUMB: u32 = 0xffffff14;
-pub const SCROLLBAR_HOVER: u32 = 0xffffff26;
-pub const SCROLLBAR_ACTIVE: u32 = 0xffffff40;
-
-// ── Windows caption buttons ──────────────
-
-pub const CAPTION_HOVER_BG: u32 = 0xffffff0d;
-pub const CAPTION_PRESSED_BG: u32 = 0xffffff1a;
-pub const CAPTION_CLOSE_HOVER_BG: u32 = 0x2c191d;
-pub const CAPTION_CLOSE_PRESSED_BG: u32 = 0xa32318;
-pub const CAPTION_CLOSE_HOVER_FG: u32 = 0xffffff;
-
-// ── Terminal ──────────────────────────────
-
-pub const TERMINAL_BG: u32 = 0x0d0d12;
-pub const TERMINAL_FG: u32 = 0xe4e4e7;
-pub const TERMINAL_CURSOR: u32 = 0xfafafa;
-pub const TERMINAL_SELECTION: u32 = 0xffffff1a;
-
-pub const ANSI_BLACK: u32 = 0x27272f;
-pub const ANSI_RED: u32 = 0xf87171;
-pub const ANSI_GREEN: u32 = 0x4ade80;
-pub const ANSI_YELLOW: u32 = 0xfbbf24;
-pub const ANSI_BLUE: u32 = 0x60a5fa;
-pub const ANSI_MAGENTA: u32 = 0xc4b5fd;
-pub const ANSI_CYAN: u32 = 0x67e8f9;
-pub const ANSI_WHITE: u32 = 0xe4e4e7;
-
-pub const ANSI_BRIGHT_BLACK: u32 = 0x737380;
-pub const ANSI_BRIGHT_RED: u32 = 0xfca5a5;
-pub const ANSI_BRIGHT_GREEN: u32 = 0x86efac;
-pub const ANSI_BRIGHT_YELLOW: u32 = 0xfde68a;
-pub const ANSI_BRIGHT_BLUE: u32 = 0x93c5fd;
-pub const ANSI_BRIGHT_MAGENTA: u32 = 0xddd6fe;
-pub const ANSI_BRIGHT_CYAN: u32 = 0xa5f3fc;
-pub const ANSI_BRIGHT_WHITE: u32 = 0xfafafa;
+//! The colors the app draws with, from the color theme: VS Code's workbench colors by their ids.
+//! Values are 0xRRGGBBAA for `gpui::rgba`; 0 is no color, which is not drawn.
+
+use theme::ColorTheme;
+
+#[derive(Debug, Clone, Copy, PartialEq, Eq)]
+pub struct Colors {
+    pub title_bar_bg: u32,
+    pub title_bar_fg: u32,
+    pub title_bar_inactive_bg: u32,
+    pub title_bar_inactive_fg: u32,
+    pub title_bar_border: u32,
+    /// The hover of the minimize and maximize buttons: lighter or darker than the title bar.
+    pub caption_hover_bg: u32,
+    pub activity_bar_bg: u32,
+    pub activity_bar_border: u32,
+    pub side_bar_bg: u32,
+    pub side_bar_border: u32,
+    pub panel_bg: u32,
+    pub panel_border: u32,
+    /// The status bar without a folder open, which is always so for now.
+    pub status_bar_bg: u32,
+    pub status_bar_border: u32,
+
+    pub editor_bg: u32,
+    pub editor_fg: u32,
+    pub cursor: u32,
+    pub selection: u32,
+    pub selection_inactive: u32,
+    pub current_line: u32,
+    /// Drawn around the current line when the theme has no background for it, or asks for it.
+    pub current_line_border: u32,
+    pub line_number: u32,
+    pub line_number_active: u32,
+    pub find_match: u32,
+    pub find_match_border: u32,
+    pub find_match_highlight: u32,
+    /// What find searches in, with "Find in Selection".
+    pub find_range: u32,
+    /// The line of the current match, while the find widget moves to it.
+    pub range_highlight: u32,
+    pub scrollbar_slider: u32,
+    pub scrollbar_slider_hover: u32,
+    pub scrollbar_slider_active: u32,
+
+    /// The find widget.
+    pub widget_bg: u32,
+    pub widget_fg: u32,
+    pub widget_border: u32,
+    pub input_bg: u32,
+    pub input_fg: u32,
+    pub input_border: u32,
+    pub input_placeholder: u32,
+    pub input_error_border: u32,
+    pub focus_border: u32,
+    pub error_fg: u32,
+    pub icon: u32,
+    pub icon_disabled: u32,
+    pub toolbar_hover: u32,
+    pub option_active_bg: u32,
+    pub option_active_fg: u32,
+    pub option_active_border: u32,
+    pub option_hover: u32,
+}
+
+/// The close button's hover, as in VS Code's title bar.
+pub const CAPTION_CLOSE_HOVER_BG: u32 = 0xe81123e6;
+pub const CAPTION_CLOSE_HOVER_FG: u32 = 0xffffffff;
+
+impl Colors {
+    pub fn new(theme: &ColorTheme) -> Colors {
+        let color = |id: &str| theme.color(id).map_or(0, |color| color.0);
+        let title_bar_bg = color("titleBar.activeBackground");
+        let current_line = color("editor.lineHighlightBackground");
+        // `currentLineHighlight.ts`: the border shows without a background, or when the theme
+        // sets it.
+        let current_line_border =
+            if current_line & 0xff == 0 || theme.defines("editor.lineHighlightBorder") {
+                color("editor.lineHighlightBorder")
+            } else {
+                0
+            };
+        Colors {
+            title_bar_bg,
+            title_bar_fg: color("titleBar.activeForeground"),
+            title_bar_inactive_bg: color("titleBar.inactiveBackground"),
+            title_bar_inactive_fg: color("titleBar.inactiveForeground"),
+            title_bar_border: color("titleBar.border"),
+            caption_hover_bg: if is_light(title_bar_bg) {
+                0x0000001a
+            } else {
+                0xffffff1a
+            },
+            activity_bar_bg: color("activityBar.background"),
+            activity_bar_border: color("activityBar.border"),
+            side_bar_bg: color("sideBar.background"),
+            side_bar_border: color("sideBar.border"),
+            panel_bg: color("panel.background"),
+            panel_border: color("panel.border"),
+            status_bar_bg: color("statusBar.noFolderBackground"),
+            status_bar_border: color("statusBar.noFolderBorder"),
+            editor_bg: color("editor.background"),
+            editor_fg: color("editor.foreground"),
+            cursor: color("editorCursor.foreground"),
+            selection: color("editor.selectionBackground"),
+            selection_inactive: color("editor.inactiveSelectionBackground"),
+            current_line,
+            current_line_border,
+            line_number: color("editorLineNumber.foreground"),
+            line_number_active: color("editorLineNumber.activeForeground"),
+            find_match: color("editor.findMatchBackground"),
+            find_match_border: color("editor.findMatchBorder"),
+            find_match_highlight: color("editor.findMatchHighlightBackground"),
+            find_range: color("editor.findRangeHighlightBackground"),
+            range_highlight: color("editor.rangeHighlightBackground"),
+            scrollbar_slider: color("scrollbarSlider.background"),
+            scrollbar_slider_hover: color("scrollbarSlider.hoverBackground"),
+            scrollbar_slider_active: color("scrollbarSlider.activeBackground"),
+            widget_bg: color("editorWidget.background"),
+            widget_fg: color("editorWidget.foreground"),
+            widget_border: color("editorWidget.border"),
+            input_bg: color("input.background"),
+            input_fg: color("input.foreground"),
+            input_border: color("input.border"),
+            input_placeholder: color("input.placeholderForeground"),
+            input_error_border: color("inputValidation.errorBorder"),
+            focus_border: color("focusBorder"),
+            error_fg: color("errorForeground"),
+            icon: color("icon.foreground"),
+            // A disabled action is drawn at 40 %, as in VS Code's action bar.
+            icon_disabled: theme
+                .color("icon.foreground")
+                .map_or(0, |color| color.transparent(0.4).0),
+            toolbar_hover: color("toolbar.hoverBackground"),
+            option_active_bg: color("inputOption.activeBackground"),
+            option_active_fg: color("inputOption.activeForeground"),
+            option_active_border: color("inputOption.activeBorder"),
+            option_hover: color("inputOption.hoverBackground"),
+        }
+    }
+}
+
+/// `Color.isLighter`: VS Code's title bar picks its hover by it.
+fn is_light(color: u32) -> bool {
+    let [r, g, b, _] = color.to_be_bytes().map(u32::from);
+    (r * 299 + g * 587 + b * 114) / 1000 >= 128
+}
```

`crates/ui/src/editor_font.rs`:

```diff
diff --git a/crates/ui/src/editor_font.rs b/crates/ui/src/editor_font.rs
index ee76cdf..e498c56 100644
--- a/crates/ui/src/editor_font.rs
+++ b/crates/ui/src/editor_font.rs
@@ -5,10 +5,12 @@ use std::sync::Arc;
 
 use editor::FontOptions;
 use gpui::{
-    Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Pixels, SharedString, TextRun,
-    Window, px, rgb,
+    Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Pixels, SharedString,
+    StrikethroughStyle, TextRun, UnderlineStyle, Window, px, rgba,
 };
 
+use crate::active_theme::TokenStyle;
+
 #[derive(Clone)]
 pub struct EditorFont {
     pub font: Font,
@@ -46,7 +48,7 @@ impl EditorFont {
         let run = TextRun {
             len: full_width.len(),
             font: font.clone(),
-            color: rgb(0).into(),
+            color: rgba(0).into(),
             background_color: None,
             underline: None,
             strikethrough: None,
@@ -69,17 +71,44 @@ impl EditorFont {
         }
     }
 
-    /// The style for `len` bytes of text in a 0xRRGGBB colour.
+    /// The style for `len` bytes of text in a 0xRRGGBBAA colour.
     pub fn run(&self, len: usize, color: u32) -> TextRun {
         TextRun {
             len,
             font: self.font.clone(),
-            color: rgb(color).into(),
+            color: rgba(color).into(),
             background_color: None,
             underline: None,
             strikethrough: None,
         }
     }
+
+    /// `len` bytes of text in the style of its part of the text.
+    pub fn styled_run(&self, len: usize, style: TokenStyle) -> TextRun {
+        let mut font = self.font.clone();
+        if style.bold {
+            font.weight = FontWeight::BOLD;
+        }
+        if style.italic {
+            font.style = FontStyle::Italic;
+        }
+        let line = px(1.0);
+        TextRun {
+            len,
+            font,
+            color: rgba(style.color).into(),
+            background_color: None,
+            underline: style.underline.then_some(UnderlineStyle {
+                thickness: line,
+                color: None,
+                wavy: false,
+            }),
+            strikethrough: style.strikethrough.then_some(StrikethroughStyle {
+                thickness: line,
+                color: None,
+            }),
+        }
+    }
 }
 
 /// The first wanted family that is installed, and the other installed ones as fallbacks. GPUI
```

`crates/ui/src/editor_mouse.rs`:

```diff
diff --git a/crates/ui/src/editor_mouse.rs b/crates/ui/src/editor_mouse.rs
index 34d54a6..2bab107 100644
--- a/crates/ui/src/editor_mouse.rs
+++ b/crates/ui/src/editor_mouse.rs
@@ -79,7 +79,7 @@ impl EditorView {
     /// The view column nearest to a distance from the start of a row.
     fn column_at(&self, row: &ViewRow, x: Pixels, window: &Window) -> usize {
         let tab_size = self.editor.options().tab_size;
-        let Some((text, shaped)) = self.shape_row(row, &[], window) else {
+        let Some((text, shaped)) = self.shape_row(row, &[], None, window) else {
             return row.min_column();
         };
         if x <= px(0.0) {
```

`crates/ui/src/editor_syntax.rs`:

```diff
diff --git a/crates/ui/src/editor_syntax.rs b/crates/ui/src/editor_syntax.rs
index 73638de..447149a 100644
--- a/crates/ui/src/editor_syntax.rs
+++ b/crates/ui/src/editor_syntax.rs
@@ -3,9 +3,9 @@
 
 use editor::{ViewRow, display_offsets_from};
 use gpui::{Context, TextRun, prelude::*};
-use syntax::{Highlight, Language, Span};
+use syntax::{Language, Scope, Span};
 
-use crate::colors;
+use crate::active_theme::TokenStyle;
 use crate::editor_font::EditorFont;
 use crate::editor_view::EditorView;
 
@@ -39,31 +39,9 @@ impl EditorView {
     }
 }
 
-/// The color of a part of the text.
-pub fn color(highlight: Highlight) -> u32 {
-    match highlight {
-        Highlight::Keyword => colors::SYNTAX_KEYWORD,
-        Highlight::String => colors::SYNTAX_STRING,
-        Highlight::Escape => colors::SYNTAX_ESCAPE,
-        Highlight::Comment => colors::SYNTAX_COMMENT,
-        Highlight::Number => colors::SYNTAX_NUMBER,
-        Highlight::Constant | Highlight::Label => colors::SYNTAX_CONSTANT,
-        Highlight::Type => colors::SYNTAX_TYPE,
-        Highlight::Function => colors::SYNTAX_FUNCTION,
-        Highlight::Macro => colors::SYNTAX_MACRO,
-        Highlight::Variable => colors::SYNTAX_VARIABLE,
-        Highlight::Parameter => colors::SYNTAX_PARAMETER,
-        Highlight::Property => colors::SYNTAX_PROPERTY,
-        Highlight::Attribute => colors::SYNTAX_ATTRIBUTE,
-        Highlight::Namespace => colors::SYNTAX_NAMESPACE,
-        Highlight::Tag => colors::SYNTAX_TAG,
-        Highlight::Operator => colors::SYNTAX_OPERATOR,
-        Highlight::Punctuation => colors::SYNTAX_PUNCTUATION,
-    }
-}
-
 /// The text runs of a row: `text` is the row's text, `display_len` the length of what is drawn
-/// for it, and `spans` the colors of its line.
+/// for it, and `spans` the scopes of its line. `style` is how a scope looks; text without one is
+/// `None`.
 pub fn runs(
     row: &ViewRow,
     text: &str,
@@ -71,21 +49,22 @@ pub fn runs(
     spans: &[Span],
     tab_size: usize,
     font: &EditorFont,
+    style: &dyn Fn(Option<Scope>) -> TokenStyle,
 ) -> Vec<TextRun> {
-    colored(row, text, display_len, spans, tab_size)
+    scoped(row, text, display_len, spans, tab_size)
         .into_iter()
-        .map(|(len, color)| font.run(len, color))
+        .map(|(len, scope)| font.styled_run(len, style(scope)))
         .collect()
 }
 
-/// The colors of a row as (bytes of the drawn text, color), in order.
-pub fn colored(
+/// The scopes of a row as (bytes of the drawn text, scope), in order.
+pub fn scoped(
     row: &ViewRow,
     text: &str,
     display_len: usize,
     spans: &[Span],
     tab_size: usize,
-) -> Vec<(usize, u32)> {
+) -> Vec<(usize, Option<Scope>)> {
     // A column of the line as a byte of the drawn row. Its first column is the row's start, after
     // the indentation of a wrapped row.
     // Where each char of the row starts, worked out once: a long row has many spans.
@@ -103,13 +82,13 @@ pub fn colored(
         }
         let start = start.max(at);
         if start > at {
-            runs.push((start - at, colors::EDITOR_FG));
+            runs.push((start - at, None));
         }
-        runs.push((end - start, color(span.highlight)));
+        runs.push((end - start, Some(span.scope)));
         at = end;
     }
     if at < display_len {
-        runs.push((display_len - at, colors::EDITOR_FG));
+        runs.push((display_len - at, None));
     }
     runs
 }
```

`crates/ui/src/editor_view.rs`:

```diff
diff --git a/crates/ui/src/editor_view.rs b/crates/ui/src/editor_view.rs
index 7d09eb6..e96f9ef 100644
--- a/crates/ui/src/editor_view.rs
+++ b/crates/ui/src/editor_view.rs
@@ -11,15 +11,15 @@ use editor::{
     visible_lines, wheel_pixels, wheel_scroll,
 };
 use gpui::{
-    App, Axis, Bounds, ContentMask, Context, Corners, CursorStyle, DispatchPhase,
-    ElementInputHandler, Entity, FocusHandle, Focusable, Hitbox, HitboxBehavior, IntoElement,
-    KeyContext, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render,
-    ScrollDelta, ScrollEvent, ShapedLine, SharedString, Task, TextAlign, TextRun, Window, canvas,
-    div, fill, point, prelude::*, px, rgb, rgba, size,
+    App, Axis, BorderStyle, Bounds, ContentMask, Context, Corners, CursorStyle, DispatchPhase,
+    Edges, ElementInputHandler, Entity, FocusHandle, Focusable, Hitbox, HitboxBehavior,
+    IntoElement, KeyContext, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad,
+    Pixels, Point, Render, ScrollDelta, ScrollEvent, ShapedLine, SharedString, Task, TextAlign,
+    TextRun, Window, canvas, div, fill, point, prelude::*, px, quad, rgba, size,
 };
-use syntax::Span;
+use syntax::{Scope, Span};
 
-use crate::colors;
+use crate::active_theme::{self, Theme, TokenStyle};
 use crate::editor_font::EditorFont;
 use crate::editor_input::Composing;
 use crate::editor_mouse::Selecting;
@@ -131,8 +131,8 @@ struct Frame {
     cursors: Vec<Bounds<Pixels>>,
     /// Whole lines: the scope of Find in Selection, and the lines of the current match.
     find_lines: Vec<(Bounds<Pixels>, u32)>,
-    /// The matches of the find widget, and the current one.
-    find_matches: Vec<(Bounds<Pixels>, u32)>,
+    /// The matches of the find widget, and the current one: background and border.
+    find_matches: Vec<(Bounds<Pixels>, u32, u32)>,
     /// The line under text that an input method is composing.
     composing: Option<Bounds<Pixels>>,
     editor: Hitbox,
@@ -172,7 +172,8 @@ impl EditorView {
         cx.notify();
     }
 
-    fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window) -> Frame {
+    fn prepaint(&mut self, bounds: Bounds<Pixels>, theme: &Theme, window: &mut Window) -> Frame {
+        let colors = theme.colors;
         let options = self.editor.options();
         let font = self
             .font
@@ -268,27 +269,27 @@ impl EditorView {
         let in_view = |range: &&Range| {
             range.end.line >= lines_in_view.start && range.start.line < lines_in_view.end
         };
-        let mut find_ranges: Vec<((ViewPosition, ViewPosition), u32)> = highlights
+        let mut find_ranges: Vec<((ViewPosition, ViewPosition), u32, u32)> = highlights
             .matches
             .iter()
             .filter(in_view)
-            .map(|range| (to_rows(range), colors::EDITOR_SEARCH_MATCH))
+            .map(|range| (to_rows(range), colors.find_match_highlight, 0))
             .collect();
         find_ranges.extend(
             highlights
                 .current
-                .map(|range| (to_rows(&range), colors::EDITOR_SEARCH_MATCH_ACTIVE)),
+                .map(|range| (to_rows(&range), colors.find_match, colors.find_match_border)),
         );
         let mut find_lines: Vec<(Range, u32)> = highlights
             .scopes
             .iter()
             .filter(in_view)
-            .map(|range| (*range, colors::EDITOR_SELECTION_INACTIVE))
+            .map(|range| (*range, colors.find_range))
             .collect();
         find_lines.extend(
             highlights
                 .range_highlight
-                .map(|range| (range, colors::EDITOR_CURRENT_LINE)),
+                .map(|range| (range, colors.range_highlight)),
         );
         let mut width = 0.0_f64;
         for row in visible.clone() {
@@ -299,9 +300,9 @@ impl EditorView {
             let number = line_numbers.at(line, primary, buffer.line_count());
             if let Some(number) = number.filter(|_| view_row.index == 0) {
                 let color = if line == primary {
-                    colors::EDITOR_LINE_NUMBER_ACTIVE
+                    colors.line_number_active
                 } else {
-                    colors::EDITOR_LINE_NUMBER
+                    colors.line_number
                 };
                 let number = shape(number.to_string(), &font, color, window);
                 let origin = window.pixel_snap_point(point(numbers_left, y));
@@ -311,7 +312,7 @@ impl EditorView {
             let spans = colored
                 .get(line.wrapping_sub(lines_in_view.start))
                 .map_or(&[][..], Vec::as_slice);
-            let Some((text, shaped)) = self.shape_row(&view_row, spans, window) else {
+            let Some((text, shaped)) = self.shape_row(&view_row, spans, Some(theme), window) else {
                 continue;
             };
             width = width.max(f64::from(shaped.width().as_f32()));
@@ -365,7 +366,7 @@ impl EditorView {
                     frame.find_lines.push((current_row(), *color));
                 }
             }
-            for ((start, end), color) in &find_ranges {
+            for ((start, end), color, border) in &find_ranges {
                 if !(start.row..=end.row).contains(&row) {
                     continue;
                 }
@@ -382,7 +383,7 @@ impl EditorView {
                 // An empty match, such as one of `^`, shows as a thin line.
                 let width = (right - left).max(px(2.0));
                 let bounds = Bounds::new(point(left, origin.y), size(width, frame.line_height));
-                frame.find_matches.push((bounds, *color));
+                frame.find_matches.push((bounds, *color, *border));
             }
             if let Some(Composing { before, after }) = self.composing
                 && heads[0].row == row
@@ -452,6 +453,7 @@ impl EditorView {
         &self,
         row: &ViewRow,
         spans: &[Span],
+        theme: Option<&Theme>,
         window: &Window,
     ) -> Option<(String, ShapedLine)> {
         let font = self.font.as_ref()?;
@@ -459,7 +461,14 @@ impl EditorView {
         let text = self.editor.view_row_text(row, MAX_LINE_CHARS + 1);
         let tab_size = self.editor.options().tab_size;
         let display = display_text_from(&text, tab_size, row.start_visible);
-        let runs = editor_syntax::runs(row, &text, display.len(), spans, tab_size, font);
+        let language = self.editor.language();
+        let style = |scope: Option<Scope>| match (theme, language, scope) {
+            (Some(theme), Some(language), Some(scope)) => theme.style(language, scope),
+            (Some(theme), ..) => theme.plain(),
+            // Only where things are matters.
+            (None, ..) => TokenStyle::default(),
+        };
+        let runs = editor_syntax::runs(row, &text, display.len(), spans, tab_size, font, &style);
         let shaped = shape_runs(display, font, &runs, window);
         Some((text, shaped))
     }
@@ -467,7 +476,7 @@ impl EditorView {
     /// How far a place in the rows is from the start of its row, and the width of that row.
     fn x_at(&self, at: ViewPosition, window: &Window) -> (f64, f64) {
         let row = self.editor.view_row(at.row);
-        let Some((text, shaped)) = self.shape_row(&row, &[], window) else {
+        let Some((text, shaped)) = self.shape_row(&row, &[], None, window) else {
             return (0.0, 0.0);
         };
         let tab_size = self.editor.options().tab_size;
@@ -810,6 +819,7 @@ fn paint(
         ..
     } = *view.read(cx);
     let focus = focus.clone();
+    let colors = active_theme::colors(cx);
     // Painting a line only fails when a glyph cannot be drawn; the rest is still worth showing.
     window.with_content_mask(Some(ContentMask { bounds }), |window| {
         for (origin, number) in &frame.numbers {
@@ -830,15 +840,23 @@ fn paint(
         }),
         |window| {
             for line in &frame.current_lines {
-                window.paint_quad(fill(*line, rgba(colors::EDITOR_CURRENT_LINE)));
+                window.paint_quad(bordered(
+                    *line,
+                    colors.current_line,
+                    colors.current_line_border,
+                    2.0,
+                ));
             }
-            for (bounds, color) in frame.find_lines.iter().chain(&frame.find_matches) {
+            for (bounds, color) in &frame.find_lines {
                 window.paint_quad(fill(*bounds, rgba(*color)));
             }
+            for (bounds, color, border) in &frame.find_matches {
+                window.paint_quad(bordered(*bounds, *color, *border, 2.0));
+            }
             let color = if focused {
-                colors::EDITOR_SELECTION
+                colors.selection
             } else {
-                colors::EDITOR_SELECTION_INACTIVE
+                colors.selection_inactive
             };
             for (bounds, corners) in &frame.selections {
                 window.paint_quad(fill(*bounds, rgba(color)).corner_radii(*corners));
@@ -854,11 +872,11 @@ fn paint(
                 );
             }
             if let Some(underline) = frame.composing {
-                window.paint_quad(fill(underline, rgb(colors::EDITOR_FG)));
+                window.paint_quad(fill(underline, rgba(colors.editor_fg)));
             }
             if focused && cursor_visible {
                 for cursor in &frame.cursors {
-                    window.paint_quad(fill(*cursor, rgb(colors::EDITOR_CURSOR)));
+                    window.paint_quad(fill(*cursor, rgba(colors.cursor)));
                 }
             }
         },
@@ -868,20 +886,34 @@ fn paint(
     handle_mouse(view, frame, window);
 }
 
+/// A quad with a background and a border inside its bounds, either of which can be none (0).
+fn bordered(bounds: Bounds<Pixels>, background: u32, border: u32, width: f32) -> PaintQuad {
+    let width = if border == 0 { 0.0 } else { width };
+    quad(
+        bounds,
+        Corners::default(),
+        rgba(background),
+        Edges::all(px(width)),
+        rgba(border),
+        BorderStyle::Solid,
+    )
+}
+
 fn paint_scrollbars(view: &Entity<EditorView>, frame: &Frame, window: &mut Window, cx: &App) {
     window.set_cursor_style(CursorStyle::IBeam, &frame.text);
     let dragged = view.read(cx).drag.as_ref().map(|drag| drag.axis);
     let mouse_over = window.is_window_hovered() && frame.editor.is_hovered(window);
+    let colors = active_theme::colors(cx);
     for bar in &frame.bars {
         window.set_cursor_style(CursorStyle::Arrow, &bar.track);
         let color = if dragged == Some(bar.axis) {
-            colors::SCROLLBAR_ACTIVE
+            colors.scrollbar_slider_active
         } else if !mouse_over {
             continue;
         } else if bar.slider.is_hovered(window) {
-            colors::SCROLLBAR_HOVER
+            colors.scrollbar_slider_hover
         } else {
-            colors::SCROLLBAR_THUMB
+            colors.scrollbar_slider
         };
         window.paint_quad(fill(bar.slider.bounds, rgba(color)));
     }
@@ -1009,7 +1041,8 @@ impl Render for EditorView {
             .child(
                 canvas(
                     move |bounds, window, cx| {
-                        view.update(cx, |view, _| view.prepaint(bounds, window))
+                        let theme = active_theme::active(cx);
+                        view.update(cx, |view, _| view.prepaint(bounds, &theme, window))
                     },
                     move |bounds, frame, window, cx| paint(&painted, bounds, frame, window, cx),
                 )
```

`crates/ui/src/find_widget.rs`:

```diff
diff --git a/crates/ui/src/find_widget.rs b/crates/ui/src/find_widget.rs
index 77c25a2..a0de475 100644
--- a/crates/ui/src/find_widget.rs
+++ b/crates/ui/src/find_widget.rs
@@ -5,11 +5,11 @@
 use editor::{FindArgs, FindFocus, FindToggle, MATCHES_LIMIT, RESEARCH_DELAY};
 use gpui::{
     AnyElement, ClickEvent, Context, Entity, Focusable, KeyDownEvent, MouseButton, SharedString,
-    Subscription, Task, Window, div, prelude::*, px, rgb, rgba, svg,
+    Subscription, Task, Window, div, prelude::*, px, rgba, svg,
 };
 use settings::Value;
 
-use crate::colors;
+use crate::active_theme;
 use crate::editor_view::{EditorView, Reveal, VERTICAL_SCROLLBAR_WIDTH};
 use crate::text_field::{FieldEvent, TextField};
 
@@ -402,7 +402,7 @@ fn icon(icon: Icon, color: u32) -> impl IntoElement {
         .data(icon.svg().as_bytes())
         .size(px(ICON_SIZE))
         .flex_none()
-        .text_color(rgb(color))
+        .text_color(rgba(color))
 }
 
 /// Runs a command when clicked.
@@ -422,10 +422,11 @@ fn button(
     command: &'static str,
     cx: &mut Context<EditorView>,
 ) -> impl IntoElement {
+    let colors = active_theme::colors(cx);
     let color = if enabled {
-        colors::ICON_DEFAULT
+        colors.icon
     } else {
-        colors::ICON_DISABLED
+        colors.icon_disabled
     };
     div()
         .id(name)
@@ -439,7 +440,7 @@ fn button(
         .rounded(px(5.0))
         .when(enabled, |button| {
             button
-                .hover(|style| style.bg(rgba(colors::BUTTON_GHOST_HOVER)))
+                .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
                 .on_click(on_click(command, cx))
         })
         .child(icon(symbol, color))
@@ -452,10 +453,11 @@ fn toggle(
     command: &'static str,
     cx: &mut Context<EditorView>,
 ) -> impl IntoElement {
+    let colors = active_theme::colors(cx);
     let color = if checked {
-        colors::ICON_ACTIVE
+        colors.option_active_fg
     } else {
-        colors::ICON_DEFAULT
+        colors.icon
     };
     div()
         .id(name)
@@ -468,9 +470,13 @@ fn toggle(
         .ml(px(2.0))
         .rounded(px(3.0))
         .border_1()
-        .border_color(rgba(if checked { colors::BORDER_FOCUS } else { 0 }))
-        .when(checked, |toggle| toggle.bg(rgb(colors::SURFACE_SELECTED)))
-        .hover(|style| style.bg(rgba(colors::BUTTON_GHOST_HOVER)))
+        .border_color(rgba(if checked {
+            colors.option_active_border
+        } else {
+            0
+        }))
+        .when(checked, |toggle| toggle.bg(rgba(colors.option_active_bg)))
+        .hover(move |style| style.bg(rgba(colors.option_hover)))
         .on_click(on_click(command, cx))
         .child(icon(symbol, color))
 }
@@ -483,12 +489,13 @@ fn input(
     window: &Window,
     cx: &Context<EditorView>,
 ) -> impl IntoElement {
+    let colors = active_theme::colors(cx);
     let border = if red {
-        colors::ERROR
+        colors.input_error_border
     } else if field.read(cx).is_focused(window) {
-        colors::INPUT_FOCUS_BORDER
+        colors.focus_border
     } else {
-        colors::INPUT_BORDER
+        colors.input_border
     };
     div()
         .flex_none()
@@ -500,9 +507,9 @@ fn input(
         .pl(px(4.0))
         .pr(px(2.0))
         .rounded(px(4.0))
-        .bg(rgb(colors::INPUT_BG))
+        .bg(rgba(colors.input_bg))
         .border_1()
-        .border_color(rgb(border))
+        .border_color(rgba(border))
         .child(field.clone())
         .children(toggles)
 }
@@ -547,10 +554,11 @@ pub fn find_widget(
         .into_any_element(),
     ];
     let matches = matches_label(state.matches_position, state.matches_count);
+    let colors = active_theme::colors(cx);
     let matches_color = if no_matches {
-        colors::ERROR
+        colors.error_fg
     } else {
-        colors::TEXT_PRIMARY
+        colors.widget_fg
     };
     let navigate = has_search && state.matches_count > 0;
     let in_selection = state.search_scope.is_some();
@@ -568,7 +576,7 @@ pub fn find_widget(
                 .ml(px(3.0))
                 .pl(px(2.0))
                 .text_size(px(12.0))
-                .text_color(rgb(matches_color))
+                .text_color(rgba(matches_color))
                 .child(SharedString::from(matches)),
         )
         .child(button(
@@ -647,7 +655,7 @@ pub fn find_widget(
         .items_center()
         .justify_center()
         .rounded(px(3.0))
-        .hover(|style| style.bg(rgba(colors::BUTTON_GHOST_HOVER)))
+        .hover(move |style| style.bg(rgba(colors.toolbar_hover)))
         .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
             let shown = view.editor.find_state().is_replace_revealed;
             view.editor.change_find(
@@ -664,7 +672,7 @@ pub fn find_widget(
             };
             view.after_find(focus, window, cx);
         }))
-        .child(icon(replace_icon, colors::ICON_DEFAULT));
+        .child(icon(replace_icon, colors.icon));
     let widget = div()
         .id("find-widget")
         .debug_selector(|| "find-widget".into())
@@ -680,12 +688,12 @@ pub fn find_widget(
         .pr(px(4.0))
         .flex()
         .flex_col()
-        .bg(rgb(colors::POPOVER_BG))
+        .bg(rgba(colors.widget_bg))
         .border_1()
         .border_t_0()
-        .border_color(rgb(colors::BORDER_DEFAULT))
+        .border_color(rgba(colors.widget_border))
         .rounded_b(px(6.0))
-        .text_color(rgb(colors::TEXT_PRIMARY))
+        .text_color(rgba(colors.widget_fg))
         .child(expand)
         .child(find_row)
         .children(replace_row);
```

`crates/ui/src/lib.rs`:

```diff
diff --git a/crates/ui/src/lib.rs b/crates/ui/src/lib.rs
index badd160..f9515d7 100644
--- a/crates/ui/src/lib.rs
+++ b/crates/ui/src/lib.rs
@@ -1,5 +1,6 @@
 //! Window, rendering, input and layout. The only crate that depends on GPUI.
 
+mod active_theme;
 mod colors;
 mod commands;
 mod editor_font;
@@ -59,6 +60,7 @@ pub fn run(backend: Arc<dyn Backend>, options: RunOptions) {
     let user_data_dir = user_data_dir.or_else(state::default_user_data_dir);
     let store = user_data_dir.as_deref().and_then(open_store).map(Rc::new);
     application().run(move |cx: &mut App| {
+        active_theme::install(cx);
         keymap::install(cx);
         let (window_bounds, display_id) = window_state::initial(store.as_deref(), cx);
         let window = cx.open_window(
```

`crates/ui/src/shell.rs`:

```diff
diff --git a/crates/ui/src/shell.rs b/crates/ui/src/shell.rs
index a835ded..7a4c34d 100644
--- a/crates/ui/src/shell.rs
+++ b/crates/ui/src/shell.rs
@@ -7,12 +7,12 @@ use std::sync::Arc;
 use backend::Backend;
 use gpui::{
     App, Context, FocusHandle, IntoElement, Render, SharedString, Task, Window, div, prelude::*,
-    px, rgb,
+    px, rgba,
 };
 use settings::Settings;
 use state::{Backups, StateStore};
 
-use crate::colors;
+use crate::active_theme;
 use crate::files::Document;
 use crate::keymap::{self, RunCommand};
 use crate::layout::{ACTIVITY_BAR_WIDTH, STATUS_BAR_HEIGHT, Sizes};
@@ -120,46 +120,47 @@ impl Render for Shell {
         let viewport = window.viewport_size();
         let sizes = Sizes::for_window(viewport.width.as_f32(), viewport.height.as_f32());
 
-        let title_bar = crate::title_bar::title_bar(self.title.clone(), window);
+        let colors = active_theme::colors(cx);
+        let title_bar = crate::title_bar::title_bar(self.title.clone(), &colors, window);
         let activity_bar = div()
             .debug_selector(|| "activity-bar".into())
             .flex_none()
             .w(px(ACTIVITY_BAR_WIDTH))
             .h_full()
-            .bg(rgb(colors::ACTIVITY_BAR_BG))
+            .bg(rgba(colors.activity_bar_bg))
             .border_r_1()
-            .border_color(rgb(colors::BORDER));
+            .border_color(rgba(colors.activity_bar_border));
         let side_bar = div()
             .debug_selector(|| "side-bar".into())
             .flex_none()
             .w(px(sizes.side_bar_width))
             .h_full()
-            .bg(rgb(colors::SIDE_BAR_BG))
+            .bg(rgba(colors.side_bar_bg))
             .border_r_1()
-            .border_color(rgb(colors::BORDER));
+            .border_color(rgba(colors.side_bar_border));
         let editor_area = div()
             .debug_selector(|| "editor-area".into())
             .flex_1()
             .min_h(px(0.0))
             .w_full()
-            .bg(rgb(colors::EDITOR_BG))
+            .bg(rgba(colors.editor_bg))
             .children(self.document.as_ref().map(|doc| doc.view.clone()));
         let panel = div()
             .debug_selector(|| "panel".into())
             .flex_none()
             .w_full()
             .h(px(sizes.panel_height))
-            .bg(rgb(colors::PANEL_BG))
+            .bg(rgba(colors.panel_bg))
             .border_t_1()
-            .border_color(rgb(colors::BORDER));
+            .border_color(rgba(colors.panel_border));
         let status_bar = div()
             .debug_selector(|| "status-bar".into())
             .flex_none()
             .w_full()
             .h(px(STATUS_BAR_HEIGHT))
-            .bg(rgb(colors::STATUS_BAR_BG))
+            .bg(rgba(colors.status_bar_bg))
             .border_t_1()
-            .border_color(rgb(colors::BORDER));
+            .border_color(rgba(colors.status_bar_border));
 
         let mut context = gpui::KeyContext::default();
         if self.document.is_some() {
@@ -186,7 +187,7 @@ impl Render for Shell {
             .size_full()
             .flex()
             .flex_col()
-            .bg(rgb(colors::EDITOR_BG))
+            .bg(rgba(colors.editor_bg))
             .child(title_bar)
             .child(
                 div()
```

`crates/ui/src/text_field.rs`:

```diff
diff --git a/crates/ui/src/text_field.rs b/crates/ui/src/text_field.rs
index 9df5843..1702abe 100644
--- a/crates/ui/src/text_field.rs
+++ b/crates/ui/src/text_field.rs
@@ -10,11 +10,12 @@ use gpui::{
     App, Bounds, ClipboardItem, Context, CursorStyle, ElementInputHandler, EntityInputHandler,
     EventEmitter, FocusHandle, Focusable, KeyContext, MouseButton, MouseDownEvent, MouseMoveEvent,
     Pixels, Point, Render, ShapedLine, SharedString, TextRun, UTF16Selection, Window, canvas, div,
-    fill, point, prelude::*, px, rgb, rgba, size,
+    fill, point, prelude::*, px, rgba, size,
 };
 use settings::Value;
 
-use crate::colors;
+use crate::active_theme;
+use crate::colors::Colors;
 use crate::commands::{self, Command};
 use crate::keymap::RunCommand;
 
@@ -264,18 +265,18 @@ impl TextField {
     }
 
     /// Shapes the text and scrolls so that the cursor is in view.
-    fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window) -> Frame {
+    fn prepaint(&mut self, bounds: Bounds<Pixels>, colors: &Colors, window: &mut Window) -> Frame {
         let text = self.text();
         let style = window.text_style();
         let (shown, color) = if text.is_empty() {
-            (self.placeholder.to_string(), colors::INPUT_PLACEHOLDER)
+            (self.placeholder.to_string(), colors.input_placeholder)
         } else {
-            (display(&text), colors::INPUT_FG)
+            (display(&text), colors.input_fg)
         };
         let run = TextRun {
             len: shown.len(),
             font: style.font(),
-            color: rgb(color).into(),
+            color: rgba(color).into(),
             background_color: None,
             underline: None,
             strikethrough: None,
@@ -367,17 +368,19 @@ impl Render for TextField {
             .child(
                 canvas(
                     move |bounds, window, cx| {
-                        prepainted.update(cx, |field, _| field.prepaint(bounds, window))
+                        let colors = active_theme::colors(cx);
+                        prepainted.update(cx, |field, _| field.prepaint(bounds, &colors, window))
                     },
                     move |bounds, frame, window, cx| {
                         let focus = painted.read(cx).focus.clone();
                         let focused = focus.is_focused(window);
+                        let colors = active_theme::colors(cx);
                         window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                             if let Some(selection) = frame.selection {
                                 let color = if focused {
-                                    colors::EDITOR_SELECTION
+                                    colors.selection
                                 } else {
-                                    colors::EDITOR_SELECTION_INACTIVE
+                                    colors.selection_inactive
                                 };
                                 window.paint_quad(fill(selection, rgba(color)));
                             }
@@ -390,10 +393,11 @@ impl Render for TextField {
                                 cx,
                             );
                             if let Some(underline) = frame.composing {
-                                window.paint_quad(fill(underline, rgb(colors::INPUT_FG)));
+                                window.paint_quad(fill(underline, rgba(colors.input_fg)));
                             }
                             if focused {
-                                window.paint_quad(fill(frame.cursor, rgb(colors::EDITOR_CURSOR)));
+                                // An input's caret has the color of its text.
+                                window.paint_quad(fill(frame.cursor, rgba(colors.input_fg)));
                             }
                         });
                         window.handle_input(&focus, ElementInputHandler::new(bounds, painted), cx);
```

`crates/ui/src/title_bar.rs`:

```diff
diff --git a/crates/ui/src/title_bar.rs b/crates/ui/src/title_bar.rs
index 91de307..f28bfb9 100644
--- a/crates/ui/src/title_bar.rs
+++ b/crates/ui/src/title_bar.rs
@@ -7,9 +7,9 @@
 //! `WindowControlArea`, which also gives the drag area double-click to maximize and the maximize
 //! button Windows 11's snap layouts.
 
-use gpui::{SharedString, Window, WindowControlArea, div, prelude::*, px, rgb, rgba, svg};
+use gpui::{SharedString, Window, WindowControlArea, div, prelude::*, px, rgba, svg};
 
-use crate::colors;
+use crate::colors::{CAPTION_CLOSE_HOVER_BG, CAPTION_CLOSE_HOVER_FG, Colors};
 use crate::layout::TITLE_BAR_HEIGHT;
 
 const CAPTION_BUTTON_WIDTH: f32 = 46.0;
@@ -68,11 +68,11 @@ impl Icon {
     }
 }
 
-pub fn title_bar(title: SharedString, window: &Window) -> impl IntoElement {
+pub fn title_bar(title: SharedString, colors: &Colors, window: &Window) -> impl IntoElement {
     let (bg, fg) = if window.is_window_active() {
-        (colors::TITLE_BAR_BG, colors::TITLE_BAR_FG)
+        (colors.title_bar_bg, colors.title_bar_fg)
     } else {
-        (colors::TITLE_BAR_INACTIVE_BG, colors::TITLE_BAR_INACTIVE_FG)
+        (colors.title_bar_inactive_bg, colors.title_bar_inactive_fg)
     };
     let scale = window.scale_factor();
     let maximize = if window.is_maximized() {
@@ -88,10 +88,10 @@ pub fn title_bar(title: SharedString, window: &Window) -> impl IntoElement {
         .flex_row()
         .w_full()
         .h(px(TITLE_BAR_HEIGHT))
-        .bg(rgb(bg))
-        .text_color(rgb(fg))
+        .bg(rgba(bg))
+        .text_color(rgba(fg))
         .border_b_1()
-        .border_color(rgb(colors::BORDER))
+        .border_color(rgba(colors.title_bar_border))
         .child(
             div()
                 .id("title-drag")
@@ -111,7 +111,7 @@ pub fn title_bar(title: SharedString, window: &Window) -> impl IntoElement {
             "caption-min",
             Icon::Minimize,
             WindowControlArea::Min,
-            fg,
+            (fg, colors.caption_hover_bg),
             scale,
             false,
         ))
@@ -119,7 +119,7 @@ pub fn title_bar(title: SharedString, window: &Window) -> impl IntoElement {
             "caption-max",
             maximize,
             WindowControlArea::Max,
-            fg,
+            (fg, colors.caption_hover_bg),
             scale,
             false,
         ))
@@ -127,7 +127,7 @@ pub fn title_bar(title: SharedString, window: &Window) -> impl IntoElement {
             "caption-close",
             Icon::Close,
             WindowControlArea::Close,
-            fg,
+            (fg, colors.caption_hover_bg),
             scale,
             true,
         ))
@@ -137,7 +137,7 @@ fn caption_button(
     id: &'static str,
     icon: Icon,
     area: WindowControlArea,
-    fg: u32,
+    (fg, hover): (u32, u32),
     scale: f32,
     close: bool,
 ) -> impl IntoElement {
@@ -155,9 +155,9 @@ fn caption_button(
         .h_full()
         .hover(move |style| {
             if close {
-                style.bg(rgb(colors::CAPTION_CLOSE_HOVER_BG))
+                style.bg(rgba(CAPTION_CLOSE_HOVER_BG))
             } else {
-                style.bg(rgba(colors::CAPTION_HOVER_BG))
+                style.bg(rgba(hover))
             }
         })
         .child(
@@ -165,11 +165,9 @@ fn caption_button(
                 .data(icon.as_bytes())
                 .size(px(size / scale))
                 // An svg does not take over the colour of the element around it.
-                .text_color(rgb(fg))
+                .text_color(rgba(fg))
                 .when(close, |icon| {
-                    icon.group_hover(id, |style| {
-                        style.text_color(rgb(colors::CAPTION_CLOSE_HOVER_FG))
-                    })
+                    icon.group_hover(id, |style| style.text_color(rgba(CAPTION_CLOSE_HOVER_FG)))
                 }),
         )
 }
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test --workspace`
Expect: all pass. `cargo test -p theme --test colorize -- --nocapture` prints the agreement of each theme and language: Dark 2026 at least Rust 91.7 %, TypeScript 98.2 %, TSX 100 %, JavaScript 99.2 %, JSX 94.9 %, JSON 97.6 %.

Run: `cargo build -p app`, then start `target\debug\app.exe crates\theme\src\color.rs` and look: the editor background is `#121314`, keywords `#FF7B72`, comments `#8B949E`, as the same file in VS Code with Dark 2026.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
pwsh -NoProfile -File scripts/check-gpui-boundary.ps1
git add Cargo.toml Cargo.lock crates/syntax crates/theme crates/editor crates/ui
git commit -m "feat(ui): color the editor and the window from the theme"
```

---

### Task 3: `workbench.colorTheme`

**Files:**
- Modify: `crates/settings/src/values.rs`, `crates/ui/src/active_theme.rs`, `crates/ui/src/user_files.rs`
- Test: `crates/settings/src/values.rs` (its tests), `crates/ui/src/user_files/tests.rs`

**Interfaces:**
- Consumes: `active_theme` (Task 2); `extension_themes`, `ThemeEntry` (Task 1); `UserFiles::folder` (`<user data>/User`, P10).
- Produces: `Settings::color_theme: String` (default `"Dark 2026"`); `Theme::settings_id`; `active_theme::use_theme(setting: &str, extensions: Option<&Path>, cx: &mut App) -> Result<(), String>`.

- [ ] **Step 1: Write the failing tests**

`crates/settings/src/values.rs`:

```diff
diff --git a/crates/settings/src/values.rs b/crates/settings/src/values.rs
index 824e220..ca98e8e 100644
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -328,6 +336,7 @@ mod tests {
             "files.autoSave": "afterDelay",
             "files.autoSaveDelay": 500,
             "files.hotExit": "off",
+            "workbench.colorTheme": "Light+",
         }"#;
         let expected = Settings {
             editor: EditorOptions {
@@ -367,6 +376,7 @@ mod tests {
                 auto_save_delay: 500,
                 hot_exit: HotExit::Off,
             },
+            color_theme: "Light+".into(),
         };
         assert_eq!(Settings::parse(text), Ok(expected));
     }
@@ -374,7 +384,8 @@ mod tests {
     #[test]
     fn unknown_and_invalid_settings_change_nothing() {
         let text = r#"{
-            "workbench.colorTheme": "Default Dark+",
+            "workbench.iconTheme": "vs-seti",
+            "workbench.colorTheme": 7,
             "[rust]": { "editor.tabSize": 8 },
             "editor.fontSize": "large",
             "editor.fontFamily": 3,
```

`crates/ui/src/user_files/tests.rs`:

```diff
diff --git a/crates/ui/src/user_files/tests.rs b/crates/ui/src/user_files/tests.rs
index d216638..54fa304 100644
--- a/crates/ui/src/user_files/tests.rs
+++ b/crates/ui/src/user_files/tests.rs
@@ -164,3 +164,68 @@ fn one_bad_keybinding_does_not_stop_the_others(cx: &mut TestAppContext) {
     cx.simulate_keystrokes("ctrl-e");
     assert_eq!(text(&shell, cx), "x");
 }
+
+fn theme_id(cx: &mut VisualTestContext) -> String {
+    cx.update(|_, cx| crate::active_theme::active(cx).settings_id.clone())
+}
+
+#[gpui::test]
+fn the_color_theme_follows_the_setting(cx: &mut TestAppContext) {
+    let (dir, _shell, cx) = start(cx, Some(r#"{ "workbench.colorTheme": "Light+" }"#), None);
+    assert_eq!(theme_id(cx), "Light+");
+    let editor_bg = cx.update(|_, cx| crate::active_theme::colors(cx).editor_bg);
+    assert_eq!(editor_bg, 0xffffffff);
+    // An old name of a built-in theme.
+    write(&dir, SETTINGS, r#"{ "workbench.colorTheme": "Default Dark+" }"#);
+    come_back(cx);
+    assert_eq!(theme_id(cx), "Dark+");
+    // A theme that is not there is the default one, as in VS Code.
+    write(&dir, SETTINGS, r#"{ "workbench.colorTheme": "Monokai" }"#);
+    come_back(cx);
+    assert_eq!(theme_id(cx), "Dark 2026");
+    assert!(!cx.has_pending_prompt());
+}
+
+/// An extension with one theme, `Night`, in the `extensions` folder next to `User`.
+fn write_night(dir: &TempDir, theme: &str) {
+    let folder = dir.path().join("extensions").join("someone.night-1.0.0");
+    fs::create_dir_all(&folder).unwrap();
+    let manifest = r#"{ "contributes": { "themes": [
+        { "label": "Night", "uiTheme": "vs-dark", "path": "./night.json" }
+    ] } }"#;
+    fs::write(folder.join("package.json"), manifest).unwrap();
+    fs::write(folder.join("night.json"), theme).unwrap();
+}
+
+#[gpui::test]
+fn a_theme_of_an_extension_is_used(cx: &mut TestAppContext) {
+    let dir = tempdir().unwrap();
+    write_night(&dir, r##"{ "colors": { "editor.background": "#000010" } }"##);
+    write(&dir, SETTINGS, r#"{ "workbench.colorTheme": "Night" }"#);
+    cx.update(keymap::install);
+    let folder = dir.path().to_owned();
+    let (_shell, cx) = cx.add_window_view(|window, cx| {
+        let mut shell = Shell::new(Arc::new(LocalBackend), None, window, cx);
+        shell.use_files_in(&folder, window, cx);
+        shell
+    });
+    cx.run_until_parked();
+    assert_eq!(theme_id(cx), "Night");
+    let editor_bg = cx.update(|_, cx| crate::active_theme::colors(cx).editor_bg);
+    assert_eq!(editor_bg, 0x000010ff);
+}
+
+#[gpui::test]
+fn a_theme_that_cannot_be_read_is_reported_and_the_old_one_stays(cx: &mut TestAppContext) {
+    let (dir, _shell, cx) = start(cx, Some(r#"{ "workbench.colorTheme": "Dark+" }"#), None);
+    write_night(&dir, "{ \"include\": \"./missing.json\" }");
+    write(&dir, SETTINGS, r#"{ "workbench.colorTheme": "Night" }"#);
+    come_back(cx);
+    let (message, _) = cx.pending_prompt().unwrap();
+    assert!(
+        message.starts_with("Could not load the color theme 'Night'"),
+        "{message}"
+    );
+    cx.simulate_prompt_answer("OK");
+    assert_eq!(theme_id(cx), "Dark+");
+}
```

- [ ] **Step 2: Run them, confirm they fail**

Run: `cargo test -p settings`
Expect: a build error, `struct Settings has no field named color_theme`.

- [ ] **Step 3: Implement**

`crates/settings/src/values.rs`:

```diff
diff --git a/crates/settings/src/values.rs b/crates/settings/src/values.rs
index 824e220..ca98e8e 100644
--- a/crates/settings/src/values.rs
+++ b/crates/settings/src/values.rs
@@ -16,6 +16,8 @@ pub struct Settings {
     /// `files.eol`: for new files, and for files without a line break.
     pub eol: Eol,
     pub files: FileOptions,
+    /// `workbench.colorTheme`: the label or id of a color theme.
+    pub color_theme: String,
 }
 
 impl Default for Settings {
@@ -24,6 +26,7 @@ impl Default for Settings {
             editor: EditorOptions::default(),
             eol: if cfg!(windows) { Eol::CrLf } else { Eol::Lf },
             files: FileOptions::default(),
+            color_theme: "Dark 2026".to_owned(),
         }
     }
 }
@@ -105,6 +108,11 @@ impl Settings {
         }
         let editor = &mut self.editor;
         match name {
+            "workbench.colorTheme" => {
+                if let Some(theme) = value.as_str() {
+                    self.color_theme = theme.to_owned();
+                }
+            }
             "files.eol" => match value.as_str() {
                 Some("\n") => self.eol = Eol::Lf,
                 Some("\r\n") => self.eol = Eol::CrLf,
```

`crates/ui/src/active_theme.rs`:

```diff
diff --git a/crates/ui/src/active_theme.rs b/crates/ui/src/active_theme.rs
index d8d6fc7..f1c9860 100644
--- a/crates/ui/src/active_theme.rs
+++ b/crates/ui/src/active_theme.rs
@@ -1,12 +1,16 @@
-//! The color theme of the app.
+//! The color theme of the app: `workbench.colorTheme`, from VS Code's own themes or from the
+//! `.vsix` files and extension folders in the `extensions` folder next to `User`.
 
 use std::cell::RefCell;
 use std::collections::HashMap;
+use std::path::Path;
 use std::rc::Rc;
 
 use gpui::{App, Global};
 use syntax::{Language, Scope};
-use theme::{ColorTheme, DEFAULT_THEME, TokenTheme, built_in_themes, find};
+use theme::{
+    ColorTheme, DEFAULT_THEME, ThemeEntry, TokenTheme, built_in_themes, extension_themes, find,
+};
 
 use crate::colors::Colors;
 
@@ -22,6 +26,8 @@ pub struct TokenStyle {
 }
 
 pub struct Theme {
+    /// What `workbench.colorTheme` names it by.
+    pub settings_id: String,
     pub colors: Colors,
     tokens: TokenTheme,
     /// The style of each scope seen, worked out once.
@@ -31,6 +37,7 @@ pub struct Theme {
 impl Theme {
     pub fn new(theme: &ColorTheme) -> Theme {
         Theme {
+            settings_id: theme.settings_id.clone(),
             colors: Colors::new(theme),
             tokens: theme.tokens.clone(),
             styles: RefCell::new(HashMap::new()),
@@ -97,3 +104,29 @@ pub fn colors(cx: &App) -> Colors {
 pub fn install(cx: &mut App) {
     cx.set_global(ActiveTheme(DEFAULT.with(Rc::clone)));
 }
+
+/// Uses the theme `workbench.colorTheme` names, from the built-in themes and those in
+/// `extensions`. A theme that is not there is the default one, as in VS Code. The error is for
+/// the user: the theme in use stays then.
+pub fn use_theme(setting: &str, extensions: Option<&Path>, cx: &mut App) -> Result<(), String> {
+    if active(cx).settings_id == setting {
+        return Ok(());
+    }
+    let mut themes = built_in_themes();
+    if let Some(folder) = extensions {
+        themes.extend(extension_themes(folder));
+    }
+    let entry: &ThemeEntry = match find(&themes, setting) {
+        Some(entry) => entry,
+        None => find(&themes, DEFAULT_THEME).expect("the default theme is built in"),
+    };
+    if active(cx).settings_id == entry.settings_id {
+        return Ok(());
+    }
+    let theme = entry
+        .load()
+        .map_err(|error| format!("Could not load the color theme '{}': {error}", entry.label))?;
+    cx.set_global(ActiveTheme(Rc::new(Theme::new(&theme))));
+    cx.refresh_windows();
+    Ok(())
+}
```

`crates/ui/src/user_files.rs`:

```diff
diff --git a/crates/ui/src/user_files.rs b/crates/ui/src/user_files.rs
index 2c79612..873073e 100644
--- a/crates/ui/src/user_files.rs
+++ b/crates/ui/src/user_files.rs
@@ -11,6 +11,7 @@ use std::path::{Path, PathBuf};
 use gpui::{Context, Window, prelude::*};
 use settings::{AutoSave, Settings, user_rules};
 
+use crate::active_theme;
 use crate::files::{ask, open};
 use crate::keymap;
 use crate::shell::Shell;
@@ -129,6 +130,19 @@ impl Shell {
     }
 
     fn set_settings(&mut self, settings: Settings, window: &Window, cx: &mut Context<Self>) {
+        // Extensions are next to the user's files, as in a VS Code profile folder.
+        let extensions = self
+            .user_files
+            .as_ref()
+            .and_then(|files| files.folder.parent())
+            .map(|folder| folder.join("extensions"));
+        if let Err(error) =
+            active_theme::use_theme(&settings.color_theme, extensions.as_deref(), cx)
+        {
+            self.start(window, cx, async move |_, cx| {
+                ask(cx, &error, None, &["OK"]).await;
+            });
+        }
         if let Some(doc) = &self.document {
             let options = settings.editor.clone();
             doc.view
```

- [ ] **Step 4: Run them, confirm they pass**

Run: `cargo test -p settings; cargo test -p ui user_files`
Expect: all pass.

Run: `cargo build -p app`, put `{ "workbench.colorTheme": "Light+" }` in the `settings.json` of a scratch `--user-data-dir`, start the app with it, and look: a white editor, a light side bar and a purple status bar, as VS Code's Light+ with no folder open.

- [ ] **Step 5: Commit**

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/settings crates/ui
git commit -m "feat(settings): choose the color theme with workbench.colorTheme"
```

---

### Task 4: Review, measure, update the documents, open and merge the PR

**Files:**
- Modify: `README.md`, `docs/design/XSCode design document.md`, this plan ("Changes made while building")

**Interfaces:**
- Consumes: the app from Task 3; the `bench` program from P04; `D:\bench\p12.json`.
- Produces: the measured P15 row, and the merged PR.

- [ ] **Step 1: Review**

Run `/code-review` on `main..HEAD` with this plan as the intent. Fix what holds up, each with a test that fails first, and record it under "Changes made while building". Check a finding against VS Code's and vscode-textmate's behaviour before acting on it.

- [ ] **Step 2: The "done when"**

Run `cargo test -p theme --test colorize -- --nocapture` and note the agreement of each language in Dark 2026.

Open the same Rust file in VS Code (Dark 2026) and in the app, side by side, and compare: background, text, keywords, types, functions, strings, comments, line numbers, current line, selection.

- [ ] **Step 3: Measure startup and idle use**

```powershell
cargo build --release -p app -p bench
$bench = 'D:\repos\xscode\target\release\bench.exe'
& $bench startup --config D:\bench\p12.json --scenario xscode-app --out D:\bench\results\p15.jsonl
& $bench idle --config D:\bench\p12.json --scenario xscode-app --out D:\bench\results\p15.jsonl
& $bench report D:\bench\results\p15.jsonl
```

Expect: memory ≤ 279 MiB, idle CPU ≤ 0.59 %, startup ≤ 3860 ms. P14 had 670 ms, 69 MiB and 0.43 %. The idle runs take about 21 minutes; leave the machine alone. If one is over its target, stop and report.

- [ ] **Step 4: Update the documents**

In the design document, below the "Our app, P14" row, with the measured values:

```markdown
| Our app, P15 (color themes, a colored Rust file in Dark 2026) | <startup median> (<min>–<max>) | – | <idle MiB> | <peak MiB> | – | <idle CPU %> | – |
```

In the design document's "Syntax and looks" section, after the "Themes" bullet, add:

```markdown
- **Themes, as built in P15:** VS Code's ten built-in themes, and those of `.vsix` files and extension folders in `<user data>/extensions`, read as VS Code reads them (includes, VS Code's default for each color a theme leaves out); token colors by a port of vscode-textmate's theme matching. Captures become TextMate scopes from their names, the text of keywords and operators, and patterns of our own around each grammar's query. On VS Code's colorize test files, <lowest> % to 100 % of the chars have VS Code's color in Dark 2026.
```

In `README.md`:

- Under **Works today**, add at the end:

```markdown
- VS Code's color themes (`workbench.colorTheme`): the built-in ones, Dark 2026 by default, and those of `.vsix` files in the `extensions` folder
```

- Replace "**Next:** VS Code color themes." with "**Next:** folding and indent guides."
- In the performance table, put the new startup, memory and CPU.
- In the roadmap, set M2 to "In progress: 2 of 6 phases done".

- [ ] **Step 5: Final checks**

Run, all must pass: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check bans licenses sources`, `pwsh -NoProfile -File scripts/check-gpui-boundary.ps1`, `cargo build -p app; pwsh -NoProfile -File scripts/check-window-restore.ps1; pwsh -NoProfile -File scripts/check-hot-exit.ps1`.

- [ ] **Step 6: Commit, push, open the PR, merge**

```powershell
git add README.md docs
git commit -m "docs: record the P15 color theme decisions and measurements"
git push -u origin feat/p15-color-themes
```

Open the PR with `gh pr create`, using the `writing-commits-and-prs` skill: what changed, the decisions above, and the measurements. Wait for CI (fmt, linux, windows, deny, advisories). When it passes, squash-merge with the title "P15: color themes (#<number>)", delete the branch, and pull `main`.

---

## Done when

- The app's colors come from a VS Code theme: Dark 2026 unless `workbench.colorTheme` names another built-in or extension theme.
- On VS Code's colorize files, the share of chars with VS Code's colors is at least Rust 91 %, TypeScript 97 %, TSX 99 %, JavaScript 98 %, JSX 94 %, JSON 97 %, in Dark 2026, Dark+ and Light+ (`crates/theme/tests/colorize.rs`).
- A `.vsix` and an unpacked extension folder load (`crates/theme/tests/themes.rs`), and changing the setting switches the theme at once (`crates/ui/src/user_files/tests.rs`).
- Idle CPU, memory and startup stay within the targets.

## Not in this phase

- **Semantic tokens** from language servers (M5), which VS Code layers over TextMate scopes for TypeScript.
- **Color customizations:** `editor.tokenColorCustomizations`, `workbench.colorCustomizations`, `editor.semanticTokenColorCustomizations`.
- **The theme picker** (Ctrl+K Ctrl+T) and **`window.autoDetectColorScheme`**: with the command palette (M3).
- **Icon themes:** P19.
- **Installing extensions** and Open VSX: P55 reads all declarative contributions.

## Changes made while building

- Builds ran in the Visual Studio dev shell.
- The side-by-side check with VS Code (Task 4 Step 2) found Rust constants in the wrong colors: `const` red in VS Code, blue here, and `ALL_CAPS` names in the text color. tree-sitter-rust's all-caps pattern never matches (its regex ends in a stray `'`), so `scopes.rs` has its own, with VS Code's `[A-Z]{2}[A-Z0-9_]*`, and scopes `const NAME` as VS Code's grammar does: `storage.type` and `constant.other.caps`. The only other difference left is bracket pair colors, which come in P17.
- The review found five more, each fixed with a test that failed first (four of them):
  - Themes in the old form, with their rules in a top-level `settings` array, had no token colors. They are now read as VS Code's `themeCompatibility.ts` converts them: every entry is a rule, and the keys of the rule without a scope are editor colors too.
  - A node over 16 bytes was scoped by the start of its rope chunk, which could be a single byte: a `/* … */` comment starting at the end of a chunk became `comment.line.double-slash`. Its first bytes are now taken across chunks.
  - Text without a scope was styled without the file's root scope, so a theme rule for `source.rust` or `source` did not color it. `Theme::plain` now takes the language.
  - High contrast dark leaves `titleBar.inactiveForeground` unset, and the title of an inactive window was drawn transparent. It now falls back to `foreground`, as VS Code's title inherits it.
  - Clicks shaped rows without the theme's bold and italic, which the plan assumed keep a monospace font's advances. DirectWrite's synthesized bold does not, so `x_at` and `column_at` now shape a row as it was drawn: with its spans and the theme of the last frame. The one-entry highlight cache of `Syntax` now also serves a single line of the lines drawn, so a click does not evict it. GPUI's test text system gives every glyph the same width, so this one has no failing test.
- Running the checks on a display scaled to 125 % found a bug from P05: a window restored there grew by 25 % at every start. GPUI creates the window on the primary display and then sets its placement, already in the target display's pixels; moving across displays sends `WM_DPICHANGED`, whose suggested rect scaled it once more. The local GPUI patch now keeps the first placement (`vendor/gpui_platform_windows/PATCHES.md`). `scripts/check-window-restore.ps1` found it, once run there.
- **Measured:** startup 879 ms (656–993), idle memory 63 MiB (peak 68), idle CPU 0.32 % of a core; P14 had 670 ms, 69 MiB and 0.43 %. All within their targets.
- **The default is XSCode's own palette, not Dark 2026** (the user's decision while building). Task 2 had replaced the palette in `crates/ui/src/colors.rs` with VS Code's colors; the palette is back as the source of every color the app draws, with new syntax colors (Graphite: keywords `#D8A0AE`, strings `#A3BFA8`, functions `#B4C7E7`, types `#D9CEB8` …). `Colors::palette()` maps it to what the UI draws, and `SYNTAX_SCOPES` gives each TextMate scope its `SYNTAX_*` color, matched by `TokenTheme::from_colors` as a VS Code theme would be. A VS Code theme applies only when `workbench.colorTheme` names one; its default is `XSCode`, and a theme that is not there falls back to it. The colorize test still measures Dark 2026, Dark+ and Light+ against VS Code.
- `scripts/check-window-restore.ps1` and `check-hot-exit.ps1` start the app without a console window, and take `-StartFrom <user data dir>`: its saved placement puts the window on that screen from the first start.

## Self-review (2026-12-18)

1. **Spec coverage.** "Load VS Code themes from `.vsix`": Task 1 (`extension_themes` reads `.vsix` files and folders) and Task 3 (`workbench.colorTheme` picks one). "tree-sitter to TextMate scope mapping": Task 2 (`scopes.rs`). "My current theme looks the same as in VS Code": Dark 2026 is the default (Task 1), and `crates/theme/tests/colorize.rs` (Task 2) measures it against VS Code's own colors.
2. **Placeholders.** Only the `<…>` values in Task 4 Step 4, which are measured in Step 3.
3. **Names.** The code blocks were generated from the three task commits, each of which was built, linted and tested (789 tests, clippy clean at the last) and run in the app, so the names in them match. The Interfaces blocks were checked against them.
4. **Order.** Each task needs only the ones before it: 2 uses 1's `ColorTheme` and `TokenTheme`, 3 uses 2's `active_theme` and 1's `extension_themes`.
