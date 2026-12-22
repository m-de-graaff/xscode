//! The settings of the editor area, its groups and tabs: VS Code 1.150.0's `workbench.editor.*`,
//! as `src/vs/workbench/browser/workbench.contribution.ts` registers them.

use serde_json::Value;

/// Declares a setting's enum, with the strings `settings.json` uses.
macro_rules! choice {
    ($(#[$doc:meta])* $name:ident { $($variant:ident = $text:literal),+ $(,)? } default $default:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant,)+
        }

        impl Default for $name {
            fn default() -> Self {
                Self::$default
            }
        }

        impl $name {
            pub fn parse(text: &str) -> Option<Self> {
                match text {
                    $($text => Some(Self::$variant),)+
                    _ => None,
                }
            }

            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)+
                }
            }
        }
    };
}

choice!(
    /// `workbench.editor.showTabs`.
    ShowTabs { Multiple = "multiple", Single = "single", None = "none" } default Multiple
);
choice!(
    /// `workbench.editor.labelFormat`: what the tab adds to the name of the file.
    LabelFormat { Default = "default", Short = "short", Medium = "medium", Long = "long" } default Default
);
choice!(
    /// `workbench.editor.untitled.labelFormat`: an untitled file is named after its first line,
    /// or `Untitled-N`.
    UntitledLabelFormat { Content = "content", Name = "name" } default Content
);
choice!(
    /// `workbench.editor.tabActionLocation`: the side of the tab its close button is on.
    TabActionLocation { Left = "left", Right = "right" } default Right
);
choice!(
    /// `workbench.editor.tabSizing`.
    TabSizing { Fit = "fit", Shrink = "shrink", Fixed = "fixed" } default Fit
);
choice!(
    /// `workbench.editor.pinnedTabSizing`.
    PinnedTabSizing { Normal = "normal", Compact = "compact", Shrink = "shrink" } default Normal
);
choice!(
    /// `workbench.editor.preventPinnedEditorClose`: which ways of closing leave a pinned tab.
    PreventPinnedClose {
        KeyboardAndMouse = "keyboardAndMouse",
        Keyboard = "onlyKeyboard",
        Mouse = "onlyMouse",
        Never = "never",
    } default KeyboardAndMouse
);
choice!(
    /// `workbench.editor.splitSizing`.
    SplitSizing { Auto = "auto", Distribute = "distribute", Split = "split" } default Auto
);
choice!(
    /// `workbench.editor.openPositioning`: where a new tab goes.
    OpenPositioning { Left = "left", Right = "right", First = "first", Last = "last" } default Right
);
choice!(
    /// `workbench.editor.openSideBySideDirection`.
    SideBySide { Right = "right", Down = "down" } default Right
);
choice!(
    /// `workbench.editor.navigationScope`: what Go Back and Go Forward go through.
    NavigationScope { Default = "default", EditorGroup = "editorGroup", Editor = "editor" } default Default
);
choice!(
    /// `workbench.editor.doubleClickTabToToggleEditorGroupSizes`.
    DoubleClickTab { Maximize = "maximize", Expand = "expand", Off = "off" } default Expand
);
choice!(
    /// `workbench.editor.titleScrollbarSizing`: the height of the tabs' scrollbar.
    ScrollbarSizing { Default = "default", Large = "large" } default Default
);
choice!(
    /// `explorer.openEditors.sortOrder`.
    OpenEditorsSortOrder {
        EditorOrder = "editorOrder",
        Alphabetical = "alphabetical",
        FullPath = "fullPath",
    } default EditorOrder
);

