//! Making, moving, copying and deleting files and folders, as the explorer does.

use std::fs;
use std::path::Path;
use std::task::{Context, Poll, Waker};

use backend::{Backend, FileError, LocalBackend, Reply};
use tempfile::tempdir;

/// The local backend does its work when it is first polled.
fn now<T>(mut reply: Reply<T>) -> Result<T, FileError> {
    match reply.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(result) => result,
        Poll::Pending => panic!("it waits for something"),
    }
}

fn tree(root: &Path) {
    fs::create_dir_all(root.join("src/inner")).unwrap();
    fs::write(root.join("src/lib.rs"), "lib").unwrap();
    fs::write(root.join("src/inner/a.rs"), "a").unwrap();
    fs::write(root.join("README.md"), "readme").unwrap();
}

#[test]
fn stat_tells_a_folder_from_a_file() {
    let dir = tempdir().unwrap();
    tree(dir.path());
    let folder = now(LocalBackend.stat(&dir.path().join("src"))).unwrap();
    assert!(folder.is_folder);
    let file = now(LocalBackend.stat(&dir.path().join("README.md"))).unwrap();
    assert!(!file.is_folder);
    assert_eq!(file.size, 6);
    let missing = now(LocalBackend.stat(&dir.path().join("missing")));
    assert_eq!(missing, Err(FileError::NotFound));
}

#[test]
fn a_listed_entry_has_its_time() {
    let dir = tempdir().unwrap();
    tree(dir.path());
    let entries = now(LocalBackend.list(dir.path())).unwrap();
    let readme = entries.iter().find(|e| e.name == "README.md").unwrap();
    let modified = fs::metadata(dir.path().join("README.md"))
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(readme.modified, Some(modified));
}

#[test]
fn a_folder_is_made_with_the_folders_it_is_in() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("a/b/c");
    now(LocalBackend.create_folder(&path)).unwrap();
    assert!(path.is_dir());
    // VS Code: "A file or folder **c** already exists at this location."
    assert_eq!(
        now(LocalBackend.create_folder(&path)),
        Err(FileError::Exists)
    );
}

#[test]
fn a_rename_moves_a_folder_with_what_is_in_it() {
    let dir = tempdir().unwrap();
    tree(dir.path());
    let to = dir.path().join("lib");
    now(LocalBackend.rename(&dir.path().join("src"), &to, false)).unwrap();
    assert_eq!(fs::read_to_string(to.join("inner/a.rs")).unwrap(), "a");
    assert!(!dir.path().join("src").exists());
}

#[test]
fn a_rename_does_not_replace_unless_asked() {
    let dir = tempdir().unwrap();
    tree(dir.path());
    let from = dir.path().join("README.md");
    let to = dir.path().join("src/lib.rs");
    assert_eq!(
        now(LocalBackend.rename(&from, &to, false)),
        Err(FileError::Exists)
    );
    now(LocalBackend.rename(&from, &to, true)).unwrap();
    assert_eq!(fs::read_to_string(&to).unwrap(), "readme");
}

#[test]
fn a_rename_that_only_changes_case_is_not_a_replace() {
    let dir = tempdir().unwrap();
    tree(dir.path());
    let to = dir.path().join("readme.md");
    now(LocalBackend.rename(&dir.path().join("README.md"), &to, false)).unwrap();
    let names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert!(names.contains(&"readme.md".to_owned()), "{names:?}");
}

#[test]
fn a_folder_cannot_go_into_itself() {
    let dir = tempdir().unwrap();
    tree(dir.path());
    let src = dir.path().join("src");
    let inside = src.join("inner/src");
    assert_eq!(
        now(LocalBackend.rename(&src, &inside, false)),
        Err(FileError::IntoItself)
    );
    assert_eq!(
        now(LocalBackend.copy(&src, &inside, false)),
        Err(FileError::IntoItself)
    );
}

#[test]
fn a_copy_copies_a_folder_with_what_is_in_it() {
    let dir = tempdir().unwrap();
    tree(dir.path());
    let to = dir.path().join("src copy");
    now(LocalBackend.copy(&dir.path().join("src"), &to, false)).unwrap();
    assert_eq!(fs::read_to_string(to.join("inner/a.rs")).unwrap(), "a");
    assert_eq!(
        fs::read_to_string(dir.path().join("src/lib.rs")).unwrap(),
        "lib"
    );
    assert_eq!(
        now(LocalBackend.copy(&dir.path().join("src"), &to, false)),
        Err(FileError::Exists)
    );
    // Replacing a folder replaces it whole.
    fs::write(to.join("only-here.txt"), "").unwrap();
    now(LocalBackend.copy(&dir.path().join("src"), &to, true)).unwrap();
    assert!(!to.join("only-here.txt").exists());
}

#[test]
fn delete_for_good_deletes_a_folder_with_what_is_in_it() {
    let dir = tempdir().unwrap();
    tree(dir.path());
    let src = dir.path().join("src");
    now(LocalBackend.delete(&src, false)).unwrap();
    assert!(!src.exists());
    assert_eq!(
        now(LocalBackend.delete(&src, false)),
        Err(FileError::NotFound)
    );
    now(LocalBackend.delete(&dir.path().join("README.md"), false)).unwrap();
    assert!(!dir.path().join("README.md").exists());
}
