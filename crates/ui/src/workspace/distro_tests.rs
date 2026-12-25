//! A folder in a WSL distro as the workspace. The distro is a temporary folder, whose answers never
//! come at once, and which Windows knows nothing of: what the UI does not ask the backend for is not
//! there.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;

use backend::wsl::WslPath;
use backend::{
    Backend, DirEntry, FileContent, FileError, FileStat, LocalBackend, Reply, Stat, Watch,
    WriteOptions,
};
use gpui::{Entity, TestAppContext, VisualTestContext};
use state::StateStore;
use tempfile::{TempDir, tempdir};

use crate::notifications::testing::{Listed, listed};
use crate::pictures::{Source, load};
use crate::shell::Shell;

const PROJECT: &str = r"\\wsl.localhost\xscode-test\project";

#[derive(Clone)]
struct Distro {
    folder: PathBuf,
    gone: Arc<AtomicBool>,
    /// It never answers.
    stuck: Arc<AtomicBool>,
}

impl Distro {
    fn at(&self, path: &Path) -> PathBuf {
        let path = WslPath::parse(path).expect("only paths in the distro are asked for");
        self.folder.join(&path.path[1..])
    }

    /// The answer, but not at once.
    fn later<T: 'static>(&self, reply: Reply<T>) -> Reply<T> {
        if self.stuck.load(Ordering::Relaxed) {
            return Box::pin(std::future::pending());
        }
        let gone = self.gone.load(Ordering::Relaxed);
        let mut asked = false;
        Box::pin(async move {
            std::future::poll_fn(|cx| {
                if std::mem::replace(&mut asked, true) {
                    return Poll::Ready(());
                }
                cx.waker().wake_by_ref();
                Poll::Pending
            })
            .await;
            if gone {
                return Err(FileError::NoConnection("The agent did not start.".into()));
            }
            reply.await
        })
    }
}

impl Backend for Distro {
    fn read(&self, path: &Path) -> Reply<FileContent> {
        self.later(LocalBackend.read(&self.at(path)))
    }

    fn write(&self, path: &Path, bytes: Vec<u8>, options: WriteOptions) -> Reply<FileStat> {
        self.later(LocalBackend.write(&self.at(path), bytes, options))
    }

    fn list(&self, path: &Path) -> Reply<Vec<DirEntry>> {
        self.later(LocalBackend.list(&self.at(path)))
    }

    fn stat(&self, path: &Path) -> Reply<Stat> {
        self.later(LocalBackend.stat(&self.at(path)))
    }

    fn create_folder(&self, path: &Path) -> Reply<()> {
        self.later(LocalBackend.create_folder(&self.at(path)))
    }

    fn rename(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
        self.later(LocalBackend.rename(&self.at(from), &self.at(to), overwrite))
    }

    fn copy(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
        self.later(LocalBackend.copy(&self.at(from), &self.at(to), overwrite))
    }

    fn delete(&self, path: &Path, to_trash: bool) -> Reply<()> {
        assert!(!to_trash, "there is no recycle bin");
        self.later(LocalBackend.delete(&self.at(path), false))
    }

    fn has_trash(&self, _: &Path) -> bool {
        false
    }

    /// Reaches the limit at once.
    fn watch(&self, _: &Path, _: &[String]) -> Result<Watch, FileError> {
        let (sender, changes) = flume::unbounded();
        sender.send(Err(FileError::WatchLimit)).unwrap();
        Ok(Watch::new(changes, sender))
    }
}

struct Setup {
    user: TempDir,
    distro: TempDir,
    gone: Arc<AtomicBool>,
    /// It never answers.
    stuck: Arc<AtomicBool>,
}

impl Setup {
    /// A user data folder, and a distro with a project in it.
    fn new() -> Self {
        let distro = tempdir().unwrap();
        fs::create_dir_all(distro.path().join("project/src")).unwrap();
        fs::write(distro.path().join("project/README.md"), "readme").unwrap();
        Setup {
            user: tempdir().unwrap(),
            distro,
            gone: Arc::default(),
            stuck: Arc::default(),
        }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.distro.path().join("project").join(name)
    }

    fn backend(&self) -> Distro {
        Distro {
            folder: self.distro.path().to_owned(),
            gone: self.gone.clone(),
            stuck: self.stuck.clone(),
        }
    }

