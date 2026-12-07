use super::*;

#[test]
fn set_enabled_plugin_changes_only_that_line() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("settings.json");
    fs::write(&p, SETTINGS).unwrap();
    set_enabled_plugin(&p, "vercel@claude-plugins-official", false).unwrap();
    let after = fs::read_to_string(&p).unwrap();
    assert_eq!(
        changed_lines(SETTINGS, &after),
        [(r#"    "vercel@claude-plugins-official": true,"#.into(), r#"    "vercel@claude-plugins-official": false,"#.into())]
    );
}

#[test]
fn set_enabled_plugin_creates_file_and_object() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join(".claude/settings.local.json");
    set_enabled_plugin(&p, "x@y", false).unwrap();
    let v = fs::read_to_string(&p).unwrap();
    assert!(v.contains(r#""enabledPlugins""#) && v.contains(r#""x@y": false"#), "{v}");

    let q = t.path().join("s.json");
    fs::write(&q, "{\n  \"theme\": \"dark\"\n}\n").unwrap();
    set_enabled_plugin(&q, "x@y", true).unwrap();
    let v = fs::read_to_string(&q).unwrap();
    assert!(v.contains("\"theme\": \"dark\"") && v.contains(r#""x@y": true"#), "{v}");
}

#[test]
fn remove_enabled_plugin_drops_only_that_key() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("settings.json");
    fs::write(&p, SETTINGS).unwrap();
    remove_enabled_plugin(&p, "vercel@claude-plugins-official").unwrap();
    let want = SETTINGS.replace("    \"vercel@claude-plugins-official\": true,\n", "");
    assert_eq!(fs::read_to_string(&p).unwrap(), want);
    let missing = t.path().join("nope.json");
    remove_enabled_plugin(&missing, "x").unwrap();
    assert!(!missing.exists(), "no crea archivos");
}
