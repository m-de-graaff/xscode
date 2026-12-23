//! The settings this app knows. Follows the `validate` functions of VS Code 1.150.0's
//! `src/vs/editor/common/config/editorOptions.ts` and `_readModelOptions` in
//! `src/vs/editor/common/services/modelService.ts`.

use buffer::Eol;
use editor::{
    AutoFindInSelection, BracketGuides, EditorOptions, FoldingStrategy, HighlightActiveIndentation,
    LineNumbers, MatchBrackets, SeedSearchString, ShowFoldingControls, StickyModel, WordWrap,
    WrappingIndent, WrappingStrategy,
};
use serde_json::{Map, Value};

use crate::editors::EditorPartOptions;
use crate::explorer::{self, ExplorerOptions, GlobMap};
use crate::json;
use crate::markdown_preview::MarkdownPreviewOptions;
use crate::search::{QuickOpenOptions, SearchOptions};
use crate::workbench::WorkbenchOptions;
use crate::zen_mode::ZenModeOptions;

/// Settings that only the user's file sets: VS Code's `ConfigurationScope.APPLICATION`.
const APPLICATION_SETTINGS: &[&str] = &["files.hotExit"];

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub editor: EditorOptions,
    /// `files.eol`: for new files, and for files without a line break.
    pub eol: Eol,
    pub files: FileOptions,
    /// `workbench.colorTheme`: the label or id of a VS Code color theme, or `XSCode` for the app's
    /// own colors.
    pub color_theme: String,
    /// `workbench.iconTheme`: the id of a file icon theme; `None` (`null`) for no file icons.
    pub icon_theme: Option<String>,
    /// `workbench.sideBar.location`, `workbench.panel.*`, `workbench.activityBar.location` and
    /// `workbench.statusBar.visible`.
    pub workbench: WorkbenchOptions,
    /// `workbench.editor.*`: the editor groups and their tabs.
    pub editors: EditorPartOptions,
    /// `explorer.*`.
    pub explorer: ExplorerOptions,
    /// `files.exclude`: what the explorer hides.
    pub files_exclude: GlobMap,
    /// `files.watcherExclude`: what is not watched, relative to the folder.
    pub watcher_exclude: GlobMap,
    /// `search.*`.
    pub search: SearchOptions,
    /// `workbench.quickOpen.*` and `workbench.commandPalette.*`.
    pub quick_open: QuickOpenOptions,
    /// `zenMode.*`.
    pub zen_mode: ZenModeOptions,
    /// `markdown.preview.*` and `markdown.links.openLocation`.
    pub markdown_preview: MarkdownPreviewOptions,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            editor: EditorOptions::default(),
            eol: if cfg!(windows) { Eol::CrLf } else { Eol::Lf },
            files: FileOptions::default(),
            color_theme: "XSCode".to_owned(),
            icon_theme: Some("xscode-lucide".to_owned()),
            workbench: WorkbenchOptions::default(),
            editors: EditorPartOptions::default(),
            explorer: ExplorerOptions::default(),
            files_exclude: explorer::default_files_exclude(),
            watcher_exclude: explorer::default_watcher_exclude(),
            search: SearchOptions::default(),
            quick_open: QuickOpenOptions::default(),
            zen_mode: ZenModeOptions::default(),
            markdown_preview: MarkdownPreviewOptions::default(),
        }
    }
}

/// When files save themselves, and what is kept of unsaved text when the app quits. The settings
/// of VS Code 1.150.0's `src/vs/workbench/contrib/files/browser/files.contribution.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileOptions {
    /// `files.autoSave`
    pub auto_save: AutoSave,
    /// `files.autoSaveDelay`, in milliseconds.
    pub auto_save_delay: u64,
    /// `files.hotExit`
    pub hot_exit: HotExit,
    /// `files.autoSaveWorkspaceFilesOnly`: files outside the open folder are not saved without
    /// being asked.
    pub auto_save_workspace_files_only: bool,
}

impl Default for FileOptions {
    fn default() -> Self {
        Self {
            auto_save: AutoSave::Off,
            auto_save_delay: 1000,
            hot_exit: HotExit::OnExit,
            auto_save_workspace_files_only: false,
        }
    }
}