    fn start<'a>(
        &self,
        cx: &'a mut TestAppContext,
        folder: Option<&str>,
    ) -> (Entity<Shell>, &'a mut VisualTestContext) {
        cx.update(crate::keymap::install);
        let (user, backend) = (self.user.path().to_owned(), self.backend());
        let folder = folder.map(PathBuf::from);
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let store = Rc::new(StateStore::open(&user).unwrap());
            let mut shell = Shell::new(Arc::new(backend), Some(store), window, cx);
            shell.use_files_in(&user, window, cx);
            shell.start_up(folder, None, window, cx);
            shell
        });
        cx.run_until_parked();
        (shell, cx)
    }
}

fn click(cx: &mut VisualTestContext, name: &'static str) {
    let at = cx.debug_bounds(name).unwrap_or_else(|| panic!("no {name}"));
    cx.simulate_click(at.center(), gpui::Modifiers::none());
    cx.run_until_parked();
}

fn messages(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<Listed> {
    listed(shell, cx)
}

#[gpui::test]
fn the_last_folder_opens_again(cx: &mut TestAppContext) {
    let setup = Setup::new();
    {
        let (shell, cx) = setup.start(cx, Some(PROJECT));
        assert!(cx.debug_bounds("explorer-row-src").is_some());
        cx.update(|window, _| window.remove_window());
        cx.run_until_parked();
        drop(shell);
    }
    cx.run_until_parked();
    let (shell, cx) = setup.start(cx, None);
    shell.read_with(cx, |shell, _| {
        let workspace = shell.workspace.as_ref().unwrap();
        assert_eq!(workspace.folder, Path::new(PROJECT));
        assert!(!shell.file_search_options().ignore_case);
    });
    assert!(cx.debug_bounds("explorer-row-README.md").is_some());
}

#[gpui::test]
fn the_settings_of_the_folder_are_used_once_they_are_there(cx: &mut TestAppContext) {
    let setup = Setup::new();
    fs::create_dir(setup.file(".vscode")).unwrap();
    let settings = r#"{ "editor.tabSize": 7 }"#;
    fs::write(setup.file(".vscode/settings.json"), settings).unwrap();
    let (shell, cx) = setup.start(cx, Some(PROJECT));
    let tab_size =
        |cx: &VisualTestContext| shell.read_with(cx, |shell, _| shell.settings.editor.tab_size);
    assert_eq!(tab_size(cx), 7);

    // They stay when the connection goes.
    setup.gone.store(true, Ordering::Relaxed);
    shell.update_in(cx, |shell, window, cx| shell.reload_user_files(window, cx));
    cx.run_until_parked();
    assert_eq!(tab_size(cx), 7);

    // They go with the folder, also when they were on their way.
    setup.gone.store(false, Ordering::Relaxed);
    shell.update_in(cx, |shell, window, cx| {
        shell.reload_user_files(window, cx);
        shell.use_folder(None, window, cx);
    });
    cx.run_until_parked();
    assert_eq!(tab_size(cx), 4);
}

#[gpui::test]
fn a_folder_without_a_connection_says_so_once(cx: &mut TestAppContext) {
    let setup = Setup::new();
    setup.gone.store(true, Ordering::Relaxed);
    let (shell, cx) = setup.start(cx, Some(PROJECT));
    let said = messages(&shell, cx);
    assert_eq!(said.len(), 1, "{said:?}");
    let expected = format!("Could not read the folder '{PROJECT}'. The agent did not start.");
    assert_eq!(said[0].message, expected);
}

#[gpui::test]
fn too_many_folders_to_watch_is_a_warning_with_instructions(cx: &mut TestAppContext) {
    let setup = Setup::new();
    let (shell, cx) = setup.start(cx, Some(PROJECT));
    assert!(messages(&shell, cx).is_empty());
    let explorer = shell.read_with(cx, |shell, _| shell.explorer.clone());
    explorer.update(cx, |explorer, cx| explorer.watch_in_test(cx));
    cx.run_until_parked();
    let said = messages(&shell, cx);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0]
            .message
            .starts_with("Unable to watch for file changes.")
    );
    assert_eq!(said[0].buttons, ["Instructions"]);
}

#[gpui::test]
fn delete_asks_at_once_whether_it_is_for_good(cx: &mut TestAppContext) {
    let setup = Setup::new();
    let (_shell, cx) = setup.start(cx, Some(PROJECT));
    click(cx, "explorer-row-src");
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    cx.simulate_prompt_answer("Delete");
    cx.run_until_parked();
    assert!(!setup.file("src").exists());
    assert!(!cx.has_pending_prompt());
}

