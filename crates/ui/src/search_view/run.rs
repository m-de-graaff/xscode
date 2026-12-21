//! Running the Search view's search, as VS Code 1.150.0's `searchView.ts` does
//! (`triggerQueryChange`, `onQueryTriggered`, `onSearchComplete`): on type after
//! `search.searchOnTypeDebouncePeriod`, at once on Enter or a toggle. The search runs on the
//! background executor and hands over each file's matches as it finds them; the window takes
//! what was found ten times a second and when the search ends, so a large folder never blocks
//! it. A new search stops the last.
//! MIT, Copyright (c) Microsoft Corporation.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::future::{self, Either};
use gpui::{AppContext, Context, Entity, Task, Window};
use search::{
    FileResult, FileSearchOptions, OpenText, PreviewOptions, TextSearch, parse_search_paths,
};

use super::message::{Found, MessageLink, Scope};
use super::results::SearchResults;
use super::{SearchInput, SearchToggle, SearchView, SearchViewEvent};
use crate::shell::Shell;

/// `previewOptions` of the Search editor's search: one line of at most 1,000 characters.
const EDITOR_PREVIEW: PreviewOptions = PreviewOptions {
    match_lines: 1,
    chars_per_line: 1000,
};

/// How often the window takes in what the search found so far.
const STREAM_INTERVAL: Duration = Duration::from_millis(100);

/// A search that runs: dropped, it stops.
pub struct RunningSearch {
    _task: Task<()>,
    cancel: Arc<AtomicBool>,
}

impl Drop for RunningSearch {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Shell {
    /// What the Search view told the window.
    pub(crate) fn search_view_event(
        &mut self,
        event: SearchViewEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SearchViewEvent::QueryChanged => self.search_on_type(cx),
            SearchViewEvent::Submit => self.run_search(cx),
            SearchViewEvent::ReplaceChanged => cx.notify(),
            SearchViewEvent::ReplaceAll => self.replace_all_search_results(window, cx),
            SearchViewEvent::Link(link) => self.follow_search_link(link, window, cx),
            SearchViewEvent::Open(open) => self.open_search_match(open, window, cx),
            SearchViewEvent::UndoReplace => self.undo_search_replace(window, cx),
            SearchViewEvent::Run(id) => {
                self.run(id, window, cx);
            }
        }
    }

    /// `search.searchOnType`: the search runs once typing stops for the debounce period.
    fn search_on_type(&mut self, cx: &mut Context<Self>) {
        let view = self.search_view.clone();
        self.search_on_type_in(&view, cx);
    }