impl FileOptions {
    /// `hasShortAutoSaveDelay`: saves come so often that backups wait longer, so they do not
    /// race them.
    pub fn short_auto_save_delay(&self) -> bool {
        self.auto_save == AutoSave::AfterDelay && self.auto_save_delay <= 1000
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoSave {
    Off,
    /// `files.autoSaveDelay` after the last change.
    AfterDelay,
    /// When the editor or the window loses the focus.
    OnFocusChange,
    /// When the window loses the focus.
    OnWindowChange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotExit {
    /// Ask to save unsaved text when the window closes.
    Off,
    /// Keep a backup of unsaved text when the app quits, and show it again at the next start.
    /// Closing the only window quits the app.
    OnExit,
    /// The same, also when a window with a folder closes. With one window, as `OnExit`.
    OnExitAndWindowClose,
}

impl Settings {
    /// Reads the text of `settings.json`. What is not in it, not known or not valid has its
    /// default. The error is for the user.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut settings = Self::default();
        let file = object(text)?;
        for (name, value) in &file {
            settings.set(name, value);
        }
        settings.zen_mode.migrate(&file);
        Ok(settings)
    }

    /// Reads the user's `settings.json` and then a folder's `.vscode/settings.json` over it, as
    /// VS Code's workspace settings, without the settings only the user's file may set. The error
    /// is for the user, and says which file.
    pub fn parse_layers(user: &str, folder: &str) -> Result<Self, String> {
        let mut settings = Self::parse(user)?;
        let folder = object(folder).map_err(|error| format!("The folder's settings: {error}"))?;
        for (name, value) in &folder {
            if !APPLICATION_SETTINGS.contains(&name.as_str()) {
                settings.set(name, value);
            }
        }
        settings.zen_mode.migrate(&folder);
        Ok(settings)
    }

    fn set(&mut self, name: &str, value: &Value) {
        if let ("editor.find" | "editor.stickyScroll", Value::Object(object)) = (name, value) {
            for (key, value) in object {
                self.set(&format!("{name}.{key}"), value);
            }
            return;
        }
        if self.workbench.set(name, value)
            || self.editors.set(name, value)
            || self.explorer.set(name, value)
            || self.search.set(name, value)
            || self.quick_open.set(name, value)
            || self.zen_mode.set(name, value)
            || self.markdown_preview.set(name, value)
        {
            return;
        }
        let editor = &mut self.editor;
        match name {
            "workbench.colorTheme" => {
                if let Some(theme) = value.as_str() {
                    self.color_theme = theme.to_owned();
                }
            }
            "workbench.iconTheme" => match value {
                Value::String(theme) => self.icon_theme = Some(theme.clone()),
                Value::Null => self.icon_theme = None,
                _ => {}
            },
            "files.eol" => match value.as_str() {
                Some("\n") => self.eol = Eol::Lf,
                Some("\r\n") => self.eol = Eol::CrLf,
                _ => {}
            },
            "files.autoSave" => {
                let auto_save = match value.as_str() {
                    Some("off") => Some(AutoSave::Off),
                    Some("afterDelay") => Some(AutoSave::AfterDelay),
                    Some("onFocusChange") => Some(AutoSave::OnFocusChange),
                    Some("onWindowChange") => Some(AutoSave::OnWindowChange),
                    _ => None,
                };
                set(&mut self.files.auto_save, auto_save);
            }
            // A negative delay is the default, as in `FilesConfigurationService`.
            "files.autoSaveDelay" => set(
                &mut self.files.auto_save_delay,
                number(value).map(|delay| {
                    if delay < 0.0 {
                        1000
                    } else {
                        delay.min(1e12) as u64
                    }
                }),
            ),
            "files.exclude" => self.files_exclude.merge(value),
            "files.watcherExclude" => self.watcher_exclude.merge(value),
            "files.autoSaveWorkspaceFilesOnly" => {
                set(&mut self.files.auto_save_workspace_files_only, flag(value))
            }
            "files.hotExit" => {
                let hot_exit = match value.as_str() {
                    Some("off") => Some(HotExit::Off),
                    Some("onExit") => Some(HotExit::OnExit),
                    Some("onExitAndWindowClose") => Some(HotExit::OnExitAndWindowClose),
                    _ => None,
                };
                set(&mut self.files.hot_exit, hot_exit);
            }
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
            "editor.wordWrap" => {
                let wrap = match value {
                    Value::Bool(true) => Some(WordWrap::On),
                    Value::Bool(false) => Some(WordWrap::Off),
                    _ => match value.as_str() {
                        Some("off") => Some(WordWrap::Off),
                        Some("on") => Some(WordWrap::On),
                        Some("wordWrapColumn") => Some(WordWrap::WordWrapColumn),
                        Some("bounded") => Some(WordWrap::Bounded),
                        _ => None,
                    },
                };
                set(&mut editor.word_wrap, wrap);
            }
            "editor.wordWrapColumn" => set(
                &mut editor.word_wrap_column,
                number(value).map(|column| column.clamp(1.0, 1e9) as usize),
            ),
            "editor.wrappingIndent" => {
                let indent = match value.as_str() {
                    Some("none") => Some(WrappingIndent::None),
                    Some("same") => Some(WrappingIndent::Same),
                    Some("indent") => Some(WrappingIndent::Indent),
                    Some("deepIndent") => Some(WrappingIndent::DeepIndent),
                    _ => None,
                };
                set(&mut editor.wrapping_indent, indent);
            }
            "editor.wrappingStrategy" => {
                let strategy = match value.as_str() {
                    Some("simple") => Some(WrappingStrategy::Simple),
                    Some("advanced") => Some(WrappingStrategy::Advanced),
                    _ => None,
                };
                set(&mut editor.wrapping_strategy, strategy);
            }
            "editor.wordBreak" => {
                let keep_all = match value.as_str() {
                    Some("normal") => Some(false),
                    Some("keepAll") => Some(true),
                    _ => None,
                };
                set(&mut editor.word_break_keep_all, keep_all);
            }
            "editor.wordWrapBreakBeforeCharacters" => {
                set(&mut editor.break_before, value.as_str().map(str::to_owned))
            }
            "editor.wordWrapBreakAfterCharacters" => {
                set(&mut editor.break_after, value.as_str().map(str::to_owned))
            }
            "editor.find.cursorMoveOnType" => {
                set(&mut editor.find.cursor_move_on_type, flag(value))
            }
            "editor.find.findOnType" => set(&mut editor.find.find_on_type, flag(value)),
            "editor.find.seedSearchStringFromSelection" => {
                let seed = match value {
                    Value::Bool(true) => Some(SeedSearchString::Always),
                    Value::Bool(false) => Some(SeedSearchString::Never),
                    _ => match value.as_str() {
                        Some("never") => Some(SeedSearchString::Never),
                        Some("always") => Some(SeedSearchString::Always),
                        Some("selection") => Some(SeedSearchString::Selection),
                        _ => None,
                    },
                };
                set(&mut editor.find.seed_search_string_from_selection, seed);
            }
            "editor.find.autoFindInSelection" => {
                let auto = match value {
                    Value::Bool(true) => Some(AutoFindInSelection::Always),
                    Value::Bool(false) => Some(AutoFindInSelection::Never),
                    _ => match value.as_str() {
                        Some("never") => Some(AutoFindInSelection::Never),
                        Some("always") => Some(AutoFindInSelection::Always),
                        Some("multiline") => Some(AutoFindInSelection::Multiline),
                        _ => None,
                    },
                };
                set(&mut editor.find.auto_find_in_selection, auto);
            }
            "editor.find.loop" => set(&mut editor.find.loop_search, flag(value)),
            "editor.find.closeOnResult" => set(&mut editor.find.close_on_result, flag(value)),
            "editor.folding" => set(&mut editor.folding, flag(value)),
            "editor.foldingStrategy" => {
                let strategy = match value.as_str() {
                    Some("auto") => Some(FoldingStrategy::Auto),
                    Some("indentation") => Some(FoldingStrategy::Indentation),
                    _ => None,
                };
                set(&mut editor.folding_strategy, strategy);
            }
            "editor.foldingHighlight" => set(&mut editor.folding_highlight, flag(value)),
            "editor.foldingMaximumRegions" => set(
                &mut editor.folding_maximum_regions,
                number(value).map(|limit| limit.clamp(10.0, 65000.0) as usize),
            ),
            "editor.foldingImportsByDefault" => {
                set(&mut editor.folding_imports_by_default, flag(value));
            }
            "editor.showFoldingControls" => {
                let controls = match value.as_str() {
                    Some("always") => Some(ShowFoldingControls::Always),
                    Some("never") => Some(ShowFoldingControls::Never),
                    Some("mouseover") => Some(ShowFoldingControls::Mouseover),
                    _ => None,
                };
                set(&mut editor.show_folding_controls, controls);
            }
            "editor.unfoldOnClickAfterEndOfLine" => {
                set(&mut editor.unfold_on_click_after_end_of_line, flag(value));
            }
            "editor.guides.indentation" => set(&mut editor.indent_guides, flag(value)),
            "editor.guides.highlightActiveIndentation" => {
                let highlight = match value.as_str() {
                    Some("always") => Some(HighlightActiveIndentation::Always),
                    _ => flag(value).map(|on| {
                        if on {
                            HighlightActiveIndentation::On
                        } else {
                            HighlightActiveIndentation::Off
                        }
                    }),
                };
                set(&mut editor.highlight_active_indentation, highlight);
            }
            "editor.matchBrackets" => {
                let mode = match value.as_str() {
                    Some("always") => Some(MatchBrackets::Always),
                    Some("near") => Some(MatchBrackets::Near),
                    Some("never") => Some(MatchBrackets::Never),
                    _ => None,
                };
                set(&mut editor.match_brackets, mode);
            }
            "editor.bracketPairColorization.enabled" => {
                set(&mut editor.bracket_pair_colorization, flag(value));
            }
            "editor.bracketPairColorization.independentColorPoolPerBracketType" => {
                set(&mut editor.independent_color_pool, flag(value));
            }
            "editor.guides.bracketPairs" => set(&mut editor.bracket_pair_guides, guides(value)),
            "editor.guides.bracketPairsHorizontal" => {
                set(&mut editor.bracket_pair_guides_horizontal, guides(value));
            }
            "editor.guides.highlightActiveBracketPair" => {
                set(&mut editor.highlight_active_bracket_pair, flag(value));
            }
            "editor.stickyScroll.enabled" => set(&mut editor.sticky_scroll.enabled, flag(value)),
            // `clampedInt`: whole lines, from 1 to 20.
            "editor.stickyScroll.maxLineCount" => set(
                &mut editor.sticky_scroll.max_line_count,
                number(value).map(|lines| lines.trunc().clamp(1.0, 20.0) as usize),
            ),
            "editor.stickyScroll.defaultModel" => {
                let model = match value.as_str() {
                    Some("outlineModel") => Some(StickyModel::Outline),
                    Some("foldingProviderModel") => Some(StickyModel::FoldingProvider),
                    Some("indentationModel") => Some(StickyModel::Indentation),
                    _ => None,
                };
                set(&mut editor.sticky_scroll.default_model, model);
            }
            "editor.stickyScroll.scrollWithEditor" => {
                set(&mut editor.sticky_scroll.scroll_with_editor, flag(value));
            }
            _ => {}
        }
    }
}

/// `true`, `"active"` or `false`.
fn guides(value: &Value) -> Option<BracketGuides> {
    match value {
        Value::Bool(true) => Some(BracketGuides::On),
        Value::Bool(false) => Some(BracketGuides::Off),
        Value::String(text) if text == "active" => Some(BracketGuides::Active),
        _ => None,
    }
}

fn set<T>(setting: &mut T, value: Option<T>) {
    if let Some(value) = value {
        *setting = value;
    }
}

/// The object of a settings file; an empty file is an empty object.
fn object(text: &str) -> Result<Map<String, Value>, String> {
    match json::parse(text)? {
        Some(Value::Object(object)) => Ok(object),
        Some(_) => Err("Expected an object: { ... }".into()),
        None => Ok(Map::new()),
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

#[cfg(test)]
mod tests {
    use editor::{FindOptions, FontOptions, StickyScrollOptions};

    use super::*;
    use crate::workbench::{ActivityBarLocation, OpensMaximized, PanelLocation, SideBarLocation};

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
            "editor.wordWrap": "bounded",
            "editor.wordWrapColumn": 100,
            "editor.wrappingIndent": "deepIndent",
            "editor.wrappingStrategy": "advanced",
            "editor.wordBreak": "keepAll",
            "editor.wordWrapBreakBeforeCharacters": "(",
            "editor.wordWrapBreakAfterCharacters": " ,",
            "editor.find.cursorMoveOnType": false,
            "editor.find.findOnType": false,
            "editor.find.seedSearchStringFromSelection": "selection",
            "editor.find.autoFindInSelection": "multiline",
            "editor.find.loop": false,
            "editor.find.closeOnResult": true,
            "editor.folding": false,
            "editor.foldingStrategy": "indentation",
            "editor.foldingHighlight": false,
            "editor.foldingMaximumRegions": 1,
            "editor.foldingImportsByDefault": true,
            "editor.showFoldingControls": "always",
            "editor.unfoldOnClickAfterEndOfLine": true,
            "editor.guides.indentation": false,
            "editor.guides.highlightActiveIndentation": "always",
            "editor.matchBrackets": "near",
            "editor.bracketPairColorization.enabled": false,
            "editor.bracketPairColorization.independentColorPoolPerBracketType": true,
            "editor.guides.bracketPairs": "active",
            "editor.guides.bracketPairsHorizontal": false,
            "editor.guides.highlightActiveBracketPair": false,
            "editor.stickyScroll.enabled": false,
            "editor.stickyScroll.maxLineCount": 7,
            "editor.stickyScroll.defaultModel": "indentationModel",
            "editor.stickyScroll.scrollWithEditor": false,
            "files.eol": "\n",
            "files.autoSave": "afterDelay",
            "files.autoSaveDelay": 500,
            "files.hotExit": "off",
            "workbench.colorTheme": "Light+",
            "workbench.iconTheme": "vscode-icons",
            "workbench.sideBar.location": "right",
            "workbench.panel.defaultLocation": "left",
            "workbench.panel.opensMaximized": "always",
            "workbench.activityBar.location": "top",
            "workbench.statusBar.visible": false,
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
                word_wrap: WordWrap::Bounded,
                word_wrap_column: 100,
                wrapping_indent: WrappingIndent::DeepIndent,
                wrapping_strategy: WrappingStrategy::Advanced,
                word_break_keep_all: true,
                break_before: "(".into(),
                break_after: " ,".into(),
                find: FindOptions {
                    cursor_move_on_type: false,
                    find_on_type: false,
                    seed_search_string_from_selection: SeedSearchString::Selection,
                    auto_find_in_selection: AutoFindInSelection::Multiline,
                    loop_search: false,
                    close_on_result: true,
                },
                folding: false,
                folding_strategy: FoldingStrategy::Indentation,
                folding_highlight: false,
                // At least 10.
                folding_maximum_regions: 10,
                folding_imports_by_default: true,
                show_folding_controls: ShowFoldingControls::Always,
                unfold_on_click_after_end_of_line: true,
                indent_guides: false,
                highlight_active_indentation: HighlightActiveIndentation::Always,
                match_brackets: MatchBrackets::Near,
                bracket_pair_colorization: false,
                independent_color_pool: true,
                bracket_pair_guides: BracketGuides::Active,
                bracket_pair_guides_horizontal: BracketGuides::Off,
                highlight_active_bracket_pair: false,
                sticky_scroll: StickyScrollOptions {
                    enabled: false,
                    max_line_count: 7,
                    default_model: StickyModel::Indentation,
                    scroll_with_editor: false,
                },
            },
            eol: Eol::Lf,
            files: FileOptions {
                auto_save: AutoSave::AfterDelay,
                auto_save_delay: 500,
                hot_exit: HotExit::Off,
                auto_save_workspace_files_only: false,
            },
            color_theme: "Light+".into(),
            icon_theme: Some("vscode-icons".into()),
            workbench: WorkbenchOptions {
                side_bar_location: SideBarLocation::Right,
                panel_default_location: PanelLocation::Left,
                panel_opens_maximized: OpensMaximized::Always,
                activity_bar_location: ActivityBarLocation::Top,
                status_bar_visible: false,
                ..WorkbenchOptions::default()
            },
            ..Settings::default()
        };
        assert_eq!(Settings::parse(text), Ok(expected));
    }

    #[test]
    fn unknown_and_invalid_settings_change_nothing() {
        let text = r#"{
            "workbench.productIconTheme": "fluent-icons",
            "workbench.colorTheme": 7,
            "workbench.iconTheme": false,
            "[rust]": { "editor.tabSize": 8 },
            "editor.fontSize": "large",
            "editor.fontFamily": 3,
            "editor.tabSize": [2],
            "editor.indentSize": "tabSize",
            "editor.insertSpaces": null,
            "editor.multiCursorPaste": "some",
            "editor.find.seedSearchStringFromSelection": "word",
            "editor.find.loop": 0,
            "files.eol": "auto",
            "workbench.sideBar.location": "center",
            "workbench.panel.defaultLocation": "middle",
            "workbench.activityBar.location": false,
            "workbench.statusBar.visible": "no"
        }"#;
        assert_eq!(Settings::parse(text), Ok(Settings::default()));
        assert_eq!(Settings::parse(""), Ok(Settings::default()));
        assert!(Settings::parse("[]").is_err());
    }