/// `workbench.editor.*`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditorPartOptions {
    pub show_tabs: ShowTabs,
    pub wrap_tabs: bool,
    pub scroll_to_switch_tabs: bool,
    pub highlight_modified_tabs: bool,
    pub label_format: LabelFormat,
    pub untitled_label_format: UntitledLabelFormat,
    pub tab_action_location: TabActionLocation,
    pub tab_action_close_visibility: bool,
    pub tab_action_unpin_visibility: bool,
    pub tab_sizing: TabSizing,
    pub tab_sizing_fixed_min_width: f32,
    pub tab_sizing_fixed_max_width: f32,
    pub pinned_tab_sizing: PinnedTabSizing,
    pub pinned_tabs_on_separate_row: bool,
    pub prevent_pinned_editor_close: PreventPinnedClose,
    pub split_sizing: SplitSizing,
    pub split_on_drag_and_drop: bool,
    pub focus_recent_editor_after_close: bool,
    pub show_icons: bool,
    pub enable_preview: bool,
    pub enable_preview_from_quick_open: bool,
    pub close_on_file_delete: bool,
    pub open_positioning: OpenPositioning,
    pub open_side_by_side_direction: SideBySide,
    pub close_empty_groups: bool,
    pub reveal_if_open: bool,
    pub mouse_back_forward_to_navigate: bool,
    pub navigation_scope: NavigationScope,
    pub restore_view_state: bool,
    /// `workbench.editor.doubleClickTabToToggleEditorGroupSizes`.
    pub double_click_tab: DoubleClickTab,
    pub title_scrollbar_sizing: ScrollbarSizing,
    /// `workbench.editor.centeredLayoutAutoResize`: the centered layout takes the whole width
    /// while there is more than one group.
    pub centered_layout_auto_resize: bool,
    /// `workbench.editor.centeredLayoutFixedWidth`: the centered editor keeps its width when the
    /// window is resized, in place of its share.
    pub centered_layout_fixed_width: bool,
}

impl Default for EditorPartOptions {
    fn default() -> Self {
        Self {
            show_tabs: ShowTabs::Multiple,
            wrap_tabs: false,
            scroll_to_switch_tabs: false,
            highlight_modified_tabs: false,
            label_format: LabelFormat::Default,
            untitled_label_format: UntitledLabelFormat::Content,
            tab_action_location: TabActionLocation::Right,
            tab_action_close_visibility: true,
            tab_action_unpin_visibility: true,
            tab_sizing: TabSizing::Fit,
            tab_sizing_fixed_min_width: 50.0,
            tab_sizing_fixed_max_width: 160.0,
            pinned_tab_sizing: PinnedTabSizing::Normal,
            pinned_tabs_on_separate_row: false,
            prevent_pinned_editor_close: PreventPinnedClose::KeyboardAndMouse,
            split_sizing: SplitSizing::Auto,
            split_on_drag_and_drop: true,
            focus_recent_editor_after_close: true,
            show_icons: true,
            enable_preview: true,
            enable_preview_from_quick_open: false,
            close_on_file_delete: false,
            open_positioning: OpenPositioning::Right,
            open_side_by_side_direction: SideBySide::Right,
            close_empty_groups: true,
            reveal_if_open: false,
            mouse_back_forward_to_navigate: true,
            navigation_scope: NavigationScope::Default,
            restore_view_state: true,
            double_click_tab: DoubleClickTab::Expand,
            title_scrollbar_sizing: ScrollbarSizing::Default,
            centered_layout_auto_resize: true,
            centered_layout_fixed_width: false,
        }
    }
}

/// Sets `$setting` from a string `$value` that `$kind` knows.
macro_rules! take {
    ($setting:expr, $kind:ident, $value:expr) => {
        if let Some(parsed) = $value.as_str().and_then($kind::parse) {
            $setting = parsed;
        }
    };
}

