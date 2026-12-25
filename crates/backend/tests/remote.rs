//! The files of an agent, through a pipe in memory. The agent is on this machine, so its paths are
//! those of this machine.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use backend::protocol::{Connection, Service, serve};
use backend::remote::{ConnectError, serve_files};
use backend::{
    Backend, ChangeKind, Expected, FileChange, FileError, LocalBackend, RemoteBackend, Watch,
    WriteOptions,
};
use tempfile::{TempDir, tempdir};
use tokio::runtime::Handle;
use tokio::task::JoinHandle;
use tokio::time::timeout;

fn same_path(path: &Path) -> Option<String> {
    path.to_str().map(str::to_owned)
}

/// An agent of its own for each connection. The task is the agent.
async fn connect() -> (Connection, JoinHandle<()>) {
    let (app, agent) = tokio::io::duplex(64 * 1024);
    let agent = tokio::spawn(async move {
        let service = serve_files(Service::new(), Arc::new(LocalBackend));
        let (read, write) = tokio::io::split(agent);
        let _ = serve(read, write, "agent 1", &service).await;
    });
    let (read, write) = tokio::io::split(app);
    let connection = Connection::connect(read, write, "app 1").await.unwrap();
    (connection, agent)
}

fn remote() -> RemoteBackend {
    RemoteBackend::new(Handle::current(), same_path, || async {
        Ok(connect().await.0)
    })
}

async fn soon<T>(future: impl Future<Output = T>) -> T {
    let limit = Duration::from_secs(20);
    timeout(limit, future).await.expect("it takes too long")
}

fn write_options(expected: Expected) -> WriteOptions {
    WriteOptions {
        expected,
        unlock: false,
    }
}

#[tokio::test]
async fn files_and_folders_are_as_on_this_machine() {
    let (dir, remote) = (tempdir().unwrap(), remote());
    let at = |name: &str| dir.path().join(name);
    let any = WriteOptions::default();
    let stat = soon(remote.write(&at("src/a é.rs"), b"fn a() {}".to_vec(), any)).await;
    let content = soon(remote.read(&at("src/a é.rs"))).await.unwrap();
    assert_eq!(content.bytes, b"fn a() {}");
    assert_eq!(content.stat, stat.unwrap());

    soon(remote.create_folder(&at("docs/deep"))).await.unwrap();
    soon(remote.copy(&at("src"), &at("docs/src"), false))
        .await
        .unwrap();
    soon(remote.rename(&at("docs/src/a é.rs"), &at("b.rs"), false))
        .await
        .unwrap();
    soon(remote.delete(&at("src"), false)).await.unwrap();
    assert_eq!(fs::read(at("b.rs")).unwrap(), b"fn a() {}");
    assert!(!at("src").exists());

    let mut listed = soon(remote.list(dir.path())).await.unwrap();
    let mut local = LocalBackend.list(dir.path()).await.unwrap();
    listed.sort_by(|a, b| a.name.cmp(&b.name));
    local.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(listed, local);
    assert_eq!(listed.len(), 2);
    let stat = soon(remote.stat(&at("docs"))).await;
    assert_eq!(stat, LocalBackend.stat(&at("docs")).await);
}

#[tokio::test]
async fn errors_come_through() {
    let (dir, remote) = (tempdir().unwrap(), remote());
    let file = dir.path().join("a.txt");
    assert_eq!(soon(remote.read(&file)).await, Err(FileError::NotFound));
    assert_eq!(
        soon(remote.read(dir.path())).await,
        Err(FileError::IsFolder)
    );
    fs::write(&file, "1").unwrap();
    let missing = write_options(Expected::Missing);
    let written = soon(remote.write(&file, b"2".to_vec(), missing)).await;
    assert_eq!(written, Err(FileError::Exists));

    let stat = soon(remote.read(&file)).await.unwrap().stat;
    let later = stat.modified + Duration::from_secs(10);
    fs::write(&file, "other").unwrap();
    let open = fs::File::options().write(true).open(&file).unwrap();
    open.set_modified(later).unwrap();
    let same = write_options(Expected::Same(stat));
    let written = soon(remote.write(&file, b"mine".to_vec(), same)).await;
    assert_eq!(written, Err(FileError::Changed));
    assert_eq!(fs::read(&file).unwrap(), b"other");
}

