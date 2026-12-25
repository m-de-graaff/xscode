//! The user's `settings.json` and `keybindings.json`: reads them, applies them, and opens them in
//! the editor. They are on this machine, whatever backend the other files come from. The open
//! folder's `.vscode/settings.json` goes over the user's settings, as VS Code's workspace
//! settings, and comes from the backend of that folder.

#[cfg(test)]
mod tests;

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use backend::{Backend, FileError};
use buffer::{Edit, TextBuffer};
use futures::FutureExt;
use gpui::{Context, Window, prelude::*};
use settings::{AutoSave, Settings, Value, set_setting, user_rules};

use crate::active_theme;
use crate::file_icons;
use crate::files::{Document, open, save_doc};
use crate::keymap;
use crate::notifications::{
    self,
    model::{Action, Actions, Notification},
};
use crate::shell::Shell;

const SETTINGS: &str = "settings.json";
/// The folder's settings, in the workspace folder.
const FOLDER_SETTINGS: &str = ".vscode/settings.json";
const KEYBINDINGS: &str = "keybindings.json";

/// What VS Code puts in a new file.
const NEW_SETTINGS: &str = "{\n}";
const NEW_KEYBINDINGS: &str =
    "// Place your key bindings in this file to override the defaults\n[\n]";

/// The two files, as last read.
pub struct UserFiles {
    folder: PathBuf,
    texts: Texts,
}

/// The error says why a file could not be read. A missing file is an empty one.
#[derive(Debug, Clone, PartialEq)]
struct Texts {
    settings: Result<String, String>,
    keybindings: Result<String, String>,
    /// The folder's settings; empty without a folder.
    folder_settings: Result<String, String>,
}

impl Texts {
    fn read(folder: &Path, folder_settings: Result<String, String>) -> Self {
        let read = |path: PathBuf| match fs::read(path) {
            Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            Err(err) => Err(err.to_string()),
        };
        Self {
            settings: read(folder.join(SETTINGS)),
            keybindings: read(folder.join(KEYBINDINGS)),
            folder_settings,
        }
    }
}

/// The settings of a folder. `None` when there is no connection to it, which the explorer says.
async fn read_folder_settings(
    backend: Arc<dyn Backend>,
    workspace: Option<PathBuf>,
) -> Option<Result<String, String>> {
    let Some(workspace) = workspace else {
        return Some(Ok(String::new()));
    };
    match backend.read(&workspace.join(FOLDER_SETTINGS)).await {
        Ok(content) => Some(Ok(String::from_utf8_lossy(&content.bytes).into_owned())),
        Err(FileError::NotFound) => Some(Ok(String::new())),
        Err(FileError::NoConnection(_)) => None,
        Err(error) => Some(Err(error.to_string())),
    }
}

impl Shell {
    /// Reads the user's files and applies them, before anything is drawn. `user_data_dir` is the
    /// app's folder; they are in `User` in it, as in VS Code.
    pub fn use_files_in(
        &mut self,
        user_data_dir: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // As if the files were empty until now.
        self.user_files = Some(UserFiles {
            folder: user_data_dir.join("User"),
            texts: Texts {
                settings: Ok(String::new()),
                keybindings: Ok(String::new()),
                folder_settings: Ok(String::new()),
            },
        });
        self.read_folder_settings(window, cx);
    }

    /// Reads the files again now, as when the folder changed. The settings of a folder that is not on
    /// this machine follow once they are there: the window does not wait for them.
    pub fn read_folder_settings(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(files) = &self.user_files else {
            return;
        };
        let workspace = self.workspace.as_ref().map(|w| w.folder.clone());
        // The local backend is done when it is asked for the first time.
        let now = read_folder_settings(self.backend.clone(), workspace).now_or_never();
        let is_there = now.is_some();
        let texts = Texts::read(&files.folder, now.flatten().unwrap_or(Ok(String::new())));
        self.apply(texts, window, cx);
        if !is_there {
            self.reload_user_files(window, cx);
        }
    }

