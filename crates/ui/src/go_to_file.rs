//! Go to File: quick access without a prefix (Ctrl+P). Follows VS Code 1.150.0's
//! `src/vs/workbench/contrib/search/browser/anythingQuickAccess.ts` (MIT, Copyright (c) Microsoft
//! Corporation): the files opened before come first, under "recently opened", then the files of
//! the folder that match, under "file results", best first. The files are listed once in the
//! background, kept up to date from the watcher, and matched off the UI thread as each character
//! is typed. `name:12:5` opens the file at line 12, column 5. Enter opens the file, kept unless
//! `workbench.editor.enablePreviewFromQuickOpen` is on; Ctrl+Enter keeps it, or with previews off
//! opens it to the side, as Alt+Enter and the row's button do; Right opens it without the
//! keyboard and keeps the pick open.

use std::mem;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use backend::{ChangeKind, FileChange};
use buffer::{Position, Selection};
use fuzzy::{Item, ItemScore, Scorer, compare_item_scores, prepare_query};
use gpui::{AppContext, Context, Task, Window};
use search::{FileIndex, FileSearchOptions, MAX_FILE_RESULTS};
use settings::{HistorySortOrder, SideBySide};

use crate::editor_view::{EditorView, Reveal};
use crate::icons;
use crate::quick_access::Purpose;
use crate::quick_access::providers::Provider;
use crate::quick_pick::{Accept, QuickButton, QuickItem, RowIcon};
use crate::shell::Shell;

/// The files of the folder for quick open, and the work under way on them.
#[derive(Default)]
pub struct FileSearch {
    pub index: Option<Arc<FileIndex>>,
    /// The folder and the options the index was listed with.
    listed: Option<(PathBuf, FileSearchOptions)>,
    /// Counts the listings: a listing or change for an older one is dropped.
    generation: u64,
    listing: Option<Running>,
    /// The watcher's changes not yet taken in, and the work taking some in.
    pending: Vec<FileChange>,
    updating: Option<Task<()>>,
    searching: Option<Running>,
}

/// Work in the background, and the flag that stops it.
struct Running {
    _task: Task<()>,
    cancel: Arc<AtomicBool>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl FileSearch {
    /// Whether the files are still being listed.
    pub fn is_listing(&self) -> bool {
        self.listing.is_some()
    }
}

/// A row of Go to File: the file, and whether it is from the editor history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRow {
    pub path: PathBuf,
    pub history: bool,
}

/// `extractRangeFromFilter`, for `LINE_COLON_PATTERN` (`search/common/search.ts`): `name:12`,
/// `name#12`, `name(12)`, `name:12:5`, `name:line 12` and the like, with an end that is ignored
/// (`name:12-40`). Returns the text before, and where to go: `name:` alone is the first line.
pub fn extract_range(filter: &str) -> Option<(&str, Position)> {
    for (at, c) in filter.char_indices() {
        if !matches!(c, '#' | ':' | '(') {
            continue;
        }
        let Some((line, column)) = line_and_column(&filter[at + 1..]) else {
            continue;
        };
        // `\s?` before the mark belongs to the match.
        let start = match filter[..at].chars().next_back() {
            Some(space) if space.is_whitespace() => at - space.len_utf8(),
            _ => at,
        };
        let position = match line {
            Some(line) => Position::new(line.max(1), column.unwrap_or(1).max(1)),
            None => Position::new(1, 1),
        };
        return Some((&filter[..start], position));
    }
    None
}

/// `(?:line )?(\d*)(?:[#:,](\d*))?(?:-(\d*)(?:[#:,](\d*))?)?\)?:?\s*$`: the line and column, if
/// the whole text after the mark is one.
fn line_and_column(text: &str) -> Option<(Option<usize>, Option<usize>)> {
    fn digits(text: &str) -> (&str, &str) {
        let end = text
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(text.len());
        text.split_at(end)
    }
    let rest = text.strip_prefix("line ").unwrap_or(text);
    let (line, mut rest) = digits(rest);
    let mut column = "";
    if let Some(after) = rest.strip_prefix(['#', ':', ',']) {
        (column, rest) = digits(after);
    }
    if let Some(after) = rest.strip_prefix('-') {
        let (_, after) = digits(after);
        rest = after;
        if let Some(after) = rest.strip_prefix(['#', ':', ',']) {
            rest = digits(after).1;
        }
    }
    let rest = rest.strip_prefix(')').unwrap_or(rest);
    let rest = rest.strip_prefix(':').unwrap_or(rest);
    if !rest.trim().is_empty() {
        return None;
    }
    Some((line.parse().ok(), column.parse().ok()))
}