#[tokio::test]
async fn a_large_file_goes_in_parts() {
    let (dir, remote) = (tempdir().unwrap(), remote());
    let file = dir.path().join("large");
    let bytes: Vec<u8> = (0..3_000_001_u32).map(|i| (i % 251) as u8).collect();
    let any = WriteOptions::default();
    soon(remote.write(&file, bytes.clone(), any)).await.unwrap();
    assert!(fs::read(&file).unwrap() == bytes);
    // Another one does not get what was sent for the first.
    soon(remote.write(&file, bytes[1..].to_vec(), any))
        .await
        .unwrap();
    assert!(soon(remote.read(&file)).await.unwrap().bytes == bytes[1..]);
}

#[tokio::test]
async fn there_is_no_recycle_bin() {
    let (dir, remote) = (tempdir().unwrap(), remote());
    let file = dir.path().join("a.txt");
    fs::write(&file, "").unwrap();
    assert!(!remote.has_trash(&file));
    let deleted = soon(remote.delete(&file, true)).await;
    assert!(matches!(deleted, Err(FileError::NoTrash(_))));
    assert!(file.exists());
}

#[tokio::test]
async fn many_calls_share_a_connection_and_its_error() {
    let tries = Arc::new(AtomicUsize::new(0));
    let count = tries.clone();
    let remote = RemoteBackend::new(Handle::current(), same_path, move || {
        let first = count.fetch_add(1, Ordering::Relaxed) == 0;
        async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            if first {
                return Err(ConnectError::Start("There is no such distro.".into()));
            }
            Ok(connect().await.0)
        }
    });
    let dir = tempdir().unwrap();
    let both = async { tokio::join!(remote.stat(dir.path()), remote.list(dir.path())) };
    let (stat, list) = soon(both).await;
    let expected = "The agent did not start. There is no such distro.";
    assert_eq!(stat.unwrap_err().to_string(), expected);
    assert_eq!(list.unwrap_err().to_string(), expected);
    assert_eq!(tries.load(Ordering::Relaxed), 1);

    // The next ones try again, together.
    let both = async { tokio::join!(remote.stat(dir.path()), remote.list(dir.path())) };
    let (stat, list) = soon(both).await;
    assert!(stat.is_ok() && list.is_ok());
    assert_eq!(tries.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn a_closed_connection_is_made_again() {
    let agents = Arc::new(std::sync::Mutex::new(Vec::new()));
    let started = agents.clone();
    let remote = RemoteBackend::new(Handle::current(), same_path, move || {
        let started = started.clone();
        async move {
            let (connection, agent) = connect().await;
            started.lock().unwrap().push((connection.clone(), agent));
            Ok(connection)
        }
    });
    let dir = tempdir().unwrap();
    soon(remote.stat(dir.path())).await.unwrap();
    let watch = remote.watch(dir.path(), &[]).unwrap();
    assert!(soon(watch.next()).await.unwrap().is_ok());

    let (connection, agent) = agents.lock().unwrap().pop().unwrap();
    agent.abort();
    soon(connection.closed()).await;
    // The watch says so, and ends.
    assert!(soon(watch.next()).await.unwrap().is_err());
    assert!(soon(watch.next()).await.is_none());
    soon(remote.stat(dir.path())).await.unwrap();
    assert_eq!(agents.lock().unwrap().len(), 1);
}

/// The changes until `done` says that they are all there.
async fn changes(watch: &Watch, done: impl Fn(&[FileChange]) -> bool) -> Vec<FileChange> {
    let mut all = Vec::new();
    while !done(&all) {
        all.extend(soon(watch.next()).await.unwrap().unwrap());
    }
    all
}

fn has(changes: &[FileChange], path: &Path, kind: ChangeKind) -> bool {
    changes.iter().any(|c| c.path == path && c.kind == kind)
}

/// A folder whose path has no links in it, which the system would report another path for.
fn folder() -> (TempDir, PathBuf) {
    let dir = tempdir().unwrap();
    let path = fs::canonicalize(dir.path()).unwrap();
    let text = path.to_str().unwrap();
    let path = PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text));
    (dir, path)
}

