//! Where each part of the window goes, as VS Code 1.150.0 lays out a window with Modern UI
//! (`workbench.experimental.modernUI`, on by default): the activity bar, side bar, editor and panel
//! are cards with a 4 px gap around them, on the shell's background. Sources, under
//! `.opensrc/vscode/src/vs`:
//!
//! - `platform/window/common/window.ts`: the title bar, 35 px (`DEFAULT_CUSTOM_TITLEBAR_HEIGHT`).
//! - `workbench/browser/parts/statusbar/statusbarPart.ts`: the status bar, 22 px and 6 more below
//!   with floating panels.
//! - `workbench/browser/parts/activitybar/activitybarPart.ts`: the activity bar's cell, 36 px of
//!   items, an 8 px lane and the 4 px gap: 48 px.
//! - `workbench/services/layout/browser/layoutService.ts` and `contrib/modernUI/browser/media/
//!   floatingPanels.css`: a 4 px gap at the window's edges and between parts, none below the title
//!   bar, and none between the activity bar and the side bar, whose cards meet; 8 px corners.
//! - `workbench/browser/parts/sidebar/sidebarPart.ts` (170 px at least), `parts/panel/panelPart.ts`
//!   (77 px high or 300 px wide at least), `parts/editor/editor.ts` (220 by 70 at least).
//! - `workbench/browser/layout.ts`: a new window's side bar is `min(300, width / 4)` wide and its
//!   panel a third of the height or a quarter of the width.
//!
//! The size of a part is the size of its cell: its card with the gaps it keeps. A card has a 1 px
//! border inside it. The grid's sashes lie in the gaps.

use settings::PanelLocation;

