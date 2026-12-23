//! XSCode's palette: every color the app draws comes from here. By default the app is drawn in
//! these colors; a VS Code color theme, when `workbench.colorTheme` names one, takes their place
//! through `Colors::new`.
//!
//! Values are 0xRRGGBB for `gpui::rgb`, or 0xRRGGBBAA for `gpui::rgba`.
// The whole palette is here from the start; later phases use the rest.
#![allow(dead_code)]

use theme::{Color, ColorTheme, ThemeKind, TokenTheme};

// ── Window chrome ────────────────────────

pub const TITLE_BAR_BG: u32 = 0x0b0b0f;
pub const ACTIVITY_BAR_BG: u32 = 0x0b0b0f;
pub const SIDE_BAR_BG: u32 = 0x0f0f15;
pub const EDITOR_BG: u32 = 0x0d0d12;
pub const PANEL_BG: u32 = 0x101016;
pub const STATUS_BAR_BG: u32 = 0x0b0b0f;
pub const BORDER: u32 = 0x23232b;

pub const TITLE_BAR_INACTIVE_BG: u32 = 0x0d0d12;
pub const TITLE_BAR_FG: u32 = 0xe4e4e7;
pub const TITLE_BAR_INACTIVE_FG: u32 = 0x85858f;

// ── Surfaces ─────────────────────────────

pub const SURFACE_BASE: u32 = 0x09090b;
pub const SURFACE_ELEVATED: u32 = 0x16161e;
pub const SURFACE_HOVER: u32 = 0x1c1c25;
pub const SURFACE_SELECTED: u32 = 0x23232e;
pub const SURFACE_PRESSED: u32 = 0x2b2b38;

pub const POPOVER_BG: u32 = 0x16161e;
pub const MODAL_BG: u32 = 0x16161e;
pub const TOOLTIP_BG: u32 = 0x23232e;
pub const MODAL_OVERLAY: u32 = 0x00000080;

// ── Borders ──────────────────────────────

pub const BORDER_SUBTLE: u32 = 0x19191f;
pub const BORDER_DEFAULT: u32 = 0x23232b;
pub const BORDER_STRONG: u32 = 0x35353f;
pub const BORDER_HOVER: u32 = 0x454550;
pub const BORDER_FOCUS: u32 = 0x71717a;
pub const BORDER_ACTIVE: u32 = 0xa78bfa;

// ── Typography ───────────────────────────

pub const TEXT_HEADING: u32 = 0xfafafa;
pub const TEXT_PRIMARY: u32 = 0xe4e4e7;
pub const TEXT_SECONDARY: u32 = 0xa1a1aa;
pub const TEXT_MUTED: u32 = 0x85858f;
pub const TEXT_DISABLED: u32 = 0x52525b;
pub const TEXT_INVERSE: u32 = 0x09090b;
pub const TEXT_LINK: u32 = 0x93b9f5;

// ── Icons ────────────────────────────────

pub const ICON_DEFAULT: u32 = 0xa1a1aa;
pub const ICON_HOVER: u32 = 0xe4e4e7;
pub const ICON_ACTIVE: u32 = 0xfafafa;
pub const ICON_MUTED: u32 = 0x85858f;
pub const ICON_DISABLED: u32 = 0x52525b;

// ── Brand ────────────────────────────────

pub const ACCENT: u32 = 0xfafafa;
pub const ACCENT_HOVER: u32 = 0xe4e4e7;
pub const ACCENT_PRESSED: u32 = 0xd4d4d8;
pub const ACCENT_FG: u32 = 0x09090b;

// ── AI ───────────────────────────────────

pub const AI_ACCENT: u32 = 0xa78bfa;
pub const AI_ACCENT_HOVER: u32 = 0xb9a3fc;
pub const AI_ACCENT_PRESSED: u32 = 0x8b5cf6;
pub const AI_FG: u32 = 0xddd6fe;
pub const AI_SURFACE: u32 = 0x211b30;
pub const AI_BORDER: u32 = 0x3d3158;
pub const AI_SELECTION: u32 = 0xa78bfa26;
pub const AI_FOCUS_RING: u32 = 0xa78bfa40;
pub const AI_GENERATING: u32 = 0xc4b5fd;

// ── Semantic ─────────────────────────────

pub const SUCCESS: u32 = 0x4ade80;
pub const SUCCESS_BG: u32 = 0x12251b;
pub const SUCCESS_BORDER: u32 = 0x234532;

pub const WARNING: u32 = 0xfbbf24;
pub const WARNING_BG: u32 = 0x292213;
pub const WARNING_BORDER: u32 = 0x493a1d;

pub const ERROR: u32 = 0xf87171;
pub const ERROR_BG: u32 = 0x2c191d;
pub const ERROR_BORDER: u32 = 0x50282e;

pub const INFO: u32 = 0x60a5fa;
pub const INFO_BG: u32 = 0x152133;
pub const INFO_BORDER: u32 = 0x263e60;

// ── Buttons ──────────────────────────────

pub const BUTTON_PRIMARY_BG: u32 = 0xfafafa;
pub const BUTTON_PRIMARY_FG: u32 = 0x09090b;
pub const BUTTON_PRIMARY_HOVER: u32 = 0xe4e4e7;
pub const BUTTON_PRIMARY_PRESSED: u32 = 0xd4d4d8;

pub const BUTTON_SECONDARY_BG: u32 = 0x16161e;
pub const BUTTON_SECONDARY_FG: u32 = 0xe4e4e7;
pub const BUTTON_SECONDARY_HOVER: u32 = 0x23232e;
pub const BUTTON_SECONDARY_BORDER: u32 = 0x35353f;

pub const BUTTON_GHOST_HOVER: u32 = 0xffffff0a;
pub const BUTTON_GHOST_PRESSED: u32 = 0xffffff14;

// ── Inputs ───────────────────────────────

pub const INPUT_BG: u32 = 0x101016;
pub const INPUT_FG: u32 = 0xe4e4e7;
pub const INPUT_PLACEHOLDER: u32 = 0x85858f;
pub const INPUT_BORDER: u32 = 0x35353f;
pub const INPUT_FOCUS_BORDER: u32 = 0x71717a;
pub const INPUT_DISABLED_BG: u32 = 0x0f0f15;

// ── Tabs ─────────────────────────────────

pub const TAB_ACTIVE_BG: u32 = 0x16161e;
pub const TAB_ACTIVE_FG: u32 = 0xfafafa;
pub const TAB_INACTIVE_BG: u32 = 0x0d0d12;
pub const TAB_INACTIVE_FG: u32 = 0xa1a1aa;
pub const TAB_HOVER_BG: u32 = 0x1c1c25;
pub const TAB_ACTIVE_BORDER: u32 = 0xa78bfa;

// ── Editor ───────────────────────────────

