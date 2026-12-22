//! What the window's layout keeps between runs: which parts show, their sizes, where the panel
//! is, and which view the side bar shows. Follows the layout state keys of VS Code 1.150.0's
//! `src/vs/workbench/browser/layout.ts` (`LayoutStateKeys`): `sideBar.hidden`, `sideBar.size`,
//! `panel.hidden`, `panel.position`, `panel.size`, `panel.lastNonMaximizedHeight` and `Width`,
//! `panel.wasLastMaximized`, and from P25 `zenMode.active`, `zenMode.exitInfo` and
//! `editor.centered`, with the editor part's `editorpart.centeredview`. VS Code keeps most of
//! them per workspace; there are no workspaces before P21, so this app keeps one set.

use serde::{Deserialize, Serialize};

/// Where the panel is, as kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelPosition {
    Left,
    Bottom,
    Top,
    Right,
}

/// Which view the side bar shows: VS Code's `workbench.sidebar.activeviewletid`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SideBarView {
    #[default]
    Explorer,
    Search,
}

/// Sizes in logical pixels: the size of a part's cell, its gaps included. `None` is a size never
/// set, which takes VS Code's default for the window.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutState {
    pub side_bar_hidden: bool,
    pub side_bar_width: Option<f32>,
    pub side_bar_view: SideBarView,
    pub panel_hidden: bool,
    /// `None` until a command moves the panel: `workbench.panel.defaultLocation` decides then.
    pub panel_position: Option<PanelPosition>,
    /// The panel's height below or above the editor, and its width beside it.
    pub panel_height: Option<f32>,
    pub panel_width: Option<f32>,
    /// The panel filled the editor's place when it was last hidden.
    pub panel_was_last_maximized: bool,
    /// The window was in Zen Mode.
    pub zen_mode_active: bool,
    /// What Zen Mode changed, to undo when it ends.
    pub zen_mode_exit_info: ZenModeExitInfo,
    /// The editor area is centered: `workbench.action.toggleCenteredLayout`.
    pub editor_centered: bool,
    /// The centered layout's sizes, `None` while they are the defaults.
    pub centered_view: Option<CenteredViewState>,
}

/// VS Code's `zenMode.exitInfo`: what Zen Mode turned on, and which parts were shown before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZenModeExitInfo {
    pub transitioned_to_full_screen: bool,
    pub transitioned_to_centered_editor_layout: bool,
    /// Zen Mode turned Do Not Disturb mode on, so it turns it off again.
    pub handle_notifications_do_not_disturb_mode: bool,
    pub was_visible: ZenModeWasVisible,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZenModeWasVisible {
    pub side_bar: bool,
    pub panel: bool,
}

/// `CenteredViewState` of `base/browser/ui/centered/centeredViewLayout.ts`: the width the
/// editor keeps with `workbench.editor.centeredLayoutFixedWidth`, and the share of the width at
/// each side of it otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CenteredViewState {
    pub target_width: f32,
    pub left_margin_ratio: f32,
    pub right_margin_ratio: f32,
}

impl Default for CenteredViewState {
    /// `defaultState`.
    fn default() -> Self {
        Self {
            target_width: 900.0,
            left_margin_ratio: 0.1909,
            right_margin_ratio: 0.1909,
        }
    }
}

impl Default for LayoutState {
    /// A new window: the side bar shows and the panel does not.
    fn default() -> Self {
        Self {
            side_bar_hidden: false,
            side_bar_width: None,
            side_bar_view: SideBarView::Explorer,
            panel_hidden: true,
            panel_position: None,
            panel_height: None,
            panel_width: None,
            panel_was_last_maximized: false,
            zen_mode_active: false,
            zen_mode_exit_info: ZenModeExitInfo::default(),
            editor_centered: false,
            centered_view: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_state_reads_back() {
        let state = LayoutState {
            side_bar_hidden: true,
            side_bar_width: Some(250.0),
            side_bar_view: SideBarView::Search,
            panel_hidden: false,
            panel_position: Some(PanelPosition::Right),
            panel_height: Some(200.0),
            panel_width: Some(400.0),
            panel_was_last_maximized: true,
            zen_mode_active: true,
            zen_mode_exit_info: ZenModeExitInfo {
                transitioned_to_full_screen: true,
                transitioned_to_centered_editor_layout: true,
                handle_notifications_do_not_disturb_mode: true,
                was_visible: ZenModeWasVisible {
                    side_bar: true,
                    panel: false,
                },
            },
            editor_centered: true,
            centered_view: Some(CenteredViewState {
                target_width: 1000.0,
                left_margin_ratio: 0.25,
                right_margin_ratio: 0.2,
            }),
        };
        let json = serde_json::to_string(&state).unwrap();
        assert!(json.contains(r#""panel_position":"right""#), "{json}");
        assert!(json.contains(r#""side_bar_view":"search""#), "{json}");
        assert_eq!(serde_json::from_str::<LayoutState>(&json).unwrap(), state);
    }

    #[test]
    fn missing_fields_have_their_defaults() {
        let state: LayoutState = serde_json::from_str(r#"{ "panel_hidden": false }"#).unwrap();
        assert_eq!(
            state,
            LayoutState {
                panel_hidden: false,
                ..LayoutState::default()
            }
        );
    }

    #[test]
    fn a_new_window_is_not_in_zen_mode_nor_centered() {
        let state = LayoutState::default();
        assert!(!state.zen_mode_active && !state.editor_centered);
        assert_eq!(state.zen_mode_exit_info, ZenModeExitInfo::default());
        assert_eq!(state.centered_view, None);
    }

    #[test]
    fn the_centered_view_starts_as_vs_codes() {
        // `centeredViewLayout.ts` `defaultState`.
        let state = CenteredViewState::default();
        assert_eq!(state.target_width, 900.0);
        assert_eq!(state.left_margin_ratio, 0.1909);
        assert_eq!(state.right_margin_ratio, 0.1909);
    }
}
