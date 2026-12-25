//! Moving and copying rows by dragging them, as VS Code 1.150.0's `FileDragAndDrop`
//! (`explorerViewer.ts`: `handleDragOver`, `handleExplorerDrop`, `doHandleExplorerDropOnCopy`,
//! `doHandleExplorerDropOnMove`) and `abstractTree.ts` (a closed folder held over for 500 ms
//! opens). A drop on a folder goes into it, one on a file into its folder, one below the rows
//! into the workspace folder; the folder and what is shown in it are drawn in
//! `list.dropBackground`. Ctrl copies. Nothing goes onto itself, into what it is in already
//! (unless copied), or into itself. A move asks first with `explorer.confirmDragAndDrop`, and
//! asks before it replaces what is there. (MIT, Copyright (c) Microsoft Corporation.)

use std::path::{Path, PathBuf};
use std::time::Duration;

use backend::{FileError, relative};
use gpui::{
    AppContext, AsyncWindowContext, Context, DragMoveEvent, Render, SharedString, WeakEntity,
    Window, div, prelude::*, px, rgba,
};

use super::operations::{Clipboard, Item, Transfer, distinct_parents, file_names, paste_items};
use super::tree::Row;
use super::{Explorer, ExplorerEvent, ROW_HEIGHT, undo};
use crate::active_theme;
use crate::files::ask;
use crate::notifications;

/// How long a closed folder is held over before it opens.
const AUTO_EXPAND: Duration = Duration::from_millis(500);

/// What is dragged: the rows, with the name, or the count, the mouse carries.
#[derive(Debug, Clone)]
pub struct DraggedItems {
    pub items: Vec<Item>,
    label: SharedString,
}

impl DraggedItems {
    pub fn new(items: Vec<Item>) -> Self {
        let label = match items.as_slice() {
            [item] => item
                .path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            _ => items.len().to_string(),
        };
        Self {
            items,
            label: label.into(),
        }
    }
}

/// `.monaco-drag-image`
impl Render for DraggedItems {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = active_theme::colors(cx);
        div()
            .debug_selector(|| "explorer-drag-image".into())
            .px(px(7.0))
            .py(px(1.0))
            .rounded(px(10.0))
            .text_size(px(12.0))
            .bg(rgba(colors.list_active_selection_bg))
            .text_color(rgba(colors.list_active_selection_fg))
            .border_1()
            .border_color(rgba(colors.list_focus_outline))
            .child(self.label.clone())
    }
}

/// The folder a drop goes into, or `None` where nothing can be dropped (`handleDragOver`).
/// `on` is the row under the mouse, with whether it is a folder; `None` below the rows.
pub fn drop_folder(
    root: &Path,
    on: Option<(&Path, bool)>,
    sources: &[Item],
    copy: bool,
) -> Option<PathBuf> {
    let parent = |path: &Path| path.parent().unwrap_or(path).to_owned();
    let target = match on {
        None => {
            // Into the folder they are all in already, only as copies.
            if !copy && sources.iter().all(|source| parent(&source.path) == root) {
                return None;
            }
            return Some(root.to_owned());
        }
        Some((path, true)) => path.to_owned(),
        Some((path, false)) => parent(path),
    };
    let refused = sources.iter().any(|source| {
        source.path == target
            || (!copy && parent(&source.path) == target)
            || relative(&source.path, &target).is_some()
    });
    (!refused).then_some(target)
}

/// `confirmMove` and `confirmMultiMove`
fn move_message(sources: &[Item], target: &Path) -> (String, Option<String>) {
    let target_name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    match sources {
        [source] => {
            let name = source
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            (
                format!("Are you sure you want to move '{name}' into '{target_name}'?"),
                None,
            )
        }
        _ => (
            format!(
                "Are you sure you want to move the following {} files into '{target_name}'?",
                sources.len()
            ),
            Some(file_names(sources)),
        ),
    }
}

/// `getFileOverwriteConfirm` and `getMultipleFilesOverwriteConfirm`
fn overwrite_message(targets: &[Item]) -> (String, String) {
    let irreversible = "This action is irreversible!";
    match targets {
        [target] => {
            let name = target
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            (
                format!(
                    "A file or folder with the name '{name}' already exists in the destination \
                     folder. Do you want to replace it?"
                ),
                irreversible.to_owned(),
            )
        }
        _ => (
            format!(
                "The following {} files and/or folders already exist in the destination folder. \
                 Do you want to replace them?",
                targets.len()
            ),
            format!("{}\n{irreversible}", file_names(targets)),
        ),
    }
}

impl Explorer {
    /// What dragging a selected row takes: the selection (`ElementsDragAndDropData`). Another
    /// row takes itself.
    pub(super) fn dragged_selection(&self, rows: &[Row]) -> DraggedItems {
        let items = self
            .selection
            .selected()
            .iter()
            .filter_map(|path| rows.iter().find(|row| row.path == *path))
            .map(|row| Item {
                path: row.path.clone(),
                is_folder: row.is_folder,
            })
            .collect();
        DraggedItems::new(distinct_parents(items))
    }

