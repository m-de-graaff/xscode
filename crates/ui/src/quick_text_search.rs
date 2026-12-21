//! `%` in quick access: text searched for across the folder's files, as VS Code 1.150.0's
//! `textSearchQuickAccess.ts` (`src/vs/workbench/contrib/search/browser/quickTextSearch/`, MIT,
//! Copyright (c) Microsoft Corporation). Each file is a header with an Open File button over its
//! matches, at most 30 files of 10 matches; a match opens with its text selected, or moves the
//! search to the Search view. The search runs on the background executor and the rows follow
//! what it found ten times a second, so typing never waits for it.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use buffer::{Position, Selection};
use futures::future::{self, Either};
use gpui::{AppContext, Context, Task, Window};
use search::{FileResult, FileSearchOptions, PreviewOptions, TextQuery, TextRange, TextSearch};

use crate::icons;
use crate::quick_access::Purpose;
use crate::quick_access::providers::Provider;
use crate::quick_pick::{Accept, QuickButton, QuickItem, RowIcon};
use crate::search_view::results::SearchResults;
use crate::shell::Shell;

/// `TEXT_SEARCH_QUICK_ACCESS_PREFIX`.
pub const PREFIX: &str = "%";
/// `MAX_FILES_SHOWN` and `MAX_RESULTS_PER_FILE`.
pub const MAX_FILES_SHOWN: usize = 30;
pub const MAX_RESULTS_PER_FILE: usize = 10;
/// `previewText.substring(0, 999)`.
const MAX_LABEL_CHARS: usize = 999;
/// How often the rows take in what the search found so far.
const STREAM_INTERVAL: Duration = Duration::from_millis(100);

/// What a row of `%` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextRow {
    /// "Enter a term to search for across your files." or "No matching results".
    Message,
    /// A file's header: its button opens it.
    File(PathBuf),
    /// A match: opens its file with the match selected; its button moves the search to the
    /// Search view.
    Match(PathBuf, TextRange),
    /// "More" after a file's tenth match, and "See More Files" after the thirtieth file: the
    /// Search view.
    More,
}

/// The search behind `%`, and what it found so far.
#[derive(Default)]
pub struct TextAccess {
    pub rows: Vec<TextRow>,
    pub results: SearchResults,
    /// The search ended.
    pub done: bool,
    pub running: Option<RunningTextSearch>,
}

/// A search that runs: dropped, it stops.
pub struct RunningTextSearch {
    _task: Task<()>,
    cancel: Arc<AtomicBool>,
}

impl Drop for RunningTextSearch {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// `_getPicksFromMatches`: a header for each file, the active editor's first, the rest in
/// `search.sortOrder`; then its matches, their line trimmed with the match highlighted.
pub fn text_rows(
    results: &SearchResults,
    order: settings::SearchSortOrder,
    first: Option<&std::path::Path>,
) -> Vec<(QuickItem, TextRow)> {
    let mut files = results.sorted(order);
    if let Some(first) = first
        && let Some(at) = files
            .iter()
            .position(|&index| results.files()[index].path == first)
    {
        let index = files.remove(at);
        files.insert(0, index);
    }
    let mut rows = Vec::new();
    for (shown, &index) in files.iter().enumerate() {
        if shown == MAX_FILES_SHOWN {
            rows.push((
                QuickItem::new("See More Files")
                    .with_icon(RowIcon::Lucide(icons::ELLIPSIS))
                    .with_separator(""),
                TextRow::More,
            ));
            break;
        }
        let file = &results.files()[index];
        let mut header = QuickItem::new(file.name())
            .with_header()
            .with_button(QuickButton {
                icon: icons::FILE,
                tooltip: "Open File",
                always_visible: false,
            });
        if let Some(description) = results.description(file) {
            header = header.with_description(description);
        }
        rows.push((header, TextRow::File(file.path.clone())));
        for (count, found) in file.matches.iter().enumerate() {
            if count == MAX_RESULTS_PER_FILE {
                rows.push((
                    QuickItem::new("More").with_icon(RowIcon::Lucide(icons::ELLIPSIS)),
                    TextRow::More,
                ));
                break;
            }
            let preview = found.preview();
            let line = format!("{}{}{}", preview.before, preview.inside, preview.after);
            let trimmed = line.trim();
            let lead = line[..line.len() - line.trim_start().len()].chars().count();
            let label: String = trimmed.chars().take(MAX_LABEL_CHARS).collect();
            let start = preview.before.chars().count().saturating_sub(lead);
            let end = start + preview.inside.chars().count();
            let mut item = QuickItem::new(label).with_button(QuickButton {
                icon: icons::SEARCH,
                tooltip: "Open in Search View",
                always_visible: false,
            });
            item.highlights.push(start..end);
            rows.push((item, TextRow::Match(file.path.clone(), found.range)));
        }
    }
    rows
}

impl Shell {
    /// `workbench.action.quickTextSearch` (Search: Quick Search): `%` with the text selected in
    /// the editor that has the keyboard.
    pub fn quick_text_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let seed = self
            .active_view()
            .filter(|view| view.read(cx).focus.is_focused(window))
            .and_then(|_| self.search_seed(false, window, cx))
            .unwrap_or_default();
        let value = format!("{PREFIX}{seed}");
        self.quick_access(&value, window, cx);
    }

