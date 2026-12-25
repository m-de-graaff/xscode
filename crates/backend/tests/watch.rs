//! Watching a folder for changes by other programs.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use backend::{Backend, ChangeKind, FileChange, LocalBackend, Watch};
use tempfile::tempdir;

/// The changes that come within `wait`, batches joined.
fn changes(watch: &Watch, wait: Duration) -> Vec<FileChange> {
    let end = Instant::now() + wait;
    let mut all = Vec::new();
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        match watch.next_timeout(left) {
            Some(batch) => all.extend(batch.unwrap()),
            None => break,
        }
    }
    all
}

fn has(changes: &[FileChange], path: &Path, kind: ChangeKind) -> bool {
    changes.iter().any(|c| c.path == path && c.kind == kind)
}

/// The watcher has started once a change it sees comes in.
fn started(root: &Path, watch: &Watch) {
    let probe = root.join("probe");
    fs::write(&probe, "").unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        let batch = watch
            .next_timeout(left)
            .expect("the watcher started")
            .unwrap();
        if has(&batch, &probe, ChangeKind::Added) {
            // What else comes of the probe.
            changes(watch, Duration::from_millis(200));
            return;
        }
    }
    panic!("the watcher did not start");
}

fn canonical(dir: &Path) -> PathBuf {
    dunce_like(fs::canonicalize(dir).unwrap())
}

/// `canonicalize` gives `\\?\C:\...` on Windows; the watcher reports `C:\...`.
fn dunce_like(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text))
}

#[test]
fn a_new_changed_and_deleted_file_are_seen_within_a_second() {
    let dir = tempdir().unwrap();
    let root = canonical(dir.path());
    let watch = LocalBackend.watch(&root, &[]).unwrap();
    started(&root, &watch);

    let file = root.join("a.txt");
    fs::write(&file, "1").unwrap();
    let seen = changes(&watch, Duration::from_secs(1));
    assert!(has(&seen, &file, ChangeKind::Added), "{seen:?}");

    fs::write(&file, "22").unwrap();
    let seen = changes(&watch, Duration::from_secs(1));
    assert!(has(&seen, &file, ChangeKind::Updated), "{seen:?}");

    fs::remove_file(&file).unwrap();
    let seen = changes(&watch, Duration::from_secs(1));
    assert!(has(&seen, &file, ChangeKind::Deleted), "{seen:?}");
}

#[test]
fn a_rename_is_a_delete_and_an_add() {
    let dir = tempdir().unwrap();
    let root = canonical(dir.path());
    fs::write(root.join("old.txt"), "").unwrap();
    let watch = LocalBackend.watch(&root, &[]).unwrap();
    started(&root, &watch);
    fs::rename(root.join("old.txt"), root.join("new.txt")).unwrap();
    let seen = changes(&watch, Duration::from_secs(1));
    assert!(
        has(&seen, &root.join("old.txt"), ChangeKind::Deleted),
        "{seen:?}"
    );
    assert!(
        has(&seen, &root.join("new.txt"), ChangeKind::Added),
        "{seen:?}"
    );
}

#[test]
fn excluded_paths_are_not_reported() {
    let dir = tempdir().unwrap();
    let root = canonical(dir.path());
    fs::create_dir_all(root.join(".git/objects")).unwrap();
    let excludes = [".git/objects/**".to_owned()];
    let watch = LocalBackend.watch(&root, &excludes).unwrap();
    started(&root, &watch);
    fs::write(root.join(".git/objects/ab"), "").unwrap();
    fs::write(root.join("kept.txt"), "").unwrap();
    let seen = changes(&watch, Duration::from_secs(1));
    assert!(
        has(&seen, &root.join("kept.txt"), ChangeKind::Added),
        "{seen:?}"
    );
    assert!(
        !seen
            .iter()
            .any(|c| c.path.starts_with(root.join(".git/objects"))),
        "{seen:?}"
    );
}

#[test]
fn a_deleted_folder_is_one_change() {
    let dir = tempdir().unwrap();
    let root = canonical(dir.path());
    fs::create_dir_all(root.join("gone/deep")).unwrap();
    fs::write(root.join("gone/deep/a.txt"), "").unwrap();
    let watch = LocalBackend.watch(&root, &[]).unwrap();
    started(&root, &watch);
    fs::remove_dir_all(root.join("gone")).unwrap();
    let seen = changes(&watch, Duration::from_secs(1));
    let deleted: Vec<_> = seen
        .iter()
        .filter(|c| c.kind == ChangeKind::Deleted)
        .collect();
    assert_eq!(deleted.len(), 1, "{seen:?}");
    assert_eq!(deleted[0].path, root.join("gone"));
}

#[test]
fn coalescing_follows_vscode() {
    use backend::coalesce;
    let a = PathBuf::from("/r/a");
    let b = PathBuf::from("/r/b");
    let change = |path: &PathBuf, kind| FileChange {
        path: path.clone(),
        kind,
    };
    // Added then deleted: nothing. Deleted then added: updated. Added then updated: added.
    let out = coalesce(vec![
        change(&a, ChangeKind::Added),
        change(&a, ChangeKind::Deleted),
        change(&b, ChangeKind::Deleted),
        change(&b, ChangeKind::Added),
    ]);
    assert_eq!(out, [change(&b, ChangeKind::Updated)]);
    let out = coalesce(vec![
        change(&a, ChangeKind::Added),
        change(&a, ChangeKind::Updated),
    ]);
    assert_eq!(out, [change(&a, ChangeKind::Added)]);
}

