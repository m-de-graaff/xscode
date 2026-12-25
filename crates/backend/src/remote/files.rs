//! What the app asks the agent about files, and how the agent answers: with a [`Backend`] of its own,
//! which is a [`crate::LocalBackend`]. Paths go as text, with `/` between their parts. A name that is
//! not Unicode does not get through whole, as in VS Code: it shows, and it cannot be opened.
//!
//! What can be large goes in parts, so that a small request never waits long for a large one.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use tokio::runtime::Handle;
use tokio::task::spawn_blocking;

use crate::protocol::{Items, Request, Service, StreamRequest};
use crate::{
    Backend, ChangeKind, DirEntry, FileError, FileStat, Reply, Stat, WriteOptions, relative,
};

/// How much of a file goes in one frame.
pub(crate) const PART: usize = 256 * 1024;

/// A request with one reply, which can fail as a [`Backend`] does.
macro_rules! request {
    ($(#[$doc:meta])* $method:literal $name:ident { $($field:ident: $type:ty),* } -> $reply:ty) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Serialize, Deserialize)]
        pub(crate) struct $name {
            $(pub $field: $type),*
        }

        impl Request for $name {
            const METHOD: &'static str = $method;
            type Reply = $reply;
            type Error = FileError;
        }
    };
}

request!("files/stat" StatPath { path: String } -> Stat);
request!("files/list" List { path: String } -> Vec<DirEntry>);
request!(
    /// Its items are the content, in parts.
    "files/read" Read { path: String } -> FileStat
);
request!(
    /// A part of the content of a [`Write`] that comes later.
    "files/upload" Upload { upload: u64, part: Vec<u8> } -> ()
);
request!(
    /// The [`Write`] does not come.
    "files/forget" Forget { upload: u64 } -> ()
);
request!("files/write" Write { path: String, content: Content, options: WriteOptions } -> FileStat);
request!("files/create-folder" CreateFolder { path: String } -> ());
request!("files/rename" Rename { from: String, to: String, overwrite: bool } -> ());
request!("files/copy" Copy { from: String, to: String, overwrite: bool } -> ());
request!("files/delete" Delete { path: String } -> ());
request!(
    /// Goes on until it is cancelled. Its first item is there once the folder is watched, and says
    /// that all of it may have changed: the app may have read it before that.
    "files/watch" WatchFolder { path: String, excludes: Vec<String> } -> ()
);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum Content {
    Whole(Vec<u8>),
    /// What was sent with [`Upload`], and its size.
    Uploaded(u64, usize),
}

/// A change, with its path relative to the folder that is watched.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Change {
    pub path: String,
    pub kind: ChangeKind,
}

impl StreamRequest for Read {
    type Item = Vec<u8>;
}

impl StreamRequest for WatchFolder {
    /// An error says what is not watched. The rest still is.
    type Item = Result<Vec<Change>, FileError>;
}

type Uploads = Arc<Mutex<HashMap<u64, Vec<u8>>>>;

/// Adds the answers to the requests about files.
pub fn serve_files(service: Service, backend: Arc<dyn Backend>) -> Service {
    /// Handles a request with a call of the backend.
    macro_rules! on {
        ($service:expr, $request:ident, |$backend:ident, $asked:ident| $call:expr) => {{
            let backend = backend.clone();
            $service.on_call(move |$asked: $request| {
                let $backend = backend.clone();
                work(move || $call)
            })
        }};
    }
    let service = on!(service, StatPath, |backend, asked| backend
        .stat(asked.path.as_ref()));
    let service = on!(service, List, |backend, asked| backend
        .list(asked.path.as_ref()));
    let service = on!(service, CreateFolder, |backend, asked| backend
        .create_folder(asked.path.as_ref()));
    let service = on!(service, Rename, |backend, asked| backend.rename(
        asked.from.as_ref(),
        asked.to.as_ref(),
        asked.overwrite
    ));
    let service = on!(service, Copy, |backend, asked| backend.copy(
        asked.from.as_ref(),
        asked.to.as_ref(),
        asked.overwrite
    ));
    let service = on!(service, Delete, |backend, asked| backend
        .delete(asked.path.as_ref(), false));

    let uploads = Uploads::default();
    let (parts, forgotten) = (uploads.clone(), uploads.clone());
    let (reads, writes) = (backend.clone(), backend.clone());
    service
        .on_stream(move |asked: Read, items| read(reads.clone(), asked, items))
        .on_call(move |asked: Upload| {
            let mut parts = parts.lock().unwrap_or_else(PoisonError::into_inner);
            parts.entry(asked.upload).or_default().extend(asked.part);
            async { Ok(()) }
        })
        .on_call(move |asked: Forget| {
            let mut uploads = forgotten.lock().unwrap_or_else(PoisonError::into_inner);
            uploads.remove(&asked.upload);
            async { Ok(()) }
        })
        .on_call(move |asked: Write| write(writes.clone(), uploads.clone(), asked))
        .on_stream(move |asked: WatchFolder, items| watch(backend.clone(), asked, items))
}

/// Does what a [`crate::LocalBackend`] does on the thread that polls it, on a thread that may
/// block. It is finished also when the request is cancelled, so no file is left half written.
async fn work<T: Send + 'static>(
    call: impl FnOnce() -> Reply<T> + Send + 'static,
) -> Result<T, FileError> {
    let done = spawn_blocking(move || Handle::current().block_on(call())).await;
    done.unwrap_or_else(|error| Err(FileError::Other(error.to_string())))
}

async fn read(
    backend: Arc<dyn Backend>,
    asked: Read,
    items: Items<Vec<u8>>,
) -> Result<FileStat, FileError> {
    let content = work(move || backend.read(asked.path.as_ref())).await?;
    for part in content.bytes.chunks(PART) {
        if items.send(&part.to_vec()).await.is_err() {
            break;
        }
    }
    Ok(content.stat)
}

async fn write(
    backend: Arc<dyn Backend>,
    uploads: Uploads,
    asked: Write,
) -> Result<FileStat, FileError> {
    let bytes = match asked.content {
        Content::Whole(bytes) => bytes,
        Content::Uploaded(upload, size) => {
            let mut uploads = uploads.lock().unwrap_or_else(PoisonError::into_inner);
            let bytes = uploads.remove(&upload).unwrap_or_default();
            if bytes.len() != size {
                return Err(FileError::Other("Only a part of it arrived.".into()));
            }
            bytes
        }
    };
    work(move || backend.write(asked.path.as_ref(), bytes, asked.options)).await
}

async fn watch(
    backend: Arc<dyn Backend>,
    asked: WatchFolder,
    items: Items<Result<Vec<Change>, FileError>>,
) -> Result<(), FileError> {
    let root = PathBuf::from(asked.path);
    let folder = root.clone();
    let watch = work(move || {
        let watch = backend.watch(&folder, &asked.excludes);
        Box::pin(async move { watch })
    })
    .await?;
    let all = Change {
        path: String::new(),
        kind: ChangeKind::Updated,
    };
    if items.send(&Ok(vec![all])).await.is_err() {
        return Ok(());
    }
    while let Some(changes) = watch.next().await {
        let changes = changes.map(|changes| {
            let changes = changes.into_iter().filter_map(|change| {
                let path = relative(&root, &change.path)?;
                Some(Change {
                    path: path
                        .to_string_lossy()
                        .replace(std::path::MAIN_SEPARATOR, "/"),
                    kind: change.kind,
                })
            });
            changes.collect()
        });
        if items.send(&changes).await.is_err() {
            break;
        }
    }
    Ok(())
}
