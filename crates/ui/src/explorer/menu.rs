//! The explorer's context menu, with the items of VS Code 1.150.0's `MenuId.ExplorerContext`
//! (`fileActions.contribution.ts`, and `revealFileInOS` from `electron-browser`), in its groups:
//! New File, New Folder and Reveal in File Explorer; Cut, Copy and Paste; Copy Path and Copy
//! Relative Path; Rename and Delete. A right-click on a row focuses it and selects it unless it
//! is in the selection (`explorerView.ts` `onContextMenu`); the commands work on the selection
//! then, or on the row. One below the rows works on the folder. Copy Path follows
//! `resourcesToClipboard` (`fileCommands.ts`) and `labelService.ts` `getUriLabel`.
//! (MIT, Copyright (c) Microsoft Corporation.)

use std::path::{Path, PathBuf};

use gpui::{ClipboardItem, Context, Pixels, Point, Window};
use settings::PathSeparator;

use super::{Explorer, ExplorerEvent};
use crate::context_menu::{MenuItem, entries};
use crate::keymap;
use crate::previews::is_markdown_file;

/// `REVEAL_IN_OS_LABEL`
const REVEAL_LABEL: &str = if cfg!(windows) {
    "Reveal in File Explorer"
} else if cfg!(target_os = "macos") {
    "Reveal in Finder"
} else {
    "Open Containing Folder"
};

/// How a path is copied: from the folder with `relative`, else whole, with the drive letter in
/// capitals (`normalizeDriveLetter`), and with `separator` between names.
pub fn path_label(
    path: &Path,
    root: Option<&Path>,
    relative: bool,
    separator: PathSeparator,
) -> String {
    let separator = match separator {
        PathSeparator::Slash => '/',
        PathSeparator::Backslash => '\\',
        PathSeparator::Auto => std::path::MAIN_SEPARATOR,
    };
    let inside = root
        .filter(|_| relative)
        .and_then(|root| backend::relative(root, path));
    let text = match inside {
        Some(rest) => rest.to_string_lossy().into_owned(),
        None => {
            let mut text = path.to_string_lossy().into_owned();
            let bytes = text.as_bytes();
            if cfg!(windows) && bytes.len() >= 2 && bytes[1] == b':' {
                text[..1].make_ascii_uppercase();
            }
            text
        }
    };
    text.chars()
        .map(|c| if c == '/' || c == '\\' { separator } else { c })
        .collect()
}

impl Explorer {
    /// A right-click on the row of `path`, or below the rows.
    pub(super) fn open_menu(
        &mut self,
        path: Option<PathBuf>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.tree.as_ref().map(|tree| tree.root().to_owned()) else {
            return;
        };
        if self.edit.is_some() {
            return;
        }
        window.focus(&self.focus, cx);
        let rows = self.rows();
        let is_folder = path
            .as_ref()
            .is_none_or(|path| rows.iter().any(|row| row.path == *path && row.is_folder));
        self.menu_target = Some(match &path {
            Some(path) => {
                if self.selection.is_selected(path) {
                    self.selection.focus_only(path);
                } else {
                    self.selection.set(path);
                }
                self.selection.selected().to_vec()
            }
            None => {
                self.selection.unfocus();
                vec![root]
            }
        });
        let on_root = path.is_none();
        let context = [self.key_context()];
        let item = |label: &str, command: &'static str, enabled: bool| MenuItem {
            label: label.to_owned().into(),
            command,
            keys: keymap::label_for(command, &context, cx).map(Into::into),
            enabled,
            checked: false,
        };
        let mut navigation = Vec::new();
        let mut cut_copy_paste = Vec::new();
        let mut modification = Vec::new();
        if is_folder {
            navigation.push(item("New File...", "explorer.newFile", true));
            navigation.push(item("New Folder...", "explorer.newFolder", true));
        }
        navigation.push(item(REVEAL_LABEL, "revealFileInOS", true));
        if !is_folder && path.as_deref().is_some_and(is_markdown_file) {
            navigation.push(item("Open Preview", "markdown.showPreview", true));
        }
        if !on_root {
            cut_copy_paste.push(item("Cut", "filesExplorer.cut", true));
            cut_copy_paste.push(item("Copy", "filesExplorer.copy", true));
        }
        if is_folder {
            let copied = self.clipboard.is_some();
            cut_copy_paste.push(item("Paste", "filesExplorer.paste", copied));
        }
        let copy_path = vec![
            item("Copy Path", "copyFilePath", true),
            item("Copy Relative Path", "copyRelativeFilePath", true),
        ];
        if !on_root {
            modification.push(item("Rename...", "renameFile", true));
            modification.push(item("Delete", "moveFileToTrash", true));
        }
        let entries = entries(vec![navigation, cut_copy_paste, copy_path, modification]);
        cx.emit(ExplorerEvent::ContextMenu { position, entries });
        cx.notify();
    }

    /// The menu closed: commands work on the focus and the selection again.
    pub fn menu_closed(&mut self) {
        self.menu_target = None;
    }

    /// What Copy Path and Reveal work on: the menu's row or rows, else the selection or the
    /// focus, else the folder.
    pub(crate) fn target_paths(&self) -> Vec<PathBuf> {
        if let Some(target) = &self.menu_target {
            return target.clone();
        }
        let items: Vec<PathBuf> = self
            .context_items()
            .into_iter()
            .map(|item| item.path)
            .collect();
        if items.is_empty() {
            return self
                .tree
                .as_ref()
                .map(|tree| vec![tree.root().to_owned()])
                .unwrap_or_default();
        }
        items
    }

    /// `copyFilePath` and `copyRelativeFilePath`: one path a line.
    pub(super) fn copy_paths(&self, relative: bool, cx: &mut Context<Self>) {
        let paths = self.target_paths();
        if paths.is_empty() {
            return;
        }
        let separator = if relative {
            self.options.copy_relative_path_separator
        } else {
            self.options.copy_path_separator
        };
        let root = self.tree.as_ref().map(|tree| tree.root());
        let lines: Vec<String> = paths
            .iter()
            .map(|path| path_label(path, root, relative, separator))
            .collect();
        let delimiter = if cfg!(windows) { "\r\n" } else { "\n" };
        cx.write_to_clipboard(ClipboardItem::new_string(lines.join(delimiter)));
    }

    /// `revealFileInOS`: the system's file manager, with each item selected.
    pub(super) fn reveal_in_os(&self, cx: &mut Context<Self>) {
        for path in self.target_paths() {
            cx.reveal_path(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_copied_as_vscode_labels_them() {
        let root = Path::new("d:/dev/app");
        let file = Path::new("d:/dev/app/src/main.rs");
        assert_eq!(
            path_label(file, Some(root), true, PathSeparator::Slash),
            "src/main.rs"
        );
        assert_eq!(
            path_label(file, Some(root), true, PathSeparator::Backslash),
            "src\\main.rs"
        );
        // The folder itself is the empty path.
        assert_eq!(path_label(root, Some(root), true, PathSeparator::Slash), "");
        // Outside the folder, the whole path.
        let other = Path::new("e:/notes.txt");
        let whole = path_label(other, Some(root), true, PathSeparator::Backslash);
        let drive = if cfg!(windows) { "E:" } else { "e:" };
        assert_eq!(whole, format!("{drive}\\notes.txt"));
        assert_eq!(
            path_label(file, Some(root), false, PathSeparator::Slash),
            format!(
                "{}/dev/app/src/main.rs",
                if cfg!(windows) { "D:" } else { "d:" }
            )
        );
    }
}