    /// Reads the files again, in the background, and applies what changed. Other work does not wait
    /// for the folder's settings: they can be in a distro that does not answer.
    pub fn reload_user_files(&mut self, window: &Window, cx: &Context<Self>) {
        let Some(files) = &self.user_files else {
            return;
        };
        let folder = files.folder.clone();
        let workspace = self.workspace.as_ref().map(|w| w.folder.clone());
        let of = workspace.clone();
        self.settings_reads += 1;
        let read = self.settings_reads;
        let settings = cx.background_spawn(read_folder_settings(self.backend.clone(), workspace));
        cx.spawn_in(window, async move |shell, cx| {
            let settings = settings.await;
            // Fails only when the window is gone.
            let _ = shell.update_in(cx, |shell, window, cx| {
                // They were asked for again meanwhile.
                if shell.settings_reads == read {
                    shell.apply_user_files(folder, of, settings, window, cx);
                }
            });
        })
        .detach();
    }

    /// Reads the user's files after other work, and applies them with the settings of the folder
    /// `of`: `None` when there is no connection to it.
    fn apply_user_files(
        &mut self,
        folder: PathBuf,
        of: Option<PathBuf>,
        settings: Option<Result<String, String>>,
        window: &Window,
        cx: &Context<Self>,
    ) {
        self.start(window, cx, async move |shell, cx| {
            let has_folder = settings.is_some();
            let settings = settings.unwrap_or(Ok(String::new()));
            let mut texts = cx
                .background_spawn(async move { Texts::read(&folder, settings) })
                .await;
            // Fails only when the window is gone.
            let _ = shell.update_in(cx, |shell, window, cx| {
                // Another folder was opened meanwhile, and its settings were read.
                if shell.workspace.as_ref().map(|w| &w.folder) != of.as_ref() {
                    return;
                }
                if let Some(files) = shell.user_files.as_ref().filter(|_| !has_folder) {
                    texts.folder_settings = files.texts.folder_settings.clone();
                }
                shell.apply(texts, window, cx);
            });
        });
    }

    /// Reads the files again if this is one of them.
    pub fn saved(&mut self, path: &Path, window: &Window, cx: &Context<Self>) {
        let files = self.user_files.as_ref();
        let folder_settings = self
            .workspace
            .as_ref()
            .is_some_and(|w| path == w.folder.join(FOLDER_SETTINGS));
        if folder_settings || files.is_some_and(|files| path.parent() == Some(&files.folder)) {
            self.reload_user_files(window, cx);
        }
    }

    /// A file that cannot be used changes nothing: what was read before stays.
    fn apply(&mut self, texts: Texts, window: &Window, cx: &mut Context<Self>) {
        let Some(files) = &mut self.user_files else {
            return;
        };
        let before = std::mem::replace(&mut files.texts, texts.clone());
        let mut problems = Vec::new();
        if texts.settings != before.settings || texts.folder_settings != before.folder_settings {
            let user = texts
                .settings
                .and_then(|text| Settings::parse(&text).map(|_| text));
            match user {
                Err(error) => problems.push((SETTINGS, error)),
                Ok(user) => {
                    // A folder file that cannot be used leaves the user's settings alone.
                    let folder = texts.folder_settings.and_then(|folder| {
                        Settings::parse(&folder)?;
                        Ok(folder)
                    });
                    let folder = folder.unwrap_or_else(|error| {
                        problems.push((FOLDER_SETTINGS, error));
                        String::new()
                    });
                    match Settings::parse_layers(&user, &folder) {
                        Ok(settings) => self.set_settings(settings, window, cx),
                        Err(error) => problems.push((SETTINGS, error)),
                    }
                }
            }
        }
        if texts.keybindings != before.keybindings {
            match texts.keybindings.and_then(|text| user_rules(&text)) {
                Ok((rules, skipped)) => {
                    keymap::set_user_rules(rules, cx);
                    if !skipped.is_empty() {
                        problems.push((KEYBINDINGS, skipped.join("\n")));
                    }
                }
                Err(error) => problems.push((KEYBINDINGS, error)),
            }
        }
        // VS Code has only its Problems view for these.
        for (name, problem) in problems {
            let message = format!("There is a problem in '{name}': {problem}");
            self.notify(notifications::error(message), cx);
        }
    }

