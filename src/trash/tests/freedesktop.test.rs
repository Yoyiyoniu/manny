use std::fs;
use std::path::Path;

use super::*;
use crate::trash::freedesktop::encode;

#[test]
fn trash_moves_and_writes_trashinfo() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("agents/reviewer.md");
    fs::create_dir_all(src.parent().unwrap()).unwrap();
    fs::write(&src, "x").unwrap();
    let bin = t.path().join("Trash");
    let r = trash(&src, Some(&bin)).unwrap();
    assert!(!src.exists());
    assert_eq!(r.file, bin.join("files/reviewer.md"));
    assert_eq!(fs::read_to_string(&r.file).unwrap(), "x");
    let info = fs::read_to_string(bin.join("info/reviewer.md.trashinfo")).unwrap();
    let lines: Vec<&str> = info.lines().collect();
    assert_eq!(lines[0], "[Trash Info]");
    assert_eq!(lines[1], format!("Path={}", encode(&src)));
    let date = lines[2].strip_prefix("DeletionDate=").unwrap();
    assert_eq!((date.len(), &date[10..11]), (19, "T"));
}

#[test]
fn repeated_names_get_a_numeric_suffix() {
    let t = tempfile::tempdir().unwrap();
    let bin = t.path().join("Trash");
    for dir in ["a", "b", "c"] {
        let src = t.path().join(dir).join("reviewer.md");
        fs::create_dir_all(src.parent().unwrap()).unwrap();
        fs::write(&src, dir).unwrap();
        trash(&src, Some(&bin)).unwrap();
    }
    assert_eq!(fs::read_to_string(bin.join("files/reviewer.md.2")).unwrap(), "b");
    assert_eq!(fs::read_to_string(bin.join("files/reviewer.md.3")).unwrap(), "c");
    assert!(bin.join("info/reviewer.md.3.trashinfo").is_file());
}

#[test]
fn symlinks_are_trashed_as_links_and_untrash_restores() {
    let t = tempfile::tempdir().unwrap();
    let target = t.path().join("real");
    fs::create_dir_all(&target).unwrap();
    let link = t.path().join("skills/x");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink("../real", &link).unwrap();
    let r = trash(&link, Some(&t.path().join("Trash"))).unwrap();
    assert!(target.is_dir(), "el destino no se toca");
    assert_eq!(fs::read_link(&r.file).unwrap(), Path::new("../real"));
    untrash(&r).unwrap();
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("../real"));
    assert!(!r.info.exists());
}

#[test]
fn without_a_trash_dir_nothing_moves() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("reviewer.md");
    fs::write(&src, "x").unwrap();
    assert!(trash(&src, None).is_err());
    assert!(src.exists());
}
