//! Files on another system, through the agent there.

use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::runtime::Handle;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use super::ConnectError;
use super::files::{
    Content, Copy, CreateFolder, Delete, Forget, List, PART, Read, Rename, StatPath, Upload,
    WatchFolder, Write,
};
use crate::protocol::{CallError, Connection, Request};
use crate::watch::Changes;
use crate::wsl::name_in_app;
use crate::{
    Backend, DirEntry, FileChange, FileContent, FileError, FileStat, Reply, Stat, Watch,
    WriteOptions,
};

type Connecting = Pin<Box<dyn Future<Output = Result<Connection, ConnectError>> + Send>>;

/// The files that an agent has. It is connected to when something is asked of it for the first
/// time, and again after the connection was closed. A clone is the same.
#[derive(Clone)]
pub struct RemoteBackend(Arc<Remote>);

struct Remote {
    runtime: Handle,
    path: fn(&Path) -> Option<String>,
    connect: Box<dyn Fn() -> Connecting + Send + Sync>,
    link: Mutex<Link>,
    /// How often connecting has failed.
    failures: AtomicU64,
    uploads: AtomicU64,
}

#[derive(Default)]
struct Link {
    connection: Option<Connection>,
    /// Why there is none, after the last try.
    error: Option<ConnectError>,
}

impl RemoteBackend {
    /// `connect` runs on `runtime`, which has to run as long as this is used. `path` gives the path
    /// that the other system has for one of the app.
    pub fn new<F>(
        runtime: Handle,
        path: fn(&Path) -> Option<String>,
        connect: impl Fn() -> F + Send + Sync + 'static,
    ) -> Self
    where
        F: Future<Output = Result<Connection, ConnectError>> + Send + 'static,
    {
        RemoteBackend(Arc::new(Remote {
            runtime,
            path,
            connect: Box::new(move || Box::pin(connect())),
            link: Mutex::default(),
            failures: AtomicU64::new(0),
            uploads: AtomicU64::new(0),
        }))
    }

    fn path(&self, path: &Path) -> Result<String, FileError> {
        (self.0.path)(path)
            .ok_or_else(|| FileError::Other(format!("{} is not on that system.", path.display())))
    }

    /// Asks once there is a connection. `request` is made from the path in the other system.
    fn ask<T: Request<Error = FileError>>(&self, request: Result<T, FileError>) -> Reply<T::Reply> {
        let remote = self.0.clone();
        Box::pin(async move {
            let request = request?;
            let connection = remote.connection().await?;
            connection.call(&request).await.map_err(file_error)
        })
    }
}

impl Remote {
    async fn connection(self: &Arc<Self>) -> Result<Connection, FileError> {
        // The caller is not in the runtime, and may go before there is a connection. The next one
        // then finds it.
        let remote = self.clone();
        let failures = self.failures.load(Ordering::Relaxed);
        let connecting = self
            .runtime
            .spawn(async move { remote.link(failures).await });
        let connected = connecting.await;
        let connected = connected.map_err(|error| FileError::NoConnection(error.to_string()))?;
        connected.map_err(|error| FileError::NoConnection(error.to_string()))
    }

    /// Connects, unless there is a connection. Those who waited while it failed, when `failures`
    /// were behind them, get the same error, and do not each try again.
    async fn link(&self, failures: u64) -> Result<Connection, ConnectError> {
        let mut link = self.link.lock().await;
        if let Some(connection) = link.connection.as_ref().filter(|it| !it.is_closed()) {
            return Ok(connection.clone());
        }
        if self.failures.load(Ordering::Relaxed) != failures
            && let Some(error) = &link.error
        {
            return Err(error.clone());
        }
        let connected = (self.connect)().await;
        *link = match &connected {
            Ok(connection) => Link {
                connection: Some(connection.clone()),
                error: None,
            },
            Err(error) => {
                self.failures.fetch_add(1, Ordering::Relaxed);
                Link {
                    connection: None,
                    error: Some(error.clone()),
                }
            }
        };
        connected
    }
}

fn file_error(error: CallError<FileError>) -> FileError {
    match error {
        CallError::Failed(error) => error,
        CallError::Closed(_) => FileError::NoConnection(error.to_string()),
        CallError::Fault(_) => FileError::Other(error.to_string()),
    }
}

/// Parts that the agent keeps for a write. Dropped before that, they go.
struct Parts<'a> {
    remote: &'a Remote,
    connection: &'a Connection,
    upload: u64,
    done: bool,
}

impl Drop for Parts<'_> {
    fn drop(&mut self) {
        if !self.done {
            let forget = self.connection.call(&Forget {
                upload: self.upload,
            });
            self.remote.runtime.spawn(forget);
        }
    }
}