    pub(crate) fn set_settings(
        &mut self,
        settings: Settings,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        // Extensions are next to the user's files, as in a VS Code profile folder.
        let extensions = self
            .user_files
            .as_ref()
            .and_then(|files| files.folder.parent())
            .map(|folder| folder.join("extensions"));
        let icon_theme = settings.icon_theme.as_deref();
        let errors = [
            active_theme::use_theme(&settings.color_theme, extensions.as_deref(), cx),
            file_icons::use_icon_theme(icon_theme, extensions.as_deref(), cx),
        ];
        for error in errors.into_iter().filter_map(Result::err) {
            self.notify(notifications::error(error), cx);
        }
        let options = crate::zen_mode::editor_options(&settings, self.in_zen_mode());
        for view in self.documents.iter().flat_map(Document::views) {
            let options = options.clone();
            view.update(cx, |view, cx| view.set_options(options, cx));
        }
        let panes = self.documents.iter().flat_map(|doc| &doc.panes);
        for preview in panes.filter_map(|pane| pane.content.markdown()) {
            preview.update(cx, |preview, cx| {
                preview.set_options(&settings.markdown_preview, &settings.editor, cx)
            });
        }
        self.editors
            .set_options(crate::editors::part::model_options(&settings));
        self.explorer
            .update(cx, |explorer, cx| explorer.set_settings(&settings, cx));
        let results = crate::search_view::list::ResultOptions::new(&settings.search);
        self.search_view
            .update(cx, |view, cx| view.set_result_options(results, cx));
        // Turning auto-save on saves what is unsaved, as in VS Code.
        let auto_save_on = self.settings.files.auto_save == AutoSave::Off
            && settings.files.auto_save != AutoSave::Off;
        let zen_before = self.settings.zen_mode;
        self.settings = settings;
        self.zen_settings_changed(zen_before, cx);
        self.index_files(cx);
        self.refresh_untitled_names(cx);
        if auto_save_on {
            self.auto_save_all(window, cx);
        }
        // The layout follows some of them.
        cx.notify();
    }

    /// `editor.action.toggleStickyScroll`: turns sticky scroll on or off in the user's settings.
    /// A sticky line with the keyboard gives it back to the text.
    pub fn toggle_sticky_scroll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let enabled = !self.settings.editor.sticky_scroll.enabled;
        if let Some(view) = self.active_view() {
            let view = view.read(cx);
            if view.sticky.focused {
                let focus = view.focus.clone();
                window.focus(&focus, cx);
            }
        }
        self.set_user_setting(
            "editor.stickyScroll.enabled",
            Value::Bool(enabled),
            window,
            cx,
        );
    }

    /// `updateValue` in the user's settings: writes the file and applies it. An open
    /// `settings.json` with changes that are not saved stays as it is, as in VS Code; one with
    /// none takes the change and is saved, as `ConfigurationEditing` edits the open model.
    pub fn set_user_setting(
        &mut self,
        key: &'static str,
        value: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(files) = &self.user_files else {
            return;
        };
        let path = files.folder.join(SETTINGS);
        let open = self.doc_by_path(&path).and_then(|id| self.doc(id));
        if let Some(doc) = open.filter(|doc| doc.is_dirty(cx)) {
            let id = doc.id;
            let message = "Unable to write into user settings because the file has unsaved \
                           changes. Please save the user settings file first and then try again.";
            let save_and_retry = Action::new(
                "saveAndRetry",
                "Save and Retry",
                move |shell, window, cx| {
                    let value = value.clone();
                    shell.start(window, cx, async move |shell, cx| {
                        if save_doc(&shell, id, cx).await {
                            let _ = shell.update_in(cx, |shell, window, cx| {
                                shell.set_user_setting(key, value, window, cx)
                            });
                        }
                    });
                },
            );
            let notification = notifications::error(message).with_actions(Actions {
                primary: vec![save_and_retry, open_settings()],
                secondary: Vec::new(),
            });
            self.notify(notification, cx);
            return;
        }
        if let Some(doc) = open {
            let id = doc.id;
            let view = doc.view.clone();
            let text = view.read(cx).editor.buffer().text();
            match set_setting(&text, key, &value) {
                Ok(changed) => {
                    view.update(cx, |view, cx| {
                        let edit = edit_between(view.editor.buffer(), &text, &changed);
                        view.editor.edit(&[edit]);
                        cx.notify();
                    });
                    // Saving applies the settings. Another file can be the active one.
                    self.start(window, cx, async move |shell, cx| {
                        save_doc(&shell, id, cx).await;
                    });
                }
                Err(_) => {
                    self.notify(invalid_settings(), cx);
                }
            }
            return;
        }
        self.start(window, cx, async move |shell, cx| {
            let written = cx.background_spawn(async move { write_setting(&path, key, &value) });
            if let Err(error) = written.await {
                let notification = match error {
                    WriteError::Invalid => invalid_settings(),
                    WriteError::File(error) => notifications::error(error),
                };
                notifications::show(notification, cx);
                return;
            }
            let _ = shell.update_in(cx, |shell, window, cx| shell.reload_user_files(window, cx));
        });
    }

    /// `workbench.action.openSettingsJson`
    pub fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_user_file(SETTINGS, NEW_SETTINGS, window, cx);
    }

    /// `workbench.action.openGlobalKeybindingsFile`
    pub fn open_keybindings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_user_file(KEYBINDINGS, NEW_KEYBINDINGS, window, cx);
    }

    /// Opens one of the files, and makes it first if it is not there.
    fn open_user_file(
        &mut self,
        name: &'static str,
        content: &'static str,
        window: &Window,
        cx: &Context<Self>,
    ) {
        let Some(files) = &self.user_files else {
            return;
        };
        let path = files.folder.join(name);
        self.start(window, cx, async move |shell, cx| {
            let target = path.clone();
            let created = cx.background_spawn(async move { create(&target, content) });
            if let Err(error) = created.await {
                let message = format!("Could not create '{name}': {error}");
                notifications::show(notifications::error(message), cx);
                return;
            }
            open(&shell, path, false, cx).await;
        });
    }
}

