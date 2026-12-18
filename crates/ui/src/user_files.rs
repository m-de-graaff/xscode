//! The user's `settings.json` and `keybindings.json`: reads them, applies them, and opens them in
//! the editor. They are on this machine, whatever backend the other files come from.

#[cfg(test)]
mod tests;

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use gpui::{Context, Window, prelude::*};
use settings::{AutoSave, Settings, user_rules};

use crate::active_theme;
use crate::files::{ask, open};
use crate::keymap;
use crate::shell::Shell;

const SETTINGS: &str = "settings.json";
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
}

impl Texts {
    fn read(folder: &Path) -> Self {
        let read = |name| match fs::read(folder.join(name)) {
            Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            Err(err) => Err(err.to_string()),
        };
        Self {
            settings: read(SETTINGS),
            keybindings: read(KEYBINDINGS),
        }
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
        let folder = user_data_dir.join("User");
        let texts = Texts::read(&folder);
        // As if both files were empty until now.
        self.user_files = Some(UserFiles {
            folder,
            texts: Texts {
                settings: Ok(String::new()),
                keybindings: Ok(String::new()),
            },
        });
        self.apply(texts, window, cx);
    }

    /// Reads the files again, in the background, and applies what changed.
    pub fn reload_user_files(&mut self, window: &Window, cx: &Context<Self>) {
        let Some(files) = &self.user_files else {
            return;
        };
        let folder = files.folder.clone();
        self.start(window, cx, async move |shell, cx| {
            let read = cx.background_spawn(async move { Texts::read(&folder) });
            let texts = read.await;
            // Fails only when the window is gone.
            let _ = shell.update_in(cx, |shell, window, cx| shell.apply(texts, window, cx));
        });
    }

    /// Reads the files again if this is one of them.
    pub fn saved(&mut self, path: &Path, window: &Window, cx: &Context<Self>) {
        let files = self.user_files.as_ref();
        if files.is_some_and(|files| path.parent() == Some(&files.folder)) {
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
        if texts.settings != before.settings {
            match texts.settings.and_then(|text| Settings::parse(&text)) {
                Ok(settings) => self.set_settings(settings, window, cx),
                Err(error) => problems.push((SETTINGS, error)),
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
        if !problems.is_empty() {
            self.start(window, cx, async move |_, cx| {
                for (name, problem) in problems {
                    let message = format!("There is a problem in '{name}'.");
                    ask(cx, &message, Some(&problem), &["OK"]).await;
                }
            });
        }
    }

    fn set_settings(&mut self, settings: Settings, window: &Window, cx: &mut Context<Self>) {
        // Extensions are next to the user's files, as in a VS Code profile folder.
        let extensions = self
            .user_files
            .as_ref()
            .and_then(|files| files.folder.parent())
            .map(|folder| folder.join("extensions"));
        if let Err(error) =
            active_theme::use_theme(&settings.color_theme, extensions.as_deref(), cx)
        {
            self.start(window, cx, async move |_, cx| {
                ask(cx, &error, None, &["OK"]).await;
            });
        }
        if let Some(doc) = &self.document {
            let options = settings.editor.clone();
            doc.view
                .update(cx, |view, cx| view.set_options(options, cx));
        }
        // Turning auto-save on saves what is unsaved, as in VS Code.
        let auto_save_on = self.settings.files.auto_save == AutoSave::Off
            && settings.files.auto_save != AutoSave::Off;
        self.settings = settings;
        if auto_save_on {
            self.auto_save(window, cx);
        }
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
                let message = format!("Could not create '{name}'.");
                ask(cx, &message, Some(&error.to_string()), &["OK"]).await;
                return;
            }
            open(&shell, path, false, cx).await;
        });
    }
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
