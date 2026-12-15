//! Region sizes, as VS Code 1.150.0 lays out a new window. Sources, under `.opensrc/vscode/src/vs`:
//! `workbench/browser/parts/activitybar/activitybarPart.ts` (`ACTIVITYBAR_WIDTH` 48),
//! `workbench/browser/parts/statusbar/statusbarPart.ts` (`HEIGHT` 22),
//! `platform/window/common/window.ts` (`DEFAULT_CUSTOM_TITLEBAR_HEIGHT` 35),
//! `workbench/browser/layout.ts` (side bar `min(300, width / 4)`, panel `height / 3`).
//! Fixed until resizing comes in P20.

pub const TITLE_BAR_HEIGHT: f32 = 35.0;
pub const ACTIVITY_BAR_WIDTH: f32 = 48.0;
pub const STATUS_BAR_HEIGHT: f32 = 22.0;

/// The sizes that depend on the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    pub side_bar_width: f32,
    pub panel_height: f32,
}

impl Sizes {
    pub fn for_window(width: f32, height: f32) -> Self {
        Self {
            side_bar_width: (width / 4.0).min(300.0).floor(),
            panel_height: (height / 3.0).floor(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_bar_is_a_quarter_of_the_width_up_to_300() {
        assert_eq!(Sizes::for_window(1000.0, 600.0).side_bar_width, 250.0);
        assert_eq!(Sizes::for_window(1200.0, 800.0).side_bar_width, 300.0);
        assert_eq!(Sizes::for_window(2000.0, 1200.0).side_bar_width, 300.0);
    }

    #[test]
    fn panel_is_a_third_of_the_height_in_whole_pixels() {
        assert_eq!(Sizes::for_window(1200.0, 800.0).panel_height, 266.0);
        assert_eq!(Sizes::for_window(1000.0, 600.0).panel_height, 200.0);
    }
}
