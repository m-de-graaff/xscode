use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use backend::{
    Backend, DirEntry, Expected, FileError, FileStat, LocalBackend, Reply, WriteOptions,
};
use tempfile::{TempDir, tempdir};

fn file(content: &[u8]) -> (TempDir, PathBuf) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("a.txt");
    fs::write(&path, content).unwrap();
    (dir, path)
}

/// The local backend does its work when it is first polled.
fn now<T>(mut reply: Reply<T>) -> Result<T, FileError> {
    match reply.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(result) => result,
        Poll::Pending => panic!("it waits for something"),
    }
}

fn save(path: &Path, bytes: &[u8], options: WriteOptions) -> Result<FileStat, FileError> {
    now(LocalBackend.write(path, bytes.to_vec(), options))
}

/// Another program writes the file, two seconds later.
fn change(path: &Path, content: &[u8]) {
    let before = fs::metadata(path).unwrap().modified().unwrap();
    let mut file = File::create(path).unwrap();
    file.write_all(content).unwrap();
    file.set_modified(before + Duration::from_secs(2)).unwrap();
}

#[test]
fn what_is_written_is_read() {
    let (_dir, path) = file(b"a longer text than the new one");
    let stat = save(&path, b"\xFFnew\r\n", WriteOptions::default()).unwrap();
    let content = now(LocalBackend.read(&path)).unwrap();
    assert_eq!(content.bytes, b"\xFFnew\r\n");
    assert_eq!(content.stat, stat);
    assert_eq!(stat.size, 6);
}

#[test]
fn a_new_file_gets_its_folder() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("new/folder/a.txt");
    assert_eq!(now(LocalBackend.read(&path)), Err(FileError::NotFound));
    save(&path, b"x", WriteOptions::default()).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"x");
}

#[test]
fn a_folder_is_not_a_file() {
    let dir = tempdir().unwrap();
    let read = now(LocalBackend.read(dir.path()));
    assert_eq!(read, Err(FileError::IsFolder));
    let written = save(dir.path(), b"x", WriteOptions::default());
    assert_eq!(written, Err(FileError::IsFolder));
}

#[test]
fn a_change_by_another_program_is_not_overwritten() {
    let (_dir, path) = file(b"one");
    let expected = Expected::Same(now(LocalBackend.read(&path)).unwrap().stat);
    let options = WriteOptions {
        expected,
        unlock: false,
    };
    change(&path, b"theirs");
    assert_eq!(save(&path, b"mine", options), Err(FileError::Changed));
    assert_eq!(fs::read(&path).unwrap(), b"theirs");
    // Both made the same change.
    assert!(save(&path, b"theirs", options).is_ok());
    assert!(save(&path, b"mine", WriteOptions::default()).is_ok());
}

#[test]
fn a_deleted_file_is_written_again() {
    let (_dir, path) = file(b"one");
    let expected = Expected::Same(now(LocalBackend.read(&path)).unwrap().stat);
    fs::remove_file(&path).unwrap();
    let options = WriteOptions {
        expected,
        unlock: false,
    };
    assert!(save(&path, b"two", options).is_ok());
    assert_eq!(fs::read(&path).unwrap(), b"two");
}

#[test]
fn a_read_only_file_needs_unlocking() {
    let (_dir, path) = file(b"one");
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();
    let locked = save(&path, b"two", WriteOptions::default());
    assert_eq!(locked, Err(FileError::ReadOnly));
    let options = WriteOptions {
        expected: Expected::Anything,
        unlock: true,
    };
    assert!(save(&path, b"two", options).is_ok());
    assert_eq!(fs::read(&path).unwrap(), b"two");
}

#[test]
fn a_file_that_should_not_exist_is_not_overwritten() {
    let (_dir, path) = file(b"theirs");
    let options = WriteOptions {
        expected: Expected::Missing,
        unlock: false,
    };
    assert_eq!(save(&path, b"", options), Err(FileError::Exists));
    assert_eq!(save(&path, b"mine", options), Err(FileError::Exists));
    assert_eq!(fs::read(&path).unwrap(), b"theirs");
    assert!(save(&path, b"theirs", options).is_ok());
}

/// On Linux a lock does not stop other programs.
#[cfg(windows)]
#[test]
fn a_locked_file_keeps_its_content() {
    let (_dir, path) = file(b"theirs");
    let other = File::open(&path).unwrap();
    other.lock().unwrap();
    let locked = save(&path, b"new", WriteOptions::default());
    assert!(matches!(locked, Err(FileError::Incomplete(_))));
    drop(other);
    assert_eq!(fs::read(&path).unwrap(), b"theirs");
}

#[test]
fn a_folder_lists_its_files_and_folders() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("b.txt"), b"").unwrap();
    fs::create_dir(dir.path().join("a")).unwrap();
    let mut entries = now(LocalBackend.list(dir.path())).unwrap();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    for entry in &mut entries {
        entry.modified = None;
    }
    let folder = |name: &str| DirEntry {
        name: name.into(),
        is_folder: true,
        modified: None,
    };
    let file = DirEntry {
        name: "b.txt".into(),
        is_folder: false,
        modified: None,
    };
    assert_eq!(entries, [folder("a"), file]);
}

#[test]
fn only_a_folder_can_be_listed() {
    let (dir, path) = file(b"text");
    assert_eq!(now(LocalBackend.list(&path)), Err(FileError::NotFolder));
    let missing = dir.path().join("missing");
    assert_eq!(now(LocalBackend.list(&missing)), Err(FileError::NotFound));
}