impl EditorPartOptions {
    /// Takes one setting. Returns false when it is not one of these.
    pub(crate) fn set(&mut self, name: &str, value: &Value) -> bool {
        let Some(key) = name.strip_prefix("workbench.editor.") else {
            return false;
        };
        let flag = |setting: &mut bool| {
            if let Value::Bool(on) = value {
                *setting = *on;
            }
        };
        let width = |setting: &mut f32| {
            if let Some(width) = value.as_f64().filter(|width| *width >= 0.0) {
                *setting = width as f32;
            }
        };
        match key {
            "showTabs" => take!(self.show_tabs, ShowTabs, value),
            "wrapTabs" => flag(&mut self.wrap_tabs),
            "scrollToSwitchTabs" => flag(&mut self.scroll_to_switch_tabs),
            "highlightModifiedTabs" => flag(&mut self.highlight_modified_tabs),
            "labelFormat" => take!(self.label_format, LabelFormat, value),
            "untitled.labelFormat" => take!(self.untitled_label_format, UntitledLabelFormat, value),
            "tabActionLocation" => take!(self.tab_action_location, TabActionLocation, value),
            "tabActionCloseVisibility" => flag(&mut self.tab_action_close_visibility),
            "tabActionUnpinVisibility" => flag(&mut self.tab_action_unpin_visibility),
            "tabSizing" => take!(self.tab_sizing, TabSizing, value),
            "tabSizingFixedMinWidth" => width(&mut self.tab_sizing_fixed_min_width),
            "tabSizingFixedMaxWidth" => width(&mut self.tab_sizing_fixed_max_width),
            "pinnedTabSizing" => take!(self.pinned_tab_sizing, PinnedTabSizing, value),
            "pinnedTabsOnSeparateRow" => flag(&mut self.pinned_tabs_on_separate_row),
            "preventPinnedEditorClose" => {
                take!(self.prevent_pinned_editor_close, PreventPinnedClose, value)
            }
            "splitSizing" => take!(self.split_sizing, SplitSizing, value),
            "splitOnDragAndDrop" => flag(&mut self.split_on_drag_and_drop),
            "focusRecentEditorAfterClose" => flag(&mut self.focus_recent_editor_after_close),
            "showIcons" => flag(&mut self.show_icons),
            "enablePreview" => flag(&mut self.enable_preview),
            "enablePreviewFromQuickOpen" => flag(&mut self.enable_preview_from_quick_open),
            "closeOnFileDelete" => flag(&mut self.close_on_file_delete),
            "openPositioning" => take!(self.open_positioning, OpenPositioning, value),
            "openSideBySideDirection" => take!(self.open_side_by_side_direction, SideBySide, value),
            "closeEmptyGroups" => flag(&mut self.close_empty_groups),
            "revealIfOpen" => flag(&mut self.reveal_if_open),
            "mouseBackForwardToNavigate" => flag(&mut self.mouse_back_forward_to_navigate),
            "navigationScope" => take!(self.navigation_scope, NavigationScope, value),
            "restoreViewState" => flag(&mut self.restore_view_state),
            "doubleClickTabToToggleEditorGroupSizes" => {
                take!(self.double_click_tab, DoubleClickTab, value)
            }
            "titleScrollbarSizing" => take!(self.title_scrollbar_sizing, ScrollbarSizing, value),
            "centeredLayoutAutoResize" => flag(&mut self.centered_layout_auto_resize),
            "centeredLayoutFixedWidth" => flag(&mut self.centered_layout_fixed_width),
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
    fn the_defaults_are_vscodes() {
        let editors = EditorPartOptions::default();
        assert_eq!(editors.show_tabs, ShowTabs::Multiple);
        assert!(!editors.wrap_tabs && !editors.scroll_to_switch_tabs);
        assert!(!editors.highlight_modified_tabs);
        assert_eq!(editors.label_format, LabelFormat::Default);
        assert_eq!(editors.untitled_label_format, UntitledLabelFormat::Content);
        assert_eq!(editors.tab_action_location, TabActionLocation::Right);
        assert!(editors.tab_action_close_visibility && editors.tab_action_unpin_visibility);
        assert_eq!(editors.tab_sizing, TabSizing::Fit);
        assert_eq!(editors.tab_sizing_fixed_min_width, 50.0);
        assert_eq!(editors.tab_sizing_fixed_max_width, 160.0);
        assert_eq!(editors.pinned_tab_sizing, PinnedTabSizing::Normal);
        assert!(!editors.pinned_tabs_on_separate_row);
        assert_eq!(
            editors.prevent_pinned_editor_close,
            PreventPinnedClose::KeyboardAndMouse
        );
        assert_eq!(editors.split_sizing, SplitSizing::Auto);
        assert!(editors.split_on_drag_and_drop);
        assert!(editors.focus_recent_editor_after_close && editors.show_icons);
        assert!(editors.enable_preview);
        assert!(!editors.enable_preview_from_quick_open);
        assert!(!editors.close_on_file_delete);
        assert_eq!(editors.open_positioning, OpenPositioning::Right);
        assert_eq!(editors.open_side_by_side_direction, SideBySide::Right);
        assert!(editors.close_empty_groups);
        assert!(!editors.reveal_if_open);
        assert!(editors.mouse_back_forward_to_navigate);
        assert_eq!(editors.navigation_scope, NavigationScope::Default);
        assert!(editors.restore_view_state);
        assert_eq!(editors.double_click_tab, DoubleClickTab::Expand);
        assert_eq!(editors.title_scrollbar_sizing, ScrollbarSizing::Default);
        assert_eq!(Settings::default().editors, editors);
    }

    #[test]
    fn the_centered_layout_resizes_with_groups_and_not_to_a_fixed_width_by_default() {
        let editors = EditorPartOptions::default();
        assert!(editors.centered_layout_auto_resize);
        assert!(!editors.centered_layout_fixed_width);
        let text = r#"{
            "workbench.editor.centeredLayoutAutoResize": false,
            "workbench.editor.centeredLayoutFixedWidth": true
        }"#;
        let editors = Settings::parse(text).unwrap().editors;
        assert!(!editors.centered_layout_auto_resize);
        assert!(editors.centered_layout_fixed_width);
        let wrong = r#"{ "workbench.editor.centeredLayoutAutoResize": "no" }"#;
        assert!(
            Settings::parse(wrong)
                .unwrap()
                .editors
                .centered_layout_auto_resize
        );
    }

    #[test]
    fn every_editor_part_setting_is_read() {
        let text = r#"{
            "workbench.editor.showTabs": "single",
            "workbench.editor.wrapTabs": true,
            "workbench.editor.scrollToSwitchTabs": true,
            "workbench.editor.highlightModifiedTabs": true,
            "workbench.editor.labelFormat": "medium",
            "workbench.editor.untitled.labelFormat": "name",
            "workbench.editor.tabActionLocation": "left",
            "workbench.editor.tabActionCloseVisibility": false,
            "workbench.editor.tabActionUnpinVisibility": false,
            "workbench.editor.tabSizing": "fixed",
            "workbench.editor.tabSizingFixedMinWidth": 80,
            "workbench.editor.tabSizingFixedMaxWidth": 200,
            "workbench.editor.pinnedTabSizing": "compact",
            "workbench.editor.pinnedTabsOnSeparateRow": true,
            "workbench.editor.preventPinnedEditorClose": "never",
            "workbench.editor.splitSizing": "split",
            "workbench.editor.splitOnDragAndDrop": false,
            "workbench.editor.focusRecentEditorAfterClose": false,
            "workbench.editor.showIcons": false,
            "workbench.editor.enablePreview": false,
            "workbench.editor.enablePreviewFromQuickOpen": true,
            "workbench.editor.closeOnFileDelete": true,
            "workbench.editor.openPositioning": "last",
            "workbench.editor.openSideBySideDirection": "down",
            "workbench.editor.closeEmptyGroups": false,
            "workbench.editor.revealIfOpen": true,
            "workbench.editor.mouseBackForwardToNavigate": false,
            "workbench.editor.navigationScope": "editorGroup",
            "workbench.editor.restoreViewState": false,
            "workbench.editor.doubleClickTabToToggleEditorGroupSizes": "maximize",
            "workbench.editor.titleScrollbarSizing": "large"
        }"#;
        let editors = Settings::parse(text).unwrap().editors;
        assert_eq!(editors.show_tabs, ShowTabs::Single);
        assert!(editors.wrap_tabs && editors.scroll_to_switch_tabs);
        assert!(editors.highlight_modified_tabs);
        assert_eq!(editors.label_format, LabelFormat::Medium);
        assert_eq!(editors.untitled_label_format, UntitledLabelFormat::Name);
        assert_eq!(editors.tab_action_location, TabActionLocation::Left);
        assert!(!editors.tab_action_close_visibility && !editors.tab_action_unpin_visibility);
        assert_eq!(editors.tab_sizing, TabSizing::Fixed);
        assert_eq!(editors.tab_sizing_fixed_min_width, 80.0);
        assert_eq!(editors.tab_sizing_fixed_max_width, 200.0);
        assert_eq!(editors.pinned_tab_sizing, PinnedTabSizing::Compact);
        assert!(editors.pinned_tabs_on_separate_row);
        assert_eq!(
            editors.prevent_pinned_editor_close,
            PreventPinnedClose::Never
        );
        assert_eq!(editors.split_sizing, SplitSizing::Split);
        assert!(!editors.split_on_drag_and_drop);
        assert!(!editors.focus_recent_editor_after_close && !editors.show_icons);
        assert!(!editors.enable_preview);
        assert!(editors.enable_preview_from_quick_open);
        assert!(editors.close_on_file_delete);
        assert_eq!(editors.open_positioning, OpenPositioning::Last);
        assert_eq!(editors.open_side_by_side_direction, SideBySide::Down);
        assert!(!editors.close_empty_groups);
        assert!(editors.reveal_if_open);
        assert!(!editors.mouse_back_forward_to_navigate);
        assert_eq!(editors.navigation_scope, NavigationScope::EditorGroup);
        assert!(!editors.restore_view_state);
        assert_eq!(editors.double_click_tab, DoubleClickTab::Maximize);
        assert_eq!(editors.title_scrollbar_sizing, ScrollbarSizing::Large);
    }