pub const TITLE_BAR_HEIGHT: f32 = 35.0;
/// The bar's 22 px and 6 below them.
pub const STATUS_BAR_HEIGHT: f32 = 28.0;
pub const ACTIVITY_BAR_WIDTH: f32 = 48.0;
/// Between cards, and between a card and the window's edge.
pub const GAP: f32 = 4.0;
pub const CARD_RADIUS: f32 = 8.0;
pub const BORDER: f32 = 1.0;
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

    /// The rectangle with these margins taken off.
    fn inset(&self, margins: Margins) -> Rect {
        Rect::new(
            self.x + margins.left,
            self.y + margins.top,
            (self.width - margins.left - margins.right).max(0.0),
            (self.height - margins.top - margins.bottom).max(0.0),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Margins {
    top: f32,
    right: f32,
    bottom: f32,
    left: f32,
}

/// The radius of each corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corners {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl Corners {
    const ROUND: Corners = Corners {
        top_left: CARD_RADIUS,
        top_right: CARD_RADIUS,
        bottom_right: CARD_RADIUS,
        bottom_left: CARD_RADIUS,
    };

    /// Square on one side, where the card meets another.
    fn square(side: Side) -> Corners {
        match side {
            Side::Left => Corners {
                top_left: 0.0,
                bottom_left: 0.0,
                ..Corners::ROUND
            },
            Side::Right => Corners {
                top_right: 0.0,
                bottom_right: 0.0,
                ..Corners::ROUND
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// A part drawn as a card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Card {
    pub bounds: Rect,
    pub corners: Corners,
    /// The side where the side bar meets the activity bar: the activity bar's border is the line
    /// between them, and the side bar has none there.
    pub seam: Option<Side>,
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
    /// The gap it lies in, as long as the cards beside it.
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
    pub activity_bar: Option<Card>,
    pub side_bar: Option<Card>,
    /// `None` while the panel is maximized.
    pub editor: Option<Card>,
    pub panel: Option<Card>,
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

/// The smallest cell of a card: its content, its border and its gaps.
fn min_cell(content: f32, before: f32, after: f32) -> f32 {
    content + 2.0 * BORDER + before + after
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

        // The gap before each column: none between the activity bar and the side bar. A gap
        // before the activity bar on the right belongs to the column before it, so that its card
        // is as wide on either side.
        let gap_before = |index: usize| -> f32 {
            if index == 0 {
                return GAP;
            }
            let pair = (columns[index - 1], columns[index]);
            match pair {
                (Column::ActivityBar, Column::SideBar) | (Column::SideBar, Column::ActivityBar) => {
                    0.0
                }
                (_, Column::ActivityBar) => 0.0,
                _ => GAP,
            }
        };
        let gap_after = |index: usize| {
            if index + 1 == columns.len() {
                return GAP;
            }
            match (columns[index], columns[index + 1]) {
                (Column::SideBar, Column::ActivityBar) => 0.0,
                (_, Column::ActivityBar) => GAP,
                _ => 0.0,
            }
        };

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
            .enumerate()
            .map(|(index, column)| match column {
                Column::ActivityBar => ACTIVITY_BAR_WIDTH,
                Column::SideBar => SIDE_BAR_MIN_WIDTH,
                // As VS Code's grid, the panel's least size counts its gaps (`panelPart.ts`).
                Column::Panel => PANEL_MIN_WIDTH,
                Column::Editor => min_cell(EDITOR_MIN_WIDTH, gap_before(index), gap_after(index)),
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
        let has_side_bar = columns.contains(&Column::SideBar);
        let mut x = 0.0;
        for (index, column) in columns.iter().enumerate() {
            let cell = Rect::new(x, top, widths[index], middle_height);
            let margins = Margins {
                top: 0.0,
                right: gap_after(index),
                bottom: GAP,
                left: gap_before(index),
            };
            // A sash in the gap before this column resizes the side bar or the panel next to it.
            // The gap at the activity bar is the hidden side bar's.
            if index > 0 {
                let before = columns[index - 1];
                let target = match (before, column) {
                    (Column::SideBar, _) | (_, Column::SideBar) => Some(SashTarget::SideBar),
                    (Column::ActivityBar, _) | (_, Column::ActivityBar) => None,
                    (Column::Panel, _) | (_, Column::Panel) => Some(SashTarget::Panel),
                    _ => None,
                };
                let target = target.filter(|_| gap_before(index) > 0.0);
                if let Some(target) = target {
                    let grows_toward = if matches!(before, Column::SideBar | Column::Panel)
                        && target_matches(before, target)
                    {
                        GrowDirection::Forward
                    } else {
                        GrowDirection::Back
                    };
                    parts.sashes.push(Sash {
                        target,
                        vertical: true,
                        bounds: Rect::new(x, top, SASH_SIZE, middle_height - GAP),
                        grows_toward,
                    });
                }
            }
            match column {
                Column::ActivityBar => {
                    let toward_side_bar = match self.side_bar_side {
                        Side::Left => Side::Right,
                        Side::Right => Side::Left,
                    };
                    parts.activity_bar = Some(Card {
                        bounds: cell.inset(margins),
                        corners: if has_side_bar {
                            Corners::square(toward_side_bar)
                        } else {
                            Corners::ROUND
                        },
                        seam: None,
                    });
                }
                Column::SideBar => {
                    parts.side_bar_width = Some(widths[index]);
                    let seam = self.activity_bar.then_some(self.side_bar_side);
                    parts.side_bar = Some(Card {
                        bounds: cell.inset(margins),
                        corners: seam.map_or(Corners::ROUND, Corners::square),
                        seam,
                    });
                }
                Column::Panel => {
                    parts.panel_size = Some(widths[index]);
                    parts.panel = Some(Card {
                        bounds: cell.inset(margins),
                        corners: Corners::ROUND,
                        seam: None,
                    });
                }
                Column::Editor => {
                    self.lay_out_editor_column(cell, margins, horizontal_panel, &mut parts);
                }
            }
            x += widths[index];
        }

        // A hidden side bar can be dragged out of the gap where it would be.
        if self.side_bar.is_none() {
            let (edge, grows_toward) = match self.side_bar_side {
                Side::Left => (
                    if self.activity_bar {
                        ACTIVITY_BAR_WIDTH
                    } else {
                        0.0
                    },
                    GrowDirection::Forward,
                ),
                Side::Right => (
                    self.width
                        - if self.activity_bar {
                            ACTIVITY_BAR_WIDTH
                        } else {
                            0.0
                        }
                        - SASH_SIZE,
                    GrowDirection::Back,
                ),
            };
            parts.sashes.push(Sash {
                target: SashTarget::SideBar,
                vertical: true,
                bounds: Rect::new(edge, top, SASH_SIZE, middle_height - GAP),
                grows_toward,
            });
        }
        parts
    }

    /// The editor, with the panel above or below it.
    fn lay_out_editor_column(
        &self,
        cell: Rect,
        margins: Margins,
        panel: Option<PanelInput>,
        parts: &mut Parts,
    ) {
        let Some(panel) = panel else {
            parts.editor = Some(Card {
                bounds: cell.inset(margins),
                corners: Corners::ROUND,
                seam: None,
            });
            return;
        };
        if panel.maximized {
            parts.panel_size = Some(panel.size);
            parts.panel = Some(Card {
                bounds: cell.inset(margins),
                corners: Corners::ROUND,
                seam: None,
            });
            return;
        }
        let below = panel.position == PanelLocation::Bottom;
        // Below: the editor keeps no gap at its bottom, the panel one at its top and its bottom.
        // Above: the panel keeps none, the editor one at its top and its bottom.
        let editor_gaps = if below { (0.0, 0.0) } else { (GAP, GAP) };
        // As VS Code's grid, the panel's least size counts its gaps (`panelPart.ts`).
        let panel_min = PANEL_MIN_HEIGHT;
        let editor_min = min_cell(EDITOR_MIN_HEIGHT, editor_gaps.0, editor_gaps.1);
        let mut size = panel.size.max(panel_min);
        // The editor gives way first.
        let room = cell.height - editor_min;
        if size > room {
            size = room.max(panel_min);
        }
        parts.panel_size = Some(size);
        let editor_height = (cell.height - size).max(0.0);
        let (editor_cell, panel_cell) = if below {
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
        let editor_margins = Margins {
            top: if below { 0.0 } else { GAP },
            bottom: if below { 0.0 } else { GAP },
            ..margins
        };
        let panel_margins = Margins {
            top: if below { GAP } else { 0.0 },
            bottom: if below { GAP } else { 0.0 },
            ..margins
        };
        parts.editor = Some(Card {
            bounds: editor_cell.inset(editor_margins),
            corners: Corners::ROUND,
            seam: None,
        });
        let panel_card = panel_cell.inset(panel_margins);
        parts.panel = Some(Card {
            bounds: panel_card,
            corners: Corners::ROUND,
            seam: None,
        });
        // In the gap between them, as wide as the cards.
        let sash_y = if below { panel_cell.y } else { editor_cell.y };
        parts.sashes.push(Sash {
            target: SashTarget::Panel,
            vertical: false,
            bounds: Rect::new(panel_card.x, sash_y, panel_card.width, SASH_SIZE),
            grows_toward: if below {
                GrowDirection::Back
            } else {
                GrowDirection::Forward
            },
        });
    }
}

fn target_matches(column: Column, target: SashTarget) -> bool {
    matches!(
        (column, target),
        (Column::SideBar, SashTarget::SideBar) | (Column::Panel, SashTarget::Panel)
    )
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

    fn bottom_panel(size: f32) -> Option<PanelInput> {
        Some(PanelInput {
            position: PanelLocation::Bottom,
            size,
            maximized: false,
        })
    }

    #[test]
    fn a_new_window_has_vs_codes_cards() {
        // VS Code 1.150.0 at 1200 by 800: title 35, status 28, so 737 in between.
        let parts = window(1200.0, 800.0).layout();
        let activity_bar = parts.activity_bar.unwrap();
        assert_eq!(activity_bar.bounds, Rect::new(4.0, 35.0, 44.0, 733.0));
        assert_eq!(activity_bar.corners, Corners::square(Side::Right));
        let side_bar = parts.side_bar.unwrap();
        assert_eq!(side_bar.bounds, Rect::new(48.0, 35.0, 300.0, 733.0));
        assert_eq!(side_bar.seam, Some(Side::Left));
        assert_eq!(side_bar.corners, Corners::square(Side::Left));
        let editor = parts.editor.unwrap();
        assert_eq!(editor.bounds, Rect::new(352.0, 35.0, 844.0, 733.0));
        assert_eq!(editor.corners, Corners::ROUND);
        assert_eq!(parts.panel, None);
        assert_eq!(parts.status_bar, Some(Rect::new(0.0, 772.0, 1200.0, 28.0)));
        // The side bar's sash fills the gap before the editor.
        assert_eq!(
            parts.sashes,
            [Sash {
                target: SashTarget::SideBar,
                vertical: true,
                bounds: Rect::new(348.0, 35.0, 4.0, 733.0),
                grows_toward: GrowDirection::Forward,
            }]
        );
    }

    #[test]
    fn the_panel_below_shares_the_editors_column() {
        let mut input = window(1200.0, 800.0);
        input.panel = bottom_panel(default_panel_size(PanelLocation::Bottom, 1200.0, 800.0));
        let parts = input.layout();
        // 266 high: the editor's cell is 737 - 266 = 471, with no gap below it.
        assert_eq!(
            parts.editor.unwrap().bounds,
            Rect::new(352.0, 35.0, 844.0, 471.0)
        );
        assert_eq!(
            parts.panel.unwrap().bounds,
            Rect::new(352.0, 510.0, 844.0, 258.0)
        );
        assert_eq!(parts.panel_size, Some(266.0));
        let sash = parts.sashes[1];
        assert_eq!(sash.target, SashTarget::Panel);
        assert_eq!(sash.bounds, Rect::new(352.0, 506.0, 844.0, 4.0));
        assert_eq!(sash.grows_toward, GrowDirection::Back);
    }

    #[test]
    fn the_panel_above_keeps_the_gap_at_the_editor() {
        let mut input = window(1200.0, 800.0);
        input.panel = Some(PanelInput {
            position: PanelLocation::Top,
            size: 200.0,
            maximized: false,
        });
        let parts = input.layout();
        assert_eq!(
            parts.panel.unwrap().bounds,
            Rect::new(352.0, 35.0, 844.0, 200.0)
        );
        assert_eq!(
            parts.editor.unwrap().bounds,
            Rect::new(352.0, 239.0, 844.0, 529.0)
        );
        assert_eq!(parts.sashes[1].bounds, Rect::new(352.0, 235.0, 844.0, 4.0));
        assert_eq!(parts.sashes[1].grows_toward, GrowDirection::Forward);
    }

    #[test]
    fn a_maximized_panel_takes_the_editors_place() {
        let mut input = window(1200.0, 800.0);
        input.panel = Some(PanelInput {
            maximized: true,
            ..bottom_panel(266.0).unwrap()
        });
        let parts = input.layout();
        assert_eq!(parts.editor, None);
        assert_eq!(
            parts.panel.unwrap().bounds,
            Rect::new(352.0, 35.0, 844.0, 733.0)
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
            Rect::new(4.0, 35.0, 848.0, 733.0)
        );
        let side_bar = parts.side_bar.unwrap();
        assert_eq!(side_bar.bounds, Rect::new(856.0, 35.0, 296.0, 733.0));
        assert_eq!(side_bar.seam, Some(Side::Right));
        let activity_bar = parts.activity_bar.unwrap();
        assert_eq!(activity_bar.bounds, Rect::new(1152.0, 35.0, 44.0, 733.0));
        assert_eq!(activity_bar.corners, Corners::square(Side::Left));
        assert_eq!(parts.sashes[0].bounds, Rect::new(852.0, 35.0, 4.0, 733.0));
        assert_eq!(parts.sashes[0].grows_toward, GrowDirection::Back);
    }

    #[test]
    fn a_panel_beside_the_editor_has_its_own_column() {
        let mut input = window(1200.0, 800.0);
        input.panel = Some(PanelInput {
            position: PanelLocation::Right,
            size: 400.0,
            maximized: false,
        });
        let parts = input.layout();
        assert_eq!(
            parts.editor.unwrap().bounds,
            Rect::new(352.0, 35.0, 448.0, 733.0)
        );
        assert_eq!(
            parts.panel.unwrap().bounds,
            Rect::new(804.0, 35.0, 392.0, 733.0)
        );
        let sash = parts.sashes[1];
        assert_eq!((sash.target, sash.bounds.x), (SashTarget::Panel, 800.0));
        assert_eq!(sash.grows_toward, GrowDirection::Back);
    }

    #[test]
    fn without_the_bars_the_cards_keep_their_gaps() {
        let mut input = window(1200.0, 800.0);
        input.activity_bar = false;
        input.status_bar = false;
        input.side_bar = None;
        let parts = input.layout();
        assert_eq!(parts.activity_bar, None);
        assert_eq!(parts.status_bar, None);
        assert_eq!(
            parts.editor.unwrap().bounds,
            Rect::new(4.0, 35.0, 1192.0, 761.0)
        );
        // The hidden side bar's sash, at the window's edge.
        assert_eq!(parts.sashes[0].bounds, Rect::new(0.0, 35.0, 4.0, 761.0));
    }

    #[test]
    fn a_hidden_side_bar_rounds_the_activity_bar() {
        let mut input = window(1200.0, 800.0);
        input.side_bar = None;
        let parts = input.layout();
        assert_eq!(parts.activity_bar.unwrap().corners, Corners::ROUND);
        assert_eq!(
            parts.editor.unwrap().bounds,
            Rect::new(52.0, 35.0, 1144.0, 733.0)
        );
        assert_eq!(parts.sashes[0].bounds, Rect::new(48.0, 35.0, 4.0, 733.0));
    }

    #[test]
    fn on_the_right_a_hidden_side_bar_leaves_the_activity_bar_as_wide() {
        let mut input = window(1200.0, 800.0);
        input.side_bar_side = Side::Right;
        input.side_bar = None;
        let parts = input.layout();
        assert_eq!(
            parts.activity_bar.unwrap().bounds,
            Rect::new(1152.0, 35.0, 44.0, 733.0)
        );
        assert_eq!(
            parts.editor.unwrap().bounds,
            Rect::new(4.0, 35.0, 1144.0, 733.0)
        );
        // The hidden side bar's sash, in the gap between them.
        assert_eq!(parts.sashes.len(), 1);
        assert_eq!(parts.sashes[0].bounds, Rect::new(1148.0, 35.0, 4.0, 733.0));
    }

    #[test]
    fn no_panel_sash_lies_beside_the_activity_bar() {
        let panel = |position| {
            Some(PanelInput {
                position,
                size: 300.0,
                maximized: false,
            })
        };
        for (side, position, gap) in [
            (Side::Left, PanelLocation::Left, 48.0),
            (Side::Right, PanelLocation::Right, 1148.0),
        ] {
            let mut input = window(1200.0, 800.0);
            input.side_bar_side = side;
            input.side_bar = None;
            input.panel = panel(position);
            let parts = input.layout();
            // The gap at the activity bar is the hidden side bar's; the panel's sash is the
            // one at the editor.
            let at_gap: Vec<_> = parts
                .sashes
                .iter()
                .filter(|sash| sash.bounds.x == gap)
                .map(|sash| sash.target)
                .collect();
            assert_eq!(at_gap, [SashTarget::SideBar], "{side:?}");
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
    fn the_panels_least_size_counts_its_gaps_as_vs_code_does() {
        // VS Code 1.150.0 with the panel 300 wide beside the editor: a 296 px card on the left,
        // 292 on the right, where it keeps the gap at the window's edge too.
        for (position, card) in [(PanelLocation::Left, 296.0), (PanelLocation::Right, 292.0)] {
            let mut input = window(1200.0, 800.0);
            input.panel = Some(PanelInput {
                position,
                size: PANEL_MIN_WIDTH,
                maximized: false,
            });
            let parts = input.layout();
            assert_eq!(parts.panel_size, Some(300.0), "{position:?}");
            assert_eq!(parts.panel.unwrap().bounds.width, card, "{position:?}");
        }
    }

    #[test]
    fn a_small_window_shrinks_the_editor_then_the_side_bar() {
        let mut input = window(500.0, 400.0);
        input.side_bar = Some(300.0);
        let parts = input.layout();
        // The editor's least: 220 inside, its border and two gaps.
        assert_eq!(parts.editor.unwrap().bounds.width, 222.0);
        assert_eq!(parts.side_bar_width, Some(500.0 - 48.0 - 230.0));
        input.width = 400.0;
        let parts = input.layout();
        assert_eq!(parts.side_bar_width, Some(SIDE_BAR_MIN_WIDTH));
        input.side_bar = Some(50.0);
        assert_eq!(input.layout().side_bar_width, Some(SIDE_BAR_MIN_WIDTH));
    }

    #[test]
    fn a_short_window_shrinks_the_editor_before_the_panel() {
        let mut input = window(1200.0, 400.0);
        input.panel = bottom_panel(300.0);
        let parts = input.layout();
        // 337 between the bars; the editor keeps 70 inside and its border.
        assert_eq!(parts.panel_size, Some(337.0 - 72.0));
        // At least 77, its gaps counted.
        input.panel = bottom_panel(10.0);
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