pub const EDITOR_FG: u32 = 0xe4e4e7;
pub const EDITOR_CURSOR: u32 = 0xfafafa;
pub const EDITOR_LINE_NUMBER: u32 = 0x737380;
pub const EDITOR_LINE_NUMBER_ACTIVE: u32 = 0xe4e4e7;
pub const EDITOR_CURRENT_LINE: u32 = 0xffffff08;
pub const EDITOR_SELECTION: u32 = 0xa78bfa33;
pub const EDITOR_SELECTION_INACTIVE: u32 = 0xffffff14;
pub const EDITOR_INDENT_GUIDE: u32 = 0x23232b;
pub const EDITOR_INDENT_GUIDE_ACTIVE: u32 = 0x454550;
pub const EDITOR_WHITESPACE: u32 = 0x35353f;
pub const EDITOR_RULER: u32 = 0x23232b;
pub const EDITOR_SEARCH_MATCH: u32 = 0xfbbf2433;
pub const EDITOR_SEARCH_MATCH_ACTIVE: u32 = 0xfbbf2466;
pub const EDITOR_BRACKET_MATCH: u32 = 0xa78bfa26;
pub const EDITOR_GHOST_TEXT: u32 = 0x85858f;
pub const EDITOR_BREAKPOINT: u32 = 0xf87171;
/// Behind the first line of a folded range: the selection at 30 %, as VS Code's default.
pub const EDITOR_FOLD_BACKGROUND: u32 = 0xa78bfa0f;
/// The "⋯" after the first line of a folded range.
pub const EDITOR_FOLD_PLACEHOLDER: u32 = TEXT_MUTED;
/// The chevrons in the gutter.
pub const EDITOR_FOLDING_CONTROL: u32 = ICON_DEFAULT;
/// The box around a bracket and its match: gray, as VS Code's default `#888`.
pub const EDITOR_BRACKET_MATCH_BORDER: u32 = BORDER_FOCUS;
/// The colors of bracket pairs, by level: VS Code's default dark theme cycles gold, orchid and
/// blue, and these are the palette's colors nearest to them.
pub const EDITOR_BRACKETS: [u32; 3] = [SYNTAX_TYPE, SYNTAX_CONSTANT, SYNTAX_FUNCTION];
/// A closing bracket that closes nothing, and the opening bracket of a pair without one: the
/// palette's red at 80 %, as VS Code's.
pub const EDITOR_BRACKET_UNEXPECTED: u32 = SYNTAX_INVALID << 8 | 0xcc;
/// Behind the lines that stick at the top, and behind their numbers: the editor's own, as VS
/// Code's default.
pub const EDITOR_STICKY_BACKGROUND: u32 = EDITOR_BG;
pub const EDITOR_STICKY_GUTTER_BACKGROUND: u32 = EDITOR_BG;
/// Behind the sticky line under the mouse.
pub const EDITOR_STICKY_HOVER: u32 = SURFACE_HOVER;
/// The shadow below the sticky lines: the palette's darkest, as VS Code's dark default is black.
/// No border, as in VS Code's dark and light themes.
pub const EDITOR_STICKY_SHADOW: u32 = SURFACE_BASE;

// ── Syntax highlighting (Graphite) ───────

pub const SYNTAX_KEYWORD: u32 = 0xd8a0ae;
pub const SYNTAX_STRING: u32 = 0xa3bfa8;
pub const SYNTAX_FUNCTION: u32 = 0xb4c7e7;
pub const SYNTAX_TYPE: u32 = 0xd9ceb8;
pub const SYNTAX_NUMBER: u32 = 0xd4b49a;
pub const SYNTAX_CONSTANT: u32 = 0xc0b5d6;
pub const SYNTAX_BOOLEAN: u32 = 0xc0b5d6;
pub const SYNTAX_OPERATOR: u32 = 0xa1a1aa;
pub const SYNTAX_COMMENT: u32 = 0x74747e;
pub const SYNTAX_VARIABLE: u32 = 0xdedee3;
pub const SYNTAX_PARAMETER: u32 = 0xc4c4cc;
pub const SYNTAX_PROPERTY: u32 = 0xdedee3;
pub const SYNTAX_NAMESPACE: u32 = 0xa1a1aa;
pub const SYNTAX_PUNCTUATION: u32 = 0x85858f;
pub const SYNTAX_MACRO: u32 = 0xb4c7e7;
pub const SYNTAX_ESCAPE: u32 = 0xd4b49a;
pub const SYNTAX_ATTRIBUTE: u32 = 0xc0b5d6;
pub const SYNTAX_TAG: u32 = 0xb4c7e7;
pub const SYNTAX_INVALID: u32 = 0xe57373;

// ── Git and diff ─────────────────────────

pub const GIT_ADDED: u32 = 0x4ade80;
pub const GIT_MODIFIED: u32 = 0xfbbf24;
pub const GIT_DELETED: u32 = 0xf87171;
pub const GIT_RENAMED: u32 = 0x60a5fa;
pub const GIT_UNTRACKED: u32 = 0x34d399;
pub const GIT_IGNORED: u32 = 0x52525b;
pub const GIT_CONFLICT: u32 = 0xfb923c;

pub const DIFF_ADDED_BG: u32 = 0x4ade8014;
pub const DIFF_ADDED_INLINE: u32 = 0x4ade8033;
pub const DIFF_DELETED_BG: u32 = 0xf8717114;
pub const DIFF_DELETED_INLINE: u32 = 0xf8717133;

// ── Environment ──────────────────────────

pub const ENV_CONNECTED: u32 = 0x34d399;
pub const ENV_CONNECTING: u32 = 0xfbbf24;
pub const ENV_DISCONNECTED: u32 = 0xf87171;
pub const ENV_LOCAL: u32 = 0xa1a1aa;
pub const ENV_WSL: u32 = 0xe4e4e7;
pub const ENV_SSH: u32 = 0x60a5fa;
pub const ENV_CONTAINER: u32 = 0x89ddff;

// ── Integrated browser ───────────────────

pub const BROWSER_TOOLBAR_BG: u32 = 0x0f0f15;
pub const BROWSER_ADDRESS_BG: u32 = 0x16161e;
pub const BROWSER_VIEWPORT_BG: u32 = 0x0d0d12;
pub const BROWSER_SECURE: u32 = 0x34d399;
pub const BROWSER_AI_CONTROL: u32 = 0xa78bfa;
pub const BROWSER_AI_OUTLINE: u32 = 0xa78bfa80;

// ── Scrollbars ───────────────────────────

pub const SCROLLBAR_TRACK: u32 = 0x00000000;
pub const SCROLLBAR_THUMB: u32 = 0xffffff14;
pub const SCROLLBAR_HOVER: u32 = 0xffffff26;
pub const SCROLLBAR_ACTIVE: u32 = 0xffffff40;

// ── Windows caption buttons ──────────────

pub const CAPTION_HOVER_BG: u32 = 0xffffff0d;
pub const CAPTION_PRESSED_BG: u32 = 0xffffff1a;
pub const CAPTION_CLOSE_HOVER_BG: u32 = 0x2c191d;
pub const CAPTION_CLOSE_PRESSED_BG: u32 = 0xa32318;
pub const CAPTION_CLOSE_HOVER_FG: u32 = 0xffffff;

// ── Terminal ──────────────────────────────

pub const TERMINAL_BG: u32 = 0x0d0d12;
pub const TERMINAL_FG: u32 = 0xe4e4e7;
pub const TERMINAL_CURSOR: u32 = 0xfafafa;
pub const TERMINAL_SELECTION: u32 = 0xffffff1a;

pub const ANSI_BLACK: u32 = 0x27272f;
pub const ANSI_RED: u32 = 0xf87171;
pub const ANSI_GREEN: u32 = 0x4ade80;
pub const ANSI_YELLOW: u32 = 0xfbbf24;
pub const ANSI_BLUE: u32 = 0x60a5fa;
pub const ANSI_MAGENTA: u32 = 0xc4b5fd;
pub const ANSI_CYAN: u32 = 0x67e8f9;
pub const ANSI_WHITE: u32 = 0xe4e4e7;

