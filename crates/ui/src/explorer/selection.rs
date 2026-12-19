//! The explorer's focus and selection: the row with the keyboard, the rows selected, and the
//! anchor a range is selected from. Follows VS Code 1.150.0's `listWidget.ts`
//! (`MouseController`, `setAnchor`) and `listCommands.ts` (`navigate`, `updateFocus`): a click
//! selects one row, Ctrl+click adds or takes away one, Shift+click selects from the anchor; when
//! the keyboard moves the focus, a single selection that was on the focus follows it.
//! (MIT, Copyright (c) Microsoft Corporation.)

use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Selection {
    focused: Option<PathBuf>,
    /// In the order they were selected.
    selected: Vec<PathBuf>,
    anchor: Option<PathBuf>,
}

impl Selection {
    pub fn focused(&self) -> Option<&Path> {
        self.focused.as_deref()
    }

    pub fn selected(&self) -> &[PathBuf] {
        &self.selected
    }

    pub fn is_selected(&self, path: &Path) -> bool {
        self.selected.iter().any(|selected| selected == path)
    }

    /// A click, or the open file revealed: this row only, focused, and the anchor.
    pub fn set(&mut self, path: &Path) {
        self.focused = Some(path.to_owned());
        self.selected = vec![path.to_owned()];
        self.anchor = Some(path.to_owned());
    }

    /// A right-click on a selected row: it has the focus, and the selection stays.
    pub fn focus_only(&mut self, path: &Path) {
        self.focused = Some(path.to_owned());
    }

    /// A right-click below the rows: nothing has the focus, and the selection stays.
    pub fn unfocus(&mut self) {
        self.focused = None;
    }

    /// Ctrl+click: adds the row, or takes it away. It has the focus and is the anchor.
    pub fn toggle(&mut self, path: &Path) {
        if self.is_selected(path) {
            self.selected.retain(|selected| selected != path);
        } else {
            self.selected.push(path.to_owned());
        }
        self.focused = Some(path.to_owned());
        self.anchor = Some(path.to_owned());
    }

    /// Shift+click, or Shift+arrow after the focus moved there: the rows from the anchor to
    /// `path`. The anchor stays.
    pub fn select_range(&mut self, rows: &[PathBuf], path: &Path) {
        let anchor = self.anchor.clone().unwrap_or_else(|| path.to_owned());
        let (Some(from), Some(to)) = (index_of(rows, &anchor), index_of(rows, path)) else {
            self.set(path);
            return;
        };
        let (low, high) = (from.min(to), from.max(to));
        self.selected = rows[low..=high].to_vec();
        self.focused = Some(path.to_owned());
        self.anchor = Some(anchor);
    }

    /// The keyboard moved the focus: `updateFocus` and `navigate`. A selection of the focused row
    /// alone follows it; the anchor goes with the focus.
    pub fn move_focus(&mut self, path: &Path) {
        let follows = self.selected.len() <= 1
            && self.selected.first().map(PathBuf::as_path) == self.focused.as_deref()
            && self.focused.as_deref() != Some(path);
        self.focused = Some(path.to_owned());
        if follows {
            self.selected = vec![path.to_owned()];
        }
        self.anchor = Some(path.to_owned());
    }

    /// `list.selectAll`
    pub fn select_all(&mut self, rows: &[PathBuf]) {
        self.selected = rows.to_vec();
    }

    /// `list.clear`
    pub fn clear(&mut self) {
        self.selected.clear();
        self.focused = None;
        self.anchor = None;
    }

    /// Forgets rows that are gone, as after changes by other programs.
    pub fn retain(&mut self, rows: &[PathBuf]) {
        self.selected.retain(|path| rows.contains(path));
        let gone = |path: &mut Option<PathBuf>| {
            if path.as_ref().is_some_and(|path| !rows.contains(path)) {
                *path = None;
            }
        };
        gone(&mut self.focused);
        gone(&mut self.anchor);
    }
}

pub fn index_of(rows: &[PathBuf], path: &Path) -> Option<usize> {
    rows.iter().position(|row| row == path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<PathBuf> {
        ["a", "b", "c", "d"].iter().map(PathBuf::from).collect()
    }

    fn selected(selection: &Selection) -> Vec<&str> {
        let names = selection.selected().iter();
        names.map(|path| path.to_str().unwrap()).collect()
    }

    #[test]
    fn a_click_selects_one_and_ctrl_click_adds_or_takes_away() {
        let mut selection = Selection::default();
        selection.set(Path::new("b"));
        assert_eq!(selected(&selection), ["b"]);
        selection.toggle(Path::new("d"));
        assert_eq!(selected(&selection), ["b", "d"]);
        selection.toggle(Path::new("b"));
        assert_eq!(selected(&selection), ["d"]);
        assert_eq!(selection.focused(), Some(Path::new("b")));
    }

    #[test]
    fn shift_selects_from_the_anchor() {
        let rows = rows();
        let mut selection = Selection::default();
        selection.set(Path::new("c"));
        selection.select_range(&rows, Path::new("a"));
        assert_eq!(selected(&selection), ["a", "b", "c"]);
        // The anchor stays where the range began.
        selection.select_range(&rows, Path::new("d"));
        assert_eq!(selected(&selection), ["c", "d"]);
        assert_eq!(selection.focused(), Some(Path::new("d")));
    }

    #[test]
    fn a_single_selection_follows_the_keyboard_and_a_larger_one_stays() {
        let rows = rows();
        let mut selection = Selection::default();
        selection.set(Path::new("a"));
        selection.move_focus(Path::new("b"));
        assert_eq!(selected(&selection), ["b"]);
        selection.select_range(&rows, Path::new("c"));
        selection.move_focus(Path::new("d"));
        assert_eq!(selected(&selection), ["b", "c"]);
        assert_eq!(selection.focused(), Some(Path::new("d")));
    }

    #[test]
    fn rows_that_go_are_forgotten() {
        let mut selection = Selection::default();
        selection.set(Path::new("a"));
        selection.toggle(Path::new("b"));
        selection.retain(&[PathBuf::from("a")]);
        assert_eq!(selected(&selection), ["a"]);
        assert_eq!(selection.focused(), None);
    }
}
