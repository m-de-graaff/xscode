//! The panel's content: no views yet, so only its title area with its two actions, Maximize
//! Panel (Restore Panel while maximized) and Hide Panel. Sizes from VS Code 1.150.0 with Modern UI
//! (`contrib/modernUI/browser/media/padding.css`, `actionbar.css`): a 32 px title, 4 px in from
//! the sides; 22 px buttons with 4 px corners and 16 px icons, 4 px apart.

use gpui::{Div, ParentElement, Stateful, Styled, div, prelude::*, px, rgba, svg};

use crate::colors::Colors;
use crate::icons;

pub const TITLE_HEIGHT: f32 = 32.0;
const TITLE_PADDING: f32 = 4.0;
pub const BUTTON_SIZE: f32 = 22.0;
const BUTTON_ICON: f32 = 16.0;
const BUTTON_GAP: f32 = 4.0;
const BUTTON_RADIUS: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelAction {
    Maximize,
    Close,
}

impl PanelAction {
    pub fn name(self) -> &'static str {
        match self {
            PanelAction::Maximize => "panel-maximize",
            PanelAction::Close => "panel-close",
        }
    }

    fn icon(self, maximized: bool) -> &'static str {
        match (self, maximized) {
            (PanelAction::Maximize, false) => icons::MAXIMIZE,
            (PanelAction::Maximize, true) => icons::RESTORE,
            (PanelAction::Close, _) => icons::CLOSE,
        }
    }
}

/// An action's button.
pub fn button(action: PanelAction, maximized: bool, colors: &Colors) -> Stateful<Div> {
    let name = action.name();
    let hover = colors.toolbar_hover;
    div()
        .id(name)
        .debug_selector(move || name.into())
        .flex_none()
        .size(px(BUTTON_SIZE))
        .rounded(px(BUTTON_RADIUS))
        .flex()
        .items_center()
        .justify_center()
        .hover(move |style| style.bg(rgba(hover)))
        .child(
            svg()
                .data(action.icon(maximized).as_bytes())
                .size(px(BUTTON_ICON))
                .text_color(rgba(colors.icon)),
        )
}

/// The panel: its title with `buttons` at the right.
pub fn panel(buttons: Vec<Stateful<Div>>) -> Div {
    div().size_full().flex().flex_col().child(
        div()
            .debug_selector(|| "panel-title".into())
            .flex_none()
            .h(px(TITLE_HEIGHT))
            .px(px(TITLE_PADDING))
            .flex()
            .flex_row()
            .items_center()
            .justify_end()
            .gap(px(BUTTON_GAP))
            .children(buttons),
    )
}