    /// The same for the inputs of the Search view or of a Search editor.
    pub(crate) fn search_on_type_in(&mut self, view: &Entity<SearchView>, cx: &mut Context<Self>) {
        if !self.settings.search.search_on_type {
            return;
        }
        let delay = Duration::from_millis(self.settings.search.search_on_type_debounce);
        let weak = view.downgrade();
        let task = cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(delay).await;
            let _ = shell.update(cx, |shell, cx| {
                let Some(view) = weak.upgrade() else {
                    return;
                };
                // Typing that came back to the query of the last search searches nothing.
                let inputs = view.read(cx);
                if inputs.last_run.as_ref() != Some(&inputs.query_key(cx)) {
                    shell.run_search_in(&view, cx);
                }
            });
        });
        view.update(cx, |view, _| view.debounce = Some(task));
    }

    /// The texts of the open editors, searched in place of their files: untitled ones under
    /// their names.
    pub(crate) fn open_texts(&self, cx: &Context<Self>) -> Vec<OpenText> {
        self.documents
            .iter()
            // A Search editor's results are not searched.
            .filter(|doc| doc.search.is_none())
            .map(|doc| OpenText {
                path: doc
                    .path
                    .clone()
                    .unwrap_or_else(|| PathBuf::from(&doc.untitled)),
                text: doc.view.read(cx).editor.buffer().text(),
            })
            .collect()
    }

    /// `onQueryTriggered`: stops the last search and starts one with what the view has. An
    /// empty search input clears the results.
    pub fn run_search(&mut self, cx: &mut Context<Self>) {
        let view = self.search_view.clone();
        self.run_search_in(&view, cx);
    }

    /// The same for the inputs of the Search view or of a Search editor. A Search editor's
    /// search shows when it ends: [`Shell::search_editor_done`].
    pub(crate) fn run_search_in(&mut self, target: &Entity<SearchView>, cx: &mut Context<Self>) {
        let folder = self
            .workspace
            .as_ref()
            .map(|workspace| workspace.folder.clone());
        let home = std::env::home_dir();
        let options = &self.settings.search;
        let view = target.read(cx);
        let in_editor = view.in_editor;
        let query = view.text_query(options.smart_case, cx);
        let scope = Scope {
            includes: view.includes.read(cx).text(),
            excludes: view.excludes.read(cx).text(),
            only_open_editors: view.only_open_editors,
            use_excludes: view.use_excludes,
        };
        let mut search = TextSearch::new(
            query,
            folder.clone(),
            FileSearchOptions::new(&self.settings),
        );
        search.includes = parse_search_paths(&scope.includes, folder.as_deref(), home.as_deref());
        search.excludes = parse_search_paths(&scope.excludes, folder.as_deref(), home.as_deref());
        search.use_excludes_and_ignore_files = scope.use_excludes;
        search.only_open_editors = scope.only_open_editors;
        search.max_results = options.max_results;
        if in_editor {
            search.preview = EDITOR_PREVIEW;
            search.context_lines = view.context_line_count(cx);
        }
        let open = self.open_texts(cx);
        let empty = search.query.pattern.is_empty();
        target.update(cx, |view, cx| {
            view.last_run = Some(view.query_key(cx));
            view.debounce = None;
            view.running = None;
            view.results = SearchResults::new(folder);
            view.list.reset();
            view.replace_message = None;
            view.found = Found::default();
            view.done = false;
            view.query_error = None;
            view.scope = scope;
            view.set_has_results(false, cx);
            if !empty {
                view.add_to_history(cx);
            }
            cx.notify();
        });
        if empty {
            if in_editor {
                self.search_editor_done(target, cx);
            }
            return;
        }
        // The search's threads only add to the batch: waking the window from them would tie
        // it to their pace.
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
        let weak = target.downgrade();
        let task = cx.spawn(async move |shell, cx| {
            let summary = loop {
                let tick = cx.background_executor().timer(STREAM_INTERVAL);
                let ended = match future::select(&mut searching, tick).await {
                    Either::Left((summary, _)) => Some(summary),
                    Either::Right(_) => None,
                };
                let files = batch.lock().map(|mut batch| std::mem::take(&mut *batch));
                let Some(view) = weak.upgrade() else {
                    return;
                };
                let taken = shell.update(cx, |_, cx| {
                    view.update(cx, |view, cx| {
                        view.take_files(files.unwrap_or_default(), cx);
                    });
                });
                if taken.is_err() {
                    return;
                }
                if let Some(summary) = ended {
                    break summary;
                }
            };
            let Some(view) = weak.upgrade() else {
                return;
            };
            let _ = shell.update(cx, |shell, cx| {
                view.update(cx, |view, cx| {
                    match summary {
                        Ok(summary) => {
                            view.found.cancelled = summary.cancelled;
                            view.found.limit_hit = summary.limit_hit;
                        }
                        Err(err) => view.query_error = Some(err.0),
                    }
                    view.done = true;
                    view.running = None;
                    cx.notify();
                });
                if in_editor {
                    shell.search_editor_done(&view, cx);
                }
            });
        });
        target.update(cx, |view, _| {
            view.running = Some(RunningSearch {
                _task: task,
                cancel,
            });
        });
    }

    /// A link in the line under the inputs.
    fn follow_search_link(
        &mut self,
        link: MessageLink,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match link {
            MessageLink::OpenSettings => self.open_settings(window, cx),
            MessageLink::SearchAgain => self.run_search(cx),
            MessageLink::SearchAgainInAllFiles => {
                self.search_view.update(cx, |view, cx| {
                    view.set_input(SearchInput::Includes, "", cx);
                    view.set_input(SearchInput::Excludes, "", cx);
                });
                self.run_search(cx);
            }
            // The toggles search again themselves.
            MessageLink::EnableExcludes => {
                self.search_view
                    .update(cx, |view, cx| view.toggle(SearchToggle::UseExcludes, cx));
            }
            MessageLink::DisableOpenEditors => {
                self.search_view.update(cx, |view, cx| {
                    view.toggle(SearchToggle::OnlyOpenEditors, cx);
                });
            }
        }
    }

    /// Whether a search runs.
    #[cfg(test)]
    pub fn search_running(&self, cx: &gpui::App) -> bool {
        self.search_view.read(cx).running.is_some()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs;
    use std::path::Path;
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
    use state::StateStore;
    use tempfile::{TempDir, tempdir};

    use super::*;
    use crate::search_view::SearchView;

    pub(crate) struct Setup {
        pub user: TempDir,
        pub project: TempDir,
    }

    /// A folder with `hello` four times in three files, and once in a file of its own kind.
    pub(crate) fn setup() -> Setup {
        let project = tempdir().unwrap();
        fs::create_dir(project.path().join("src")).unwrap();
        fs::write(project.path().join("a.txt"), "hello world\nhello again\n").unwrap();
        fs::write(project.path().join("src/b.rs"), "fn hello() {}\n").unwrap();
        fs::write(project.path().join("notes.md"), "Hello\n").unwrap();
        Setup {
            user: tempdir().unwrap(),
            project,
        }
    }

    pub(crate) fn start<'a>(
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
            shell.keep_backups_in(&user);
            shell.start_up(Some(folder), None, window, cx);
            shell
        });
        cx.run_until_parked();
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_search(window, cx)));
        cx.run_until_parked();
        (shell, cx)
    }

    pub(crate) fn view<R>(
        shell: &Entity<Shell>,
        cx: &mut VisualTestContext,
        read: impl FnOnce(&SearchView, &gpui::App) -> R,
    ) -> R {
        cx.update(|_, cx| read(shell.read(cx).search_view.read(cx), cx))
    }

    /// Files and matches found.
    pub(crate) fn found(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (usize, usize) {
        view(shell, cx, |view, _| (view.found.files, view.found.matches))
    }

    fn message(cx: &mut VisualTestContext, shell: &Entity<Shell>) -> String {
        view(shell, cx, |view, _| {
            super::super::message::message(&view.found, view.done, &view.scope)
                .into_iter()
                .map(|part| match part {
                    MessagePart::Text(text) => text,
                    MessagePart::Link(label, _) => format!("[{label}]"),
                })
                .collect()
        })
    }

    pub(crate) fn press_alt(keys: &str, cx: &mut VisualTestContext) {
        let alt = Modifiers {
            alt: true,
            ..Modifiers::none()
        };
        cx.simulate_modifiers_change(alt);
        cx.simulate_keystrokes(keys);
        cx.simulate_modifiers_change(Modifiers::none());
        cx.run_until_parked();
    }

    use super::super::message::MessagePart;

    #[gpui::test]
    fn typing_searches_once_typing_stops(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        cx.simulate_input("hello");
        cx.run_until_parked();
        assert_eq!(found(&shell, cx), (0, 0));
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.run_until_parked();
        // Smart case is off: `Hello` matches too.
        assert_eq!(found(&shell, cx), (3, 4));
        assert_eq!(message(cx, &shell), "4 results in 3 files");
        assert!(cx.debug_bounds("search-messages").is_some());
        assert!(!view(&shell, cx, |view, _| view.running.is_some()));
        let history = view(&shell, cx, |view, _| view.query_history.items().to_vec());
        assert_eq!(history, ["hello"]);
    }

    #[gpui::test]
    fn enter_and_the_toggles_search_at_once(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        cx.simulate_input("Hello");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(found(&shell, cx), (3, 4));
        press_alt("alt-c", cx);
        assert_eq!(found(&shell, cx), (1, 1));
        press_alt("alt-c", cx);
        assert_eq!(found(&shell, cx), (3, 4));
        // `Hell` is in each, but never a whole word.
        press_alt("alt-w", cx);
        cx.simulate_keystrokes("backspace enter");
        cx.run_until_parked();
        assert_eq!(found(&shell, cx), (0, 0));
    }

    #[gpui::test]
    fn nothing_found_says_why_and_offers_the_settings(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        cx.simulate_input("absent");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(
            message(cx, &shell),
            "No results found. Review your configured exclusions and check your gitignore files \
             - [Open Settings]"
        );
        assert!(cx.debug_bounds("search-link-Open Settings").is_some());
    }

    #[gpui::test]
    fn files_to_include_narrow_the_search_until_searched_again_in_all(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        cx.simulate_input("hello");
        cx.simulate_keystrokes("ctrl-shift-j ctrl-down");
        cx.simulate_input("src");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(found(&shell, cx), (1, 1));
        cx.simulate_keystrokes("ctrl-down");
        cx.simulate_input("*.rs");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(found(&shell, cx), (0, 0));
        assert_eq!(
            message(cx, &shell),
            "No results found in 'src' excluding '*.rs' - [Search again in all files]"
        );
        let link = cx
            .debug_bounds("search-link-Search again in all files")
            .unwrap();
        cx.simulate_click(link.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(found(&shell, cx), (3, 4));
        let includes = view(&shell, cx, |view, cx| view.includes.read(cx).text());
        assert_eq!(includes, "");
    }

    #[gpui::test]
    fn open_editors_are_searched_with_their_unsaved_text(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.run("workbench.action.files.newUntitledFile", window, cx);
            })
        });
        cx.simulate_input("hello there");
        cx.run_until_parked();
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_search(window, cx)));
        cx.simulate_input("hello");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(found(&shell, cx), (4, 5));
        let untitled = view(&shell, cx, |view, _| {
            view.results
                .file(Path::new("Untitled-1"))
                .map(|file| file.count())
        });
        assert_eq!(untitled, Some(1));
        // Only in the open editors.
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.search_view.update(cx, |view, cx| {
                    view.toggle(SearchToggle::OnlyOpenEditors, cx)
                });
            })
        });
        cx.run_until_parked();
        assert_eq!(found(&shell, cx), (1, 1));
        assert_eq!(
            message(cx, &shell),
            "1 result in 1 file - searching only in open files ([disable])"
        );
    }

    #[gpui::test]
    fn a_regular_expression_that_does_not_parse_says_why(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        press_alt("alt-r", cx);
        cx.simulate_input("(hello");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let error = view(&shell, cx, |view, _| view.query_error.clone());
        assert!(error.is_some_and(|error| error.contains("unclosed group")));
        assert_eq!(found(&shell, cx), (0, 0));
    }

    #[gpui::test]
    fn the_result_limit_cuts_the_search_and_says_so(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        cx.update(|_, cx| shell.update(cx, |shell, _| shell.settings.search.max_results = Some(2)));
        cx.simulate_input("hello");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let (files, matches) = found(&shell, cx);
        assert!(matches <= 2 && files >= 1, "{files} {matches}");
        assert!(view(&shell, cx, |view, _| view.found.limit_hit));
        let shown = cx.debug_bounds("search-messages").unwrap();
        assert!(shown.size.height.as_f32() > 20.0);
    }

    #[gpui::test]
    fn a_new_search_stops_the_last(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.search_view.update(cx, |view, cx| {
                    view.set_input(SearchInput::Query, "hello", cx);
                });
                shell.run_search(cx);
                assert!(shell.search_running(cx));
                shell.search_view.update(cx, |view, cx| {
                    view.set_input(SearchInput::Query, "fn", cx);
                });
                shell.run_search(cx);
            })
        });
        cx.run_until_parked();
        assert_eq!(found(&shell, cx), (1, 1));
        assert!(!shell.read_with(cx, |shell, cx| shell.search_running(cx)));
    }

    #[gpui::test]
    fn the_view_is_kept_for_the_folder(cx: &mut TestAppContext) {
        let setup = setup();
        {
            let (shell, cx) = start(cx, &setup);
            cx.simulate_input("hello");
            cx.simulate_keystrokes("enter ctrl-shift-j");
            press_alt("alt-r", cx);
            cx.update(|_, cx| shell.update(cx, |shell, cx| shell.save_workspace_state(cx)));
            // The state file is open while the window is.
            cx.update(|window, _| window.remove_window());
            cx.run_until_parked();
            drop(shell);
        }
        cx.run_until_parked();
        let (shell, cx) = start(cx, &setup);
        let (query, regex, details, history) = view(&shell, cx, |view, cx| {
            (
                view.query.read(cx).text(),
                view.is_regex,
                view.details_shown,
                view.query_history.items().to_vec(),
            )
        });
        assert_eq!(query, "hello");
        assert!(regex && details);
        assert_eq!(history, ["hello"]);
    }
}
