//! Replacing what the Search view found, as VS Code 1.150.0 does: a match, a file's matches, a
//! folder's or all of them (`searchActionsRemoveReplace.ts`, `replaceService.ts` and
//! `searchView.replaceAll`), and dismissing results (`search.action.remove`). A file open in an
//! editor takes the replacements as one edit, which its editor undoes, and is saved, as
//! `ReplaceService.replace` saves each file it changed; any other file is read, changed and
//! written in its own encoding and line endings. Undo with the results focused takes the last
//! replacement back in all its files, if none changed since, as VS Code's workspace undo.
//! A match whose text is no longer there is left as it is.
//! MIT, Copyright (c) Microsoft Corporation.

use std::ops::Not;
use std::path::{Path, PathBuf};

use backend::{Expected, FileStat, WriteOptions};
use buffer::{Edit, Range};
use gpui::{AppContext, Context, Window};
use search::{ReplacePattern, TextRange};

use super::SearchView;
use super::list::RowKey;
use super::results::{Row, replaced_text, text_at};
use crate::editors::part::DocId;
use crate::files::{self, ask};
use crate::notifications::{
    self,
    model::{Notification, Severity},
};
use crate::shell::Shell;

/// What to replace or dismiss: a row of the results, or all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplaceTarget {
    Row(RowKey),
    All,
}

/// The replacements of one file: each match's range, the text it had and what it becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileReplacement {
    pub path: PathBuf,
    pub matches: Vec<(u64, TextRange, String, String)>,
}

/// How a file was before a replacement and after it, to undo it.
#[derive(Debug, Clone)]
enum Undo {
    Open {
        doc: DocId,
        before: String,
        after: String,
    },
    Closed {
        path: PathBuf,
        before: Vec<u8>,
        written: FileStat,
    },
}

/// The last replacement, across its files.
#[derive(Debug, Clone, Default)]
pub struct ReplaceUndo {
    files: Vec<Undo>,
}

/// `Replaced {0} occurrences across {1} files with '{2}'.`, and its other forms.
pub fn after_replace_all_message(occurrences: usize, files: usize, with: &str) -> String {
    let what = if occurrences == 1 {
        "occurrence"
    } else {
        "occurrences"
    };
    let where_ = if files == 1 { "file" } else { "files" };
    if with.is_empty() {
        format!("Replaced {occurrences} {what} across {files} {where_}.")
    } else {
        format!("Replaced {occurrences} {what} across {files} {where_} with '{with}'.")
    }
}

/// `Replace {0} occurrences across {1} files with '{2}'?`, and its other forms; a long
/// replacement shows its first 10 lines.
pub fn replace_all_confirmation(occurrences: usize, files: usize, with: &str) -> String {
    let what = if occurrences == 1 {
        "occurrence"
    } else {
        "occurrences"
    };
    let where_ = if files == 1 { "file" } else { "files" };
    let lines: Vec<&str> = with.split('\n').collect();
    let shown = if lines.len() > 10 {
        format!("{}\n...", lines[..10].join("\n"))
    } else {
        with.to_owned()
    };
    if shown.is_empty() {
        format!("Replace {occurrences} {what} across {files} {where_}?")
    } else {
        format!("Replace {occurrences} {what} across {files} {where_} with '{shown}'?")
    }
}

/// The text a match had, as a range of `text` shows it, without `\r`.
fn same_text(found: &str, expected: &str) -> bool {
    found.replace("\r\n", "\n") == expected.replace("\r\n", "\n")
}

/// The replacement, with the line breaks of the file.
fn with_line_breaks(text: &str, crlf: bool) -> String {
    if crlf {
        text.replace("\r\n", "\n").replace('\n', "\r\n")
    } else {
        text.to_owned()
    }
}

impl SearchView {
    /// The replacement pattern of the replace input, for the query of the search input.
    pub fn replace_pattern(&self, smart_case: bool, cx: &gpui::App) -> Option<ReplacePattern> {
        self.replace_pattern_or_error(smart_case, cx).ok()
    }

    /// [`Self::replace_pattern`], or why JavaScript's engine, which works out a replacement as
    /// VS Code's does, cannot read the query (Rust's engine searches with more than it reads).
    fn replace_pattern_or_error(
        &self,
        smart_case: bool,
        cx: &gpui::App,
    ) -> Result<ReplacePattern, String> {
        let query = self.text_query(smart_case, cx);
        ReplacePattern::new(&self.replace.read(cx).text(), &query)
    }

