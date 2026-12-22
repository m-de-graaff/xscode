//! The settings of the workbench's layout, as VS Code 1.150.0 registers them in
//! `src/vs/workbench/browser/workbench.contribution.ts`.

use serde_json::Value;

/// `workbench.sideBar.location`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SideBarLocation {
    #[default]
    Left,
    Right,
}

impl SideBarLocation {
    /// The value in `settings.json`.
    pub fn as_str(self) -> &'static str {
        match self {
            SideBarLocation::Left => "left",
            SideBarLocation::Right => "right",
        }
    }
}

/// Where the panel is: `workbench.panel.defaultLocation`, and the position the panel commands
/// keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PanelLocation {
    Left,
    #[default]
    Bottom,
    Top,
    Right,
}

impl PanelLocation {
    /// Above or below the editor.
    pub fn is_horizontal(self) -> bool {
        matches!(self, PanelLocation::Bottom | PanelLocation::Top)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            PanelLocation::Left => "left",
            PanelLocation::Bottom => "bottom",
            PanelLocation::Top => "top",
            PanelLocation::Right => "right",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "left" => Some(PanelLocation::Left),
            "bottom" => Some(PanelLocation::Bottom),
            "top" => Some(PanelLocation::Top),
            "right" => Some(PanelLocation::Right),
            _ => None,
        }
    }
}

/// `workbench.panel.opensMaximized`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OpensMaximized {
    Always,
    Never,
    /// As the panel was when it was hidden.
    #[default]
    Preserve,
}

/// `workbench.activityBar.location`. At the top or bottom VS Code shows the activity bar's icons
/// in the side bar's title instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActivityBarLocation {
    #[default]
    Default,
    Top,
    Bottom,
    Hidden,
}

impl ActivityBarLocation {
    pub fn as_str(self) -> &'static str {
        match self {
            ActivityBarLocation::Default => "default",
            ActivityBarLocation::Top => "top",
            ActivityBarLocation::Bottom => "bottom",
            ActivityBarLocation::Hidden => "hidden",
        }
    }
}

/// `workbench.notifications.position`: the corner of the toasts and the notification center.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotificationsPosition {
    #[default]
    BottomRight,
    BottomLeft,
    TopRight,
}

impl NotificationsPosition {
    pub fn as_str(self) -> &'static str {
        match self {
            NotificationsPosition::BottomRight => "bottom-right",
            NotificationsPosition::BottomLeft => "bottom-left",
            NotificationsPosition::TopRight => "top-right",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkbenchOptions {
    pub side_bar_location: SideBarLocation,
    pub panel_default_location: PanelLocation,
    pub panel_opens_maximized: OpensMaximized,
    pub activity_bar_location: ActivityBarLocation,
    /// `workbench.statusBar.visible`.
    pub status_bar_visible: bool,
    pub notifications_position: NotificationsPosition,
    /// `workbench.notifications.showInTitleBar`: the bell in the title bar, at the top right only.
    pub notifications_show_in_title_bar: bool,
}

impl Default for WorkbenchOptions {
    fn default() -> Self {
        Self {
            side_bar_location: SideBarLocation::Left,
            panel_default_location: PanelLocation::Bottom,
            panel_opens_maximized: OpensMaximized::Preserve,
            activity_bar_location: ActivityBarLocation::Default,
            status_bar_visible: true,
            notifications_position: NotificationsPosition::BottomRight,
            notifications_show_in_title_bar: true,
        }
    }
}

impl WorkbenchOptions {
    /// Takes one setting. Returns false when it is not one of these.
    pub(crate) fn set(&mut self, name: &str, value: &Value) -> bool {
        let text = value.as_str();
        match name {
            "workbench.sideBar.location" => match text {
                Some("left") => self.side_bar_location = SideBarLocation::Left,
                Some("right") => self.side_bar_location = SideBarLocation::Right,
                _ => {}
            },
            "workbench.panel.defaultLocation" => {
                if let Some(location) = text.and_then(PanelLocation::parse) {
                    self.panel_default_location = location;
                }
            }
            "workbench.panel.opensMaximized" => match text {
                Some("always") => self.panel_opens_maximized = OpensMaximized::Always,
                Some("never") => self.panel_opens_maximized = OpensMaximized::Never,
                Some("preserve") => self.panel_opens_maximized = OpensMaximized::Preserve,
                _ => {}
            },
            "workbench.activityBar.location" => match text {
                Some("default") => self.activity_bar_location = ActivityBarLocation::Default,
                Some("top") => self.activity_bar_location = ActivityBarLocation::Top,
                Some("bottom") => self.activity_bar_location = ActivityBarLocation::Bottom,
                Some("hidden") => self.activity_bar_location = ActivityBarLocation::Hidden,
                _ => {}
            },
            // The setting before `workbench.activityBar.location`, which VS Code still reads
            // (`layout.ts`) and moves to the new one.
            "workbench.activityBar.visible" => {
                if value == &Value::Bool(false) {
                    self.activity_bar_location = ActivityBarLocation::Hidden;
                }
            }
            "workbench.statusBar.visible" => {
                if let Value::Bool(visible) = value {
                    self.status_bar_visible = *visible;
                }
            }
            // `getNotificationsPosition`: anything else is the bottom right.
            "workbench.notifications.position" => {
                self.notifications_position = match text {
                    Some("bottom-left") => NotificationsPosition::BottomLeft,
                    Some("top-right") => NotificationsPosition::TopRight,
                    _ => NotificationsPosition::BottomRight,
                }
            }
            "workbench.notifications.showInTitleBar" => {
                if let Value::Bool(show) = value {
                    self.notifications_show_in_title_bar = *show;
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Settings;

    #[test]
    fn notifications_are_at_the_bottom_right_with_a_button_in_the_title_bar() {
        let workbench = WorkbenchOptions::default();
        assert_eq!(
            workbench.notifications_position,
            NotificationsPosition::BottomRight
        );
        assert!(workbench.notifications_show_in_title_bar);
        assert_eq!(Settings::default().workbench, workbench);
    }

    #[test]
    fn the_notifications_settings_are_read() {
        for (text, position) in [
            ("bottom-right", NotificationsPosition::BottomRight),
            ("bottom-left", NotificationsPosition::BottomLeft),
            ("top-right", NotificationsPosition::TopRight),
        ] {
            let json = format!(r#"{{ "workbench.notifications.position": "{text}" }}"#);
            let workbench = Settings::parse(&json).unwrap().workbench;
            assert_eq!(workbench.notifications_position, position);
            assert_eq!(position.as_str(), text);
        }
        let text = r#"{
            "workbench.notifications.position": "top-left",
            "workbench.notifications.showInTitleBar": false
        }"#;
        let workbench = Settings::parse(text).unwrap().workbench;
        // `getNotificationsPosition` takes any other value as the bottom right.
        assert_eq!(
            workbench.notifications_position,
            NotificationsPosition::BottomRight
        );
        assert!(!workbench.notifications_show_in_title_bar);
    }
}