    /// The mouse moved while rows are dragged: the folder they would go into is shown, and a
    /// closed one opens after a while.
    pub(super) fn drag_moved(
        &mut self,
        event: &DragMoveEvent<DraggedItems>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let position = event.event.position;
        let target = if event.bounds.contains(&position) {
            let dragged = event.drag(cx).items.clone();
            self.drop_target_at(position.y.as_f32(), &dragged, window.modifiers().control)
        } else {
            None
        };
        if target == self.drop_target {
            return;
        }
        self.drop_target = target.clone();
        self.auto_expand = target
            .filter(|folder| {
                self.tree
                    .as_ref()
                    .is_some_and(|tree| !tree.is_expanded(folder))
            })
            .map(|folder| {
                cx.spawn(async move |explorer, cx| {
                    cx.background_executor().timer(AUTO_EXPAND).await;
                    let _ = explorer.update(cx, |explorer, cx| {
                        if explorer.drop_target.as_ref() == Some(&folder) {
                            explorer.open_folder(&folder, cx);
                        }
                    });
                })
            });
        cx.notify();
    }

    /// The folder a drop at `y` in the window would go into.
    fn drop_target_at(&self, y: f32, sources: &[Item], copy: bool) -> Option<PathBuf> {
        let root = self.tree.as_ref()?.root().to_owned();
        let rows = self.rows();
        let offset = y - self.list_top.get().as_f32() + self.scroll_top;
        let index = (offset / ROW_HEIGHT).floor();
        let on = (index >= 0.0)
            .then(|| rows.get(index as usize))
            .flatten()
            .map(|row| (row.path.as_path(), row.is_folder));
        drop_folder(&root, on, sources, copy)
    }

    /// Whether a row is drawn as in the folder a drop goes into.
    pub(super) fn in_drop_target(&self, path: &Path, cx: &gpui::App) -> bool {
        cx.has_active_drag()
            && self
                .drop_target
                .as_ref()
                .is_some_and(|folder| relative(folder, path).is_some())
    }

    /// The rows were dropped at `y`.
    pub(super) fn dropped(
        &mut self,
        dragged: &DraggedItems,
        y: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let copy = window.modifiers().control;
        let target = self.drop_target_at(y, &dragged.items, copy);
        self.drop_target = None;
        self.auto_expand = None;
        cx.notify();
        let Some(target) = target else { return };
        let sources = dragged.items.clone();
        let confirm = !copy && self.options.confirm_drag_and_drop;
        let naming = self.options.incremental_naming;
        let backend = self.backend.clone();
        cx.spawn_in(window, async move |explorer, cx| {
            if copy {
                let element = Item {
                    path: target,
                    is_folder: true,
                };
                let clipboard = Clipboard {
                    paths: sources.into_iter().map(|item| item.path).collect(),
                    cut: false,
                };
                let copied = paste_items(&backend, &element, &clipboard, naming, cx).await;
                let _ = explorer.update(cx, |explorer, cx| {
                    let items: Vec<(PathBuf, bool)> = copied
                        .iter()
                        .map(|item| (item.to.clone(), item.is_folder))
                        .collect();
                    let label = format!("Copy {}", undo::suffix(&items));
                    explorer.record_transfer(label, false, &copied);
                    explorer.copied(&copied, cx);
                });
            } else {
                move_items(&explorer, sources, target, confirm, cx).await;
            }
        })
        .detach();
    }

    /// Copies were dropped: they show, and the last file opens (`openEditors`).
    fn copied(&mut self, copied: &[Transfer], cx: &mut Context<Self>) {
        self.transferred(false, copied, cx);
        if let Some(file) = copied.iter().rev().find(|item| !item.is_folder) {
            cx.emit(ExplorerEvent::OpenFile {
                path: file.to.clone(),
                focus_editor: true,
            });
        }
    }
}