    /// The files and matches a target covers.
    fn target_matches(&self, target: &ReplaceTarget) -> Vec<(PathBuf, Vec<u64>)> {
        let files = self.results.files();
        let whole = |path: &Path| {
            files
                .iter()
                .find(|file| file.path == path)
                .map(|file| {
                    (
                        file.path.clone(),
                        file.matches.iter().map(|found| found.id).collect(),
                    )
                })
                .into_iter()
                .collect()
        };
        match target {
            ReplaceTarget::All => files
                .iter()
                .map(|file| {
                    (
                        file.path.clone(),
                        file.matches.iter().map(|found| found.id).collect(),
                    )
                })
                .collect(),
            ReplaceTarget::Row(RowKey::Match(path, id)) => vec![(path.clone(), vec![*id])],
            ReplaceTarget::Row(RowKey::File(path)) => whole(path),
            ReplaceTarget::Row(RowKey::Folder(folder)) => files
                .iter()
                .filter(|file| file.path.starts_with(folder))
                .map(|file| {
                    (
                        file.path.clone(),
                        file.matches.iter().map(|found| found.id).collect(),
                    )
                })
                .collect(),
        }
    }

    /// What replacing a target changes, file by file.
    pub fn replacements(
        &self,
        target: &ReplaceTarget,
        smart_case: bool,
        cx: &gpui::App,
    ) -> Vec<FileReplacement> {
        let Some(pattern) = self.replace_pattern(smart_case, cx) else {
            return Vec::new();
        };
        self.target_matches(target)
            .into_iter()
            .filter_map(|(path, ids)| {
                let file = self.results.file(&path)?;
                let matches = file
                    .matches
                    .iter()
                    .filter(|found| ids.contains(&found.id))
                    .map(|found| {
                        (
                            found.id,
                            found.range,
                            found.full_match_text(false),
                            found.replace_string(&pattern, self.preserve_case),
                        )
                    })
                    .collect();
                Some(FileReplacement { path, matches })
            })
            .collect()
    }

    /// Takes matches out of the results; the keyboard goes to the row after them of the same
    /// kind, or the last of that kind (`getElementToFocusAfterRemoved`).
    pub fn remove_matches(&mut self, removed: &[(PathBuf, Vec<u64>)], cx: &mut Context<Self>) {
        let before = self.rows();
        let before_keys: Vec<RowKey> = before.iter().map(|row| self.row_key(row)).collect();
        let kind = |row: &Row| std::mem::discriminant(&row.kind);
        for (path, ids) in removed {
            for id in ids {
                self.results.remove_match(path, *id);
            }
        }
        self.found.files = self.results.file_count();
        self.found.matches = self.results.match_count();
        self.set_has_results(!self.results.is_empty(), cx);
        let Some(focused) = self.list.focused.clone() else {
            return;
        };
        let after = self.rows();
        let keys: Vec<RowKey> = after.iter().map(|row| self.row_key(row)).collect();
        if keys.contains(&focused) {
            return;
        }
        let old_at = before_keys.iter().position(|key| *key == focused);
        let next = old_at.and_then(|at| {
            (at + 1..before.len())
                .filter(|&later| kind(&before[later]) == kind(&before[at]))
                .map(|later| before_keys[later].clone())
                .find(|key| keys.contains(key))
        });
        let next = next.or_else(|| {
            let same = kind(&before[old_at?]);
            after
                .iter()
                .rev()
                .find(|row| kind(row) == same)
                .map(|row| self.row_key(row))
        });
        self.list.focused = next;
        cx.notify();
    }

    /// `search.action.remove` (Delete): the row, and what is below it, leave the results.
    pub fn dismiss(&mut self, key: &RowKey, cx: &mut Context<Self>) {
        let removed = self.target_matches(&ReplaceTarget::Row(key.clone()));
        self.remove_matches(&removed, cx);
    }
}

