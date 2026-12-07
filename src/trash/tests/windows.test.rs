use std::fs;

use super::*;

#[test]
fn trash_uses_the_recycle_bin_and_cannot_restore() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("reviewer.md");
    fs::write(&src, "x").unwrap();
    let r = trash(&src, None).unwrap();
    assert!(!src.exists());
    assert_eq!(r.original, src);
    assert!(untrash(&r).is_err());
}