#[tokio::test]
async fn changes_come_from_the_agent() {
    let ((_dir, root), remote) = (folder(), remote());
    fs::create_dir(root.join("src")).unwrap();
    let excludes = ["*.log".to_owned()];
    let watch = remote.watch(&root, &excludes).unwrap();
    // What changed before it was watched is not known.
    let first = soon(watch.next()).await.unwrap().unwrap();
    assert_eq!(first.len(), 1);
    assert!(has(&first, &root, ChangeKind::Updated));

    fs::write(root.join("a.log"), "").unwrap();
    let file = root.join("src").join("a.rs");
    fs::write(&file, "").unwrap();
    let seen = changes(&watch, |seen| has(seen, &file, ChangeKind::Added)).await;
    assert!(!seen.iter().any(|c| c.path.ends_with("a.log")), "{seen:?}");
}

#[tokio::test]
async fn a_folder_that_cannot_be_watched_says_so() {
    let ((_dir, root), remote) = (folder(), remote());
    let watch = remote.watch(&root.join("missing"), &[]).unwrap();
    assert!(soon(watch.next()).await.unwrap().is_err());
    assert!(soon(watch.next()).await.is_none());
}

/// A path in a distro that is a temporary folder.
#[cfg(windows)]
mod places {
    use backend::{Places, wsl};

    use super::*;

    fn in_temp(path: &Path) -> Option<String> {
        let path = wsl::WslPath::parse(path)?;
        let folder = std::env::temp_dir().join(path.distro);
        Some(format!("{}{}", folder.to_str()?, path.path))
    }

    fn places() -> (Places, Arc<AtomicUsize>) {
        let (runtime, made) = (Handle::current(), Arc::new(AtomicUsize::new(0)));
        let count = made.clone();
        let places = Places::new(move |_| {
            count.fetch_add(1, Ordering::Relaxed);
            let connect = || async { Ok(connect().await.0) };
            Arc::new(RemoteBackend::new(runtime.clone(), in_temp, connect))
        });
        (places, made)
    }

    /// The folder in the distro, as the app writes it.
    fn distro(dir: &TempDir) -> PathBuf {
        let name = dir.path().file_name().unwrap().to_str().unwrap();
        PathBuf::from(format!(r"\\wsl.localhost\{name}"))
    }

    #[tokio::test]
    async fn a_path_says_where_a_file_is() {
        let (here, there) = (tempdir().unwrap(), tempdir().unwrap());
        let (places, made) = places();
        fs::write(here.path().join("a"), "here").unwrap();
        fs::write(there.path().join("a"), "there").unwrap();
        let read = async |path: PathBuf| soon(places.read(&path)).await.unwrap().bytes;
        assert_eq!(read(here.path().join("a")).await, b"here");
        assert_eq!(made.load(Ordering::Relaxed), 0);
        assert_eq!(read(distro(&there).join("a")).await, b"there");
        let upper = distro(&there).to_str().unwrap().to_uppercase();
        assert_eq!(read(PathBuf::from(upper).join("a")).await, b"there");
        assert_eq!(made.load(Ordering::Relaxed), 1);
        assert!(places.has_trash(here.path()) && !places.has_trash(&distro(&there)));
    }