/// Replacing in the files.
impl Shell {
    /// Replaces a row's matches, or all, in their files: Replace, Replace All in a file or a
    /// folder, and Replace All, which asks first.
    pub fn replace_search_results(
        &mut self,
        target: ReplaceTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let smart_case = self.settings.search.smart_case;
        let view = self.search_view.clone();
        let error = view.read_with(cx, |view, cx| {
            if !view.replace_shown || view.results.is_empty() {
                return None;
            }
            view.replace_pattern_or_error(smart_case, cx).err()
        });
        if let Some(error) = error {
            view.update(cx, |view, cx| {
                view.replace_message = Some(error);
                cx.notify();
            });
            return;
        }
        let (replacements, with) = view.read_with(cx, |view, cx| {
            (
                view.replacements(&target, smart_case, cx),
                view.replace.read(cx).text(),
            )
        });
        if replacements.is_empty() || !view.read(cx).replace_shown {
            return;
        }
        let occurrences: usize = replacements.iter().map(|file| file.matches.len()).sum();
        let file_count = replacements.len();
        let all = target == ReplaceTarget::All;
        self.start(window, cx, async move |shell, cx| {
            if all {
                let message = replace_all_confirmation(occurrences, file_count, &with);
                if ask(cx, &message, None, &["Replace", "Cancel"]).await != 0 {
                    return;
                }
            }
            let mut undo = ReplaceUndo::default();
            let mut done: Vec<(PathBuf, Vec<u64>)> = Vec::new();
            let mut saves: Vec<DocId> = Vec::new();
            for file in replacements {
                let open = shell.update(cx, |shell, cx| shell.replace_in_open_file(&file, cx));
                let Ok(open) = open else { return };
                let replaced = match open {
                    // Nothing replaced: the file keeps its unsaved edits, unsaved.
                    Some((_, ids, _, _)) if ids.is_empty() => ids,
                    Some((doc, ids, before, after)) => {
                        undo.files.push(Undo::Open { doc, before, after });
                        if shell
                            .read_with(cx, |shell, _| {
                                shell.doc(doc).is_some_and(|doc| doc.path.is_some())
                            })
                            .unwrap_or(false)
                        {
                            saves.push(doc);
                        }
                        ids
                    }
                    None => match replace_in_closed_file(&shell, &file, cx).await {
                        Some((ids, before, written)) => {
                            undo.files.push(Undo::Closed {
                                path: file.path.clone(),
                                before,
                                written,
                            });
                            ids
                        }
                        None => Vec::new(),
                    },
                };
                done.push((file.path, replaced));
            }
            for doc in saves {
                files::save_doc(&shell, doc, cx).await;
            }
            let _ = shell.update(cx, |shell, cx| {
                shell.search_view.update(cx, |view, cx| {
                    view.replace_history.add(&with, true);
                    view.remove_matches(&done, cx);
                    view.last_replace = Some(undo);
                    if all {
                        view.replace_message =
                            Some(after_replace_all_message(occurrences, file_count, &with));
                    }
                    cx.notify();
                });
            });
        });
    }

    /// Replaces in a file open in an editor, as one edit: the document, the matches replaced, and
    /// the text before and after. None when the file is not open.
    fn replace_in_open_file(
        &mut self,
        file: &FileReplacement,
        cx: &mut Context<Self>,
    ) -> Option<(DocId, Vec<u64>, String, String)> {
        let name = file.path.to_string_lossy();
        let doc = match self.doc_by_path(&file.path) {
            Some(id) => self.doc(id)?,
            None => self
                .documents
                .iter()
                .find(|doc| doc.path.is_none() && doc.untitled == name)?,
        };
        let id = doc.id;
        let view = doc.views().next()?.clone();
        let result = view.update(cx, |view, cx| {
            let buffer = view.editor.buffer().clone();
            let before = buffer.text();
            let crlf = before.contains("\r\n");
            let mut ids = Vec::new();
            let mut edits = Vec::new();
            for (id, range, expected, with) in &file.matches {
                let range = Range::new(
                    range.start_line + 1,
                    range.start_column + 1,
                    range.end_line + 1,
                    range.end_column + 1,
                );
                if same_text(&buffer.text_in_range(range), expected) {
                    ids.push(*id);
                    edits.push(Edit::new(range, with_line_breaks(with, crlf)));
                }
            }
            if !edits.is_empty() {
                view.editor.push_undo_stop();
                view.editor.edit(&edits);
                view.editor.push_undo_stop();
                view.changed(crate::editor_view::Reveal::Nothing, cx);
            }
            let after = view.editor.buffer().text();
            (ids, before, after)
        });
        let (ids, before, after) = result;
        Some((id, ids, before, after))
    }

