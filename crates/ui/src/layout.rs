//! Where each part of the window goes, as VS Code 1.150.0 lays out a window without Modern UI
//! (`workbench.experimental.modernUI` off): the activity bar, side bar, editor and panel meet
//! edge to edge, with a 1 px line where a part's theme gives it a border. Sources, under
//! `.opensrc/vscode/src/vs`:
//!
//! - `platform/window/common/window.ts`: the title bar, 35 px (`DEFAULT_CUSTOM_TITLEBAR_HEIGHT`).
//! - `workbench/browser/parts/statusbar/statusbarPart.ts`: the status bar, 22 px.
//! - `workbench/browser/parts/activitybar/activitybarPart.ts`: the activity bar, 48 px.
//! - `workbench/browser/parts/sidebar/sidebarPart.ts` (170 px at least), `parts/panel/panelPart.ts`
//!   (77 px high or 300 px wide at least), `parts/editor/editor.ts` (220 by 70 at least).
//! - `workbench/browser/layout.ts`: a new window's side bar is `min(300, width / 4)` wide and its
//!   panel a third of the height or a quarter of the width.
//! - `base/browser/ui/sash/sash.ts`: a sash is 4 px, centered on the line between two parts.
//! - The parts' `updateStyles`: the activity bar's border on its side toward the side bar, the
//!   side bar's on its side toward the editor, the panel's on its side toward the editor.

use settings::PanelLocation;

pub const TITLE_BAR_HEIGHT: f32 = 35.0;
pub const STATUS_BAR_HEIGHT: f32 = 22.0;
pub const ACTIVITY_BAR_WIDTH: f32 = 48.0;
pub const SASH_SIZE: f32 = 4.0;

pub const SIDE_BAR_MIN_WIDTH: f32 = 170.0;
pub const PANEL_MIN_HEIGHT: f32 = 77.0;
pub const PANEL_MIN_WIDTH: f32 = 300.0;
const EDITOR_MIN_WIDTH: f32 = 220.0;
const EDITOR_MIN_HEIGHT: f32 = 70.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// An edge of a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

/// A part of the window, and the edge that has its 1 px border.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub bounds: Rect,
    pub border: Option<Edge>,
}

/// What a sash resizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SashTarget {
    SideBar,
    Panel,
}

/// A line between two parts that the mouse can drag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sash {
    pub target: SashTarget,
    /// Dragged left and right, else up and down.
    pub vertical: bool,
    /// Centered on the line between the parts, as long as they are.
    pub bounds: Rect,
    /// Dragging toward this side makes the part bigger: the side the part is on.
    pub grows_toward: GrowDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrowDirection {
    /// Toward smaller x or y.
    Back,
    /// Toward larger x or y.
    Forward,
}

/// The panel as the layout needs it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelInput {
    pub position: PanelLocation,
    /// Its height above or below the editor, its width beside it.
    pub size: f32,
    /// In the editor's place.
    pub maximized: bool,
}

/// Everything the layout depends on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutInput {
    pub width: f32,
    pub height: f32,
    pub activity_bar: bool,
    pub status_bar: bool,
    /// The side bar's width, `None` while it is hidden.
    pub side_bar: Option<f32>,
    pub side_bar_side: Side,
    /// `None` while the panel is hidden.
    pub panel: Option<PanelInput>,
}

/// Where everything goes, in the window's coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct Parts {
    pub activity_bar: Option<Part>,
    pub side_bar: Option<Part>,
    /// `None` while the panel is maximized.
    pub editor: Option<Part>,
    pub panel: Option<Part>,
    pub status_bar: Option<Rect>,
    pub sashes: Vec<Sash>,
    /// The sizes the parts got, after the window's room limited them.
    pub side_bar_width: Option<f32>,
    pub panel_size: Option<f32>,
}

/// A part in the row between the title bar and the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Column {
    ActivityBar,
    SideBar,
    /// The panel beside the editor.
    Panel,
    /// The editor, with the panel above or below it.
    Editor,
}

/// The default width of the side bar in a window this wide.
pub fn default_side_bar_width(window_width: f32) -> f32 {
    (window_width / 4.0).min(300.0).floor()
}

