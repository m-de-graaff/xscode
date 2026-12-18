//! The colors the app draws with, from the color theme: VS Code's workbench colors by their ids.
//! Values are 0xRRGGBBAA for `gpui::rgba`; 0 is no color, which is not drawn.

use theme::ColorTheme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    pub title_bar_bg: u32,
    pub title_bar_fg: u32,
    pub title_bar_inactive_bg: u32,
    pub title_bar_inactive_fg: u32,
    pub title_bar_border: u32,
    /// The hover of the minimize and maximize buttons: lighter or darker than the title bar.
    pub caption_hover_bg: u32,
    pub activity_bar_bg: u32,
    pub activity_bar_border: u32,
    pub side_bar_bg: u32,
    pub side_bar_border: u32,
    pub panel_bg: u32,
    pub panel_border: u32,
    /// The status bar without a folder open, which is always so for now.
    pub status_bar_bg: u32,
    pub status_bar_border: u32,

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
    /// What find searches in, with "Find in Selection".
    pub find_range: u32,
    /// The line of the current match, while the find widget moves to it.
    pub range_highlight: u32,
    pub scrollbar_slider: u32,
    pub scrollbar_slider_hover: u32,
    pub scrollbar_slider_active: u32,

    /// The find widget.
    pub widget_bg: u32,
    pub widget_fg: u32,
    pub widget_border: u32,
    pub input_bg: u32,
    pub input_fg: u32,
    pub input_border: u32,
    pub input_placeholder: u32,
    pub input_error_border: u32,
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

/// The close button's hover, as in VS Code's title bar.
pub const CAPTION_CLOSE_HOVER_BG: u32 = 0xe81123e6;
pub const CAPTION_CLOSE_HOVER_FG: u32 = 0xffffffff;

impl Colors {
    pub fn new(theme: &ColorTheme) -> Colors {
        let color = |id: &str| theme.color(id).map_or(0, |color| color.0);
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
                0x0000001a
            } else {
                0xffffff1a
            },
            activity_bar_bg: color("activityBar.background"),
            activity_bar_border: color("activityBar.border"),
            side_bar_bg: color("sideBar.background"),
            side_bar_border: color("sideBar.border"),
            panel_bg: color("panel.background"),
            panel_border: color("panel.border"),
            status_bar_bg: color("statusBar.noFolderBackground"),
            status_bar_border: color("statusBar.noFolderBorder"),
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
            find_range: color("editor.findRangeHighlightBackground"),
            range_highlight: color("editor.rangeHighlightBackground"),
            scrollbar_slider: color("scrollbarSlider.background"),
            scrollbar_slider_hover: color("scrollbarSlider.hoverBackground"),
            scrollbar_slider_active: color("scrollbarSlider.activeBackground"),
            widget_bg: color("editorWidget.background"),
            widget_fg: color("editorWidget.foreground"),
            widget_border: color("editorWidget.border"),
            input_bg: color("input.background"),
            input_fg: color("input.foreground"),
            input_border: color("input.border"),
            input_placeholder: color("input.placeholderForeground"),
            input_error_border: color("inputValidation.errorBorder"),
            focus_border: color("focusBorder"),
            error_fg: color("errorForeground"),
            icon: color("icon.foreground"),
            // A disabled action is drawn at 40 %, as in VS Code's action bar.
            icon_disabled: theme
                .color("icon.foreground")
                .map_or(0, |color| color.transparent(0.4).0),
            toolbar_hover: color("toolbar.hoverBackground"),
            option_active_bg: color("inputOption.activeBackground"),
            option_active_fg: color("inputOption.activeForeground"),
            option_active_border: color("inputOption.activeBorder"),
            option_hover: color("inputOption.hoverBackground"),
        }
    }
}

/// `Color.isLighter`: VS Code's title bar picks its hover by it.
fn is_light(color: u32) -> bool {
    let [r, g, b, _] = color.to_be_bytes().map(u32::from);
    (r * 299 + g * 587 + b * 114) / 1000 >= 128
}

#[cfg(test)]
mod tests {
    use theme::{built_in_themes, find};

    use super::Colors;

    #[test]
    fn an_unset_inactive_title_is_drawn_in_the_workbench_foreground() {
        // Dark High Contrast leaves `titleBar.inactiveForeground` unset, and VS Code's title then
        // has the color of the workbench text.
        let theme = find(&built_in_themes(), "Default High Contrast")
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
}
