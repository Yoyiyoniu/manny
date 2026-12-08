use super::*;

#[test]
fn disable_entry_round_trip_keeps_comments() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("opencode.jsonc");
    fs::write(&p, OC).unwrap();
    add_disable_entry(&p, "plugins", "opencode-foo").unwrap();
    let v = fs::read_to_string(&p).unwrap();
    assert!(v.contains(r#"["opencode-foo", "-opencode-foo"]"#), "{v}");
    assert!(v.contains("// plugins de npm"));
    remove_disable_entries(&p, "plugins", "opencode-foo").unwrap();
    assert_eq!(fs::read_to_string(&p).unwrap(), OC);
}

#[test]
fn invalid_json_is_not_written() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("opencode.json");
    fs::write(&p, "{ \"plugins\": [").unwrap();
    let e = add_disable_entry(&p, "plugins", "x").unwrap_err();
    assert!(e.contains("opencode.json"), "{e}");
    assert!(set_enabled_plugin(&p, "x", true).is_err());
    assert_eq!(fs::read_to_string(&p).unwrap(), "{ \"plugins\": [");
}

#[test]
fn remove_plugin_entries_drops_id_and_its_disable_entry() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("opencode.json");
    fs::write(&p, r#"{"plugins": ["opencode-foo", "-opencode-foo", "otro"]}"#).unwrap();
    remove_plugin_entries(&p, "plugins", "opencode-foo").unwrap();
    // jsonc-parser deja el espacio que seguía a la coma del primer elemento: `[ "otro"]`.
    let compact: String = fs::read_to_string(&p).unwrap().split_whitespace().collect();
    assert_eq!(compact, r#"{"plugins":["otro"]}"#);
}
