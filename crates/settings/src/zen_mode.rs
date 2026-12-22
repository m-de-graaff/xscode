//! The settings of Zen Mode: VS Code 1.150.0's `zenMode.*`, as
//! `src/vs/workbench/browser/workbench.zenMode.contribution.ts` registers them, and the migration
//! of `zenMode.hideTabs` in `workbench.contribution.ts`.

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