/// The one edit that makes `old`, the text of `buffer`, into `new`: what is between their common
/// start and their common end, never between a CR and its LF.
pub(crate) fn edit_between(buffer: &TextBuffer, old: &str, new: &str) -> Edit {
    let old: Vec<char> = old.chars().collect();
    let new: Vec<char> = new.chars().collect();
    let mut start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    if start > 0 && old[start - 1] == '\r' {
        start -= 1;
    }
    let most = old.len().min(new.len()) - start;
    let mut end = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take(most)
        .take_while(|(a, b)| a == b)
        .count();
    if end > 0 && old.len() - end > start && old[old.len() - end - 1] == '\r' {
        end -= 1;
    }
    let from = buffer.position_at(start);
    let to = buffer.position_at(old.len() - end);
    let range = buffer::Range::new(from.line, from.column, to.line, to.column);
    Edit::new(
        range,
        new[start..new.len() - end].iter().collect::<String>(),
    )
}

/// Why a setting was not written.
enum WriteError {
    /// The file has mistakes: `ERROR_INVALID_CONFIGURATION`.
    Invalid,
    File(String),
}

/// Changes one setting in the file, or makes the file with it.
fn write_setting(path: &Path, key: &str, value: &Value) -> Result<(), WriteError> {
    let file = |err: io::Error| WriteError::File(err.to_string());
    let text = match fs::read(path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(err) if err.kind() == io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(file(err)),
    };
    let text = set_setting(&text, key, value).map_err(|_| WriteError::Invalid)?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(file)?;
    }
    fs::write(path, text).map_err(file)
}

/// `ConfigurationEditing.onInvalidConfigurationError`.
fn invalid_settings() -> Notification {
    let message = "Unable to write into user settings. Please open the user settings to correct \
                   errors/warnings in it and try again.";
    notifications::error(message).with_actions(Actions {
        primary: vec![open_settings()],
        secondary: Vec::new(),
    })
}

/// The Open Settings button of `ConfigurationEditing`: the JSON file.
fn open_settings() -> Action {
    Action::new("open", "Open Settings", |shell, window, cx| {
        shell.open_settings(window, cx)
    })
}

/// Writes a new file. One that exists stays as it is.
fn create(path: &Path, content: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    match File::create_new(path) {
        Ok(mut file) => file.write_all(content.as_bytes()),
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(err) => Err(err),
    }
}