    #[test]
    fn wrong_values_keep_the_defaults() {
        let text = r#"{
            "workbench.editor.showTabs": true,
            "workbench.editor.wrapTabs": "yes",
            "workbench.editor.tabSizing": "huge",
            "workbench.editor.tabSizingFixedMinWidth": -5,
            "workbench.editor.openPositioning": 2
        }"#;
        let editors = Settings::parse(text).unwrap().editors;
        assert_eq!(editors, EditorPartOptions::default());
    }

    #[test]
    fn the_open_editors_settings_are_read() {
        let explorer = Settings::default().explorer;
        assert_eq!(explorer.open_editors_visible, 9);
        assert_eq!(explorer.open_editors_min_visible, 0);
        assert_eq!(
            explorer.open_editors_sort_order,
            OpenEditorsSortOrder::EditorOrder
        );
        let text = r#"{
            "explorer.openEditors.visible": 4,
            "explorer.openEditors.minVisible": 2,
            "explorer.openEditors.sortOrder": "fullPath"
        }"#;
        let explorer = Settings::parse(text).unwrap().explorer;
        assert_eq!(explorer.open_editors_visible, 4);
        assert_eq!(explorer.open_editors_min_visible, 2);
        assert_eq!(
            explorer.open_editors_sort_order,
            OpenEditorsSortOrder::FullPath
        );
        // At least one row.
        let explorer = Settings::parse(r#"{ "explorer.openEditors.visible": 0 }"#)
            .unwrap()
            .explorer;
        assert_eq!(explorer.open_editors_visible, 9);
    }
}