pub const ANSI_BRIGHT_BLACK: u32 = 0x737380;
pub const ANSI_BRIGHT_RED: u32 = 0xfca5a5;
pub const ANSI_BRIGHT_GREEN: u32 = 0x86efac;
pub const ANSI_BRIGHT_YELLOW: u32 = 0xfde68a;
pub const ANSI_BRIGHT_BLUE: u32 = 0x93c5fd;
pub const ANSI_BRIGHT_MAGENTA: u32 = 0xddd6fe;
pub const ANSI_BRIGHT_CYAN: u32 = 0xa5f3fc;
pub const ANSI_BRIGHT_WHITE: u32 = 0xfafafa;

// ── VS Code themes ───────────────────────

/// The close button's hover in VS Code's own title bar, used with a VS Code theme.
pub const VS_CODE_CAPTION_CLOSE_HOVER_BG: u32 = 0xe81123e6;
pub const VS_CODE_CAPTION_CLOSE_HOVER_FG: u32 = 0xffffffff;
/// The minimize and maximize hover in VS Code's title bar, on a light or a dark one.
pub const VS_CODE_CAPTION_HOVER_LIGHT: u32 = 0x0000001a;
pub const VS_CODE_CAPTION_HOVER_DARK: u32 = 0xffffff1a;

/// The `SYNTAX_*` color of each TextMate scope the syntax crate gives a token. The most specific
/// scope wins, as in a VS Code theme.
pub const SYNTAX_SCOPES: &[(&[&str], u32)] = &[
    (
        &[
            "keyword",
            "storage.type",
            "storage.modifier",
            "variable.language",
        ],
        SYNTAX_KEYWORD,
    ),
    (&["string", "punctuation.definition.string"], SYNTAX_STRING),
    (
        &["entity.name.function", "support.function"],
        SYNTAX_FUNCTION,
    ),
    (
        &[
            "entity.name.type",
            "entity.name.class",
            "support.type",
            "support.class",
            "entity.other.inherited-class",
            "storage.type.numeric",
            "storage.type.primitive",
        ],
        SYNTAX_TYPE,
    ),
    (&["constant.numeric"], SYNTAX_NUMBER),
    (
        &["constant", "constant.other.caps", "variable.other.constant"],
        SYNTAX_CONSTANT,
    ),
    (&["constant.language"], SYNTAX_BOOLEAN),
    (
        &["keyword.operator", "punctuation.accessor"],
        SYNTAX_OPERATOR,
    ),
    (
        &["comment", "punctuation.definition.comment"],
        SYNTAX_COMMENT,
    ),
    (&["variable", "support.variable"], SYNTAX_VARIABLE),
    (&["variable.parameter"], SYNTAX_PARAMETER),
    (
        &[
            "variable.other.property",
            "variable.other.object.property",
            "variable.object.property",
            "support.type.property-name",
            "meta.object-literal.key",
        ],
        SYNTAX_PROPERTY,
    ),
    (
        &["entity.name.namespace", "entity.name.type.module"],
        SYNTAX_NAMESPACE,
    ),
    (
        &["punctuation", "meta.brace", "punctuation.definition.tag"],
        SYNTAX_PUNCTUATION,
    ),
    (
        &["entity.name.function.macro", "support.function.macro"],
        SYNTAX_MACRO,
    ),
    (&["constant.character"], SYNTAX_ESCAPE),
    (
        &["meta.attribute", "entity.other.attribute-name"],
        SYNTAX_ATTRIBUTE,
    ),
    (&["entity.name.tag", "support.class.component"], SYNTAX_TAG),
    (&["invalid"], SYNTAX_INVALID),
];

/// A 0xRRGGBB palette color as 0xRRGGBBAA.
const fn opaque(rgb: u32) -> u32 {
    rgb << 8 | 0xff
}