    #[test]
    fn the_old_activity_bar_setting_still_hides_it() {
        let text = r#"{ "workbench.activityBar.visible": false }"#;
        let workbench = Settings::parse(text).unwrap().workbench;
        assert_eq!(workbench.activity_bar_location, ActivityBarLocation::Hidden);
    }

    #[test]
    fn null_turns_file_icons_off() {
        let settings = Settings::parse(r#"{ "workbench.iconTheme": null }"#).unwrap();
        assert_eq!(settings.icon_theme, None);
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

    #[test]
    fn find_settings_can_be_one_object() {
        let text = r#"{
            "editor.find": { "loop": false, "seedSearchStringFromSelection": false },
            "editor.find.autoFindInSelection": true
        }"#;
        let find = Settings::parse(text).unwrap().editor.find;
        assert!(!find.loop_search);
        assert_eq!(
            find.seed_search_string_from_selection,
            SeedSearchString::Never
        );
        assert_eq!(find.auto_find_in_selection, AutoFindInSelection::Always);
    }

    /// As one object too; the number of lines is whole, from 1 to 20.
    #[test]
    fn sticky_scroll_settings_can_be_one_object() {
        let sticky = |text: &str| Settings::parse(text).unwrap().editor.sticky_scroll;
        let text = r#"{
            "editor.stickyScroll": { "maxLineCount": 3.7, "defaultModel": "foldingProviderModel" }
        }"#;
        assert_eq!(
            sticky(text),
            StickyScrollOptions {
                max_line_count: 3,
                default_model: StickyModel::FoldingProvider,
                ..StickyScrollOptions::default()
            }
        );
        assert_eq!(
            sticky(r#"{ "editor.stickyScroll.maxLineCount": 50 }"#).max_line_count,
            20
        );
        assert_eq!(
            sticky(r#"{ "editor.stickyScroll.maxLineCount": 0 }"#).max_line_count,
            1
        );
        let text = r#"{ "editor.stickyScroll.defaultModel": "symbols" }"#;
        assert_eq!(sticky(text).default_model, StickyModel::Outline);
    }

    #[test]
    fn auto_save_and_hot_exit_take_vs_codes_values() {
        let files = |text: &str| Settings::parse(text).unwrap().files;
        assert_eq!(files("{}"), FileOptions::default());
        let text =
            r#"{ "files.autoSave": "onFocusChange", "files.hotExit": "onExitAndWindowClose" }"#;
        assert_eq!(files(text).auto_save, AutoSave::OnFocusChange);
        assert_eq!(files(text).hot_exit, HotExit::OnExitAndWindowClose);
        assert_eq!(
            files(r#"{ "files.autoSave": "onWindowChange" }"#).auto_save,
            AutoSave::OnWindowChange
        );
        // Unknown values keep the default; a negative delay is the default.
        assert_eq!(
            files(r#"{ "files.autoSave": "sometimes" }"#).auto_save,
            AutoSave::Off
        );
        assert_eq!(
            files(r#"{ "files.autoSaveDelay": -5 }"#).auto_save_delay,
            1000
        );
        assert_eq!(files(r#"{ "files.autoSaveDelay": 0 }"#).auto_save_delay, 0);
    }

    #[test]
    fn backups_wait_longer_when_saves_come_often() {
        let options = |auto_save, auto_save_delay| FileOptions {
            auto_save,
            auto_save_delay,
            ..FileOptions::default()
        };
        assert!(options(AutoSave::AfterDelay, 1000).short_auto_save_delay());
        assert!(!options(AutoSave::AfterDelay, 1001).short_auto_save_delay());
        assert!(!options(AutoSave::OnFocusChange, 0).short_auto_save_delay());
    }
}
