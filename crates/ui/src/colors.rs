//! XSCode's dark theme. Fixed until color themes load in P15.
//!
//! Values are 0xRRGGBB for `gpui::rgb`, or 0xRRGGBBAA for `gpui::rgba`.
// The whole palette is here from the start; later phases use the rest.
#![allow(dead_code)]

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

// ── Syntax highlighting ──────────────────

pub const SYNTAX_KEYWORD: u32 = 0xc4b5fd;
pub const SYNTAX_STRING: u32 = 0xa7d7a0;
pub const SYNTAX_FUNCTION: u32 = 0x93b9f5;
pub const SYNTAX_TYPE: u32 = 0xf0d399;
pub const SYNTAX_NUMBER: u32 = 0xf5b78e;
pub const SYNTAX_CONSTANT: u32 = 0xe8b4f8;
pub const SYNTAX_BOOLEAN: u32 = 0xe8b4f8;
pub const SYNTAX_OPERATOR: u32 = 0x89ddff;
pub const SYNTAX_COMMENT: u32 = 0x737380;
pub const SYNTAX_VARIABLE: u32 = 0xe4e4e7;
pub const SYNTAX_PARAMETER: u32 = 0xe8b4f8;
pub const SYNTAX_PROPERTY: u32 = 0x93b9f5;
pub const SYNTAX_NAMESPACE: u32 = 0xf0d399;
pub const SYNTAX_PUNCTUATION: u32 = 0xa1a1aa;
pub const SYNTAX_MACRO: u32 = 0xc4b5fd;
pub const SYNTAX_ESCAPE: u32 = 0xf5b78e;
pub const SYNTAX_ATTRIBUTE: u32 = 0xf0d399;
pub const SYNTAX_TAG: u32 = 0x93b9f5;
pub const SYNTAX_INVALID: u32 = 0xf87171;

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
