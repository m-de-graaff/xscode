//! Writing and reading backups. Partly ported from VS Code 1.150.0 (MIT, Copyright (c) Microsoft
//! Corporation): `src/vs/workbench/services/workingCopy/test/electron-browser/workingCopyBackupService.test.ts`.

use std::fs;
use std::path::PathBuf;

use state::{Backup, Backups, Meta, Resource};
use tempfile::{TempDir, tempdir};

fn backups() -> (TempDir, Backups) {
    let dir = tempdir().unwrap();
    let backups = Backups::new(dir.path());
    (dir, backups)
}

fn file(name: &str) -> Resource {
    let root = if cfg!(windows) { "c:\\" } else { "/" };
    Resource::File(PathBuf::from(format!("{root}{name}")))
}

#[test]
fn text_file_with_meta() {
    let (_dir, backups) = backups();
    let resource = file("foo.txt");
    let meta = Meta {
        mtime: Some(1_000),
        size: Some(4),
        encoding: Some("utf8".into()),
        ..Meta::default()
    };
    backups.write(&resource, &meta, ["te", "st"]).unwrap();
    let path = backups.path(&resource);
    assert!(path.ends_with(PathBuf::from("file").join(resource.hash())));
    let written = fs::read_to_string(&path).unwrap();
    let expected = format!(
        "{} {{\"mtime\":1000,\"size\":4,\"encoding\":\"utf8\",\"typeId\":\"\"}}\ntest",
        resource.to_uri()
    );
    assert_eq!(written, expected);
    let backup = backups.read_of(&resource).unwrap();
    assert_eq!(
        backup,
        Backup {
            resource,
            meta,
            text: "test".into()
        }
    );
}

#[test]
fn untitled_text_without_meta() {
    let (_dir, backups) = backups();
    let resource = Resource::Untitled("Untitled-1".into());
    backups
        .write(&resource, &Meta::default(), ["a\r\nb\n"])
        .unwrap();
    let written = fs::read_to_string(backups.path(&resource)).unwrap();
    assert_eq!(written, "untitled:Untitled-1 {\"typeId\":\"\"}\na\r\nb\n");
    assert_eq!(backups.read_of(&resource).unwrap().text, "a\r\nb\n");
}

#[test]
fn whitespace_and_unicode_in_the_name() {
    let (_dir, backups) = backups();
    for name in ["Foo \n Bar", "Foo 🚀 Bar"] {
        let resource = file(name);
        backups
            .write(&resource, &Meta::default(), ["test"])
            .unwrap();
        let backup = backups.read_of(&resource).unwrap();
        assert_eq!(backup.resource, resource);
        assert_eq!(backup.text, "test");
    }
}

#[test]
fn a_backup_replaces_the_one_before() {
    let (_dir, backups) = backups();
    let resource = file("foo.txt");
    backups.write(&resource, &Meta::default(), ["one"]).unwrap();
    backups.write(&resource, &Meta::default(), ["two"]).unwrap();
    assert_eq!(backups.read_of(&resource).unwrap().text, "two");
    assert_eq!(backups.list().len(), 1);
}

#[test]
fn too_large_meta_is_left_out() {
    let (_dir, backups) = backups();
    let resource = file("foo.txt");
    let meta = Meta {
        encoding: Some("x".repeat(10_000)),
        ..Meta::default()
    };
    backups.write(&resource, &meta, ["test"]).unwrap();
    let backup = backups.read_of(&resource).unwrap();
    assert_eq!(backup.meta, Meta::default());
    assert_eq!(backup.text, "test");
}

#[test]
fn broken_meta_is_no_meta() {
    let (_dir, backups) = backups();
    let resource = file("foo.txt");
    backups
        .write(&resource, &Meta::default(), ["test"])
        .unwrap();
    let path = backups.path(&resource);
    fs::write(&path, format!("{} {{broken\ntest", resource.to_uri())).unwrap();
    let backup = backups.read_of(&resource).unwrap();
    assert_eq!(backup.meta, Meta::default());
    assert_eq!(backup.text, "test");
}

#[test]
fn invalid_backups_are_ignored() {
    let (_dir, backups) = backups();
    let resource = file("foo.txt");
    backups
        .write(&resource, &Meta::default(), ["test\nand more stuff"])
        .unwrap();
    let path = backups.path(&resource);
    // Empty.
    fs::write(&path, "").unwrap();
    assert_eq!(backups.read_of(&resource), None);
    // No first line.
    fs::write(&path, "testand more stuff").unwrap();
    assert_eq!(backups.read_of(&resource), None);
    assert!(backups.list().is_empty());
}

#[test]
fn discarded_backups_are_gone() {
    let (_dir, backups) = backups();
    let resource = Resource::Untitled("Untitled-1".into());
    backups.discard(&resource).unwrap();
    backups
        .write(&resource, &Meta::default(), ["test"])
        .unwrap();
    backups.discard(&resource).unwrap();
    assert_eq!(backups.read_of(&resource), None);
    assert!(backups.list().is_empty());
}

#[test]
fn the_list_has_the_newest_first() {
    let (_dir, backups) = backups();
    let (a, b) = (file("a.txt"), Resource::Untitled("Untitled-1".into()));
    backups.write(&a, &Meta::default(), ["a"]).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    backups.write(&b, &Meta::default(), ["b"]).unwrap();
    let texts: Vec<String> = backups
        .list()
        .into_iter()
        .map(|backup| backup.text)
        .collect();
    assert_eq!(texts, ["b", "a"]);
}

#[test]
fn an_older_write_does_not_replace_a_newer_one() {
    let (_dir, backups) = backups();
    let resource = file("foo.txt");
    let older = backups.ticket();
    let newer = backups.ticket();
    assert!(
        backups
            .write_in_turn(newer, &resource, &Meta::default(), ["new"])
            .unwrap()
    );
    assert!(
        !backups
            .write_in_turn(older, &resource, &Meta::default(), ["old"])
            .unwrap()
    );
    assert_eq!(backups.read_of(&resource).unwrap().text, "new");
}

#[test]
fn a_write_from_before_a_discard_is_dropped() {
    let (_dir, backups) = backups();
    let resource = file("foo.txt");
    let write = backups.ticket();
    backups
        .discard_in_turn(backups.ticket(), &resource)
        .unwrap();
    assert!(
        !backups
            .write_in_turn(write, &resource, &Meta::default(), ["text"])
            .unwrap()
    );
    assert_eq!(backups.read_of(&resource), None);
    // A later write is not.
    backups
        .write(&resource, &Meta::default(), ["text"])
        .unwrap();
    assert_eq!(backups.read_of(&resource).unwrap().text, "text");
}

#[test]
fn a_backup_says_when_the_file_had_bytes_that_are_not_text() {
    let (_dir, backups) = backups();
    let resource = file("foo.txt");
    let meta = Meta {
        lossy: true,
        ..Meta::default()
    };
    backups.write(&resource, &meta, ["text"]).unwrap();
    let bytes = fs::read(backups.path(&resource)).unwrap();
    let first = String::from_utf8(bytes).unwrap();
    assert!(
        first
            .lines()
            .next()
            .unwrap()
            .ends_with(r#" {"lossy":true,"typeId":""}"#)
    );
    assert!(backups.read_of(&resource).unwrap().meta.lossy);
}
