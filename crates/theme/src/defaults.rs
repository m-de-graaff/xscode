//! What a workbench color is when a theme does not set it: the defaults VS Code 1.150.0 registers
//! in `src/vs/platform/theme/common/colors/*.ts`, `src/vs/editor/common/core/editorColorRegistry.ts`
//! and `src/vs/workbench/common/theme.ts`, for the colors this app draws.

use crate::{Color, ThemeKind};

/// How a default is made.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Fallback {
    /// No color: nothing is drawn.
    Unset,
    Hex(u32),
    /// Another color.
    Ref(&'static str),
    /// Another color, more transparent.
    Transparent(&'static str, f32),
    /// A color at this opacity, made opaque over another: VS Code's `opaque(transparent(...))`.
    Over(&'static str, f32, &'static str),
    /// Another color, darker: VS Code's `darken`.
    Darken(&'static str, f64),
    /// Another color, lighter: VS Code's `lighten`.
    Lighten(&'static str, f64),
    /// The first color, or the second when the first has none.
    First(&'static str, &'static str),
}

use Fallback::{Darken, First, Hex, Lighten, Over, Ref, Transparent, Unset};

/// VS Code's `WORKBENCH_BACKGROUND`, which no theme sets: Modern UI makes its shell opaque over it.
pub const WORKBENCH_BACKGROUND: &str = "_workbench.background";

/// Each color with its default for dark, light, high contrast dark and high contrast light
/// themes.
const DEFAULTS: &[(&str, [Fallback; 4])] = &[
    // Base colors.
    (
        "foreground",
        [
            Hex(0xccccccff),
            Hex(0x616161ff),
            Hex(0xffffffff),
            Hex(0x292929ff),
        ],
    ),
    (
        "disabledForeground",
        [
            Hex(0xcccccc80),
            Hex(0x61616180),
            Hex(0xa5a5a5ff),
            Hex(0x7f7f7fff),
        ],
    ),
    (
        "errorForeground",
        [
            Hex(0xf48771ff),
            Hex(0xa1260dff),
            Hex(0xf48771ff),
            Hex(0xb5200dff),
        ],
    ),
    (
        "icon.foreground",
        [
            Hex(0xc5c5c5ff),
            Hex(0x424242ff),
            Hex(0xffffffff),
            Hex(0x292929ff),
        ],
    ),
    (
        "focusBorder",
        [
            Hex(0x007fd4ff),
            Hex(0x0090f1ff),
            Hex(0xf38518ff),
            Hex(0x006bbdff),
        ],
    ),
    (
        "contrastBorder",
        [Unset, Unset, Hex(0x6fc3dfff), Hex(0x0f4a85ff)],
    ),
    (
        "contrastActiveBorder",
        [Unset, Unset, Ref("focusBorder"), Ref("focusBorder")],
    ),
    // Inputs.
    (
        "input.background",
        [
            Hex(0x3c3c3cff),
            Hex(0xffffffff),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    ("input.foreground", [Ref("foreground"); 4]),
    (
        "input.border",
        [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
    ),
    (
        "input.placeholderForeground",
        [
            Transparent("foreground", 0.5),
            Transparent("foreground", 0.5),
            Transparent("foreground", 0.7),
            Transparent("foreground", 0.7),
        ],
    ),
    (
        "inputOption.activeBorder",
        [
            Hex(0x007accff),
            Hex(0x007accff),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    (
        "inputOption.activeBackground",
        [
            Transparent("focusBorder", 0.4),
            Transparent("focusBorder", 0.2),
            Hex(0x00000000),
            Hex(0x00000000),
        ],
    ),
    (
        "inputOption.activeForeground",
        [
            Hex(0xffffffff),
            Hex(0x000000ff),
            Ref("foreground"),
            Ref("foreground"),
        ],
    ),
    (
        "inputOption.hoverBackground",
        [Hex(0x5a5d5e80), Hex(0xb8b8b850), Unset, Unset],
    ),
    (
        "inputValidation.errorBackground",
        [
            Hex(0x5a1d1dff),
            Hex(0xf2dedeff),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    (
        "inputValidation.warningBackground",
        [
            Hex(0x352a05ff),
            Hex(0xf6f5d2ff),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    (
        "inputValidation.warningBorder",
        [
            Hex(0xb89500ff),
            Hex(0xb89500ff),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    (
        "inputValidation.errorBorder",
        [
            Hex(0xbe1100ff),
            Hex(0xbe1100ff),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    (
        "toolbar.hoverBackground",
        [Hex(0x5a5d5e50), Hex(0xb8b8b850), Unset, Unset],
    ),
    // Scroll bars.
    (
        "scrollbarSlider.background",
        [
            Hex(0x79797966),
            Hex(0x64646466),
            Transparent("contrastBorder", 0.6),
            Transparent("contrastBorder", 0.4),
        ],
    ),
    (
        "scrollbarSlider.hoverBackground",
        [
            Hex(0x646464b3),
            Hex(0x646464b3),
            Transparent("contrastBorder", 0.8),
            Transparent("contrastBorder", 0.8),
        ],
    ),
    (
        "scrollbarSlider.activeBackground",
        [
            Hex(0xbfbfbf66),
            Hex(0x00000099),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    // The editor.
    (
        "editor.background",
        [
            Hex(0x1e1e1eff),
            Hex(0xffffffff),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    (
        "editor.foreground",
        [
            Hex(0xbbbbbbff),
            Hex(0x333333ff),
            Hex(0xffffffff),
            Ref("foreground"),
        ],
    ),
    (
        "editor.selectionBackground",
        [
            Hex(0x264f78ff),
            Hex(0xadd6ffff),
            Hex(0xf3f518ff),
            Hex(0x0f4a85ff),
        ],
    ),
    (
        "editor.inactiveSelectionBackground",
        [
            Transparent("editor.selectionBackground", 0.5),
            Transparent("editor.selectionBackground", 0.5),
            Transparent("editor.selectionBackground", 0.7),
            Transparent("editor.selectionBackground", 0.5),
        ],
    ),
    ("editor.lineHighlightBackground", [Unset; 4]),
    (
        "editor.lineHighlightBorder",
        [
            Hex(0x282828ff),
            Hex(0xeeeeeeff),
            Hex(0xf38518ff),
            Ref("contrastBorder"),
        ],
    ),
    (
        "editorCursor.foreground",
        [
            Hex(0xaeafadff),
            Hex(0x000000ff),
            Hex(0xffffffff),
            Hex(0x0f4a85ff),
        ],
    ),
    (
        "editorLineNumber.foreground",
        [
            Hex(0x858585ff),
            Hex(0x237893ff),
            Hex(0xffffffff),
            Hex(0x292929ff),
        ],
    ),
    (
        "editorLineNumber.activeForeground",
        [Ref("editorActiveLineNumber.foreground"); 4],
    ),
    (
        "editorActiveLineNumber.foreground",
        [
            Hex(0xc6c6c6ff),
            Hex(0x0b216fff),
            Ref("contrastActiveBorder"),
            Ref("contrastActiveBorder"),
        ],
    ),
    (
        "editor.findRangeHighlightBackground",
        [Hex(0x3a3d4166), Hex(0xb4b4b44d), Unset, Unset],
    ),
    (
        "editor.rangeHighlightBackground",
        [Hex(0xffffff0b), Hex(0xfdff0033), Unset, Unset],
    ),
    (
        "editor.findMatchBackground",
        [Hex(0x515c6aff), Hex(0xa8ac94ff), Unset, Unset],
    ),
    (
        "editor.findMatchHighlightBackground",
        [Hex(0xea5c0055), Hex(0xea5c0055), Unset, Unset],
    ),
    (
        "searchEditor.findMatchBackground",
        [
            Transparent("editor.findMatchHighlightBackground", 0.66),
            Transparent("editor.findMatchHighlightBackground", 0.66),
            Ref("editor.findMatchHighlightBackground"),
            Ref("editor.findMatchHighlightBackground"),
        ],
    ),
    (
        "editor.findMatchBorder",
        [
            Unset,
            Unset,
            Ref("contrastActiveBorder"),
            Ref("contrastActiveBorder"),
        ],
    ),
    // Widgets: find.
    (
        "editorWidget.background",
        [
            Hex(0x252526ff),
            Hex(0xf3f3f3ff),
            Hex(0x0c141fff),
            Hex(0xffffffff),
        ],
    ),
    ("editorWidget.foreground", [Ref("foreground"); 4]),
    (
        "editorWidget.border",
        [
            Transparent("editorWidget.foreground", 0.2),
            Transparent("editorWidget.foreground", 0.2),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    // The workbench.
    (
        "titleBar.activeBackground",
        [
            Hex(0x3c3c3cff),
            Hex(0xddddddff),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    (
        "titleBar.activeForeground",
        [
            Hex(0xccccccff),
            Hex(0x333333ff),
            Hex(0xffffffff),
            Hex(0x292929ff),
        ],
    ),
    (
        "titleBar.inactiveBackground",
        [
            Transparent("titleBar.activeBackground", 0.6),
            Transparent("titleBar.activeBackground", 0.6),
            Unset,
            Unset,
        ],
    ),
    (
        "titleBar.inactiveForeground",
        [
            Transparent("titleBar.activeForeground", 0.6),
            Transparent("titleBar.activeForeground", 0.6),
            Unset,
            Hex(0x292929ff),
        ],
    ),
    (
        "titleBar.border",
        [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
    ),
    (
        "activityBar.background",
        [
            Hex(0x333333ff),
            Hex(0x2c2c2cff),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    (
        "activityBar.border",
        [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
    ),
    (
        "sideBar.background",
        [
            Hex(0x252526ff),
            Hex(0xf3f3f3ff),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    (
        "sideBar.border",
        [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
    ),
    ("panel.background", [Ref("editor.background"); 4]),
    (
        "panel.border",
        [
            Hex(0x80808059),
            Hex(0x80808059),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    (
        "statusBar.noFolderBackground",
        [Hex(0x68217aff), Hex(0x68217aff), Unset, Unset],
    ),
    (
        "statusBar.border",
        [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
    ),
    ("statusBar.noFolderBorder", [Ref("statusBar.border"); 4]),
    // Indent guides, through the ids that are now deprecated.
    (
        "editorWhitespace.foreground",
        [
            Hex(0xe3e4e229),
            Hex(0x33333333),
            Hex(0xe3e4e229),
            Hex(0xccccccff),
        ],
    ),
    (
        "editorIndentGuide.background",
        [Ref("editorWhitespace.foreground"); 4],
    ),
    (
        "editorIndentGuide.activeBackground",
        [Ref("editorWhitespace.foreground"); 4],
    ),
    (
        "editorIndentGuide.background1",
        [Ref("editorIndentGuide.background"); 4],
    ),
    (
        "editorIndentGuide.activeBackground1",
        [Ref("editorIndentGuide.activeBackground"); 4],
    ),
    // Folding: `foldingDecorations.ts` and `editorColorRegistry.ts`.
    (
        "editor.foldBackground",
        [
            Transparent("editor.selectionBackground", 0.3),
            Transparent("editor.selectionBackground", 0.3),
            Unset,
            Unset,
        ],
    ),
    (
        "editor.foldPlaceholderForeground",
        [Hex(0x808080ff), Hex(0x808080ff), Unset, Unset],
    ),
    (
        "editorGutter.foldingControlForeground",
        [Ref("icon.foreground"); 4],
    ),
    // Brackets: `editorColorRegistry.ts`.
    (
        "editorBracketMatch.background",
        [
            Hex(0x0064001a),
            Hex(0x0064001a),
            Hex(0x0064001a),
            Hex(0x00000000),
        ],
    ),
    (
        "editorBracketMatch.border",
        [
            Hex(0x888888ff),
            Hex(0xb9b9b9ff),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    (
        "editorBracketHighlight.foreground1",
        [
            Hex(0xffd700ff),
            Hex(0x0431faff),
            Hex(0xffd700ff),
            Hex(0x0431faff),
        ],
    ),
    (
        "editorBracketHighlight.foreground2",
        [
            Hex(0xda70d6ff),
            Hex(0x319331ff),
            Hex(0xda70d6ff),
            Hex(0x319331ff),
        ],
    ),
    (
        "editorBracketHighlight.foreground3",
        [
            Hex(0x179fffff),
            Hex(0x7b3814ff),
            Hex(0x87cefaff),
            Hex(0x7b3814ff),
        ],
    ),
    ("editorBracketHighlight.foreground4", [Hex(0x00000000); 4]),
    ("editorBracketHighlight.foreground5", [Hex(0x00000000); 4]),
    ("editorBracketHighlight.foreground6", [Hex(0x00000000); 4]),
    (
        "editorBracketHighlight.unexpectedBracket.foreground",
        [
            Hex(0xff1212cc),
            Hex(0xff1212cc),
            Hex(0xff3232ff),
            Hex(0xb5200dff),
        ],
    ),
    ("editorBracketPairGuide.background1", [Hex(0x00000000); 4]),
    ("editorBracketPairGuide.background2", [Hex(0x00000000); 4]),
    ("editorBracketPairGuide.background3", [Hex(0x00000000); 4]),
    ("editorBracketPairGuide.background4", [Hex(0x00000000); 4]),
    ("editorBracketPairGuide.background5", [Hex(0x00000000); 4]),
    ("editorBracketPairGuide.background6", [Hex(0x00000000); 4]),
    (
        "editorBracketPairGuide.activeBackground1",
        [Hex(0x00000000); 4],
    ),
    (
        "editorBracketPairGuide.activeBackground2",
        [Hex(0x00000000); 4],
    ),
    (
        "editorBracketPairGuide.activeBackground3",
        [Hex(0x00000000); 4],
    ),
    (
        "editorBracketPairGuide.activeBackground4",
        [Hex(0x00000000); 4],
    ),
    (
        "editorBracketPairGuide.activeBackground5",
        [Hex(0x00000000); 4],
    ),
    (
        "editorBracketPairGuide.activeBackground6",
        [Hex(0x00000000); 4],
    ),
    // Sticky scroll: `editorColors.ts` and `miscColors.ts`.
    (
        "scrollbar.shadow",
        [Hex(0x000000ff), Hex(0xddddddff), Unset, Unset],
    ),
    (
        "editorStickyScroll.background",
        [Ref("editor.background"); 4],
    ),
    (
        "editorStickyScrollGutter.background",
        [Ref("editor.background"); 4],
    ),
    (
        "editorStickyScrollHover.background",
        [Hex(0x2a2d2eff), Hex(0xf0f0f0ff), Unset, Hex(0x0f4a851a)],
    ),
    (
        "editorStickyScroll.border",
        [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
    ),
    ("editorStickyScroll.shadow", [Ref("scrollbar.shadow"); 4]),
    // Tabs and the side bar: `theme.ts`; lists: `listColors.ts`.
    (
        "editorGroupHeader.tabsBackground",
        [Hex(0x252526ff), Hex(0xf3f3f3ff), Unset, Unset],
    ),
    ("editorGroupHeader.tabsBorder", [Unset; 4]),
    (
        "editorGroupHeader.connectedTabsBackground",
        [Ref("editorGroupHeader.tabsBackground"); 4],
    ),
    ("tab.activeBackground", [Ref("editor.background"); 4]),
    (
        "tab.activeForeground",
        [
            Hex(0xffffffff),
            Hex(0x333333ff),
            Hex(0xffffffff),
            Hex(0x292929ff),
        ],
    ),
    (
        "tab.border",
        [
            Hex(0x252526ff),
            Hex(0xf3f3f3ff),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    ("tab.activeBorder", [Unset; 4]),
    ("tab.hoverBackground", [Unset; 4]),
    (
        "tab.activeModifiedBorder",
        [
            Hex(0x3399ccff),
            Hex(0x33aaeeff),
            Unset,
            Ref("contrastBorder"),
        ],
    ),
    (
        "badge.background",
        [
            Hex(0x4d4d4dff),
            Hex(0xc4c4c4ff),
            Hex(0x000000ff),
            Hex(0x0f4a85ff),
        ],
    ),
    (
        "badge.foreground",
        [
            Hex(0xffffffff),
            Hex(0x333333ff),
            Hex(0xffffffff),
            Hex(0xffffffff),
        ],
    ),
    (
        "tab.dragAndDropBorder",
        [
            Ref("tab.activeForeground"),
            Ref("tab.activeForeground"),
            Ref("contrastActiveBorder"),
            Ref("contrastActiveBorder"),
        ],
    ),
    (
        "editorGroup.dropBackground",
        [Hex(0x53595d80), Hex(0x2677cb2e), Unset, Hex(0x0f4a8580)],
    ),
    (
        "editorGroup.border",
        [
            Hex(0x444444ff),
            Hex(0xe7e7e7ff),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    ("editorPane.background", [Ref("editor.background"); 4]),
    (
        "tab.inactiveModifiedBorder",
        [
            Transparent("tab.activeModifiedBorder", 0.5),
            Transparent("tab.activeModifiedBorder", 0.5),
            Hex(0xffffffff),
            Ref("contrastBorder"),
        ],
    ),
    (
        "tab.inactiveBackground",
        [Hex(0x2d2d2dff), Hex(0xecececff), Unset, Unset],
    ),
    (
        "tab.inactiveForeground",
        [
            Transparent("tab.activeForeground", 0.5),
            Transparent("tab.activeForeground", 0.7),
            Hex(0xffffffff),
            Hex(0x292929ff),
        ],
    ),
    (
        "tab.activeBorderTop",
        [Unset, Unset, Unset, Hex(0xb5200dff)],
    ),
    ("sideBar.foreground", [Unset; 4]),
    ("sideBarTitle.foreground", [Ref("sideBar.foreground"); 4]),
    (
        "sideBarSectionHeader.background",
        [Hex(0x80808033), Hex(0x80808033), Unset, Unset],
    ),
    (
        "sideBarSectionHeader.foreground",
        [Ref("sideBar.foreground"); 4],
    ),
    ("sideBarSectionHeader.border", [Ref("contrastBorder"); 4]),
    (
        "list.focusOutline",
        [
            Ref("focusBorder"),
            Ref("focusBorder"),
            Ref("contrastActiveBorder"),
            Ref("contrastActiveBorder"),
        ],
    ),
    ("button.foreground", [Hex(0xffffffff); 4]),
    (
        "button.background",
        [
            Hex(0x0e639cff),
            Hex(0x007accff),
            Hex(0x000000ff),
            Hex(0x0f4a85ff),
        ],
    ),
    (
        "button.hoverBackground",
        [
            Lighten("button.background", 0.2),
            Darken("button.background", 0.2),
            Ref("button.background"),
            Ref("button.background"),
        ],
    ),
    (
        "listFilterWidget.noMatchesOutline",
        [
            Hex(0xbe1100ff),
            Hex(0xbe1100ff),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    (
        "list.dropBackground",
        [Hex(0x062f4aff), Hex(0xd6ebffff), Unset, Unset],
    ),
    (
        "list.errorForeground",
        [Hex(0xf88070ff), Hex(0xb01011ff), Unset, Unset],
    ),
    (
        "list.hoverBackground",
        [
            Hex(0x2a2d2eff),
            Hex(0xf0f0f0ff),
            Hex(0xffffff1a),
            Hex(0x0f4a851a),
        ],
    ),
    (
        "list.activeSelectionBackground",
        [Hex(0x04395eff), Hex(0x0060c0ff), Unset, Hex(0x0f4a851a)],
    ),
    (
        "list.activeSelectionForeground",
        [Hex(0xffffffff), Hex(0xffffffff), Unset, Unset],
    ),
    (
        "list.inactiveSelectionBackground",
        [Hex(0x37373dff), Hex(0xe4e6f1ff), Unset, Hex(0x0f4a851a)],
    ),
    ("list.inactiveSelectionForeground", [Unset; 4]),
    ("list.hoverForeground", [Unset; 4]),
    // Modern UI, from `src/vs/workbench/common/theme.ts`.
    (
        WORKBENCH_BACKGROUND,
        [
            Hex(0x252526ff),
            Hex(0xf3f3f3ff),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    (
        "modernUI.shellBackground",
        [Over("titleBar.activeBackground", 1.0, WORKBENCH_BACKGROUND); 4],
    ),
    (
        "modernUI.inactiveShellBackground",
        [Over("titleBar.inactiveBackground", 1.0, WORKBENCH_BACKGROUND); 4],
    ),
    (
        "surface.background",
        [
            Ref("sideBar.background"),
            Ref("editor.background"),
            Ref("sideBar.background"),
            Ref("sideBar.background"),
        ],
    ),
    (
        "surface.border",
        [
            Over("foreground", 0.15, "surface.background"),
            Over("foreground", 0.15, "surface.background"),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    ("editor.border", [Ref("surface.border"); 4]),
    ("modernPanel.border", [Ref("surface.border"); 4]),
    ("modernSideBar.background", [Unset; 4]),
    ("modernSideBar.border", [Unset; 4]),
    ("modernActivityBar.border", [Ref("surface.border"); 4]),
    (
        "modernActivityBar.background",
        [Ref("activityBar.background"); 4],
    ),
    (
        "modernActivityBar.inactiveBackground",
        [Ref("modernActivityBar.background"); 4],
    ),
    (
        "modernTab.activeBackground",
        [Ref("list.inactiveSelectionBackground"); 4],
    ),
    (
        "modernTab.activeForeground",
        [First("list.inactiveSelectionForeground", "foreground"); 4],
    ),
    (
        "modernTab.hoverBackground",
        [Ref("list.hoverBackground"); 4],
    ),
    (
        "modernTab.hoverForeground",
        [First("list.hoverForeground", "foreground"); 4],
    ),
    (
        "modernActivityBarItem.activeBackground",
        [Ref("modernTab.activeBackground"); 4],
    ),
    (
        "modernActivityBarItem.activeForeground",
        [Ref("modernTab.activeForeground"); 4],
    ),
    (
        "modernActivityBarItem.hoverBackground",
        [Ref("modernTab.hoverBackground"); 4],
    ),
    (
        "modernActivityBarItem.hoverForeground",
        [Ref("modernTab.hoverForeground"); 4],
    ),
    (
        "activityBar.foreground",
        [
            Hex(0xffffffff),
            Hex(0xffffffff),
            Hex(0xffffffff),
            Ref("editor.foreground"),
        ],
    ),
    (
        "activityBar.inactiveForeground",
        [
            Transparent("activityBar.foreground", 0.4),
            Transparent("activityBar.foreground", 0.4),
            Hex(0xffffffff),
            Ref("editor.foreground"),
        ],
    ),
    (
        "activityBar.activeBorder",
        [
            Ref("activityBar.foreground"),
            Ref("activityBar.foreground"),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    ("sash.hoverBorder", [Ref("focusBorder"); 4]),
    (
        "modernSash.gripForeground",
        [
            Transparent("foreground", 0.4),
            Transparent("foreground", 0.4),
            Ref("foreground"),
            Ref("foreground"),
        ],
    ),
    (
        "statusBar.foreground",
        [
            Hex(0xffffffff),
            Hex(0xffffffff),
            Hex(0xffffffff),
            Ref("editor.foreground"),
        ],
    ),
    (
        "statusBar.noFolderForeground",
        [Ref("statusBar.foreground"); 4],
    ),
    (
        "editorWarning.foreground",
        [
            Hex(0xcca700ff),
            Hex(0xbf8803ff),
            Hex(0xffd370ff),
            Hex(0x895503ff),
        ],
    ),
    (
        "statusBarItem.hoverBackground",
        [
            Hex(0xffffff1f),
            Hex(0x0000001f),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    (
        "statusBarItem.hoverForeground",
        [Ref("statusBar.foreground"); 4],
    ),
    (
        "statusBarItem.errorBackground",
        [
            Darken("errorForeground", 0.4),
            Darken("errorForeground", 0.4),
            Unset,
            Hex(0xb5200dff),
        ],
    ),
    ("statusBarItem.errorForeground", [Hex(0xffffffff); 4]),
    (
        "statusBarItem.warningBackground",
        [
            Darken("editorWarning.foreground", 0.4),
            Darken("editorWarning.foreground", 0.4),
            Unset,
            Hex(0x895503ff),
        ],
    ),
    ("statusBarItem.warningForeground", [Hex(0xffffffff); 4]),
    ("quickInput.background", [Ref("editorWidget.background"); 4]),
    ("quickInput.foreground", [Ref("editorWidget.foreground"); 4]),
    (
        "quickInputList.focusBackground",
        [
            Ref("list.activeSelectionBackground"),
            Ref("list.activeSelectionBackground"),
            Unset,
            Unset,
        ],
    ),
    (
        "quickInputList.focusForeground",
        [Ref("list.activeSelectionForeground"); 4],
    ),
    (
        "list.highlightForeground",
        [
            Hex(0x2aaaffff),
            Hex(0x0066bfff),
            Ref("focusBorder"),
            Ref("focusBorder"),
        ],
    ),
    (
        "list.focusHighlightForeground",
        [Ref("list.highlightForeground"); 4],
    ),
    (
        "descriptionForeground",
        [
            Transparent("foreground", 0.7),
            Hex(0x717171ff),
            Transparent("foreground", 0.7),
            Transparent("foreground", 0.7),
        ],
    ),
    (
        "diffEditor.insertedTextBackground",
        [Hex(0x9ccc2c33), Hex(0x9ccc2c40), Unset, Unset],
    ),
    (
        "diffEditor.removedTextBackground",
        [Hex(0xff000033), Hex(0xff000033), Unset, Unset],
    ),
    (
        "textLink.activeForeground",
        [
            Hex(0x3794ffff),
            Hex(0x006ab1ff),
            Hex(0x21a6ffff),
            Hex(0x0f4a85ff),
        ],
    ),
    (
        "textPreformat.foreground",
        [
            Hex(0xd7ba7dff),
            Hex(0xa31515ff),
            Hex(0xffffffff),
            Hex(0xffffffff),
        ],
    ),
    (
        "textPreformat.background",
        [Hex(0xffffff1a), Hex(0x0000001a), Unset, Hex(0x09345fff)],
    ),
    (
        "textBlockQuote.background",
        [Hex(0x222222ff), Hex(0xf2f2f2ff), Unset, Hex(0xf2f2f2ff)],
    ),
    (
        "textBlockQuote.border",
        [
            Hex(0x007acc80),
            Hex(0x007acc80),
            Hex(0xffffffff),
            Hex(0x292929ff),
        ],
    ),
    (
        "textCodeBlock.background",
        [
            Hex(0x0a0a0a66),
            Hex(0xdcdcdc66),
            Hex(0x000000ff),
            Hex(0xf2f2f2ff),
        ],
    ),
    (
        "testing.iconPassed",
        [
            Hex(0x73c991ff),
            Hex(0x73c991ff),
            Hex(0x73c991ff),
            Hex(0x007100ff),
        ],
    ),
    (
        "textLink.foreground",
        [
            Hex(0x3794ffff),
            Hex(0x006ab1ff),
            Hex(0x21a6ffff),
            Hex(0x0f4a85ff),
        ],
    ),
    (
        "search.resultsInfoForeground",
        [
            Transparent("foreground", 0.65),
            Ref("foreground"),
            Ref("foreground"),
            Ref("foreground"),
        ],
    ),
    (
        "pickerGroup.foreground",
        [
            Hex(0x3794ffff),
            Hex(0x0066bfff),
            Hex(0xffffffff),
            Hex(0x0f4a85ff),
        ],
    ),
    (
        "pickerGroup.border",
        [
            Hex(0x3f3f46ff),
            Hex(0xcccedbff),
            Hex(0xffffffff),
            Hex(0x0f4a85ff),
        ],
    ),
    (
        "keybindingLabel.background",
        [
            Hex(0x8080802b),
            Hex(0xdddddd66),
            Hex(0x00000000),
            Hex(0x00000000),
        ],
    ),
    (
        "keybindingLabel.foreground",
        [
            Hex(0xccccccff),
            Hex(0x555555ff),
            Hex(0xffffffff),
            Ref("foreground"),
        ],
    ),
    (
        "keybindingLabel.border",
        [
            Hex(0x33333399),
            Hex(0xcccccc66),
            Hex(0x6fc3dfff),
            Ref("contrastBorder"),
        ],
    ),
    (
        "keybindingLabel.bottomBorder",
        [
            Hex(0x44444499),
            Hex(0xbbbbbb66),
            Hex(0x6fc3dfff),
            Ref("foreground"),
        ],
    ),
    (
        "progressBar.background",
        [
            Hex(0x0e70c0ff),
            Hex(0x0e70c0ff),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    (
        "widget.shadow",
        [Hex(0x0000005c), Hex(0x00000029), Unset, Unset],
    ),
    (
        "widget.border",
        [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
    ),
    // Menus, as the explorer's context menu (`menuColors.ts`, `inputColors.ts`).
    (
        "dropdown.background",
        [
            Hex(0x3c3c3cff),
            Hex(0xffffffff),
            Hex(0x000000ff),
            Hex(0xffffffff),
        ],
    ),
    (
        "dropdown.foreground",
        [
            Hex(0xf0f0f0ff),
            Ref("foreground"),
            Hex(0xffffffff),
            Ref("foreground"),
        ],
    ),
    ("menu.background", [Ref("dropdown.background"); 4]),
    ("menu.foreground", [Ref("dropdown.foreground"); 4]),
    (
        "menu.selectionBackground",
        [Ref("list.activeSelectionBackground"); 4],
    ),
    (
        "menu.selectionForeground",
        [Ref("list.activeSelectionForeground"); 4],
    ),
    (
        "menu.selectionBorder",
        [
            Unset,
            Unset,
            Ref("contrastActiveBorder"),
            Ref("contrastActiveBorder"),
        ],
    ),
    (
        "menu.separatorBackground",
        [
            Transparent("foreground", 0.2),
            Transparent("foreground", 0.2),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    (
        "menu.border",
        [Unset, Unset, Ref("contrastBorder"), Ref("contrastBorder")],
    ),
    // Buttons that are not the first (`inputColors.ts`), and the notifications' (`theme.ts`).
    ("button.border", [Ref("contrastBorder"); 4]),
    (
        "button.secondaryForeground",
        [
            Ref("foreground"),
            Ref("foreground"),
            Hex(0xffffffff),
            Ref("foreground"),
        ],
    ),
    (
        "button.secondaryBackground",
        [
            Ref("list.hoverBackground"),
            Ref("list.hoverBackground"),
            Unset,
            Hex(0xffffffff),
        ],
    ),
    (
        "button.secondaryBorder",
        [
            Transparent("foreground", 0.15),
            Transparent("foreground", 0.15),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    (
        "button.secondaryHoverBackground",
        [
            Lighten("list.hoverBackground", 0.2),
            Lighten("list.hoverBackground", 0.2),
            Unset,
            Unset,
        ],
    ),
    (
        "editorError.foreground",
        [
            Hex(0xf14c4cff),
            Hex(0xe51400ff),
            Hex(0xf48771ff),
            Hex(0xb5200dff),
        ],
    ),
    (
        "editorInfo.foreground",
        [
            Hex(0x59a4f9ff),
            Hex(0x0063d3ff),
            Hex(0x59a4f9ff),
            Hex(0x0063d3ff),
        ],
    ),
    (
        "notificationCenter.border",
        [
            Ref("widget.border"),
            Ref("widget.border"),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    (
        "notificationToast.border",
        [
            Ref("widget.border"),
            Ref("widget.border"),
            Ref("contrastBorder"),
            Ref("contrastBorder"),
        ],
    ),
    (
        "notifications.foreground",
        [Ref("editorWidget.foreground"); 4],
    ),
    (
        "notifications.background",
        [Ref("editorWidget.background"); 4],
    ),
    (
        "notificationLink.foreground",
        [Ref("textLink.foreground"); 4],
    ),
    ("notificationCenterHeader.foreground", [Unset; 4]),
    (
        "notificationCenterHeader.background",
        [
            Lighten("notifications.background", 0.3),
            Darken("notifications.background", 0.05),
            Ref("notifications.background"),
            Ref("notifications.background"),
        ],
    ),
    (
        "notifications.border",
        [Ref("notificationCenterHeader.background"); 4],
    ),
    (
        "notificationsErrorIcon.foreground",
        [Ref("editorError.foreground"); 4],
    ),
    (
        "notificationsWarningIcon.foreground",
        [Ref("editorWarning.foreground"); 4],
    ),
    (
        "notificationsInfoIcon.foreground",
        [Ref("editorInfo.foreground"); 4],
    ),
];

/// The default of a color, `None` when it has none or is not known.
pub(crate) fn default(id: &str, kind: ThemeKind) -> Option<Fallback> {
    let index = match kind {
        ThemeKind::Dark => 0,
        ThemeKind::Light => 1,
        ThemeKind::HighContrastDark => 2,
        ThemeKind::HighContrastLight => 3,
    };
    DEFAULTS
        .iter()
        .find(|(name, _)| *name == id)
        .map(|(_, defaults)| defaults[index])
}

/// The ids of all colors with a default.
pub(crate) fn ids() -> impl Iterator<Item = &'static str> {
    DEFAULTS.iter().map(|(id, _)| *id)
}

impl Fallback {
    pub(crate) fn resolve(self, color: impl Fn(&str) -> Option<Color>) -> Option<Color> {
        match self {
            Unset => None,
            Hex(value) => Some(Color(value)),
            Ref(id) => color(id),
            Transparent(id, factor) => color(id).map(|color| color.transparent(factor)),
            Over(id, factor, background) => {
                let over = color(id)?.transparent(factor);
                Some(color(background).map_or(over, |background| over.make_opaque(background)))
            }
            Darken(id, factor) => color(id).map(|color| color.darken(factor)),
            Lighten(id, factor) => color(id).map(|color| color.lighten(factor)),
            First(id, other) => color(id).or_else(|| color(other)),
        }
    }
}