/// A file of the editor history that matched, with the texts it was matched on.
struct HistoryMatch {
    path: PathBuf,
    label: String,
    description: Option<String>,
    full: String,
    score: ItemScore,
}

impl HistoryMatch {
    fn item(&self) -> Item<'_> {
        Item {
            label: &self.label,
            description: self.description.as_deref(),
            path: Some(&self.full),
        }
    }
}

impl Shell {
    /// `workbench.action.quickOpen`: Go to File, with the text it had with
    /// `workbench.quickOpen.preserveInput`, selected.
    pub fn quick_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = if self.settings.quick_open.preserve_input {
            self.last_quick_open.clone()
        } else {
            String::new()
        };
        self.quick_access(&value, window, cx);
        if let Some(input) = &self.quick_input {
            let length = value.chars().count();
            input.pick.update(cx, |pick, cx| {
                pick.field
                    .update(cx, |field, cx| field.select_chars(0..length, cx))
            });
        }
    }

    /// Lists the folder's files in the background, when the folder or the settings of what is
    /// listed changed since the last listing.
    pub(crate) fn index_files(&mut self, cx: &mut Context<Self>) {
        let Some(workspace) = &self.workspace else {
            self.file_search = FileSearch::default();
            return;
        };
        let root = workspace.folder.clone();
        let options = FileSearchOptions::new(&self.settings);
        let listed = Some((root.clone(), options.clone()));
        if self.file_search.listed == listed {
            return;
        }
        self.file_search = FileSearch {
            listed,
            generation: self.file_search.generation + 1,
            ..FileSearch::default()
        };
        let generation = self.file_search.generation;
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let task = cx.spawn(async move |shell, cx| {
            let index = cx
                .background_spawn(async move { FileIndex::build(&root, &options, &stop) })
                .await;
            let _ = shell.update(cx, |shell, cx| {
                if shell.file_search.generation != generation {
                    return;
                }
                shell.file_search.index = Some(Arc::new(index));
                shell.file_search.listing = None;
                shell.refresh_go_to_file(cx);
                shell.take_in_file_changes(cx);
            });
        });
        self.file_search.listing = Some(Running {
            _task: task,
            cancel,
        });
    }

    /// The watcher's changes: deleted files leave the editor history, and the index takes them
    /// in, a batch at a time.
    pub(crate) fn file_index_changed(&mut self, changes: &[FileChange], cx: &mut Context<Self>) {
        for change in changes {
            if change.kind == ChangeKind::Deleted {
                self.editor_history.remove(&change.path);
            }
        }
        if self.file_search.listed.is_some() {
            self.file_search.pending.extend_from_slice(changes);
            self.take_in_file_changes(cx);
        }
    }

    fn take_in_file_changes(&mut self, cx: &mut Context<Self>) {
        let search = &mut self.file_search;
        if search.listing.is_some() || search.updating.is_some() || search.pending.is_empty() {
            return;
        }
        let (Some(index), Some((_, options))) = (&search.index, &search.listed) else {
            return;
        };
        let changes = mem::take(&mut search.pending);
        let mut index = FileIndex::clone(index);
        let options = options.clone();
        let generation = search.generation;
        search.updating = Some(cx.spawn(async move |shell, cx| {
            let updated = cx
                .background_spawn(async move {
                    let changed = index.apply_changes(&changes, &options, &AtomicBool::new(false));
                    changed.then_some(index)
                })
                .await;
            let _ = shell.update(cx, |shell, cx| {
                if shell.file_search.generation != generation {
                    return;
                }
                shell.file_search.updating = None;
                if let Some(index) = updated {
                    shell.file_search.index = Some(Arc::new(index));
                    shell.refresh_go_to_file(cx);
                }
                shell.take_in_file_changes(cx);
            });
        }));
    }

    /// The files came or changed: Go to File, if open, looks again.
    fn refresh_go_to_file(&mut self, cx: &mut Context<Self>) {
        let Some(input) = &self.quick_input else {
            return;
        };
        if let Purpose::QuickAccess(access) = &input.purpose
            && access.provider == Some(Provider::Files)
        {
            let text = input.pick.read(cx).text(cx);
            self.go_to_file_changed(&text, cx);
        }
    }

    /// A file shown in an editor goes first in the editor history.
    pub(crate) fn remember_file(&mut self, path: &Path) {
        self.editor_history.add(path);
    }

    /// The text changed: the files opened before that match show at once, and the files of the
    /// folder that match when the search is done.
    pub(crate) fn go_to_file_changed(&mut self, text: &str, cx: &mut Context<Self>) {
        let Some(input) = &self.quick_input else {
            return;
        };
        let pick = input.pick.clone();
        self.last_quick_open = text.to_owned();
        let filter = extract_range(text).map_or(text, |(filter, _)| filter);
        let query = prepare_query(filter);
        let history = self.history_matches(&query);
        let mut rows: Vec<FileRow> = Vec::new();
        let mut items: Vec<QuickItem> = Vec::new();
        for (path, score) in &history {
            let item = self.file_item(path, score, true, cx);
            items.push(if rows.is_empty() {
                item.with_separator("recently opened")
            } else {
                item
            });
            rows.push(FileRow {
                path: path.clone(),
                history: true,
            });
        }
        self.set_file_rows(rows.clone(), items.clone(), cx);
        self.file_search.searching = None;
        let index = self.file_search.index.clone();
        let searching = !query.normalized.is_empty();
        pick.update(cx, |pick, cx| {
            pick.set_busy(
                searching && (self.file_search.is_listing() || index.is_some()),
                cx,
            )
        });
        let (true, Some(index)) = (searching, index) else {
            return;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let text = text.to_owned();
        let task = cx.spawn(async move |shell, cx| {
            let found = cx
                .background_spawn(async move { index.search(&query, MAX_FILE_RESULTS, &stop) })
                .await;
            let _ = shell.update(cx, |shell, cx| {
                let Some(input) = &shell.quick_input else {
                    return;
                };
                if input.pick.read(cx).text(cx) != text {
                    return;
                }
                let mut first = true;
                for found in found {
                    if rows
                        .iter()
                        .any(|row| state::same_path(&row.path, &found.path))
                    {
                        continue;
                    }
                    let item = shell.file_item(&found.path, &found.score, false, cx);
                    items.push(if mem::take(&mut first) {
                        item.with_separator("file results")
                    } else {
                        item
                    });
                    rows.push(FileRow {
                        path: found.path,
                        history: false,
                    });
                }
                shell.file_search.searching = None;
                let listing = shell.file_search.is_listing();
                shell.set_file_rows(rows, items, cx);
                if let Some(input) = &shell.quick_input {
                    input.pick.update(cx, |pick, cx| pick.set_busy(listing, cx));
                }
            });
        });
        self.file_search.searching = Some(Running {
            _task: task,
            cancel,
        });
    }

    /// The files of the editor history that match, best first unless
    /// `search.quickOpen.history.filterSortOrder` is `recency`; all of them, by recency, before
    /// anything is typed.
    fn history_matches(&self, query: &fuzzy::PreparedQuery) -> Vec<(PathBuf, ItemScore)> {
        if !self.settings.search.quick_open_include_history {
            return Vec::new();
        }
        let entries = &self.editor_history.entries;
        if query.normalized.is_empty() {
            return entries
                .iter()
                .map(|path| (path.clone(), ItemScore::default()))
                .collect();
        }
        let mut scorer = Scorer::new();
        let mut matches: Vec<HistoryMatch> = entries
            .iter()
            .filter_map(|path| {
                let (label, description) = self.file_label(path);
                let full = path.to_string_lossy().into_owned();
                let item = Item {
                    label: &label,
                    description: description.as_deref(),
                    path: Some(&full),
                };
                let score = scorer.score_item(&item, query, true);
                (score.score > 0).then(|| HistoryMatch {
                    path: path.clone(),
                    label,
                    description,
                    full,
                    score,
                })
            })
            .collect();
        if self.settings.search.quick_open_history_sort == HistorySortOrder::Default {
            matches.sort_by(|a, b| {
                compare_item_scores(&a.item(), &b.item(), &a.score, &b.score, query)
            });
        }
        matches
            .into_iter()
            .map(|found| (found.path, found.score))
            .collect()
    }

    /// A file's name, and its folder: below the workspace folder, or the whole path outside it.
    fn file_label(&self, path: &Path) -> (String, Option<String>) {
        let label = path.file_name().map_or_else(
            || path.to_string_lossy().into_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        let folder = path.parent().and_then(|parent| {
            let root = self.workspace.as_ref().map(|w| w.folder.as_path());
            match root.and_then(|root| backend::relative(root, parent)) {
                Some(inside) if inside.as_os_str().is_empty() => None,
                Some(inside) => Some(inside.to_string_lossy().into_owned()),
                None => Some(parent.to_string_lossy().into_owned()),
            }
        });
        (label, folder)
    }

    /// `createAnythingPick`: the file's icon, name and folder, where they match, the button that
    /// opens it to the side, and for the editor history the one that takes it out.
    fn file_item(
        &self,
        path: &Path,
        score: &ItemScore,
        history: bool,
        cx: &Context<Self>,
    ) -> QuickItem {
        let (label, description) = self.file_label(path);
        let side = match self.settings.editors.open_side_by_side_direction {
            SideBySide::Right => QuickButton {
                icon: icons::COLUMNS_2,
                tooltip: "Open to the Side",
                always_visible: false,
            },
            SideBySide::Down => QuickButton {
                icon: icons::ROWS_2,
                tooltip: "Open to the Bottom",
                always_visible: false,
            },
        };
        let mut item = QuickItem::new(label)
            .with_icon(RowIcon::File(path.to_owned()))
            .with_button(side);
        item.highlights = score.label_match.clone();
        item.description_highlights = score.description_match.clone();
        if let Some(description) = description {
            item = item.with_description(description);
        }
        if history {
            let dirty = self
                .doc_by_path(path)
                .and_then(|id| self.doc(id))
                .is_some_and(|doc| doc.is_dirty(cx));
            item = item.with_button(QuickButton {
                icon: icons::CLOSE,
                tooltip: "Remove from Recently Opened",
                always_visible: dirty,
            });
        }
        item
    }

    fn set_file_rows(&mut self, rows: Vec<FileRow>, items: Vec<QuickItem>, cx: &mut Context<Self>) {
        let Some(input) = &mut self.quick_input else {
            return;
        };
        if let Purpose::QuickAccess(access) = &mut input.purpose {
            access.files = rows;
        }
        input.pick.update(cx, |pick, cx| pick.set_items(items, cx));
    }

    /// Enter on a file: `openAnything`.
    pub(crate) fn go_to_file_accepted(
        &mut self,
        index: usize,
        accept: Accept,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(input) = &self.quick_input else {
            return;
        };
        let Purpose::QuickAccess(access) = &input.purpose else {
            return;
        };
        let Some(row) = access.files.get(index).cloned() else {
            return;
        };
        let text = input.pick.read(cx).text(cx);
        let position = extract_range(&text).map(|(_, position)| position);
        let editors = &self.settings.editors;
        let open_pinned = !editors.enable_preview_from_quick_open || !editors.enable_preview;
        let pinned = accept.ctrl || accept.background || open_pinned;
        let side = accept.alt || (open_pinned && accept.ctrl);
        if !accept.background {
            self.close_quick_pick(false, window, cx);
        }
        self.open_file_at(
            row.path,
            position,
            pinned,
            side,
            !accept.background,
            window,
            cx,
        );
    }

    /// A row's button: open to the side, or take the file out of the editor history.
    pub(crate) fn go_to_file_button(
        &mut self,
        index: usize,
        button: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(input) = &self.quick_input else {
            return;
        };
        let Purpose::QuickAccess(access) = &input.purpose else {
            return;
        };
        let Some(row) = access.files.get(index).cloned() else {
            return;
        };
        if button == 0 {
            let text = input.pick.read(cx).text(cx);
            let position = extract_range(&text).map(|(_, position)| position);
            self.close_quick_pick(false, window, cx);
            self.open_file_at(row.path, position, true, true, true, window, cx);
            return;
        }
        self.editor_history.remove(&row.path);
        let pick = input.pick.clone();
        let keep: Vec<bool> = access.files.iter().map(|other| *other != row).collect();
        if let Some(input) = &mut self.quick_input
            && let Purpose::QuickAccess(access) = &mut input.purpose
        {
            access.files.retain(|other| *other != row);
        }
        pick.update(cx, |pick, cx| pick.keep_items(&keep, cx));
    }

    /// Opens a file in the active group, or the group to the side, and puts the cursor at the
    /// place given, in the middle of the view.
    #[allow(clippy::too_many_arguments)]
    fn open_file_at(
        &mut self,
        path: PathBuf,
        position: Option<Position>,
        pinned: bool,
        side: bool,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let selection = position.map(Selection::cursor);
        self.open_file_selecting(path, selection, pinned, side, focus, window, cx);
    }

    /// Opens a file in the active group, or the group to the side, selects what is given and
    /// shows it in the middle of the view.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open_file_selecting(
        &mut self,
        path: PathBuf,
        selection: Option<Selection>,
        pinned: bool,
        side: bool,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if side {
            let group = self.side_group();
            self.editors.activate_group(group);
        }
        self.start(window, cx, async move |shell, cx| {
            let _ = shell.update(cx, |shell, _| {
                shell.editor_takes_focus = focus;
                shell.open_pinned = Some(pinned);
            });
            crate::files::open(&shell, path, false, cx).await;
            let _ = shell.update_in(cx, |shell, window, cx| {
                shell.editor_takes_focus = true;
                shell.open_pinned = None;
                if let (Some(selection), Some(view)) = (selection, shell.active_view()) {
                    view.update(cx, |view, cx| select_in(view, selection, cx));
                }
                if focus {
                    shell.focus_active_editor(window, cx);
                }
            });
        });
    }
}