/// The default size of the panel: a third of the window's height below or above the editor, a
/// quarter of its width beside it.
pub fn default_panel_size(position: PanelLocation, window_width: f32, window_height: f32) -> f32 {
    if position.is_horizontal() {
        (window_height / 3.0).floor()
    } else {
        (window_width / 4.0).floor()
    }
}

/// What a double click on the panel's sash makes it: 40 % of the window's height below or above
/// the editor (`panelPart.ts`' `preferredHeight`), 300 beside it.
pub fn panel_reset_size(position: PanelLocation, window_height: f32) -> f32 {
    if position.is_horizontal() {
        (window_height * 0.4).floor()
    } else {
        PANEL_MIN_WIDTH
    }
}

/// The panel's border: on its side toward the editor.
fn panel_border(position: PanelLocation) -> Edge {
    match position {
        PanelLocation::Bottom => Edge::Top,
        PanelLocation::Top => Edge::Bottom,
        PanelLocation::Left => Edge::Right,
        PanelLocation::Right => Edge::Left,
    }
}

/// A vertical sash centered on the line at `x`, kept in the window.
fn vertical_sash(x: f32, window_width: f32, top: f32, height: f32) -> Rect {
    let left = (x - SASH_SIZE / 2.0).clamp(0.0, (window_width - SASH_SIZE).max(0.0));
    Rect::new(left, top, SASH_SIZE, height)
}

