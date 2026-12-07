use std::fs;

use super::*;

#[test]
fn trash_moves_to_the_given_dir_and_untrash_restores() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("agents/reviewer.md");
    fs::create_dir_all(src.parent().unwrap()).unwrap();
    fs::write(&src, "x").unwrap();
    let bin = t.path().join("Trash");
    let r = trash(&src, Some(&bin)).unwrap();
    assert!(!src.exists());
    assert_eq!(r.file, bin.join("reviewer.md"));
    assert_eq!(fs::read_to_string(&r.file).unwrap(), "x");
    untrash(&r).unwrap();
    assert_eq!(fs::read_to_string(&src).unwrap(), "x");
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
    assert_eq!(fs::read_to_string(bin.join("reviewer.md.2")).unwrap(), "b");
    assert_eq!(fs::read_to_string(bin.join("reviewer.md.3")).unwrap(), "c");
}