/// The colors of code in the palette.
pub fn syntax_tokens() -> TokenTheme {
    let rules: Vec<(&[&str], Color)> = SYNTAX_SCOPES
        .iter()
        .map(|&(scopes, color)| (scopes, Color(opaque(color))))
        .collect();
    TokenTheme::from_colors(Color(opaque(EDITOR_FG)), Color(opaque(EDITOR_BG)), &rules)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    pub title_bar_bg: u32,
    pub title_bar_fg: u32,
    pub title_bar_inactive_bg: u32,
    pub title_bar_inactive_fg: u32,
    pub title_bar_border: u32,
    /// The hover of the minimize and maximize buttons: lighter or darker than the title bar.
    pub caption_hover_bg: u32,
    pub caption_close_hover_bg: u32,
    pub caption_close_hover_fg: u32,
    /// The activity bar. A border of 0 is none.
    pub activity_bar_bg: u32,
    pub activity_bar_border: u32,
    /// Its icons; the active one and the one under the mouse, the line beside the active one,
    /// and the active one's background (0 for none).
    pub activity_bar_fg: u32,
    pub activity_item_active_fg: u32,
    pub activity_item_active_border: u32,
    pub activity_item_active_bg: u32,
    /// A sash under the mouse.
    pub sash_hover: u32,
    /// The margins of the centered layout, and the lines beside the editors.
    pub editor_pane_bg: u32,
    pub editor_group_border: u32,
    pub side_bar_bg: u32,
    pub side_bar_border: u32,
    pub panel_bg: u32,
    pub panel_border: u32,
    /// The status bar without a folder open, which is always so for now.
    pub status_bar_bg: u32,
    pub status_bar_border: u32,
    pub status_bar_fg: u32,
    /// An item under the mouse, and one that tells of an error.
    pub status_item_hover_bg: u32,
    pub status_item_hover_fg: u32,
    pub status_item_error_bg: u32,
    pub status_item_error_fg: u32,
    /// The text of the side bar, its title, and the header of its sections.
    pub side_bar_fg: u32,
    pub side_bar_title_fg: u32,
    pub side_bar_section_bg: u32,
    pub side_bar_section_fg: u32,
    pub side_bar_section_border: u32,
    /// Items with errors, such as the tab of a file another program deleted. 0 keeps the item's
    /// own color.
    pub list_error_fg: u32,
    /// The find box of a list when nothing is found.
    pub list_filter_no_match: u32,
    /// The folder dragged rows would go into, and what is shown in it.
    pub list_drop_bg: u32,
    /// The outline of the row with the keyboard, while the list has it.
    pub list_focus_outline: u32,
    /// Context menus: the box, the item under the mouse or keyboard, separators and the border.
    pub menu_bg: u32,
    pub menu_fg: u32,
    pub menu_selection_bg: u32,
    pub menu_selection_fg: u32,
    pub menu_selection_border: u32,
    pub menu_separator: u32,
    pub menu_border: u32,
    /// A button, such as the explorer's Open Folder.
    pub button_bg: u32,
    pub button_fg: u32,
    pub button_hover_bg: u32,
    /// The rows of lists and trees: under the mouse, selected while the list has the keyboard,
    /// and selected while it has not. A foreground of 0 keeps the list's own.
    pub list_hover_bg: u32,
    pub list_active_selection_bg: u32,
    pub list_active_selection_fg: u32,
    pub list_inactive_selection_bg: u32,
    pub list_inactive_selection_fg: u32,
    /// The tab bar of the editor and the active tab. A border of 0 is none.
    pub tabs_bg: u32,
    pub tabs_border: u32,
    pub tab_active_bg: u32,
    pub tab_active_fg: u32,
    pub tab_inactive_bg: u32,
    pub tab_inactive_fg: u32,
    /// 0 when hovering changes nothing.
    pub tab_hover_bg: u32,
    /// Over an unsaved tab, with `workbench.editor.highlightModifiedTabs`.
    pub tab_active_modified_border: u32,
    /// The line where a dragged tab would go.
    pub tab_drag_and_drop_border: u32,
    /// A count, such as the unsaved files of the Open Editors view.
    pub badge_bg: u32,
    pub badge_fg: u32,
    /// Over an editor where something dragged would go.
    pub editor_drop_bg: u32,
    pub tab_inactive_modified_border: u32,
    pub tab_border: u32,
    pub tab_active_border: u32,
    pub tab_active_border_top: u32,

    pub editor_bg: u32,
    pub editor_fg: u32,
    pub cursor: u32,
    pub selection: u32,
    pub selection_inactive: u32,
    pub current_line: u32,
    /// Drawn around the current line when the theme has no background for it, or asks for it.
    pub current_line_border: u32,
    pub line_number: u32,
    pub line_number_active: u32,
    pub find_match: u32,
    pub find_match_border: u32,
    pub find_match_highlight: u32,
    /// `searchEditor.findMatchBackground`: the matches in a Search editor.
    pub search_editor_find_match: u32,
    /// What find searches in, with "Find in Selection".
    pub find_range: u32,
    /// The line of the current match, while the find widget moves to it.
    pub range_highlight: u32,
    pub scrollbar_slider: u32,
    pub scrollbar_slider_hover: u32,
    pub scrollbar_slider_active: u32,
    pub indent_guide: u32,
    pub indent_guide_active: u32,
    /// Behind the first line of a folded range.
    pub fold_background: u32,
    /// The "⋯" after it.
    pub fold_placeholder: u32,
    /// The chevrons in the gutter.
    pub folding_control: u32,
    /// The colors of bracket pairs by level, `editorBracketHighlight.foreground1` to `6`; the
    /// transparent ones are skipped.
    pub brackets: [u32; 6],
    pub bracket_unexpected: u32,
    /// The box around a bracket and its match.
    pub bracket_match: u32,
    pub bracket_match_border: u32,
    /// The guides of bracket pairs by level, and of the active pair: `editorBracketPairGuide.*`, or
    /// else the color of the brackets, at 30 % for the inactive guides. Transparent when neither
    /// is set.
    pub bracket_guides: [u32; 6],
    pub bracket_guides_active: [u32; 6],
    /// The lines that stick at the top: behind them, behind their numbers, behind the one under
    /// the mouse, the line below them and the shadow below that. A border of 0 is none.
    pub sticky_bg: u32,
    pub sticky_gutter_bg: u32,
    pub sticky_hover: u32,
    pub sticky_border: u32,
    pub sticky_shadow: u32,

    /// The quick pick: its box, the active row, the text that matches, descriptions, the labels
    /// and lines of groups, and the shadow and border of widgets.
    pub quick_input_bg: u32,
    pub quick_input_fg: u32,
    pub quick_input_focus_bg: u32,
    pub quick_input_focus_fg: u32,
    pub list_highlight_fg: u32,
    pub list_focus_highlight_fg: u32,
    pub description_fg: u32,
    pub picker_group_fg: u32,
    pub picker_group_border: u32,
    /// The bar that moves while results are still coming.
    /// The keys of a command in the list: the box, its text, its border and its lower border.
    pub keybinding_label_bg: u32,
    pub keybinding_label_fg: u32,
    pub keybinding_label_border: u32,
    pub keybinding_label_bottom_border: u32,
    pub progress_bar_bg: u32,
    /// `search.resultsInfoForeground`: the Search view's line of results.
    pub search_results_info_fg: u32,
    /// `textLink.foreground`.
    pub text_link_fg: u32,
    /// The Markdown preview: a link under the mouse, inline code, quotes, code blocks, the lines
    /// of headings and tables, the line under a table's head, the bar at the block of the cursor
    /// and at the one under the mouse, the check of a copied code block, and the text of an error.
    pub text_link_active_fg: u32,
    pub text_preformat_fg: u32,
    pub text_preformat_bg: u32,
    pub text_quote_bg: u32,
    pub text_quote_border: u32,
    pub text_code_bg: u32,
    pub markdown_line: u32,
    pub markdown_line_strong: u32,
    pub markdown_active_block: u32,
    pub markdown_hover_block: u32,
    /// Every other square of the checkerboard behind an image.
    pub image_checker: u32,
    pub icon_passed: u32,
    pub editor_error_fg: u32,
    /// Buttons after the first, as in a notification; the border of every button (0 for none).
    pub button_border: u32,
    pub button_secondary_bg: u32,
    pub button_secondary_fg: u32,
    pub button_secondary_hover_bg: u32,
    pub button_secondary_border: u32,
    /// Notifications: their box and text, the line between them in the center, the border of a
    /// toast and of the center (0 for none), the center's header (a foreground of 0 keeps the
    /// box's), links, and the icons of each severity.
    pub notifications_bg: u32,
    pub notifications_fg: u32,
    pub notifications_border: u32,
    pub notification_toast_border: u32,
    pub notification_center_border: u32,
    pub notification_center_header_bg: u32,
    pub notification_center_header_fg: u32,
    pub notification_link_fg: u32,
    pub notifications_error_icon: u32,
    pub notifications_warning_icon: u32,
    pub notifications_info_icon: u32,
    /// `diffEditor.removedTextBackground` and `insertedTextBackground`: a match struck through
    /// and its replacement, in the Search view.
    pub diff_removed_text_bg: u32,
    pub diff_inserted_text_bg: u32,
    pub widget_shadow: u32,
    pub widget_border_outer: u32,
    /// The find widget.
    pub widget_bg: u32,
    pub widget_fg: u32,
    pub widget_border: u32,
    pub input_bg: u32,
    pub input_fg: u32,
    pub input_border: u32,
    pub input_placeholder: u32,
    pub input_cursor: u32,
    pub input_error_border: u32,
    /// What an input says of its text: an error, and a warning.
    pub input_error_bg: u32,
    pub input_warning_bg: u32,
    pub input_warning_border: u32,
    pub focus_border: u32,
    pub error_fg: u32,
    pub icon: u32,
    pub icon_disabled: u32,
    pub toolbar_hover: u32,
    pub option_active_bg: u32,
    pub option_active_fg: u32,
    pub option_active_border: u32,
    pub option_hover: u32,
}