#[gpui::test]
fn a_pasted_file_opens(cx: &mut TestAppContext) {
    let setup = Setup::new();
    let (shell, cx) = setup.start(cx, Some(PROJECT));
    click(cx, "explorer-row-README.md");
    cx.simulate_keystrokes("ctrl-c");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-v");
    cx.run_until_parked();
    assert!(setup.file("README copy.md").is_file());
    shell.read_with(cx, |shell, _| {
        let path = shell.active_doc().unwrap().path.clone();
        assert_eq!(path, Some(Path::new(PROJECT).join("README copy.md")));
    });
}

#[gpui::test]
async fn a_picture_comes_from_the_distro(cx: &mut TestAppContext) {
    let setup = Setup::new();
    let bitmap = crate::image_viewer::tests::bitmap(20, 10);
    fs::write(setup.file("a.bmp"), bitmap).unwrap();
    let source = Source::File(Path::new(PROJECT).join("a.bmp"));
    let backend = Arc::new(setup.backend());
    let picture = cx.update(|cx| load(source, backend, cx)).await.unwrap();
    assert_eq!((picture.width, picture.height), (20.0, 10.0));
}

/// Starts the app, lets `with` use it, and closes the window.
fn run(
    setup: &Setup,
    cx: &mut TestAppContext,
    with: impl FnOnce(&Entity<Shell>, &mut VisualTestContext),
) {
    let (shell, cx) = setup.start(cx, Some(PROJECT));
    with(&shell, cx);
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.save_workspace_state(cx));
        window.remove_window();
    });
    cx.run_until_parked();
}

fn open_files(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<PathBuf> {
    shell.read_with(cx, |shell, _| {
        let documents = shell.documents.iter();
        documents.filter_map(|doc| doc.path.clone()).collect()
    })
}

#[gpui::test]
fn tabs_come_back_after_a_start_without_a_connection(cx: &mut TestAppContext) {
    let setup = Setup::new();
    let readme = Path::new(PROJECT).join("README.md");
    run(&setup, cx, |shell, cx| {
        click(cx, "explorer-row-README.md");
        assert_eq!(open_files(shell, cx), std::slice::from_ref(&readme));
    });
    setup.gone.store(true, Ordering::Relaxed);
    run(&setup, cx, |shell, cx| {
        assert!(open_files(shell, cx).is_empty());
    });
    setup.gone.store(false, Ordering::Relaxed);
    run(&setup, cx, |shell, cx| {
        assert_eq!(open_files(shell, cx), std::slice::from_ref(&readme));
    });
    // One that is gone is left out for good.
    fs::remove_file(setup.file("README.md")).unwrap();
    run(&setup, cx, |_, _| {});
    fs::write(setup.file("README.md"), "").unwrap();
    run(&setup, cx, |shell, cx| {
        assert!(open_files(shell, cx).is_empty());
    });
}

#[gpui::test]
fn a_distro_that_does_not_answer_holds_nothing_up(cx: &mut TestAppContext) {
    let setup = Setup::new();
    setup.stuck.store(true, Ordering::Relaxed);
    let (shell, cx) = setup.start(cx, Some(PROJECT));
    let closes = shell.update_in(cx, |shell, window, cx| shell.may_close(window, cx));
    assert!(closes);
}

#[gpui::test]
fn a_folder_that_is_not_watched_says_so_also_before_it_is_read(cx: &mut TestAppContext) {
    let setup = Setup::new();
    let (shell, cx) = setup.start(cx, None);
    let explorer = shell.read_with(cx, |shell, _| shell.explorer.clone());
    explorer.update(cx, |explorer, cx| explorer.watch_in_test(cx));
    shell.update_in(cx, |shell, window, cx| {
        shell.use_folder(Some(PROJECT.into()), window, cx);
    });
    cx.run_until_parked();
    let said = messages(&shell, cx);
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].buttons, ["Instructions"]);
}

#[gpui::test]
fn the_old_root_of_wsl_opens_the_same_folder(cx: &mut TestAppContext) {
    let setup = Setup::new();
    let (shell, cx) = setup.start(cx, Some(r"\\wsl$\xscode-test\project"));
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.workspace.as_ref().unwrap().folder, Path::new(PROJECT));
    });
}