impl LayoutInput {
    pub fn layout(&self) -> Parts {
        let top = TITLE_BAR_HEIGHT;
        let status_height = if self.status_bar {
            STATUS_BAR_HEIGHT
        } else {
            0.0
        };
        let middle_height = (self.height - top - status_height).max(0.0);
        let horizontal_panel = self.panel.filter(|panel| panel.position.is_horizontal());
        let vertical_panel = self.panel.filter(|panel| !panel.position.is_horizontal());

        // The columns from left to right. On the right, the side bar keeps the activity bar
        // outside it, and the panel stays where it is beside the editor.
        let mut columns = Vec::new();
        let sides = [Column::ActivityBar, Column::SideBar];
        let shown = |column: &Column| match column {
            Column::ActivityBar => self.activity_bar,
            Column::SideBar => self.side_bar.is_some(),
            _ => true,
        };
        let mut center = Vec::new();
        if vertical_panel.is_some_and(|panel| panel.position == PanelLocation::Left) {
            center.push(Column::Panel);
        }
        center.push(Column::Editor);
        if vertical_panel.is_some_and(|panel| panel.position == PanelLocation::Right) {
            center.push(Column::Panel);
        }
        let maximized = self.panel.is_some_and(|panel| panel.maximized);
        if maximized && vertical_panel.is_some() {
            center.retain(|column| *column == Column::Panel);
        }
        match self.side_bar_side {
            Side::Left => {
                columns.extend(sides.iter().copied().filter(shown));
                columns.extend(center);
            }
            Side::Right => {
                columns.extend(center);
                columns.extend(sides.iter().rev().copied().filter(shown));
            }
        }

        // Widths: the activity bar is fixed; the editor takes what is left and gives way first,
        // then the panel, then the side bar, down to their least.
        let mut widths: Vec<f32> = columns
            .iter()
            .map(|column| match column {
                Column::ActivityBar => ACTIVITY_BAR_WIDTH,
                Column::SideBar => self.side_bar.unwrap_or(0.0),
                Column::Panel => vertical_panel.map_or(0.0, |panel| panel.size),
                Column::Editor => 0.0,
            })
            .collect();
        let mins: Vec<f32> = columns
            .iter()
            .map(|column| match column {
                Column::ActivityBar => ACTIVITY_BAR_WIDTH,
                Column::SideBar => SIDE_BAR_MIN_WIDTH,
                Column::Panel => PANEL_MIN_WIDTH,
                Column::Editor => EDITOR_MIN_WIDTH,
            })
            .collect();
        let flexible = columns
            .iter()
            .position(|column| *column == Column::Editor)
            .or_else(|| columns.iter().position(|column| *column == Column::Panel));
        for (index, width) in widths.iter_mut().enumerate() {
            if Some(index) != flexible {
                *width = width.max(mins[index]);
            }
        }
        if let Some(flexible) = flexible {
            let others: f32 = (0..columns.len())
                .filter(|index| *index != flexible)
                .map(|index| widths[index])
                .sum();
            widths[flexible] = self.width - others;
            // Not enough room: the others give way, the panel before the side bar.
            for giver in [Column::Panel, Column::SideBar] {
                let short = mins[flexible] - widths[flexible];
                if short <= 0.0 {
                    break;
                }
                if let Some(index) = columns
                    .iter()
                    .position(|column| *column == giver)
                    .filter(|index| *index != flexible)
                {
                    let give = short.min(widths[index] - mins[index]).max(0.0);
                    widths[index] -= give;
                    widths[flexible] += give;
                }
            }
            widths[flexible] = widths[flexible].max(0.0);
        }

        let mut parts = Parts {
            activity_bar: None,
            side_bar: None,
            editor: None,
            panel: None,
            status_bar: self.status_bar.then(|| {
                Rect::new(
                    0.0,
                    self.height - STATUS_BAR_HEIGHT,
                    self.width,
                    STATUS_BAR_HEIGHT,
                )
            }),
            sashes: Vec::new(),
            side_bar_width: None,
            panel_size: None,
        };
        // Toward the editor: right of the parts on the left, left of those on the right.
        let inward = match self.side_bar_side {
            Side::Left => Edge::Right,
            Side::Right => Edge::Left,
        };
        let mut x = 0.0;
        for (index, column) in columns.iter().enumerate() {
            let bounds = Rect::new(x, top, widths[index], middle_height);
            // A sash on the line before this column resizes the side bar or the panel next to
            // it. The line at the activity bar is the hidden side bar's.
            if index > 0 {
                let before = columns[index - 1];
                let target = match (before, column) {
                    (Column::ActivityBar, _) | (_, Column::ActivityBar) => None,
                    (Column::SideBar, _) | (_, Column::SideBar) => Some(SashTarget::SideBar),
                    (Column::Panel, _) | (_, Column::Panel) => Some(SashTarget::Panel),
                    _ => None,
                };
                if let Some(target) = target {
                    let grows_toward = if matches!(
                        (before, target),
                        (Column::SideBar, SashTarget::SideBar) | (Column::Panel, SashTarget::Panel)
                    ) {
                        GrowDirection::Forward
                    } else {
                        GrowDirection::Back
                    };
                    parts.sashes.push(Sash {
                        target,
                        vertical: true,
                        bounds: vertical_sash(x, self.width, top, middle_height),
                        grows_toward,
                    });
                }
            }
            match column {
                Column::ActivityBar => {
                    parts.activity_bar = Some(Part {
                        bounds,
                        border: Some(inward),
                    });
                }
                Column::SideBar => {
                    parts.side_bar_width = Some(widths[index]);
                    parts.side_bar = Some(Part {
                        bounds,
                        border: Some(inward),
                    });
                }
                Column::Panel => {
                    parts.panel_size = Some(widths[index]);
                    let position =
                        vertical_panel.map_or(PanelLocation::Left, |panel| panel.position);
                    parts.panel = Some(Part {
                        bounds,
                        border: Some(panel_border(position)),
                    });
                }
                Column::Editor => {
                    self.lay_out_editor_column(bounds, horizontal_panel, &mut parts);
                }
            }
            x += widths[index];
        }

        // A hidden side bar can be dragged out of the line where it would be.
        if self.side_bar.is_none() {
            let activity_bar = if self.activity_bar {
                ACTIVITY_BAR_WIDTH
            } else {
                0.0
            };
            let (edge, grows_toward) = match self.side_bar_side {
                Side::Left => (activity_bar, GrowDirection::Forward),
                Side::Right => (self.width - activity_bar, GrowDirection::Back),
            };
            parts.sashes.push(Sash {
                target: SashTarget::SideBar,
                vertical: true,
                bounds: vertical_sash(edge, self.width, top, middle_height),
                grows_toward,
            });
        }
        parts
    }