impl Colors {
    /// XSCode's own colors, from the palette above.
    pub fn palette() -> Colors {
        Colors {
            title_bar_bg: opaque(TITLE_BAR_BG),
            title_bar_fg: opaque(TITLE_BAR_FG),
            title_bar_inactive_bg: opaque(TITLE_BAR_INACTIVE_BG),
            title_bar_inactive_fg: opaque(TITLE_BAR_INACTIVE_FG),
            title_bar_border: opaque(BORDER),
            caption_hover_bg: CAPTION_HOVER_BG,
            caption_close_hover_bg: opaque(CAPTION_CLOSE_HOVER_BG),
            caption_close_hover_fg: opaque(CAPTION_CLOSE_HOVER_FG),
            activity_bar_bg: opaque(ACTIVITY_BAR_BG),
            activity_bar_border: opaque(BORDER),
            activity_bar_fg: opaque(ICON_MUTED),
            activity_item_active_fg: opaque(ICON_ACTIVE),
            activity_item_active_border: opaque(ICON_ACTIVE),
            activity_item_active_bg: 0,
            sash_hover: opaque(BORDER_FOCUS),
            editor_pane_bg: opaque(EDITOR_BG),
            editor_group_border: opaque(BORDER_DEFAULT),
            side_bar_bg: opaque(SIDE_BAR_BG),
            side_bar_border: opaque(BORDER),
            panel_bg: opaque(PANEL_BG),
            panel_border: opaque(BORDER),
            status_bar_bg: opaque(STATUS_BAR_BG),
            status_bar_border: opaque(BORDER),
            status_bar_fg: opaque(TEXT_SECONDARY),
            status_item_hover_bg: opaque(SURFACE_HOVER),
            status_item_hover_fg: opaque(TEXT_PRIMARY),
            status_item_error_bg: opaque(ERROR_BG),
            status_item_error_fg: opaque(ERROR),
            side_bar_fg: opaque(TEXT_SECONDARY),
            side_bar_title_fg: opaque(TEXT_MUTED),
            side_bar_section_bg: 0,
            side_bar_section_fg: opaque(TEXT_SECONDARY),
            side_bar_section_border: 0,
            list_error_fg: opaque(ERROR),
            list_focus_outline: opaque(INPUT_FOCUS_BORDER),
            list_drop_bg: opaque(SURFACE_SELECTED),
            list_filter_no_match: opaque(ERROR),
            menu_bg: opaque(POPOVER_BG),
            menu_fg: opaque(TEXT_PRIMARY),
            menu_selection_bg: opaque(SURFACE_SELECTED),
            menu_selection_fg: opaque(TEXT_HEADING),
            menu_selection_border: 0,
            menu_separator: opaque(BORDER_DEFAULT),
            menu_border: opaque(BORDER_DEFAULT),
            button_bg: opaque(BUTTON_PRIMARY_BG),
            button_fg: opaque(BUTTON_PRIMARY_FG),
            button_hover_bg: opaque(BUTTON_PRIMARY_HOVER),
            list_hover_bg: opaque(SURFACE_HOVER),
            list_active_selection_bg: opaque(SURFACE_SELECTED),
            list_active_selection_fg: opaque(TEXT_PRIMARY),
            list_inactive_selection_bg: opaque(SURFACE_ELEVATED),
            list_inactive_selection_fg: 0,
            tabs_bg: opaque(TAB_INACTIVE_BG),
            tabs_border: opaque(BORDER),
            tab_active_bg: opaque(TAB_ACTIVE_BG),
            tab_active_fg: opaque(TAB_ACTIVE_FG),
            tab_inactive_bg: opaque(TAB_INACTIVE_BG),
            tab_inactive_fg: opaque(TAB_INACTIVE_FG),
            tab_hover_bg: opaque(TAB_HOVER_BG),
            tab_active_modified_border: opaque(TAB_ACTIVE_BORDER),
            tab_drag_and_drop_border: opaque(TAB_ACTIVE_FG),
            badge_bg: opaque(SURFACE_PRESSED),
            badge_fg: opaque(TEXT_PRIMARY),
            editor_drop_bg: (SURFACE_SELECTED << 8) | 0x80,
            tab_inactive_modified_border: (TAB_ACTIVE_BORDER << 8) | 0x80,
            tab_border: opaque(BORDER),
            tab_active_border: 0,
            tab_active_border_top: opaque(TAB_ACTIVE_BORDER),
            editor_bg: opaque(EDITOR_BG),
            editor_fg: opaque(EDITOR_FG),
            cursor: opaque(EDITOR_CURSOR),
            selection: EDITOR_SELECTION,
            selection_inactive: EDITOR_SELECTION_INACTIVE,
            current_line: EDITOR_CURRENT_LINE,
            current_line_border: 0,
            line_number: opaque(EDITOR_LINE_NUMBER),
            line_number_active: opaque(EDITOR_LINE_NUMBER_ACTIVE),
            find_match: EDITOR_SEARCH_MATCH_ACTIVE,
            find_match_border: 0,
            find_match_highlight: EDITOR_SEARCH_MATCH,
            search_editor_find_match: EDITOR_SEARCH_MATCH,
            find_range: EDITOR_SELECTION_INACTIVE,
            range_highlight: EDITOR_CURRENT_LINE,
            scrollbar_slider: SCROLLBAR_THUMB,
            scrollbar_slider_hover: SCROLLBAR_HOVER,
            scrollbar_slider_active: SCROLLBAR_ACTIVE,
            indent_guide: opaque(EDITOR_INDENT_GUIDE),
            indent_guide_active: opaque(EDITOR_INDENT_GUIDE_ACTIVE),
            fold_background: EDITOR_FOLD_BACKGROUND,
            fold_placeholder: opaque(EDITOR_FOLD_PLACEHOLDER),
            folding_control: opaque(EDITOR_FOLDING_CONTROL),
            brackets: palette_brackets(),
            bracket_unexpected: EDITOR_BRACKET_UNEXPECTED,
            bracket_match: EDITOR_BRACKET_MATCH,
            bracket_match_border: opaque(EDITOR_BRACKET_MATCH_BORDER),
            bracket_guides: guides(palette_brackets(), [0; 6], 0.3),
            bracket_guides_active: guides(palette_brackets(), [0; 6], 1.0),
            sticky_bg: opaque(EDITOR_STICKY_BACKGROUND),
            sticky_gutter_bg: opaque(EDITOR_STICKY_GUTTER_BACKGROUND),
            sticky_hover: opaque(EDITOR_STICKY_HOVER),
            sticky_border: 0,
            sticky_shadow: opaque(EDITOR_STICKY_SHADOW),
            widget_bg: opaque(POPOVER_BG),
            widget_fg: opaque(TEXT_PRIMARY),
            widget_border: opaque(BORDER_DEFAULT),
            input_bg: opaque(INPUT_BG),
            input_fg: opaque(INPUT_FG),
            input_border: opaque(INPUT_BORDER),
            input_placeholder: opaque(INPUT_PLACEHOLDER),
            input_cursor: opaque(EDITOR_CURSOR),
            input_error_border: opaque(ERROR),
            input_error_bg: opaque(ERROR_BG),
            input_warning_bg: opaque(WARNING_BG),
            input_warning_border: opaque(WARNING_BORDER),
            focus_border: opaque(INPUT_FOCUS_BORDER),
            error_fg: opaque(ERROR),
            icon: opaque(ICON_DEFAULT),
            icon_disabled: opaque(ICON_DISABLED),
            toolbar_hover: BUTTON_GHOST_HOVER,
            quick_input_bg: opaque(POPOVER_BG),
            quick_input_fg: opaque(TEXT_PRIMARY),
            quick_input_focus_bg: opaque(SURFACE_SELECTED),
            quick_input_focus_fg: opaque(TEXT_HEADING),
            list_highlight_fg: opaque(INFO),
            list_focus_highlight_fg: opaque(INFO),
            description_fg: opaque(TEXT_MUTED),
            picker_group_fg: opaque(TEXT_LINK),
            picker_group_border: opaque(BORDER_DEFAULT),
            keybinding_label_bg: BUTTON_GHOST_PRESSED,
            keybinding_label_fg: opaque(TEXT_SECONDARY),
            keybinding_label_border: opaque(BORDER_STRONG),
            keybinding_label_bottom_border: opaque(BORDER_HOVER),
            progress_bar_bg: opaque(BORDER_ACTIVE),
            search_results_info_fg: opaque(TEXT_MUTED),
            text_link_fg: opaque(TEXT_LINK),
            text_link_active_fg: opaque(TEXT_LINK),
            text_preformat_fg: opaque(SYNTAX_NUMBER),
            text_preformat_bg: BUTTON_GHOST_PRESSED,
            text_quote_bg: opaque(SURFACE_ELEVATED),
            text_quote_border: opaque(BORDER_STRONG),
            text_code_bg: opaque(SURFACE_ELEVATED),
            markdown_line: opaque(BORDER_DEFAULT),
            markdown_line_strong: opaque(BORDER_HOVER),
            markdown_active_block: opaque(BORDER_STRONG),
            markdown_hover_block: opaque(BORDER_HOVER),
            image_checker: opaque(SURFACE_ELEVATED),
            icon_passed: opaque(SUCCESS),
            editor_error_fg: opaque(ERROR),
            button_border: 0,
            button_secondary_bg: opaque(BUTTON_SECONDARY_BG),
            button_secondary_fg: opaque(BUTTON_SECONDARY_FG),
            button_secondary_hover_bg: opaque(BUTTON_SECONDARY_HOVER),
            button_secondary_border: opaque(BUTTON_SECONDARY_BORDER),
            notifications_bg: opaque(POPOVER_BG),
            notifications_fg: opaque(TEXT_PRIMARY),
            notifications_border: opaque(BORDER_DEFAULT),
            notification_toast_border: opaque(BORDER_DEFAULT),
            notification_center_border: opaque(BORDER_DEFAULT),
            notification_center_header_bg: opaque(SURFACE_HOVER),
            notification_center_header_fg: 0,
            notification_link_fg: opaque(TEXT_LINK),
            notifications_error_icon: opaque(ERROR),
            notifications_warning_icon: opaque(WARNING),
            notifications_info_icon: opaque(INFO),
            diff_removed_text_bg: DIFF_DELETED_INLINE,
            diff_inserted_text_bg: DIFF_ADDED_INLINE,
            widget_shadow: MODAL_OVERLAY,
            widget_border_outer: opaque(BORDER_DEFAULT),
            option_active_bg: opaque(SURFACE_SELECTED),
            option_active_fg: opaque(ICON_ACTIVE),
            option_active_border: opaque(BORDER_FOCUS),
            option_hover: BUTTON_GHOST_HOVER,
        }
    }