    /// Undo with the results focused: the last replacement is taken back in each of its files,
    /// unless one of them changed since.
    pub fn undo_search_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(undo) = self
            .search_view
            .update(cx, |view, _| view.last_replace.take())
        else {
            return;
        };
        self.start(window, cx, async move |shell, cx| {
            // Every file has to be as the replacement left it.
            for file in &undo.files {
                let changed = match file {
                    Undo::Open { doc, after, .. } => shell
                        .read_with(cx, |shell, cx| {
                            shell
                                .doc(*doc)
                                .and_then(|doc| doc.views().next().cloned())
                                .is_none_or(|view| view.read(cx).editor.buffer().text() != *after)
                        })
                        .unwrap_or(true),
                    Undo::Closed { path, written, .. } => {
                        let stat = shell.read_with(cx, |shell, _| shell.backend.stat(path));
                        match stat {
                            Ok(stat) => cx
                                .background_spawn(stat)
                                .await
                                .is_ok_and(|stat| stat.modified == written.modified)
                                .not(),
                            Err(_) => true,
                        }
                    }
                };
                if changed {
                    let name = match file {
                        Undo::Open { doc, .. } => shell
                            .read_with(cx, |shell, _| shell.doc(*doc).map(|doc| doc.name()))
                            .ok()
                            .flatten()
                            .unwrap_or_default(),
                        Undo::Closed { path, .. } => path
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                    };
                    let message = format!(
                        "Could not undo 'Replace' across all files. Changes were made to {name}"
                    );
                    let warning = Notification::new(Severity::Warning, message);
                    notifications::show(warning, cx);
                    return;
                }
            }
            for file in undo.files {
                match file {
                    Undo::Open { doc, before, .. } => {
                        let _ = shell.update(cx, |shell, cx| {
                            let Some(view) =
                                shell.doc(doc).and_then(|doc| doc.views().next().cloned())
                            else {
                                return;
                            };
                            view.update(cx, |view, cx| {
                                let whole = {
                                    let buffer = view.editor.buffer();
                                    let last = buffer.line_count();
                                    Range::new(1, 1, last, buffer.line_len(last) + 1)
                                };
                                view.editor.push_undo_stop();
                                view.editor.edit(&[Edit::new(whole, before)]);
                                view.editor.push_undo_stop();
                                view.changed(crate::editor_view::Reveal::Nothing, cx);
                            });
                        });
                    }
                    Undo::Closed {
                        path,
                        before,
                        written,
                    } => {
                        let write = shell.read_with(cx, |shell, _| {
                            let options = WriteOptions {
                                expected: Expected::Same(written),
                                unlock: false,
                            };
                            shell.backend.write(&path, before, options)
                        });
                        if let Ok(write) = write {
                            let _ = cx.background_spawn(write).await;
                        }
                    }
                }
            }
        });
    }
}

/// Replaces in a file no editor has open: read, changed and written in its own encoding. The
/// matches replaced, the bytes before and the file as written.
async fn replace_in_closed_file(
    shell: &gpui::WeakEntity<Shell>,
    file: &FileReplacement,
    cx: &mut gpui::AsyncWindowContext,
) -> Option<(Vec<u64>, Vec<u8>, FileStat)> {
    let backend = shell.read_with(cx, |shell, _| shell.backend.clone()).ok()?;
    let file = file.clone();
    cx.background_spawn(async move {
        let content = backend.read(&file.path).await.ok()?;
        let before = content.bytes.clone();
        let decoded = encoding::decode(content.bytes)?;
        let text = decoded.text;
        let crlf = text.contains("\r\n");
        let mut ids = Vec::new();
        let mut edits = Vec::new();
        for (id, range, expected, with) in &file.matches {
            if same_text(&text_at(&text, range), expected) {
                ids.push(*id);
                edits.push((*range, with_line_breaks(with, crlf)));
            }
        }
        if edits.is_empty() {
            return Some((ids, before, content.stat));
        }
        let changed = replaced_text(&text, &edits);
        let bytes = decoded.encoding.encode([changed.as_str()]).ok()?;
        let options = WriteOptions {
            expected: Expected::Same(content.stat),
            unlock: false,
        };
        let written = backend.write(&file.path, bytes, options).await.ok()?;
        Some((ids, before, written))
    })
    .await
}

/// Dismissing results, and the commands that replace.
impl Shell {
    /// `search.action.remove` (Delete on a result).
    pub fn dismiss_search_result(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.search_view.update(cx, |view, cx| {
            if let Some(key) = view.list.focused.clone() {
                view.dismiss(&key, cx);
            }
        });
    }