    /// The editor, with the panel above or below it.
    fn lay_out_editor_column(&self, cell: Rect, panel: Option<PanelInput>, parts: &mut Parts) {
        let Some(panel) = panel else {
            parts.editor = Some(Part {
                bounds: cell,
                border: None,
            });
            return;
        };
        if panel.maximized {
            parts.panel_size = Some(panel.size);
            parts.panel = Some(Part {
                bounds: cell,
                border: Some(panel_border(panel.position)),
            });
            return;
        }
        let below = panel.position == PanelLocation::Bottom;
        let mut size = panel.size.max(PANEL_MIN_HEIGHT);
        // The editor gives way first.
        let room = cell.height - EDITOR_MIN_HEIGHT;
        if size > room {
            size = room.max(PANEL_MIN_HEIGHT);
        }
        parts.panel_size = Some(size);
        let editor_height = (cell.height - size).max(0.0);
        let (editor, panel_bounds) = if below {
            (
                Rect::new(cell.x, cell.y, cell.width, editor_height),
                Rect::new(cell.x, cell.y + editor_height, cell.width, size),
            )
        } else {
            (
                Rect::new(cell.x, cell.y + size, cell.width, editor_height),
                Rect::new(cell.x, cell.y, cell.width, size),
            )
        };
        parts.editor = Some(Part {
            bounds: editor,
            border: None,
        });
        parts.panel = Some(Part {
            bounds: panel_bounds,
            border: Some(panel_border(panel.position)),
        });
        // On the line between them, as wide as they are.
        let line = if below { panel_bounds.y } else { editor.y };
        parts.sashes.push(Sash {
            target: SashTarget::Panel,
            vertical: false,
            bounds: Rect::new(cell.x, line - SASH_SIZE / 2.0, cell.width, SASH_SIZE),
            grows_toward: if below {
                GrowDirection::Back
            } else {
                GrowDirection::Forward
            },
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(width: f32, height: f32) -> LayoutInput {
        LayoutInput {
            width,
            height,
            activity_bar: true,
            status_bar: true,
            side_bar: Some(default_side_bar_width(width)),
            side_bar_side: Side::Left,
            panel: None,
        }
    }

    fn panel(position: PanelLocation, size: f32) -> Option<PanelInput> {
        Some(PanelInput {
            position,
            size,
            maximized: false,
        })
    }

    #[test]
    fn a_new_window_has_vs_codes_parts() {
        // VS Code 1.150.0 at 1200 by 800: title 35, status 22, so 743 in between.
        let parts = window(1200.0, 800.0).layout();
        assert_eq!(
            parts.activity_bar,
            Some(Part {
                bounds: Rect::new(0.0, 35.0, 48.0, 743.0),
                border: Some(Edge::Right),
            })
        );
        assert_eq!(
            parts.side_bar,
            Some(Part {
                bounds: Rect::new(48.0, 35.0, 300.0, 743.0),
                border: Some(Edge::Right),
            })
        );
        assert_eq!(
            parts.editor,
            Some(Part {
                bounds: Rect::new(348.0, 35.0, 852.0, 743.0),
                border: None,
            })
        );
        assert_eq!(parts.panel, None);
        assert_eq!(parts.status_bar, Some(Rect::new(0.0, 778.0, 1200.0, 22.0)));
        // The side bar's sash, centered on the line before the editor.
        assert_eq!(
            parts.sashes,
            [Sash {
                target: SashTarget::SideBar,
                vertical: true,
                bounds: Rect::new(346.0, 35.0, 4.0, 743.0),
                grows_toward: GrowDirection::Forward,
            }]
        );
    }

    #[test]
    fn the_panel_below_shares_the_editors_column() {
        let mut input = window(1200.0, 800.0);
        let size = default_panel_size(PanelLocation::Bottom, 1200.0, 800.0);
        input.panel = panel(PanelLocation::Bottom, size);
        let parts = input.layout();
        assert_eq!(
            parts.editor.unwrap().bounds,
            Rect::new(348.0, 35.0, 852.0, 477.0)
        );
        let panel = parts.panel.unwrap();
        assert_eq!(panel.bounds, Rect::new(348.0, 512.0, 852.0, 266.0));
        assert_eq!(panel.border, Some(Edge::Top));
        assert_eq!(parts.panel_size, Some(266.0));
        let sash = parts.sashes[1];
        assert_eq!(sash.target, SashTarget::Panel);
        assert_eq!(sash.bounds, Rect::new(348.0, 510.0, 852.0, 4.0));
        assert_eq!(sash.grows_toward, GrowDirection::Back);
    }

    #[test]
    fn the_panel_above_has_its_border_below() {
        let mut input = window(1200.0, 800.0);
        input.panel = panel(PanelLocation::Top, 200.0);
        let parts = input.layout();
        let panel = parts.panel.unwrap();
        assert_eq!(panel.bounds, Rect::new(348.0, 35.0, 852.0, 200.0));
        assert_eq!(panel.border, Some(Edge::Bottom));
        assert_eq!(
            parts.editor.unwrap().bounds,
            Rect::new(348.0, 235.0, 852.0, 543.0)
        );
        assert_eq!(parts.sashes[1].bounds, Rect::new(348.0, 233.0, 852.0, 4.0));
        assert_eq!(parts.sashes[1].grows_toward, GrowDirection::Forward);
    }

    #[test]
    fn a_maximized_panel_takes_the_editors_place() {
        let mut input = window(1200.0, 800.0);
        input.panel = Some(PanelInput {
            maximized: true,
            ..panel(PanelLocation::Bottom, 266.0).unwrap()
        });
        let parts = input.layout();
        assert_eq!(parts.editor, None);
        assert_eq!(
            parts.panel.unwrap().bounds,
            Rect::new(348.0, 35.0, 852.0, 743.0)
        );
        assert_eq!(parts.sashes.len(), 1);
    }

    #[test]
    fn on_the_right_the_side_bar_keeps_the_activity_bar_outside() {
        let mut input = window(1200.0, 800.0);
        input.side_bar_side = Side::Right;
        let parts = input.layout();
        assert_eq!(
            parts.editor.unwrap().bounds,
            Rect::new(0.0, 35.0, 852.0, 743.0)
        );
        assert_eq!(
            parts.side_bar,
            Some(Part {
                bounds: Rect::new(852.0, 35.0, 300.0, 743.0),
                border: Some(Edge::Left),
            })
        );
        assert_eq!(
            parts.activity_bar,
            Some(Part {
                bounds: Rect::new(1152.0, 35.0, 48.0, 743.0),
                border: Some(Edge::Left),
            })
        );
        assert_eq!(parts.sashes[0].bounds, Rect::new(850.0, 35.0, 4.0, 743.0));
        assert_eq!(parts.sashes[0].grows_toward, GrowDirection::Back);
    }

    #[test]
    fn a_panel_beside_the_editor_has_its_own_column() {
        let mut input = window(1200.0, 800.0);
        input.panel = panel(PanelLocation::Right, 400.0);
        let parts = input.layout();
        assert_eq!(
            parts.editor.unwrap().bounds,
            Rect::new(348.0, 35.0, 452.0, 743.0)
        );
        assert_eq!(
            parts.panel,
            Some(Part {
                bounds: Rect::new(800.0, 35.0, 400.0, 743.0),
                border: Some(Edge::Left),
            })
        );
        let sash = parts.sashes[1];
        assert_eq!((sash.target, sash.bounds.x), (SashTarget::Panel, 798.0));
        assert_eq!(sash.grows_toward, GrowDirection::Back);
    }

    #[test]
    fn without_the_bars_the_editor_fills_the_window() {
        let mut input = window(1200.0, 800.0);
        input.activity_bar = false;
        input.status_bar = false;
        input.side_bar = None;
        let parts = input.layout();
        assert_eq!(parts.activity_bar, None);
        assert_eq!(parts.status_bar, None);
        assert_eq!(
            parts.editor.unwrap().bounds,
            Rect::new(0.0, 35.0, 1200.0, 765.0)
        );
        // The hidden side bar's sash, at the window's edge.
        assert_eq!(parts.sashes[0].bounds, Rect::new(0.0, 35.0, 4.0, 765.0));
    }

    #[test]
    fn a_hidden_side_bar_leaves_its_sash_at_the_activity_bar() {
        let mut input = window(1200.0, 800.0);
        input.side_bar = None;
        let parts = input.layout();
        assert_eq!(
            parts.editor.unwrap().bounds,
            Rect::new(48.0, 35.0, 1152.0, 743.0)
        );
        assert_eq!(parts.sashes.len(), 1);
        assert_eq!(parts.sashes[0].bounds, Rect::new(46.0, 35.0, 4.0, 743.0));
        // On the right, the same.
        input.side_bar_side = Side::Right;
        let parts = input.layout();
        assert_eq!(
            parts.activity_bar.unwrap().bounds,
            Rect::new(1152.0, 35.0, 48.0, 743.0)
        );
        assert_eq!(
            parts.editor.unwrap().bounds,
            Rect::new(0.0, 35.0, 1152.0, 743.0)
        );
        assert_eq!(parts.sashes.len(), 1);
        assert_eq!(parts.sashes[0].bounds, Rect::new(1150.0, 35.0, 4.0, 743.0));
    }

    #[test]
    fn no_panel_sash_lies_beside_the_activity_bar() {
        for (side, position, line) in [
            (Side::Left, PanelLocation::Left, 48.0),
            (Side::Right, PanelLocation::Right, 1152.0),
        ] {
            let mut input = window(1200.0, 800.0);
            input.side_bar_side = side;
            input.side_bar = None;
            input.panel = panel(position, 300.0);
            let parts = input.layout();
            // The line at the activity bar is the hidden side bar's; the panel's sash is the
            // one at the editor.
            let at_line: Vec<_> = parts
                .sashes
                .iter()
                .filter(|sash| sash.bounds.x == line - SASH_SIZE / 2.0)
                .map(|sash| sash.target)
                .collect();
            assert_eq!(at_line, [SashTarget::SideBar], "{side:?}");
            let panel_sashes: Vec<_> = parts
                .sashes
                .iter()
                .filter(|sash| sash.target == SashTarget::Panel)
                .collect();
            assert_eq!(panel_sashes.len(), 1, "{side:?}");
            let expected = match side {
                Side::Left => GrowDirection::Forward,
                Side::Right => GrowDirection::Back,
            };
            // The panel's sash is at the editor: dragging into the editor grows it.
            assert_eq!(panel_sashes[0].grows_toward, expected, "{side:?}");
        }
    }

    #[test]
    fn a_panel_beside_the_editor_is_at_least_300_wide() {
        for position in [PanelLocation::Left, PanelLocation::Right] {
            let mut input = window(1200.0, 800.0);
            input.panel = panel(position, 100.0);
            let parts = input.layout();
            assert_eq!(parts.panel_size, Some(PANEL_MIN_WIDTH), "{position:?}");
            assert_eq!(parts.panel.unwrap().bounds.width, 300.0, "{position:?}");
        }
    }

    #[test]
    fn a_small_window_shrinks_the_editor_then_the_side_bar() {
        let mut input = window(500.0, 400.0);
        input.side_bar = Some(300.0);
        let parts = input.layout();
        assert_eq!(parts.editor.unwrap().bounds.width, 220.0);
        assert_eq!(parts.side_bar_width, Some(500.0 - 48.0 - 220.0));
        input.width = 400.0;
        let parts = input.layout();
        assert_eq!(parts.side_bar_width, Some(SIDE_BAR_MIN_WIDTH));
        input.side_bar = Some(50.0);
        assert_eq!(input.layout().side_bar_width, Some(SIDE_BAR_MIN_WIDTH));
    }

    #[test]
    fn a_short_window_shrinks_the_editor_before_the_panel() {
        let mut input = window(1200.0, 400.0);
        input.panel = panel(PanelLocation::Bottom, 300.0);
        let parts = input.layout();
        // 343 between the bars; the editor keeps 70.
        assert_eq!(parts.panel_size, Some(343.0 - 70.0));
        input.panel = panel(PanelLocation::Bottom, 10.0);
        assert_eq!(input.layout().panel_size, Some(PANEL_MIN_HEIGHT));
    }

    #[test]
    fn defaults_follow_the_window() {
        assert_eq!(default_side_bar_width(1000.0), 250.0);
        assert_eq!(default_side_bar_width(2000.0), 300.0);
        assert_eq!(
            default_panel_size(PanelLocation::Bottom, 1200.0, 800.0),
            266.0
        );
        assert_eq!(
            default_panel_size(PanelLocation::Left, 1200.0, 800.0),
            300.0
        );
    }
}