    /// The colors of a VS Code theme, by VS Code's color ids.
    pub fn new(theme: &ColorTheme) -> Colors {
        let color = |id: &str| theme.color(id).map_or(0, |color| color.0);
        let six = |prefix: &str| std::array::from_fn(|i| color(&format!("{prefix}{}", i + 1)));
        let title_bar_bg = color("titleBar.activeBackground");
        let current_line = color("editor.lineHighlightBackground");
        // `currentLineHighlight.ts`: the border shows without a background, or when the theme
        // sets it.
        let current_line_border =
            if current_line & 0xff == 0 || theme.defines("editor.lineHighlightBorder") {
                color("editor.lineHighlightBorder")
            } else {
                0
            };
        // `markdown.css` has these itself, by the kind of theme; without a rule for it, high
        // contrast draws the lines in the color of the text.
        let foreground = color("editor.foreground");
        let [
            markdown_line,
            markdown_line_strong,
            markdown_active_block,
            markdown_hover_block,
        ] = match theme.kind {
            ThemeKind::Dark => [0xffffff2e, 0xffffffb0, 0xffffff66, 0xffffff99],
            ThemeKind::Light => [0x0000002e, 0x000000b0, 0x00000026, 0x00000066],
            _ => [foreground, foreground, 0xffa000b3, 0xffa000ff],
        };
        // `imagePreview.css`: rgb(230) for light themes, rgb(20) for the others.
        let image_checker = match theme.kind {
            ThemeKind::Light | ThemeKind::HighContrastLight => 0xe6e6e6ff,
            _ => 0x141414ff,
        };
        Colors {
            title_bar_bg,
            title_bar_fg: color("titleBar.activeForeground"),
            title_bar_inactive_bg: color("titleBar.inactiveBackground"),
            // High contrast dark leaves it unset: VS Code's title then has the workbench's color.
            title_bar_inactive_fg: theme
                .color("titleBar.inactiveForeground")
                .or_else(|| theme.color("foreground"))
                .map_or(0, |color| color.0),
            title_bar_border: color("titleBar.border"),
            caption_hover_bg: if is_light(title_bar_bg) {
                VS_CODE_CAPTION_HOVER_LIGHT
            } else {
                VS_CODE_CAPTION_HOVER_DARK
            },
            caption_close_hover_bg: VS_CODE_CAPTION_CLOSE_HOVER_BG,
            caption_close_hover_fg: VS_CODE_CAPTION_CLOSE_HOVER_FG,
            activity_bar_bg: color("activityBar.background"),
            activity_bar_border: color("activityBar.border"),
            activity_bar_fg: color("activityBar.inactiveForeground"),
            activity_item_active_fg: color("activityBar.foreground"),
            activity_item_active_border: color("activityBar.activeBorder"),
            activity_item_active_bg: color("activityBar.activeBackground"),
            sash_hover: color("sash.hoverBorder"),
            editor_pane_bg: color("editorPane.background"),
            editor_group_border: color("editorGroup.border"),
            side_bar_bg: color("sideBar.background"),
            side_bar_border: color("sideBar.border"),
            panel_bg: color("panel.background"),
            panel_border: color("panel.border"),
            status_bar_bg: color("statusBar.noFolderBackground"),
            status_bar_border: color("statusBar.noFolderBorder"),
            status_bar_fg: color("statusBar.noFolderForeground"),
            status_item_hover_bg: color("statusBarItem.hoverBackground"),
            status_item_hover_fg: color("statusBarItem.hoverForeground"),
            status_item_error_bg: color("statusBarItem.errorBackground"),
            status_item_error_fg: color("statusBarItem.errorForeground"),
            // Unset, the side bar has the workbench's text color.
            side_bar_fg: theme
                .color("sideBar.foreground")
                .or_else(|| theme.color("foreground"))
                .map_or(0, |color| color.0),
            side_bar_title_fg: theme
                .color("sideBarTitle.foreground")
                .or_else(|| theme.color("foreground"))
                .map_or(0, |color| color.0),
            side_bar_section_bg: color("sideBarSectionHeader.background"),
            side_bar_section_fg: theme
                .color("sideBarSectionHeader.foreground")
                .or_else(|| theme.color("foreground"))
                .map_or(0, |color| color.0),
            side_bar_section_border: color("sideBarSectionHeader.border"),
            list_error_fg: color("list.errorForeground"),
            list_drop_bg: color("list.dropBackground"),
            list_filter_no_match: color("listFilterWidget.noMatchesOutline"),
            menu_bg: color("menu.background"),
            menu_fg: color("menu.foreground"),
            menu_selection_bg: color("menu.selectionBackground"),
            menu_selection_fg: color("menu.selectionForeground"),
            menu_selection_border: color("menu.selectionBorder"),
            menu_separator: color("menu.separatorBackground"),
            menu_border: color("menu.border"),
            list_focus_outline: color("list.focusOutline"),
            button_bg: color("button.background"),
            button_fg: color("button.foreground"),
            button_hover_bg: color("button.hoverBackground"),
            list_hover_bg: color("list.hoverBackground"),
            list_active_selection_bg: color("list.activeSelectionBackground"),
            list_active_selection_fg: color("list.activeSelectionForeground"),
            list_inactive_selection_bg: color("list.inactiveSelectionBackground"),
            list_inactive_selection_fg: color("list.inactiveSelectionForeground"),
            tabs_bg: color("editorGroupHeader.tabsBackground"),
            tabs_border: color("editorGroupHeader.tabsBorder"),
            tab_active_bg: color("tab.activeBackground"),
            tab_active_fg: color("tab.activeForeground"),
            tab_inactive_bg: color("tab.inactiveBackground"),
            tab_inactive_fg: color("tab.inactiveForeground"),
            tab_hover_bg: color("tab.hoverBackground"),
            tab_active_modified_border: color("tab.activeModifiedBorder"),
            tab_drag_and_drop_border: color("tab.dragAndDropBorder"),
            badge_bg: color("badge.background"),
            badge_fg: color("badge.foreground"),
            editor_drop_bg: color("editorGroup.dropBackground"),
            tab_inactive_modified_border: color("tab.inactiveModifiedBorder"),
            tab_border: color("tab.border"),
            tab_active_border: color("tab.activeBorder"),
            tab_active_border_top: color("tab.activeBorderTop"),
            editor_bg: color("editor.background"),
            editor_fg: color("editor.foreground"),
            cursor: color("editorCursor.foreground"),
            selection: color("editor.selectionBackground"),
            selection_inactive: color("editor.inactiveSelectionBackground"),
            current_line,
            current_line_border,
            line_number: color("editorLineNumber.foreground"),
            line_number_active: color("editorLineNumber.activeForeground"),
            find_match: color("editor.findMatchBackground"),
            find_match_border: color("editor.findMatchBorder"),
            find_match_highlight: color("editor.findMatchHighlightBackground"),
            search_editor_find_match: color("searchEditor.findMatchBackground"),
            find_range: color("editor.findRangeHighlightBackground"),
            range_highlight: color("editor.rangeHighlightBackground"),
            scrollbar_slider: color("scrollbarSlider.background"),
            scrollbar_slider_hover: color("scrollbarSlider.hoverBackground"),
            scrollbar_slider_active: color("scrollbarSlider.activeBackground"),
            indent_guide: color("editorIndentGuide.background1"),
            indent_guide_active: color("editorIndentGuide.activeBackground1"),
            fold_background: color("editor.foldBackground"),
            fold_placeholder: color("editor.foldPlaceholderForeground"),
            folding_control: color("editorGutter.foldingControlForeground"),
            brackets: six("editorBracketHighlight.foreground"),
            bracket_unexpected: color("editorBracketHighlight.unexpectedBracket.foreground"),
            bracket_match: color("editorBracketMatch.background"),
            bracket_match_border: color("editorBracketMatch.border"),
            bracket_guides: guides(
                six("editorBracketHighlight.foreground"),
                six("editorBracketPairGuide.background"),
                0.3,
            ),
            bracket_guides_active: guides(
                six("editorBracketHighlight.foreground"),
                six("editorBracketPairGuide.activeBackground"),
                1.0,
            ),
            sticky_bg: color("editorStickyScroll.background"),
            sticky_gutter_bg: color("editorStickyScrollGutter.background"),
            sticky_hover: color("editorStickyScrollHover.background"),
            sticky_border: color("editorStickyScroll.border"),
            sticky_shadow: color("editorStickyScroll.shadow"),
            widget_bg: color("editorWidget.background"),
            widget_fg: color("editorWidget.foreground"),
            widget_border: color("editorWidget.border"),
            input_bg: color("input.background"),
            input_fg: color("input.foreground"),
            input_border: color("input.border"),
            input_placeholder: color("input.placeholderForeground"),
            // An input's caret has the color of its text in VS Code.
            input_cursor: color("input.foreground"),
            input_error_border: color("inputValidation.errorBorder"),
            input_error_bg: color("inputValidation.errorBackground"),
            input_warning_bg: color("inputValidation.warningBackground"),
            input_warning_border: color("inputValidation.warningBorder"),
            focus_border: color("focusBorder"),
            error_fg: color("errorForeground"),
            icon: color("icon.foreground"),
            // A disabled action is drawn at 40 %, as in VS Code's action bar.
            icon_disabled: theme
                .color("icon.foreground")
                .map_or(0, |color| color.transparent(0.4).0),
            toolbar_hover: color("toolbar.hoverBackground"),
            quick_input_bg: color("quickInput.background"),
            quick_input_fg: color("quickInput.foreground"),
            quick_input_focus_bg: color("quickInputList.focusBackground"),
            quick_input_focus_fg: color("quickInputList.focusForeground"),
            list_highlight_fg: color("list.highlightForeground"),
            list_focus_highlight_fg: color("list.focusHighlightForeground"),
            description_fg: color("descriptionForeground"),
            picker_group_fg: color("pickerGroup.foreground"),
            picker_group_border: color("pickerGroup.border"),
            keybinding_label_bg: color("keybindingLabel.background"),
            keybinding_label_fg: color("keybindingLabel.foreground"),
            keybinding_label_border: color("keybindingLabel.border"),
            keybinding_label_bottom_border: color("keybindingLabel.bottomBorder"),
            progress_bar_bg: color("progressBar.background"),
            search_results_info_fg: color("search.resultsInfoForeground"),
            text_link_fg: color("textLink.foreground"),
            text_link_active_fg: color("textLink.activeForeground"),
            text_preformat_fg: color("textPreformat.foreground"),
            text_preformat_bg: color("textPreformat.background"),
            text_quote_bg: color("textBlockQuote.background"),
            text_quote_border: color("textBlockQuote.border"),
            text_code_bg: color("textCodeBlock.background"),
            markdown_line,
            markdown_line_strong,
            markdown_active_block,
            markdown_hover_block,
            image_checker,
            icon_passed: color("testing.iconPassed"),
            editor_error_fg: color("editorError.foreground"),
            button_border: color("button.border"),
            button_secondary_bg: color("button.secondaryBackground"),
            button_secondary_fg: color("button.secondaryForeground"),
            button_secondary_hover_bg: color("button.secondaryHoverBackground"),
            button_secondary_border: color("button.secondaryBorder"),
            notifications_bg: color("notifications.background"),
            notifications_fg: color("notifications.foreground"),
            notifications_border: color("notifications.border"),
            notification_toast_border: color("notificationToast.border"),
            notification_center_border: color("notificationCenter.border"),
            notification_center_header_bg: color("notificationCenterHeader.background"),
            notification_center_header_fg: color("notificationCenterHeader.foreground"),
            notification_link_fg: color("notificationLink.foreground"),
            notifications_error_icon: color("notificationsErrorIcon.foreground"),
            notifications_warning_icon: color("notificationsWarningIcon.foreground"),
            notifications_info_icon: color("notificationsInfoIcon.foreground"),
            diff_removed_text_bg: color("diffEditor.removedTextBackground"),
            diff_inserted_text_bg: color("diffEditor.insertedTextBackground"),
            widget_shadow: color("widget.shadow"),
            widget_border_outer: color("widget.border"),
            option_active_bg: color("inputOption.activeBackground"),
            option_active_fg: color("inputOption.activeForeground"),
            option_active_border: color("inputOption.activeBorder"),
            option_hover: color("inputOption.hoverBackground"),
        }
    }
}