    fn text_access(&mut self) -> Option<&mut TextAccess> {
        match &mut self.quick_input.as_mut()?.purpose {
            Purpose::QuickAccess(access) if access.provider == Some(Provider::TextSearch) => {
                Some(&mut *access.text)
            }
            _ => None,
        }
    }

    /// The text after `%` changed: the last search stops and a new one starts.
    pub(crate) fn text_search_changed(&mut self, text: &str, cx: &mut Context<Self>) {
        let folder = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.folder.clone());
        let Some(access) = self.text_access() else {
            return;
        };
        *access = TextAccess {
            results: SearchResults::new(folder.clone()),
            ..TextAccess::default()
        };
        if text.is_empty() {
            access.done = true;
            self.show_text_rows(cx);
            return;
        }
        let options = &self.settings.search;
        let query = TextQuery::new(text, false, false, false, options.smart_case);
        let mut search = TextSearch::new(query, folder, FileSearchOptions::new(&self.settings));
        search.max_results = options.max_results;
        search.preview = PreviewOptions::for_view(false);
        let open = self.open_texts(cx);
        let batch: Arc<Mutex<Vec<FileResult>>> = Arc::default();
        let found = batch.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let mut searching = cx.background_spawn(async move {
            let add = move |file: FileResult| {
                if let Ok(mut batch) = found.lock() {
                    batch.push(file);
                }
            };
            search::search_text(&search, &open, &stop, &add)
        });
        let task = cx.spawn(async move |shell, cx| {
            loop {
                let tick = cx.background_executor().timer(STREAM_INTERVAL);
                let ended = match future::select(&mut searching, tick).await {
                    Either::Left(_) => true,
                    Either::Right(_) => false,
                };
                let files = batch.lock().map(|mut batch| std::mem::take(&mut *batch));
                let taken = shell.update(cx, |shell, cx| {
                    let Some(access) = shell.text_access() else {
                        return;
                    };
                    for file in files.unwrap_or_default() {
                        access.results.add(file);
                    }
                    if ended {
                        access.done = true;
                        access.running = None;
                    }
                    shell.show_text_rows(cx);
                });
                if taken.is_err() || ended {
                    return;
                }
            }
        });
        if let Some(access) = self.text_access() {
            access.running = Some(RunningTextSearch {
                _task: task,
                cancel,
            });
        }
        self.show_text_rows(cx);
    }

    /// The rows for what was found, the keyboard kept on its row.
    fn show_text_rows(&mut self, cx: &mut Context<Self>) {
        let order = self.settings.search.sort_order;
        let first = self.active_doc().and_then(|doc| doc.path.clone());
        let Some(input) = &mut self.quick_input else {
            return;
        };
        let pick = input.pick.clone();
        let Purpose::QuickAccess(access) = &mut input.purpose else {
            return;
        };
        let text = &mut access.text;
        let empty = pick.read(cx).text(cx).len() <= PREFIX.len();
        let mut rows = text_rows(&text.results, order, first.as_deref());
        if empty {
            rows = vec![(
                QuickItem::new("Enter a term to search for across your files."),
                TextRow::Message,
            )];
        } else if rows.is_empty() && text.done {
            rows = vec![(QuickItem::new("No matching results"), TextRow::Message)];
        }
        let active = pick
            .read(cx)
            .active_item()
            .and_then(|index| text.rows.get(index).cloned());
        let (items, kinds): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
        let keep = active.and_then(|active| kinds.iter().position(|row| *row == active));
        text.rows = kinds;
        let busy = text.running.is_some();
        pick.update(cx, |pick, cx| {
            pick.set_items(items, cx);
            if let Some(index) = keep {
                pick.set_active_item(index);
            }
            pick.set_busy(busy, cx);
        });
    }

    /// Enter or a click on a row of `%`.
    pub(crate) fn text_search_accepted(
        &mut self,
        index: usize,
        accept: Accept,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self
            .text_access()
            .and_then(|access| access.rows.get(index).cloned())
        else {
            return;
        };
        match row {
            TextRow::Message => {}
            TextRow::More => self.text_search_to_view(window, cx),
            TextRow::File(path) => self.open_text_row(path, None, accept, window, cx),
            TextRow::Match(path, range) => {
                self.open_text_row(path, Some(range), accept, window, cx);
            }
        }
    }

    /// A row's button: a header's opens its file, a match's moves the search to the Search
    /// view.
    pub(crate) fn text_search_button(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self
            .text_access()
            .and_then(|access| access.rows.get(index).cloned())
        else {
            return;
        };
        match row {
            TextRow::File(path) => {
                self.open_text_row(path, None, Accept::default(), window, cx);
            }
            TextRow::Match(..) | TextRow::More => self.text_search_to_view(window, cx),
            TextRow::Message => {}
        }
    }

    /// `handleAccept`: the file opens with the match selected, kept with Ctrl or
    /// `workbench.editor.enablePreviewFromQuickOpen` off, to the side with Alt; Right at the
    /// end of the box opens it and keeps the pick.
    fn open_text_row(
        &mut self,
        path: PathBuf,
        range: Option<TextRange>,
        accept: Accept,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let editors = &self.settings.editors;
        let open_pinned = !editors.enable_preview_from_quick_open || !editors.enable_preview;
        let pinned = accept.ctrl || accept.background || open_pinned;
        let side = accept.alt || (open_pinned && accept.ctrl);
        let selection = range.map(|range| {
            Selection::new(
                Position::new(range.start_line + 1, range.start_column + 1),
                Position::new(range.end_line + 1, range.end_column + 1),
            )
        });
        if !accept.background {
            self.close_quick_pick(false, window, cx);
        }
        self.open_result_selecting(
            path,
            selection,
            pinned,
            side,
            !accept.background,
            window,
            cx,
        );
    }

    /// `moveToSearchViewlet`: the Search view searches for the text, and the pick closes.
    fn text_search_to_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = &self.quick_input else {
            return;
        };
        let text = input.pick.read(cx).text(cx);
        let query = text.strip_prefix(PREFIX).unwrap_or(&text).to_owned();
        self.close_quick_pick(false, window, cx);
        self.show_side_bar_view(state::SideBarView::Search, cx);
        self.search_view.update(cx, |view, cx| {
            view.set_query(&query, cx);
            view.focus_input(false, window, cx);
        });
        self.run_search(cx);
    }
}

#[cfg(test)]
mod tests;