    #[tokio::test]
    async fn folders_go_from_one_place_to_the_other() {
        let (here, there) = (tempdir().unwrap(), tempdir().unwrap());
        let places = places().0;
        fs::create_dir_all(here.path().join("src/deep")).unwrap();
        fs::write(here.path().join("src/deep/a.rs"), "a").unwrap();
        fs::write(here.path().join("src/b.rs"), "b").unwrap();
        let (from, to) = (here.path().join("src"), distro(&there).join("src"));
        soon(places.copy(&from, &to, false)).await.unwrap();
        assert_eq!(fs::read(there.path().join("src/deep/a.rs")).unwrap(), b"a");
        assert!(from.join("b.rs").exists());

        let again = soon(places.copy(&from, &to, false)).await;
        assert_eq!(again, Err(FileError::Exists));
        // The folder that is there goes as a whole.
        fs::write(there.path().join("src/old"), "").unwrap();
        soon(places.rename(&from, &to, true)).await.unwrap();
        assert!(!from.exists() && !there.path().join("src/old").exists());
        assert_eq!(fs::read(there.path().join("src/b.rs")).unwrap(), b"b");
    }

    #[tokio::test]
    async fn a_source_that_is_not_there_deletes_nothing() {
        let (here, there) = (tempdir().unwrap(), tempdir().unwrap());
        fs::write(there.path().join("a"), "kept").unwrap();
        let places = places().0;
        let to = distro(&there).join("a");
        let moved = soon(places.rename(&here.path().join("a"), &to, true)).await;
        assert_eq!(moved, Err(FileError::NotFound));
        assert_eq!(fs::read(there.path().join("a")).unwrap(), b"kept");
    }

    fn names(folder: &Path) -> Vec<String> {
        let entries = fs::read_dir(folder).unwrap();
        let mut names: Vec<_> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// `/mnt/c` in a distro is the `C:` of Windows.
    #[tokio::test]
    async fn the_same_folder_by_two_paths_loses_nothing() {
        let dir = tempdir().unwrap();
        let places = places().0;
        let (here, there) = (dir.path(), distro(&dir));
        fs::create_dir_all(here.join("src/deep")).unwrap();
        fs::write(here.join("src/a"), "a").unwrap();
        fs::write(here.join("b"), "b").unwrap();

        soon(places.rename(&here.join("b"), &there.join("b"), true))
            .await
            .unwrap();
        let copied = soon(places.copy(&here.join("b"), &there.join("B"), true)).await;
        assert_eq!(copied, Err(FileError::Exists));
        soon(places.rename(&here.join("src"), &there.join("src"), true))
            .await
            .unwrap();
        for to in ["src/deep/src", "src/src"] {
            let copied = soon(places.copy(&here.join("src"), &there.join(to), false)).await;
            assert_eq!(copied, Err(FileError::IntoItself), "{to}");
        }
        assert_eq!(names(here), ["b", "src"]);
        assert_eq!(names(&here.join("src")), ["a", "deep"]);
        assert_eq!(names(&here.join("src/deep")), [""; 0]);

        // Another name there is a move as any other.
        soon(places.rename(&here.join("b"), &there.join("c"), false))
            .await
            .unwrap();
        assert_eq!(names(here), ["c", "src"]);
    }

    /// A distro with a folder of two files that Windows gives one name, or of a link to nothing.
    struct Odd(&'static [&'static str]);

    impl Backend for Odd {
        fn read(&self, path: &Path) -> backend::Reply<backend::FileContent> {
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            Box::pin(async move {
                if name == "link" {
                    return Err(FileError::NotFound);
                }
                let modified = std::time::UNIX_EPOCH;
                let bytes = name.into_bytes();
                let size = bytes.len() as u64;
                let stat = backend::FileStat { modified, size };
                Ok(backend::FileContent { bytes, stat })
            })
        }

