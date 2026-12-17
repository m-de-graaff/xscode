//! Opening files. Follows VS Code 1.150.0's
//! `src/vs/workbench/services/textfile/common/textFileEditorModel.ts`.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use backend::FileError;
use buffer::{Eol, TextBuffer};
use gpui::{
    App, AsyncWindowContext, Context, Entity, Focusable, PromptLevel, Subscription, WeakEntity,
    Window, prelude::*,
};

use crate::WINDOW_TITLE;
use crate::editor_view::EditorView;
use crate::shell::Shell;

/// VS Code's name for a file that was never saved.
const UNTITLED: &str = "Untitled-1";

/// The file in the editor area.
pub struct Document {
    pub view: Entity<EditorView>,
    /// `None` for a new file without a name.
    pub path: Option<PathBuf>,
    /// `Editor::alternative_version` when the text was the same as the file.
    saved_version: u64,
    _changes: Subscription,
}

/// As in VS Code on Windows, text without line breaks gets CRLF.
fn new_buffer(text: &str) -> TextBuffer {
    TextBuffer::exact(text, Eol::CrLf)
}

impl Document {
    pub fn is_dirty(&self, cx: &App) -> bool {
        self.view.read(cx).editor.alternative_version() != self.saved_version
    }

    fn name(&self) -> String {
        self.path.as_deref().map_or(UNTITLED.into(), name)
    }
}

fn name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Asks a question. Returns the button, or the last one when the question was closed.
async fn ask(
    cx: &mut AsyncWindowContext,
    message: &str,
    detail: Option<&str>,
    buttons: &[&str],
) -> usize {
    cx.prompt(PromptLevel::Warning, message, detail, buttons)
        .await
        .unwrap_or(buttons.len() - 1)
}

impl Shell {
    /// Shows the file from the command line. It can be one that does not exist yet.
    pub fn open(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.start(window, cx, async |shell, cx| {
            open(&shell, path, true, cx).await;
        });
    }

    /// Shows text that is in no file.
    pub fn show_text(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<EditorView> {
        self.show(None, new_buffer(text), window, cx)
    }

    /// Starts something that takes a while, after everything that was started before it.
    fn start(
        &mut self,
        window: &Window,
        cx: &Context<Self>,
        work: impl AsyncFnOnce(WeakEntity<Self>, &mut AsyncWindowContext) + 'static,
    ) {
        let before = self.last_work.take();
        self.last_work = Some(cx.spawn_in(window, async move |shell, cx| {
            if let Some(before) = before {
                before.await;
            }
            work(shell, cx).await;
        }));
    }

    fn show(
        &mut self,
        path: Option<PathBuf>,
        buffer: TextBuffer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<EditorView> {
        let options = self.options.clone();
        let view = cx.new(|cx| EditorView::new(buffer, options, cx));
        window.focus(&view.focus_handle(cx), cx);
        self.document = Some(Document {
            path,
            saved_version: view.read(cx).editor.alternative_version(),
            _changes: cx.observe_in(&view, window, |shell, _, window, cx| {
                shell.update_title(window, cx);
            }),
            view: view.clone(),
        });
        self.update_title(window, cx);
        cx.notify();
        view
    }

    /// The editor calls this for every change, and for every blink of the cursor.
    fn update_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = match &self.document {
            Some(doc) => {
                let dirty = if doc.is_dirty(cx) { "\u{25cf} " } else { "" };
                format!("{dirty}{} - {WINDOW_TITLE}", doc.name())
            }
            None => WINDOW_TITLE.into(),
        };
        if self.title != title {
            window.set_window_title(&title);
            self.title = title.into();
            cx.notify();
        }
    }
}

/// Shows a file in place of the current one. With `create`, a file that does not exist is a new
/// one with this name.
async fn open(shell: &WeakEntity<Shell>, path: PathBuf, create: bool, cx: &mut AsyncWindowContext) {
    match load(shell, &path, create, cx).await {
        Ok(buffer) => {
            // Fails only when the window is gone.
            let _ = shell.update_in(cx, |shell, window, cx| {
                shell.show(Some(path), buffer, window, cx);
            });
        }
        Err(err) => {
            let message = format!("Could not open '{}'.", name(&path));
            ask(cx, &message, Some(&err), &["OK"]).await;
        }
    }
}

/// Reads and decodes a file in the background. The error is for the user.
async fn load(
    shell: &WeakEntity<Shell>,
    path: &Path,
    create: bool,
    cx: &AsyncWindowContext,
) -> Result<TextBuffer, String> {
    let read = shell.read_with(cx, |shell, _| shell.backend.read(path));
    let read = read.map_err(|err| err.to_string())?;
    cx.background_spawn(async move {
        let content = match read.await {
            Err(FileError::NotFound) if create => return Ok(new_buffer("")),
            content => content.map_err(|err| err.to_string())?,
        };
        let decoded = encoding::decode(content.bytes)
            .ok_or("It is a binary file, or its encoding is not supported.")?;
        Ok(new_buffer(&decoded.text))
    })
    .await
}
