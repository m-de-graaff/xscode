//! Dark Modern, VS Code 1.150.0's default theme
//! (`.opensrc/vscode/extensions/theme-defaults/themes/dark_modern.json`). Fixed until color
//! themes load in P15. Values are 0xRRGGBB for `gpui::rgb`.

pub const TITLE_BAR_BG: u32 = 0x181818; // titleBar.activeBackground
pub const ACTIVITY_BAR_BG: u32 = 0x181818; // activityBar.background
pub const SIDE_BAR_BG: u32 = 0x181818; // sideBar.background
pub const EDITOR_BG: u32 = 0x1f1f1f; // editor.background
pub const PANEL_BG: u32 = 0x181818; // panel.background
pub const STATUS_BAR_BG: u32 = 0x181818; // statusBar.background
pub const BORDER: u32 = 0x2b2b2b; // titleBar/activityBar/sideBar/panel/statusBar.border

pub const TITLE_BAR_INACTIVE_BG: u32 = 0x1f1f1f; // titleBar.inactiveBackground
pub const TITLE_BAR_FG: u32 = 0xcccccc; // titleBar.activeForeground
pub const TITLE_BAR_INACTIVE_FG: u32 = 0x9d9d9d; // titleBar.inactiveForeground

/// Caption buttons as Windows 11 draws them on a dark title bar.
pub const CAPTION_HOVER_BG: u32 = 0xffffff1a; // white at 10 %, 0xRRGGBBAA for gpui::rgba
pub const CAPTION_CLOSE_HOVER_BG: u32 = 0xc42b1c;
pub const CAPTION_CLOSE_HOVER_FG: u32 = 0xffffff;

pub const EDITOR_FG: u32 = 0xcccccc; // editor.foreground
pub const LINE_NUMBER_FG: u32 = 0x6e7681; // editorLineNumber.foreground

// 0xRRGGBBAA for gpui::rgba; from `src/vs/platform/theme/common/colors/miscColors.ts`.
pub const SCROLLBAR_SLIDER: u32 = 0x79797966; // scrollbarSlider.background
pub const SCROLLBAR_SLIDER_HOVER: u32 = 0x646464b3; // scrollbarSlider.hoverBackground
pub const SCROLLBAR_SLIDER_ACTIVE: u32 = 0xbfbfbf66; // scrollbarSlider.activeBackground
