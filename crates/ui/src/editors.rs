//! The editor area: its groups, their tabs and the grid they are laid out in.

pub mod area;
pub mod centered;
pub mod dnd;
pub mod grid;
pub mod group_model;
pub mod groups;
pub mod labels;
pub mod menu;
pub mod navigation;
pub mod open_editors;
pub mod panes;
pub mod part;
pub mod restore;

#[cfg(test)]
pub(crate) mod tests;
