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

/// The names in a folder, sorted.
fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap();
    let mut names: Vec<_> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_target_that_holds_the_source_is_not_lost() {
    let dir = tempdir().unwrap();
    tree(dir.path());
    let (from, to) = (dir.path().join("src/inner"), dir.path().join("src"));
    assert!(now(LocalBackend.rename(&from, &to, true)).is_err());
    assert_eq!(fs::read(from.join("a.rs")).unwrap(), b"a");
    assert_eq!(names(dir.path()), ["README.md", "src"]);
}

#[cfg(target_os = "linux")]
mod linux {
    use std::os::unix::fs::{MetadataExt, symlink};

    use super::*;

    /// Two folders on two file systems.
    fn two() -> (tempfile::TempDir, tempfile::TempDir) {
        let (here, there) = (
            tempdir().unwrap(),
            tempfile::tempdir_in("/dev/shm").unwrap(),
        );
        let device = |dir: &tempfile::TempDir| fs::metadata(dir.path()).unwrap().dev();
        assert_ne!(device(&here), device(&there));
        (here, there)
    }

    #[test]
    fn a_move_goes_to_another_file_system() {
        let (here, there) = two();
        tree(there.path());
        symlink("nowhere", there.path().join("src/link")).unwrap();
        let (from, to) = (there.path().join("src"), here.path().join("src"));
        fs::create_dir(&to).unwrap();
        fs::write(to.join("old"), "").unwrap();
        now(LocalBackend.rename(&from, &to, true)).unwrap();
        assert!(!from.exists());
        assert_eq!(names(here.path()), ["src"]);
        assert_eq!(names(&to), ["inner", "lib.rs", "link"]);
        assert_eq!(fs::read(to.join("inner/a.rs")).unwrap(), b"a");
        assert_eq!(
            fs::read_link(to.join("link")).unwrap(),
            Path::new("nowhere")
        );
    }

    #[test]
    fn a_move_that_fails_keeps_both_sides() {
        let (here, there) = two();
        let (from, to) = (there.path().join("src"), here.path().join("src"));
        fs::create_dir(&from).unwrap();
        fs::write(from.join("a"), "new").unwrap();
        // It cannot be copied.
        std::os::unix::net::UnixListener::bind(from.join("socket")).unwrap();
        fs::create_dir(&to).unwrap();
        fs::write(to.join("old"), "kept").unwrap();
        assert!(now(LocalBackend.rename(&from, &to, true)).is_err());
        assert_eq!(fs::read(from.join("a")).unwrap(), b"new");
        assert_eq!(names(here.path()), ["src"]);
        assert_eq!(names(&to), ["old"]);
    }

    #[test]
    fn a_device_is_not_read() {
        let dir = tempdir().unwrap();
        let link = dir.path().join("logo.png");
        symlink("/dev/null", &link).unwrap();
        assert!(now(LocalBackend.read(&link)).is_err());
    }
}