        fn write(
            &self,
            _: &Path,
            _: Vec<u8>,
            _: WriteOptions,
        ) -> backend::Reply<backend::FileStat> {
            unreachable!()
        }

        fn list(&self, _: &Path) -> backend::Reply<Vec<backend::DirEntry>> {
            let entry = |name: &&str| backend::DirEntry {
                name: (*name).to_owned(),
                is_folder: false,
                modified: None,
            };
            let entries = self.0.iter().map(entry).collect();
            Box::pin(async move { Ok(entries) })
        }

        fn stat(&self, path: &Path) -> backend::Reply<backend::Stat> {
            let found = path.ends_with("src");
            Box::pin(async move {
                let stat = backend::Stat {
                    is_folder: true,
                    modified: std::time::UNIX_EPOCH,
                    size: 0,
                };
                if found {
                    Ok(stat)
                } else {
                    Err(FileError::NotFound)
                }
            })
        }

        fn create_folder(&self, _: &Path) -> backend::Reply<()> {
            unreachable!()
        }

        fn rename(&self, _: &Path, _: &Path, _: bool) -> backend::Reply<()> {
            unreachable!()
        }

        fn copy(&self, _: &Path, _: &Path, _: bool) -> backend::Reply<()> {
            unreachable!()
        }

        fn delete(&self, _: &Path, _: bool) -> backend::Reply<()> {
            panic!("the source is deleted")
        }

        fn has_trash(&self, _: &Path) -> bool {
            false
        }

        fn watch(&self, _: &Path, _: &[String]) -> Result<Watch, FileError> {
            unreachable!()
        }
    }

    #[tokio::test]
    async fn a_copy_that_fails_leaves_what_was_there() {
        for (inside, said) in [
            (&["a", "A"][..], "differ only in case"),
            (&["a", "link"], "link"),
        ] {
            let dir = tempdir().unwrap();
            let to = dir.path().join("src");
            fs::create_dir(&to).unwrap();
            fs::write(to.join("old"), "").unwrap();
            let places = Places::new(move |_| Arc::new(Odd(inside)));
            let from = Path::new(r"\\wsl.localhost\U\src");
            let error = soon(places.rename(from, &to, true)).await.unwrap_err();
            assert!(error.to_string().contains(said), "{error}");
            assert_eq!(names(dir.path()), ["src"]);
            assert_eq!(names(&to), ["old"]);
        }
    }
}

/// Waits as the app does: on a thread that tokio knows nothing of.
fn wait<T>(future: impl Future<Output = T>) -> T {
    struct Unpark(std::thread::Thread);
    impl std::task::Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Arc::new(Unpark(std::thread::current())).into();
    let mut context = std::task::Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    let end = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        let left = end.saturating_duration_since(std::time::Instant::now());
        assert!(!left.is_zero(), "it takes too long");
        std::thread::park_timeout(left);
    }
}

#[test]
fn the_caller_is_not_in_the_runtime() {
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().build().unwrap();
    let handle = runtime.handle().clone();
    std::thread::spawn(move || runtime.block_on(std::future::pending::<()>()));
    let connect = || async { Ok(connect().await.0) };
    let remote = RemoteBackend::new(handle, same_path, connect);
    let (_dir, root) = folder();
    let watch = remote.watch(&root, &[]).unwrap();
    assert!(wait(watch.next()).unwrap().is_ok());
    let file = root.join("large");
    let any = WriteOptions::default();
    wait(remote.write(&file, vec![7; 1_000_000], any)).unwrap();
    assert_eq!(wait(remote.read(&file)).unwrap().bytes.len(), 1_000_000);
    assert_eq!(wait(remote.list(&root)).unwrap().len(), 1);
    // A write that is given up halfway.
    let mut write = remote.write(&file, vec![8; 1_000_000], any);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    for _ in 0..20 {
        if write.as_mut().poll(&mut context).is_ready() {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    drop(write);
    wait(remote.stat(&root)).unwrap();
}