/// `doHandleExplorerDropOnMove`, after the question of `explorer.confirmDragAndDrop`.
async fn move_items(
    explorer: &WeakEntity<Explorer>,
    sources: Vec<Item>,
    target: PathBuf,
    confirm: bool,
    cx: &mut AsyncWindowContext,
) {
    if confirm {
        let (message, detail) = move_message(&sources, &target);
        if ask(cx, &message, detail.as_deref(), &["Move", "Cancel"]).await != 0 {
            return;
        }
    }
    let Ok(backend) = explorer.read_with(cx, |explorer, _| explorer.backend.clone()) else {
        return;
    };
    let labelled: Vec<(PathBuf, bool)> = sources
        .iter()
        .map(|source| (source.path.clone(), source.is_folder))
        .collect();
    let moves: Vec<(Item, PathBuf)> = sources
        .into_iter()
        .map(|source| {
            let to = target.join(source.path.file_name().unwrap_or_default());
            (source, to)
        })
        .collect();
    let mut taken = Vec::new();
    for (source, to) in &moves {
        if cx.background_spawn(backend.stat(to)).await.is_ok() {
            taken.push(Item {
                path: to.clone(),
                is_folder: source.is_folder,
            });
        }
    }
    let overwrite = !taken.is_empty();
    if overwrite {
        let (message, detail) = overwrite_message(&taken);
        if ask(cx, &message, Some(&detail), &["Replace", "Cancel"]).await != 0 {
            return;
        }
    }
    let mut moved = Vec::new();
    let mut failed: Option<FileError> = None;
    for (source, to) in moves {
        let done = backend.rename(&source.path, &to, overwrite);
        match cx.background_spawn(done).await {
            Ok(()) => moved.push(Transfer {
                from: source.path,
                to,
                is_folder: source.is_folder,
            }),
            Err(err) => {
                failed = Some(err);
                break;
            }
        }
    }
    let _ = explorer.update(cx, |explorer, cx| {
        let label = format!("Move {}", undo::suffix(&labelled));
        explorer.record_transfer(label, true, &moved);
        explorer.transferred(true, &moved, cx);
    });
    if let Some(err) = failed {
        notifications::show(notifications::error(err.to_string()), cx);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use gpui::{Entity, Modifiers, MouseButton, Point, TestAppContext, VisualTestContext};

    use super::*;
    use crate::explorer::tests::{bounds, explorer};

    /// Drags from the row `from` to `to`, holding `modifiers` at the drop, and lets go.
    fn drag(
        cx: &mut VisualTestContext,
        from: &'static str,
        to: Point<gpui::Pixels>,
        modifiers: Modifiers,
    ) {
        let start = bounds(cx, from).unwrap().center();
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
        let mid = gpui::point(start.x, start.y + gpui::px(3.0));
        cx.simulate_mouse_move(mid, Some(MouseButton::Left), Modifiers::none());
        cx.simulate_mouse_move(to, Some(MouseButton::Left), modifiers);
        cx.run_until_parked();
    }

    fn drop_at(cx: &mut VisualTestContext, to: Point<gpui::Pixels>, modifiers: Modifiers) {
        cx.simulate_mouse_up(to, MouseButton::Left, modifiers);
        cx.run_until_parked();
    }

    fn target(explorer: &Entity<Explorer>, cx: &VisualTestContext) -> Option<String> {
        explorer.read_with(cx, |explorer, _| {
            let folder = explorer.drop_target.as_ref()?;
            Some(folder.file_name()?.to_string_lossy().into_owned())
        })
    }

    #[gpui::test]
    fn a_file_dropped_on_a_folder_moves_into_it_after_a_question(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        let to = bounds(cx, "explorer-row-src").unwrap().center();
        drag(cx, "explorer-row-README.md", to, Modifiers::none());
        assert_eq!(target(&explorer, cx).as_deref(), Some("src"));
        assert!(bounds(cx, "explorer-drag-image").is_some());
        drop_at(cx, to, Modifiers::none());
        cx.simulate_prompt_answer("Move");
        cx.run_until_parked();
        assert!(!dir.path().join("README.md").exists());
        assert!(dir.path().join("src").join("README.md").is_file());
        assert_eq!(target(&explorer, cx), None);
    }

    #[gpui::test]
    fn ctrl_copies_without_a_question_under_a_free_name(cx: &mut TestAppContext) {
        let (dir, _explorer, cx) = explorer(cx);
        let list = bounds(cx, "explorer-list").unwrap();
        let below = gpui::point(list.center().x, list.bottom() - gpui::px(5.0));
        // Below the rows: into the folder it is in, which only a copy may do.
        drag(cx, "explorer-row-README.md", below, Modifiers::control());
        drop_at(cx, below, Modifiers::control());
        assert!(!cx.has_pending_prompt());
        assert!(dir.path().join("README copy.md").is_file());
        assert!(dir.path().join("README.md").is_file());
    }

    #[gpui::test]
    fn nothing_is_dropped_where_it_cannot_go(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        let list = bounds(cx, "explorer-list").unwrap();
        let below = gpui::point(list.center().x, list.bottom() - gpui::px(5.0));
        drag(cx, "explorer-row-README.md", below, Modifiers::none());
        assert_eq!(target(&explorer, cx), None);
        drop_at(cx, below, Modifiers::none());
        assert!(!cx.has_pending_prompt());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
        // With `explorer.enableDragAndDrop` off, rows are not dragged.
        explorer.update(cx, |explorer, cx| {
            explorer.options.drag_and_drop = false;
            cx.notify();
        });
        cx.run_until_parked();
        let to = bounds(cx, "explorer-row-src").unwrap().center();
        drag(cx, "explorer-row-README.md", to, Modifiers::none());
        assert!(bounds(cx, "explorer-drag-image").is_none());
        drop_at(cx, to, Modifiers::none());
        assert!(!cx.has_pending_prompt());
    }

    #[gpui::test]
    fn a_closed_folder_held_over_opens(cx: &mut TestAppContext) {
        let (_dir, explorer, cx) = explorer(cx);
        let to = bounds(cx, "explorer-row-src").unwrap().center();
        drag(cx, "explorer-row-README.md", to, Modifiers::none());
        assert!(bounds(cx, "explorer-row-lib.rs").is_none());
        cx.executor().advance_clock(AUTO_EXPAND);
        cx.run_until_parked();
        assert!(bounds(cx, "explorer-row-lib.rs").is_some());
        // The folder and what is shown in it are the target.
        explorer.read_with(cx, |explorer, cx| {
            let lib = explorer
                .tree
                .as_ref()
                .unwrap()
                .root()
                .join("src")
                .join("lib.rs");
            assert!(explorer.in_drop_target(&lib, cx));
        });
        drop_at(cx, to, Modifiers::none());
        cx.simulate_prompt_answer("Cancel");
    }

    #[gpui::test]
    fn what_is_there_is_replaced_only_when_asked(cx: &mut TestAppContext) {
        let (dir, explorer, cx) = explorer(cx);
        fs::write(dir.path().join("src").join("README.md"), "old").unwrap();
        fs::write(dir.path().join("README.md"), "new").unwrap();
        explorer.update(cx, |explorer, _| {
            explorer.options.confirm_drag_and_drop = false
        });
        let to = bounds(cx, "explorer-row-src").unwrap().center();
        drag(cx, "explorer-row-README.md", to, Modifiers::none());
        drop_at(cx, to, Modifiers::none());
        cx.simulate_prompt_answer("Cancel");
        cx.run_until_parked();
        assert!(dir.path().join("README.md").exists());
        drag(cx, "explorer-row-README.md", to, Modifiers::none());
        drop_at(cx, to, Modifiers::none());
        cx.simulate_prompt_answer("Replace");
        cx.run_until_parked();
        let moved = dir.path().join("src").join("README.md");
        assert_eq!(fs::read_to_string(moved).unwrap(), "new");
    }

    fn item(path: &str, is_folder: bool) -> Item {
        Item {
            path: PathBuf::from(path),
            is_folder,
        }
    }

    #[test]
    fn where_rows_can_be_dropped() {
        let root = Path::new("/w");
        let file = [item("/w/a.txt", false)];
        let src = [item("/w/src", true)];
        let target = |on, sources: &[Item], copy| drop_folder(root, on, sources, copy);
        // Onto a folder: into it. Onto a file: into its folder.
        assert_eq!(
            target(Some((Path::new("/w/src"), true)), &file, false),
            Some(PathBuf::from("/w/src"))
        );
        assert_eq!(
            target(Some((Path::new("/w/src/lib.rs"), false)), &file, false),
            Some(PathBuf::from("/w/src"))
        );
        // Not where it is already, unless copied.
        assert_eq!(
            target(Some((Path::new("/w/b.txt"), false)), &file, false),
            None
        );
        assert_eq!(
            target(Some((Path::new("/w/b.txt"), false)), &file, true),
            Some(PathBuf::from("/w"))
        );
        assert_eq!(target(None, &file, false), None);
        assert_eq!(target(None, &file, true), Some(PathBuf::from("/w")));
        // Not onto itself, nor into what is in it.
        assert_eq!(target(Some((Path::new("/w/src"), true)), &src, true), None);
        assert_eq!(
            target(Some((Path::new("/w/src/a"), true)), &src, false),
            None
        );
        let deep = [item("/w/src/lib.rs", false)];
        assert_eq!(target(None, &deep, false), Some(PathBuf::from("/w")));
    }

    #[test]
    fn the_questions_of_a_move() {
        let (message, detail) = move_message(&[item("/w/a.txt", false)], Path::new("/w/src"));
        assert_eq!(message, "Are you sure you want to move 'a.txt' into 'src'?");
        assert_eq!(detail, None);
        let two = [item("/w/a.txt", false), item("/w/b", true)];
        let (message, detail) = move_message(&two, Path::new("/w/src"));
        assert_eq!(
            message,
            "Are you sure you want to move the following 2 files into 'src'?"
        );
        assert_eq!(detail.as_deref(), Some("a.txt\nb\n"));
        let (message, detail) = overwrite_message(&[item("/w/src/a.txt", false)]);
        assert!(message.starts_with("A file or folder with the name 'a.txt' already exists"));
        assert_eq!(detail, "This action is irreversible!");
    }
}
