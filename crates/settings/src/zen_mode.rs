//! The settings of Zen Mode: VS Code 1.150.0's `zenMode.*`, as
//! `src/vs/workbench/browser/workbench.zenMode.contribution.ts` registers them, and the migration
//! of `zenMode.hideTabs` in `workbench.contribution.ts`.

use serde_json::Value;

use crate::ShowTabs;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZenModeOptions {
    /// `zenMode.fullScreen`: Zen Mode also goes full screen.
    pub full_screen: bool,
    /// `zenMode.centerLayout`: and centers the editor.
    pub center_layout: bool,
    /// `zenMode.showTabs`: the tabs in Zen Mode, in place of `workbench.editor.showTabs`.
    pub show_tabs: ShowTabs,
    pub hide_status_bar: bool,
    pub hide_activity_bar: bool,
    pub hide_line_numbers: bool,
    /// `zenMode.restore`: a window closed in Zen Mode opens in it.
    pub restore: bool,
    /// `zenMode.silentNotifications`: Do Not Disturb mode while in Zen Mode.
    pub silent_notifications: bool,
}

impl Default for ZenModeOptions {
    fn default() -> Self {
        Self {
            full_screen: true,
            center_layout: true,
            show_tabs: ShowTabs::Multiple,
            hide_status_bar: true,
            hide_activity_bar: true,
            hide_line_numbers: true,
            restore: true,
            silent_notifications: true,
        }
    }
}

impl ZenModeOptions {
    /// Takes one setting. Returns false when it is not one of these.
    pub(crate) fn set(&mut self, name: &str, value: &Value) -> bool {
        let Some(key) = name.strip_prefix("zenMode.") else {
            return false;
        };
        let flag = |setting: &mut bool| {
            if let Value::Bool(on) = value {
                *setting = *on;
            }
        };
        match key {
            "fullScreen" => flag(&mut self.full_screen),
            "centerLayout" => flag(&mut self.center_layout),
            "showTabs" => {
                if let Some(show) = value.as_str().and_then(ShowTabs::parse) {
                    self.show_tabs = show;
                }
            }
            // Read after the others, by `migrate`.
            "hideTabs" => {}
            "hideStatusBar" => flag(&mut self.hide_status_bar),
            "hideActivityBar" => flag(&mut self.hide_activity_bar),
            "hideLineNumbers" => flag(&mut self.hide_line_numbers),
            "restore" => flag(&mut self.restore),
            "silentNotifications" => flag(&mut self.silent_notifications),
            _ => return false,
        }
        true
    }

    /// The setting before `zenMode.showTabs`: `zenMode.hideTabs: true`, which VS Code moves to
    /// `"single"` when the file does not set the new one.
    pub(crate) fn migrate(&mut self, file: &serde_json::Map<String, Value>) {
        if file.get("zenMode.hideTabs") == Some(&Value::Bool(true))
            && !file.contains_key("zenMode.showTabs")
        {
            self.show_tabs = ShowTabs::Single;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Settings, ShowTabs};

    #[test]
    fn zen_mode_hides_and_centers_everything_by_default() {
        let zen = ZenModeOptions::default();
        assert!(zen.full_screen && zen.center_layout);
        assert_eq!(zen.show_tabs, ShowTabs::Multiple);
        assert!(zen.hide_status_bar && zen.hide_activity_bar && zen.hide_line_numbers);
        assert!(zen.restore && zen.silent_notifications);
        assert_eq!(Settings::default().zen_mode, zen);
    }

    #[test]
    fn every_zen_mode_setting_is_read() {
        let text = r#"{
            "zenMode.fullScreen": false,
            "zenMode.centerLayout": false,
            "zenMode.showTabs": "none",
            "zenMode.hideStatusBar": false,
            "zenMode.hideActivityBar": false,
            "zenMode.hideLineNumbers": false,
            "zenMode.restore": false,
            "zenMode.silentNotifications": false
        }"#;
        let zen = Settings::parse(text).unwrap().zen_mode;
        assert_eq!(
            zen,
            ZenModeOptions {
                full_screen: false,
                center_layout: false,
                show_tabs: ShowTabs::None,
                hide_status_bar: false,
                hide_activity_bar: false,
                hide_line_numbers: false,
                restore: false,
                silent_notifications: false,
            }
        );
    }

    #[test]
    fn values_of_the_wrong_kind_keep_the_defaults() {
        let text = r#"{
            "zenMode.fullScreen": "yes",
            "zenMode.showTabs": true,
            "zenMode.restore": 0
        }"#;
        assert_eq!(
            Settings::parse(text).unwrap().zen_mode,
            ZenModeOptions::default()
        );
    }

    #[test]
    fn hide_tabs_is_read_as_a_single_tab() {
        // VS Code moves `zenMode.hideTabs: true` to `zenMode.showTabs: "single"`.
        let text = r#"{ "zenMode.hideTabs": true }"#;
        let zen = Settings::parse(text).unwrap().zen_mode;
        assert_eq!(zen.show_tabs, ShowTabs::Single);
        let text = r#"{ "zenMode.hideTabs": false }"#;
        let zen = Settings::parse(text).unwrap().zen_mode;
        assert_eq!(zen.show_tabs, ShowTabs::Multiple);
        // The new setting wins.
        let text = r#"{ "zenMode.showTabs": "none", "zenMode.hideTabs": true }"#;
        let zen = Settings::parse(text).unwrap().zen_mode;
        assert_eq!(zen.show_tabs, ShowTabs::None);
    }
}
