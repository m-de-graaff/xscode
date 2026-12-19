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
            Some(batch) => all.extend(batch),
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
        let batch = watch.next_timeout(left).expect("the watcher started");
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
