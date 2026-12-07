use std::path::Path;

use crate::trash::freedesktop::{encode, utc};

#[test]
fn utc_formats_deletion_date() {
    assert_eq!(utc(0), "1970-01-01T00:00:00");
    assert_eq!(utc(1_700_000_000), "2023-11-14T22:13:20");
    assert_eq!(utc(951_782_400), "2000-02-29T00:00:00");
}

#[test]
fn encode_percent_escapes_but_keeps_slashes() {
    assert_eq!(encode(Path::new("/home/u/my skill/ñ.md")), "/home/u/my%20skill/%C3%B1.md");
}