impl Colors {
    /// The color of brackets at `level`: the colors that are not transparent, in turn, as VS
    /// Code's `colorizedBracketPairsDecorationProvider.ts` has them.
    pub fn bracket(&self, level: usize) -> Option<u32> {
        let colors: Vec<u32> = self.brackets.into_iter().filter(|&c| visible(c)).collect();
        cycle(&colors, level)
    }

    /// The color of a bracket pair guide at `level`: of the levels whose inactive and active
    /// colors are both set, in turn, as `indentGuides.ts` has them.
    pub fn bracket_guide(&self, level: usize, active: bool) -> Option<u32> {
        let colors: Vec<(u32, u32)> = self
            .bracket_guides
            .into_iter()
            .zip(self.bracket_guides_active)
            .filter(|&(inactive, active)| visible(inactive) && visible(active))
            .collect();
        cycle(&colors, level).map(|(inactive, on)| if active { on } else { inactive })
    }
}

/// VS Code makes 30 classes, one per level, each with one of the colors in turn.
fn cycle<T: Copy>(colors: &[T], level: usize) -> Option<T> {
    (!colors.is_empty()).then(|| colors[level % 30 % colors.len()])
}

fn visible(color: u32) -> bool {
    color & 0xff != 0
}

/// The palette's bracket colors, the rest transparent.
fn palette_brackets() -> [u32; 6] {
    let mut colors = [0; 6];
    for (color, rgb) in colors.iter_mut().zip(EDITOR_BRACKETS) {
        *color = opaque(rgb);
    }
    colors
}