    /// `search.action.replace`, `replaceAllInFile` and `replaceAllInFolder` (Ctrl+Shift+1 on a
    /// result).
    pub fn replace_search_result(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.search_view.read(cx).list.focused.clone() else {
            return;
        };
        self.replace_search_results(ReplaceTarget::Row(key), window, cx);
    }

    /// `search.action.replaceAll` (Ctrl+Alt+Enter, and the button by the replace input).
    pub fn replace_all_search_results(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_search_results(ReplaceTarget::All, window, cx);
    }

    /// The replace input, for the tests.
    #[cfg(test)]
    pub fn set_search_replace(&mut self, text: &str, cx: &mut Context<Self>) {
        self.search_view.update(cx, |view, cx| {
            view.toggle_replace(Some(true), cx);
            view.set_input(super::SearchInput::Replace, text, cx);
        });
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};

    use super::*;
    use crate::notifications::model::Severity;
    use crate::notifications::testing::{Listed, listed};
    use crate::search_view::run::tests::{found, press_alt, setup, start, view};

    fn search(text: &str, cx: &mut VisualTestContext) {
        cx.simulate_input(text);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
    }

    fn run(shell: &Entity<Shell>, id: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.run(id, window, cx)));
        cx.run_until_parked();
    }

    fn replace_with(shell: &Entity<Shell>, text: &str, cx: &mut VisualTestContext) {
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.set_search_replace(text, cx)));
        cx.run_until_parked();
    }

    /// The results take the keyboard on a row.
    fn focus_row(shell: &Entity<Shell>, key: RowKey, cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.search_view.update(cx, |view, cx| {
                    view.list.focused = Some(key);
                    window.focus(&view.list.focus, cx);
                    cx.notify();
                });
            })
        });
        cx.run_until_parked();
    }

    fn match_key(
        shell: &Entity<Shell>,
        name: &str,
        at: usize,
        cx: &mut VisualTestContext,
    ) -> RowKey {
        view(shell, cx, |view, _| {
            let file = view
                .results
                .files()
                .iter()
                .find(|file| file.path.ends_with(name))
                .unwrap();
            RowKey::Match(file.path.clone(), file.matches[at].id)
        })
    }

    #[test]
    fn the_messages_are_vs_codes() {
        assert_eq!(
            replace_all_confirmation(4, 3, "bye"),
            "Replace 4 occurrences across 3 files with 'bye'?"
        );
        assert_eq!(
            replace_all_confirmation(1, 1, ""),
            "Replace 1 occurrence across 1 file?"
        );
        let long = (0..12)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(replace_all_confirmation(2, 1, &long).ends_with("9\n...'?"));
        assert_eq!(
            after_replace_all_message(4, 3, "bye"),
            "Replaced 4 occurrences across 3 files with 'bye'."
        );
        assert_eq!(
            after_replace_all_message(1, 2, ""),
            "Replaced 1 occurrence across 2 files."
        );
    }

    #[gpui::test]
    fn replacing_a_match_changes_only_it_in_its_file(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        replace_with(&shell, "bye", cx);
        let second = match_key(&shell, "a.txt", 1, cx);
        focus_row(&shell, second, cx);
        cx.simulate_keystrokes("ctrl-shift-1");
        cx.run_until_parked();
        let a = fs::read_to_string(setup.project.path().join("a.txt")).unwrap();
        assert_eq!(a, "hello world\nbye again\n");
        assert_eq!(found(&shell, cx), (3, 3));
        // The keyboard is on the next match; the replacement goes in the history.
        let focused = view(&shell, cx, |view, _| view.list.focused.clone());
        assert!(matches!(focused, Some(RowKey::Match(path, _)) if path.ends_with("notes.md")));
        let history = view(&shell, cx, |view, _| view.replace_history.items().to_vec());
        assert_eq!(history, ["bye"]);
    }

    #[gpui::test]
    fn replace_all_asks_first_then_changes_every_file(cx: &mut TestAppContext) {
        let setup = setup();
        fs::write(setup.project.path().join("crlf.txt"), "hello\r\nhello\r\n").unwrap();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        replace_with(&shell, "bye", cx);
        let button = cx.debug_bounds("search-replace-all").unwrap();
        cx.simulate_click(button.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(cx.has_pending_prompt());
        cx.simulate_prompt_answer("Replace");
        cx.run_until_parked();
        let read = |name: &str| fs::read_to_string(setup.project.path().join(name)).unwrap();
        assert_eq!(read("a.txt"), "bye world\nbye again\n");
        assert_eq!(read("src/b.rs"), "fn bye() {}\n");
        assert_eq!(read("notes.md"), "bye\n");
        // The line endings stay.
        assert_eq!(read("crlf.txt"), "bye\r\nbye\r\n");
        assert_eq!(found(&shell, cx), (0, 0));
        let message = view(&shell, cx, |view, _| view.replace_message.clone());
        assert_eq!(
            message.as_deref(),
            Some("Replaced 6 occurrences across 4 files with 'bye'.")
        );
    }

    #[gpui::test]
    fn cancelling_replace_all_changes_nothing(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        replace_with(&shell, "bye", cx);
        run(&shell, "search.action.replaceAll", cx);
        cx.simulate_prompt_answer("Cancel");
        cx.run_until_parked();
        let a = fs::read_to_string(setup.project.path().join("a.txt")).unwrap();
        assert_eq!(a, "hello world\nhello again\n");
        assert_eq!(found(&shell, cx), (3, 4));
    }

    #[gpui::test]
    fn a_regular_expression_replaces_with_its_groups(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        press_alt("alt-r", cx);
        search("(h|H)ello", cx);
        replace_with(&shell, "$1i", cx);
        let notes = match_key(&shell, "notes.md", 0, cx);
        focus_row(&shell, notes, cx);
        run(&shell, "search.action.replace", cx);
        let notes = fs::read_to_string(setup.project.path().join("notes.md")).unwrap();
        assert_eq!(notes, "Hi\n");
    }

    #[gpui::test]
    fn a_regular_expression_javascript_cannot_read_says_why_it_replaces_nothing(
        cx: &mut TestAppContext,
    ) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        press_alt("alt-r", cx);
        // Rust's engine takes the inline flag; JavaScript's, which works out the replacement,
        // does not.
        search("(?i)hello", cx);
        assert_eq!(found(&shell, cx), (3, 4));
        replace_with(&shell, "bye", cx);
        let notes = match_key(&shell, "notes.md", 0, cx);
        focus_row(&shell, notes, cx);
        run(&shell, "search.action.replace", cx);
        let notes = fs::read_to_string(setup.project.path().join("notes.md")).unwrap();
        assert_eq!(notes, "Hello\n");
        let message = view(&shell, cx, |view, _| view.replace_message.clone());
        assert!(message.is_some_and(|message| !message.is_empty()));
    }

    #[gpui::test]
    fn an_open_file_takes_the_replacement_as_one_edit_and_is_saved(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        let path = setup.project.path().join("a.txt");
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.open_file_selecting(path.clone(), None, true, false, false, window, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_search(window, cx)));
        search("hello", cx);
        replace_with(&shell, "bye", cx);
        focus_row(&shell, RowKey::File(path.clone()), cx);
        cx.simulate_keystrokes("ctrl-shift-1");
        cx.run_until_parked();
        let text = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                let view = shell.read(cx).active_view().unwrap();
                view.read(cx).editor.buffer().text()
            })
        };
        assert_eq!(text(cx), "bye world\nbye again\n");
        assert_eq!(fs::read_to_string(&path).unwrap(), "bye world\nbye again\n");
        // One undo in the editor takes both back.
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.focus_active_editor(window, cx)));
        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        assert_eq!(text(cx), "hello world\nhello again\n");
    }

    #[gpui::test]
    fn an_open_file_with_nothing_left_to_replace_is_not_saved(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        let path = setup.project.path().join("a.txt");
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.open_file_selecting(path.clone(), None, true, false, false, window, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_search(window, cx)));
        search("hello", cx);
        // Unsaved edits take away every match the search found in the open file.
        cx.update(|_, cx| {
            let view = shell.read(cx).active_view().unwrap();
            view.update(cx, |view, cx| {
                view.editor.edit(&[
                    Edit::new(Range::new(1, 1, 1, 2), "j".to_owned()),
                    Edit::new(Range::new(2, 1, 2, 2), "j".to_owned()),
                ]);
                view.changed(crate::editor_view::Reveal::Nothing, cx);
            });
        });
        replace_with(&shell, "bye", cx);
        focus_row(&shell, RowKey::File(path.clone()), cx);
        run(&shell, "search.action.replaceAllInFile", cx);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "hello world\nhello again\n"
        );
        let undo = view(&shell, cx, |view, _| {
            view.last_replace
                .as_ref()
                .map_or(0, |undo| undo.files.len())
        });
        assert_eq!(undo, 0);
    }

    #[gpui::test]
    fn undo_in_the_results_takes_the_last_replacement_back(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        replace_with(&shell, "bye", cx);
        run(&shell, "search.action.replaceAll", cx);
        cx.simulate_prompt_answer("Replace");
        cx.run_until_parked();
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell
                    .search_view
                    .update(cx, |view, cx| window.focus(&view.list.focus, cx));
            })
        });
        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        let read = |name: &str| fs::read_to_string(setup.project.path().join(name)).unwrap();
        assert_eq!(read("a.txt"), "hello world\nhello again\n");
        assert_eq!(read("notes.md"), "Hello\n");
    }

    #[gpui::test]
    fn undo_after_a_file_changed_is_a_warning(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        replace_with(&shell, "bye", cx);
        run(&shell, "search.action.replaceAll", cx);
        cx.simulate_prompt_answer("Replace");
        cx.run_until_parked();
        let a = setup.project.path().join("a.txt");
        let modified = fs::metadata(&a).unwrap().modified().unwrap();
        fs::write(&a, "theirs\n").unwrap();
        let file = fs::File::options().write(true).open(&a).unwrap();
        file.set_modified(modified + std::time::Duration::from_secs(2))
            .unwrap();
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell
                    .search_view
                    .update(cx, |view, cx| window.focus(&view.list.focus, cx));
            })
        });
        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        assert!(!cx.has_pending_prompt());
        assert_eq!(
            listed(&shell, cx),
            [Listed {
                severity: Severity::Warning,
                message: "Could not undo 'Replace' across all files. Changes were made to a.txt"
                    .to_owned(),
                buttons: Vec::new(),
            }]
        );
        assert_eq!(fs::read_to_string(&a).unwrap(), "theirs\n");
    }

    #[gpui::test]
    fn a_match_that_changed_since_the_search_stays(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        let a = setup.project.path().join("a.txt");
        fs::write(&a, "jello world\nhello again\n").unwrap();
        replace_with(&shell, "bye", cx);
        focus_row(&shell, RowKey::File(a.clone()), cx);
        run(&shell, "search.action.replaceAllInFile", cx);
        assert_eq!(fs::read_to_string(&a).unwrap(), "jello world\nbye again\n");
        // The match that was not replaced is still a result.
        let left = view(&shell, cx, |view, _| {
            view.results.file(&a).map(|file| file.count())
        });
        assert_eq!(left, Some(1));
    }

    #[gpui::test]
    fn delete_dismisses_a_result_and_the_next_takes_the_keyboard(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        let first = match_key(&shell, "a.txt", 0, cx);
        let second = match_key(&shell, "a.txt", 1, cx);
        focus_row(&shell, first, cx);
        cx.simulate_keystrokes("delete");
        cx.run_until_parked();
        assert_eq!(found(&shell, cx), (3, 3));
        let focused = view(&shell, cx, |view, _| view.list.focused.clone());
        assert_eq!(focused, Some(second));
        // A file goes with all its matches; nothing changes on disk.
        let notes = setup.project.path().join("notes.md");
        focus_row(&shell, RowKey::File(notes.clone()), cx);
        let dismiss = cx.debug_bounds("search-dismiss-notes.md").unwrap();
        cx.simulate_click(dismiss.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(found(&shell, cx), (2, 2));
        assert_eq!(fs::read_to_string(notes).unwrap(), "Hello\n");
    }

    #[gpui::test]
    fn the_row_actions_replace_only_while_the_replace_input_shows(cx: &mut TestAppContext) {
        let setup = setup();
        let (shell, cx) = start(cx, &setup);
        search("hello", cx);
        let notes = setup.project.path().join("notes.md");
        focus_row(&shell, RowKey::File(notes.clone()), cx);
        assert!(cx.debug_bounds("search-replace-notes.md").is_none());
        replace_with(&shell, "bye", cx);
        let button = cx.debug_bounds("search-replace-notes.md").unwrap();
        cx.simulate_click(button.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(fs::read_to_string(notes).unwrap(), "bye\n");
    }
}
