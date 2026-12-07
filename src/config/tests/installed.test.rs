use super::*;

#[test]
fn remove_installed_plugin_by_scope_and_project() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("installed_plugins.json");
    let json = r#"{
  "version": 2,
  "plugins": {
    "peek@better": [
      { "scope": "user", "installPath": "/c/a" },
      { "scope": "local", "projectPath": "/repo", "installPath": "/c/a" }
    ],
    "otro@x": [{ "scope": "user", "installPath": "/c/b" }]
  }
}
"#;
    fs::write(&p, json).unwrap();
    remove_installed_plugin(&p, "peek@better", "local", Some(Path::new("/otro-repo"))).unwrap();
    assert_eq!(fs::read_to_string(&p).unwrap(), json, "otro projectPath: no se toca");
    remove_installed_plugin(&p, "peek@better", "user", None).unwrap();
    let v = fs::read_to_string(&p).unwrap();
    assert!(!v.contains(r#""scope": "user", "installPath": "/c/a""#) && v.contains(r#""projectPath": "/repo""#), "{v}");
    remove_installed_plugin(&p, "peek@better", "local", Some(Path::new("/repo"))).unwrap();
    let v = fs::read_to_string(&p).unwrap();
    assert!(!v.contains("peek@better") && v.contains("otro@x"), "{v}");
}