async fn write(
    remote: Arc<Remote>,
    path: String,
    bytes: Vec<u8>,
    options: WriteOptions,
) -> Result<FileStat, FileError> {
    let connection = remote.connection().await?;
    let mut parts = None;
    let content = if bytes.len() <= PART {
        Content::Whole(bytes)
    } else {
        let upload = remote.uploads.fetch_add(1, Ordering::Relaxed);
        parts = Some(Parts {
            remote: &remote,
            connection: &connection,
            upload,
            done: false,
        });
        for part in bytes.chunks(PART) {
            let part = part.to_vec();
            let sent = connection.call(&Upload { upload, part }).await;
            sent.map_err(file_error)?;
        }
        Content::Uploaded(upload, bytes.len())
    };
    let write = Write {
        path,
        content,
        options,
    };
    let written = connection.call(&write).await;
    if let Some(parts) = &mut parts {
        parts.done = true;
    }
    written.map_err(|error| match error {
        // It may have been written, or a part of it.
        CallError::Closed(_) => FileError::Incomplete(error.to_string()),
        error => file_error(error),
    })
}

async fn read(remote: Arc<Remote>, path: String) -> Result<FileContent, FileError> {
    let connection = remote.connection().await?;
    let mut parts = connection.stream(&Read { path });
    let mut bytes = Vec::new();
    while let Some(part) = parts.next().await {
        bytes.extend(part);
    }
    let stat = parts.finish().await.map_err(file_error)?;
    Ok(FileContent { bytes, stat })
}

/// Passes on the changes in `root` until the connection is closed.
async fn follow(
    remote: Arc<Remote>,
    root: PathBuf,
    request: WatchFolder,
    sender: &flume::Sender<Changes>,
) -> Result<(), FileError> {
    let connection = remote.connection().await?;
    let mut batches = connection.stream(&request);
    // The changes themselves do not keep the connection open.
    drop(connection);
    while let Some(changes) = batches.next().await {
        let changes = changes.map(|changes| {
            let changes = changes.into_iter().map(|change| FileChange {
                path: below(&root, &change.path),
                kind: change.kind,
            });
            changes.collect()
        });
        if sender.send(changes).is_err() {
            return Ok(());
        }
    }
    batches.finish().await.map_err(file_error)
}

/// The path of the app for one that is `rest` below `root`.
fn below(root: &Path, rest: &str) -> PathBuf {
    let mut path = root.to_owned();
    for part in rest.split('/').filter(|part| !part.is_empty()) {
        path.push(name_in_app(part));
    }
    path
}

struct StopOnDrop(JoinHandle<()>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Backend for RemoteBackend {
    fn read(&self, path: &Path) -> Reply<FileContent> {
        let (remote, path) = (self.0.clone(), self.path(path));
        Box::pin(async move { read(remote, path?).await })
    }

    fn write(&self, path: &Path, bytes: Vec<u8>, options: WriteOptions) -> Reply<FileStat> {
        let (remote, path) = (self.0.clone(), self.path(path));
        Box::pin(async move { write(remote, path?, bytes, options).await })
    }

    fn list(&self, path: &Path) -> Reply<Vec<DirEntry>> {
        let listed = self.ask(self.path(path).map(|path| List { path }));
        Box::pin(async move {
            let mut entries = listed.await?;
            for entry in &mut entries {
                entry.name = name_in_app(&entry.name);
            }
            Ok(entries)
        })
    }

    fn stat(&self, path: &Path) -> Reply<Stat> {
        self.ask(self.path(path).map(|path| StatPath { path }))
    }

    fn create_folder(&self, path: &Path) -> Reply<()> {
        self.ask(self.path(path).map(|path| CreateFolder { path }))
    }

    fn rename(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
        let paths = self.path(from).and_then(|from| Ok((from, self.path(to)?)));
        self.ask(paths.map(|(from, to)| Rename {
            from,
            to,
            overwrite,
        }))
    }

    fn copy(&self, from: &Path, to: &Path, overwrite: bool) -> Reply<()> {
        let paths = self.path(from).and_then(|from| Ok((from, self.path(to)?)));
        self.ask(paths.map(|(from, to)| Copy {
            from,
            to,
            overwrite,
        }))
    }

    /// There is no recycle bin on the other side, as in VS Code.
    fn delete(&self, path: &Path, to_trash: bool) -> Reply<()> {
        if to_trash {
            let error = FileError::NoTrash("There is no recycle bin on that system.".into());
            return Box::pin(async { Err(error) });
        }
        self.ask(self.path(path).map(|path| Delete { path }))
    }

    fn has_trash(&self, _: &Path) -> bool {
        false
    }

    /// The first changes come when the folder is watched, which is after this returns. An error
    /// comes in their place.
    fn watch(&self, root: &Path, excludes: &[String]) -> Result<Watch, FileError> {
        let request = WatchFolder {
            path: self.path(root)?,
            excludes: excludes.to_vec(),
        };
        let (remote, root) = (self.0.clone(), root.to_owned());
        let (sender, changes) = flume::unbounded();
        let task = self.0.runtime.spawn(async move {
            if let Err(error) = follow(remote, root, request, &sender).await {
                let _ = sender.send(Err(error));
            }
        });
        Ok(Watch::new(changes, StopOnDrop(task)))
    }
}