/// Selects in the editor, inside its text, and shows the selection in the middle of the view.
pub(crate) fn select_in(view: &mut EditorView, selection: Selection, cx: &mut Context<EditorView>) {
    let inside = {
        let buffer = view.editor.buffer();
        let clamp = |position: Position| {
            let line = position.line.clamp(1, buffer.line_count());
            let column = position.column.clamp(1, buffer.line_len(line) + 1);
            Position::new(line, column)
        };
        Selection::new(clamp(selection.anchor), clamp(selection.head))
    };
    view.editor.set_selections(&[inside]);
    view.changed(Reveal::LastInCenter, cx);
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::rc::Rc;

    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
    use state::StateStore;
    use tempfile::{TempDir, tempdir};

    use super::*;

    struct Setup {
        user: TempDir,
        project: TempDir,
    }

    fn setup() -> Setup {
        let project = tempdir().unwrap();
        for (path, text) in [
            ("src/main.rs", "fn main() {}\nfn other() {}\n"),
            ("src/models.rs", "struct Model;\n"),
            ("docs/readme.md", "# Read me\n"),
            ("node_modules/left-pad/index.js", ""),
        ] {
            let path = project.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        Setup {
            user: tempdir().unwrap(),
            project,
        }
    }

    fn start<'a>(
        cx: &'a mut TestAppContext,
        setup: &Setup,
    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
        cx.update(crate::keymap::install);
        let user = setup.user.path().to_owned();
        let folder = setup.project.path().to_owned();
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let store = Rc::new(StateStore::open(&user).unwrap());
            let mut shell = Shell::new(Arc::new(backend::LocalBackend), Some(store), window, cx);
            shell.use_files_in(&user, window, cx);
            shell.start_up(Some(folder), None, window, cx);
            shell
        });
        cx.run_until_parked();
        (shell, cx)
    }

    fn shown(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
        shell.read_with(cx, |shell, cx| {
            let pick = shell.quick_input.as_ref().unwrap().pick.read(cx);
            pick.shown_labels().iter().map(|s| s.to_string()).collect()
        })
    }

    fn active_path(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<PathBuf> {
        shell.read_with(cx, |shell, _| {
            shell.active_doc().and_then(|doc| doc.path.clone())
        })
    }

    fn cursor(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Position {
        shell.read_with(cx, |shell, cx| {
            shell.active_view().unwrap().read(cx).editor.primary().head
        })
    }

    fn quick_open(shell: &Entity<Shell>, text: &str, cx: &mut VisualTestContext) {
        cx.simulate_keystrokes("ctrl-p");
        cx.simulate_input(text);
        cx.run_until_parked();
        assert!(shell.read_with(cx, |shell, _| shell.quick_input.is_some()));
    }

    #[gpui::test]
    fn ctrl_p_finds_a_file_by_name_and_enter_opens_it_kept(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        quick_open(&shell, "model", cx);
        assert_eq!(shown(&shell, cx), ["models.rs"]);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let models = setup.project.path().join("src").join("models.rs");
        assert_eq!(active_path(&shell, cx), Some(models));
        assert!(shell.read_with(cx, |shell, _| shell.quick_input.is_none()));
        // `enablePreviewFromQuickOpen` is off: the tab is kept.
        shell.read_with(cx, |shell, _| {
            let group = shell.editors.active();
            let active = *group.model.active().unwrap();
            assert!(group.model.is_pinned(&active));
        });
    }

    #[gpui::test]
    fn excluded_files_are_not_found(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        quick_open(&shell, "index.js", cx);
        assert!(shown(&shell, cx).is_empty());
    }

    #[gpui::test]
    fn the_files_opened_before_come_first_and_a_button_takes_one_out(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        for name in ["readme", "main.rs"] {
            quick_open(&shell, name, cx);
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
        }
        quick_open(&shell, "", cx);
        assert_eq!(shown(&shell, cx), ["main.rs", "readme.md"]);
        // A name that the history and the folder both have shows once, in the history.
        cx.simulate_input("m");
        cx.run_until_parked();
        let found = shown(&shell, cx);
        assert_eq!(found.iter().filter(|name| *name == "main.rs").count(), 1);
        assert_eq!(found[0], "main.rs");
        cx.simulate_keystrokes("backspace");
        cx.run_until_parked();
        let row = cx.debug_bounds("quick-input-row-1").unwrap();
        cx.simulate_mouse_move(row.center(), None, Modifiers::none());
        let remove = cx.debug_bounds("quick-input-button-1-1").unwrap();
        cx.simulate_click(remove.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(shown(&shell, cx), ["main.rs"]);
        let readme = setup.project.path().join("docs").join("readme.md");
        shell.read_with(cx, |shell, _| {
            assert!(!shell.editor_history.entries.contains(&readme));
        });
    }

    #[gpui::test]
    fn a_line_and_column_after_the_name_put_the_cursor_there(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        quick_open(&shell, "main.rs:2:4", cx);
        assert_eq!(shown(&shell, cx), ["main.rs"]);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(cursor(&shell, cx), Position::new(2, 4));
    }

    #[gpui::test]
    fn alt_enter_and_ctrl_enter_open_to_the_side(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        quick_open(&shell, "main.rs", cx);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        quick_open(&shell, "models", cx);
        // A key press tells the modifiers first, as a keyboard does.
        let alt = Modifiers {
            alt: true,
            ..Modifiers::none()
        };
        cx.simulate_modifiers_change(alt);
        cx.simulate_keystrokes("alt-enter");
        cx.simulate_modifiers_change(Modifiers::none());
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| assert_eq!(shell.editors.groups.len(), 2));
        quick_open(&shell, "readme", cx);
        cx.simulate_modifiers_change(Modifiers::control());
        cx.simulate_keystrokes("ctrl-enter");
        cx.simulate_modifiers_change(Modifiers::none());
        cx.run_until_parked();
        // The side is the active group's: the second group has none, so a third opens.
        shell.read_with(cx, |shell, _| assert_eq!(shell.editors.groups.len(), 3));
        let readme = setup.project.path().join("docs").join("readme.md");
        assert_eq!(active_path(&shell, cx), Some(readme));
    }

    #[gpui::test]
    fn right_opens_the_file_and_keeps_the_pick(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        quick_open(&shell, "models", cx);
        cx.simulate_keystrokes("right");
        cx.run_until_parked();
        let models = setup.project.path().join("src").join("models.rs");
        assert_eq!(active_path(&shell, cx), Some(models));
        assert!(shell.read_with(cx, |shell, _| shell.quick_input.is_some()));
    }

    #[gpui::test]
    fn a_new_file_is_found_once_the_watcher_tells(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        let added = setup.project.path().join("src").join("parser.rs");
        fs::write(&added, "").unwrap();
        let change = FileChange {
            path: added.clone(),
            kind: ChangeKind::Added,
        };
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| shell.files_changed(&[change], window, cx))
        });
        cx.run_until_parked();
        quick_open(&shell, "parser", cx);
        assert_eq!(shown(&shell, cx), ["parser.rs"]);
    }

    #[gpui::test]
    fn ctrl_p_again_goes_down_and_letting_go_of_ctrl_opens(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        for name in ["readme", "main.rs"] {
            quick_open(&shell, name, cx);
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
        }
        cx.simulate_keystrokes("ctrl-p");
        cx.run_until_parked();
        cx.simulate_keystrokes("ctrl-p");
        cx.run_until_parked();
        cx.simulate_modifiers_change(Modifiers::none());
        cx.run_until_parked();
        let readme = setup.project.path().join("docs").join("readme.md");
        assert_eq!(active_path(&shell, cx), Some(readme));
    }

    #[gpui::test]
    fn the_history_is_kept_for_the_folder(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        quick_open(&shell, "models", cx);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        shell.update(cx, |shell, cx| shell.save_workspace_state(cx));
        let models = setup.project.path().join("src").join("models.rs");
        shell.read_with(cx, |shell, _| {
            let id = &shell.workspace.as_ref().unwrap().id;
            let store = shell.store.as_ref().unwrap();
            let kept = store.load_editor_history(Some(id)).unwrap();
            assert_eq!(kept.entries, std::slice::from_ref(&models));
        });
        // The folder opened again lists it before anything is typed.
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                let folder = shell.workspace.as_ref().unwrap().folder.clone();
                shell.use_folder(None, window, cx);
                shell.use_folder(Some(folder), window, cx);
            })
        });
        cx.run_until_parked();
        quick_open(&shell, "", cx);
        assert_eq!(shown(&shell, cx), ["models.rs"]);
    }

    #[test]
    fn a_line_and_a_column_after_the_name_are_where_to_go() {
        let at = |text| extract_range(text).map(|(filter, p)| (filter, p.line, p.column));
        assert_eq!(at("main.rs:12"), Some(("main.rs", 12, 1)));
        assert_eq!(at("main.rs:12:5"), Some(("main.rs", 12, 5)));
        assert_eq!(at("main.rs#12,5"), Some(("main.rs", 12, 5)));
        assert_eq!(at("main.rs(12)"), Some(("main.rs", 12, 1)));
        assert_eq!(at("main.rs:line 7"), Some(("main.rs", 7, 1)));
        assert_eq!(at("main.rs :12"), Some(("main.rs", 12, 1)));
        assert_eq!(at("main.rs:12-40"), Some(("main.rs", 12, 1)));
        assert_eq!(at("main.rs:"), Some(("main.rs", 1, 1)));
        assert_eq!(at("main.rs"), None);
        assert_eq!(at("a:b"), None);
    }
}