/// What only inotify needs: it watches each folder by itself.
#[cfg(target_os = "linux")]
mod each_folder {
    use std::os::unix::fs::{MetadataExt, symlink};

    use super::*;

    /// Whether this process watches a folder, as the kernel tells it.
    fn is_watched(folder: &Path) -> bool {
        let inode = format!(" ino:{:x} ", fs::metadata(folder).unwrap().ino());
        fs::read_dir("/proc/self/fdinfo")
            .unwrap()
            .filter_map(|entry| fs::read_to_string(entry.unwrap().path()).ok())
            .any(|info| {
                info.lines()
                    .any(|line| line.starts_with("inotify ") && line.contains(&inode))
            })
    }

    #[test]
    fn what_is_excluded_takes_no_watch() {
        let dir = tempdir().unwrap();
        let root = canonical(dir.path());
        let folders = [
            ("src/deep", true),
            ("node_modules", true),
            ("node_modules/a", false),
            ("node_modules/a/node_modules", false),
            ("web/node_modules/a/lib", false),
            ("target/debug", false),
            (".git/refs", true),
            (".git/objects", false),
            (".git/objects/ab", false),
        ];
        for (folder, _) in folders {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        let excludes = [".git/objects/**".to_owned()];
        let _watch = LocalBackend.watch(&root, &excludes).unwrap();
        for (folder, watched) in folders {
            assert_eq!(is_watched(&root.join(folder)), watched, "{folder}");
        }
    }

    #[test]
    fn what_is_in_a_new_folder_is_seen() {
        let (dir, other) = (tempdir().unwrap(), tempdir().unwrap());
        let (root, other) = (canonical(dir.path()), canonical(other.path()));
        fs::create_dir_all(other.join("new/deep")).unwrap();
        fs::write(other.join("new/deep/a"), "").unwrap();
        let watch = LocalBackend.watch(&root, &[]).unwrap();
        fs::rename(other.join("new"), root.join("new")).unwrap();
        let seen = changes(&watch, Duration::from_secs(1));
        for path in ["new", "new/deep", "new/deep/a"] {
            assert!(has(&seen, &root.join(path), ChangeKind::Added), "{seen:?}");
        }
        fs::write(root.join("new/deep/b"), "").unwrap();
        let seen = changes(&watch, Duration::from_secs(1));
        assert!(
            has(&seen, &root.join("new/deep/b"), ChangeKind::Added),
            "{seen:?}"
        );
    }

    #[test]
    fn a_folder_that_went_is_not_watched_any_more() {
        let (dir, other) = (tempdir().unwrap(), tempdir().unwrap());
        let (root, other) = (canonical(dir.path()), canonical(other.path()));
        fs::create_dir_all(root.join("old/deep")).unwrap();
        let watch = LocalBackend.watch(&root, &[]).unwrap();
        fs::rename(root.join("old"), other.join("old")).unwrap();
        let seen = changes(&watch, Duration::from_secs(1));
        assert!(
            has(&seen, &root.join("old"), ChangeKind::Deleted),
            "{seen:?}"
        );
        assert!(!is_watched(&other.join("old/deep")));
        fs::write(other.join("old/deep/a"), "").unwrap();
        assert_eq!(changes(&watch, Duration::from_millis(500)), []);

        // One with the same name in its place is.
        fs::create_dir_all(root.join("old/deep")).unwrap();
        changes(&watch, Duration::from_millis(500));
        assert!(is_watched(&root.join("old/deep")));
    }

    #[test]
    fn a_link_is_not_followed() {
        let (dir, other) = (tempdir().unwrap(), tempdir().unwrap());
        let root = canonical(dir.path());
        fs::create_dir(other.path().join("deep")).unwrap();
        symlink(other.path(), root.join("other")).unwrap();
        symlink(&root, root.join("itself")).unwrap();
        let watch = LocalBackend.watch(&root, &[]).unwrap();
        symlink(other.path(), root.join("later")).unwrap();
        let seen = changes(&watch, Duration::from_millis(500));
        assert!(
            has(&seen, &root.join("later"), ChangeKind::Added),
            "{seen:?}"
        );
        assert!(is_watched(&root));
        assert!(!is_watched(other.path()));
        assert!(!is_watched(&other.path().join("deep")));
    }

    #[test]
    fn dropping_the_watch_ends_it() {
        let dir = tempdir().unwrap();
        fs::create_dir(dir.path().join("src")).unwrap();
        let watch = LocalBackend.watch(dir.path(), &[]).unwrap();
        assert!(is_watched(&dir.path().join("src")));
        drop(watch);
        let end = Instant::now() + Duration::from_secs(5);
        while is_watched(&dir.path().join("src")) {
            assert!(Instant::now() < end, "it is still watched");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