/// The guide colors: each guide's own, or else the bracket color at `alpha`.
fn guides(brackets: [u32; 6], own: [u32; 6], alpha: f32) -> [u32; 6] {
    std::array::from_fn(|i| {
        let color = if visible(own[i]) {
            own[i]
        } else {
            Color(brackets[i]).transparent(alpha).0
        };
        if visible(color) { color } else { 0 }
    })
}

/// `Color.isLighter`: VS Code's title bar picks its hover by it.
fn is_light(color: u32) -> bool {
    let [r, g, b, _] = color.to_be_bytes().map(u32::from);
    (r * 299 + g * 587 + b * 114) / 1000 >= 128
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_has_the_palettes_syntax_colors() {
        let tokens = syntax_tokens();
        let color = |scope: &str| {
            let scope = format!("{scope}.rust");
            tokens.style(&["source.rust", &scope]).foreground.0
        };
        let cases = [
            ("keyword.control", SYNTAX_KEYWORD),
            ("storage.type", SYNTAX_KEYWORD),
            ("keyword.other.fn", SYNTAX_KEYWORD),
            ("storage.type.numeric", SYNTAX_TYPE),
            ("entity.name.type", SYNTAX_TYPE),
            ("string.quoted.double", SYNTAX_STRING),
            ("constant.character.escape", SYNTAX_ESCAPE),
            ("constant.numeric.decimal", SYNTAX_NUMBER),
            ("constant.language.bool", SYNTAX_BOOLEAN),
            ("constant.other.caps", SYNTAX_CONSTANT),
            ("keyword.operator.math", SYNTAX_OPERATOR),
            ("comment.line.double-slash", SYNTAX_COMMENT),
            ("variable.other", SYNTAX_VARIABLE),
            ("variable.parameter", SYNTAX_PARAMETER),
            ("entity.name.function", SYNTAX_FUNCTION),
            ("entity.name.function.macro", SYNTAX_MACRO),
            ("entity.name.namespace", SYNTAX_NAMESPACE),
            ("punctuation.semi", SYNTAX_PUNCTUATION),
            ("meta.attribute", SYNTAX_ATTRIBUTE),
            ("support.type.property-name", SYNTAX_PROPERTY),
            ("entity.name.tag", SYNTAX_TAG),
            ("invalid.illegal", SYNTAX_INVALID),
        ];
        for (scope, expected) in cases {
            assert_eq!(color(scope), opaque(expected), "{scope}");
        }
        // Text without a scope.
        assert_eq!(
            tokens.style(&["source.rust"]).foreground.0,
            opaque(EDITOR_FG)
        );
    }

    #[test]
    fn the_palette_is_drawn_in_its_own_colors() {
        let colors = Colors::palette();
        assert_eq!(colors.editor_bg, opaque(EDITOR_BG));
        assert_eq!(colors.selection, EDITOR_SELECTION);
        assert_eq!(
            colors.caption_close_hover_bg,
            opaque(CAPTION_CLOSE_HOVER_BG)
        );
    }

    #[test]
    fn an_unset_inactive_title_is_drawn_in_the_workbench_foreground() {
        // Dark High Contrast leaves `titleBar.inactiveForeground` unset, and VS Code's title then
        // has the color of the workbench text.
        let theme = theme::find(&theme::built_in_themes(), "Default High Contrast")
            .unwrap()
            .load()
            .unwrap();
        assert!(theme.color("titleBar.inactiveForeground").is_none());
        let colors = Colors::new(&theme);
        assert_eq!(
            colors.title_bar_inactive_fg,
            theme.color("foreground").unwrap().0
        );
    }

    #[test]
    fn brackets_cycle_through_the_colors_that_are_set() {
        // Dark Modern sets no bracket colors: VS Code's gold, orchid and blue, then again.
        let theme = theme::find(&theme::built_in_themes(), "Dark Modern")
            .unwrap()
            .load()
            .unwrap();
        let colors = Colors::new(&theme);
        let levels: Vec<Option<u32>> = (0..4).map(|level| colors.bracket(level)).collect();
        let (gold, orchid, blue) = (0xffd700ff, 0xda70d6ff, 0x179fffff);
        assert_eq!(levels, [Some(gold), Some(orchid), Some(blue), Some(gold)]);
        assert_eq!(colors.bracket_unexpected, 0xff1212cc);
        assert_eq!(
            (colors.bracket_match, colors.bracket_match_border),
            (0x0064001a, 0x888888ff)
        );
        // The guides: the bracket colors, at 30 % when the pair is not the active one.
        assert_eq!(colors.bracket_guide(1, false), Some(0xda70d64d));
        assert_eq!(colors.bracket_guide(4, true), Some(orchid));
        // The palette's own.
        let palette = Colors::palette();
        assert_eq!(palette.bracket(2), Some(opaque(SYNTAX_FUNCTION)));
        assert_eq!(palette.bracket_guide(0, true), Some(opaque(SYNTAX_TYPE)));
    }

    #[test]
    fn no_bracket_colors_when_all_are_transparent() {
        let mut colors = Colors::palette();
        colors.brackets = [0xffd70000; 6];
        assert_eq!(colors.bracket(0), None);
        colors.bracket_guides = [0; 6];
        assert_eq!(colors.bracket_guide(0, true), None);
    }
}
