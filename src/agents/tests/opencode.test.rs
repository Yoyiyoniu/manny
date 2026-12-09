use super::*;

#[test]
fn opencode_config_plugins() {
    let f = fx();
    write(&f.home.join(".config/opencode/opencode.json"), r#"{"plugins": ["ignored-because-jsonc-wins"]}"#);
    write(
        &f.home.join(".config/opencode/opencode.jsonc"),
        "{\n  // comentario\n  \"plugins\": [\"*\", \"team.*\", \"opencode-foo\", \"opencode-bar\", \"-opencode-foo\",],\n}\n",
    );
    write(&f.proj.join(".opencode/opencode.json"), r#"{"plugins": ["proj-plugin"]}"#);
    let items = scan(&f.home, Some(&f.proj), &builtin()).items;
    let oc: Vec<_> = items.iter().filter(|i| i.agent == agent("opencode") && i.kind == Kind::Plugin).collect();
    let names: Vec<_> = oc.iter().map(|i| (i.name.as_str(), i.scope, i.state)).collect();
    assert_eq!(
        names,
        [
            ("opencode-bar", Scope::Global, State::Enabled),
            ("opencode-foo", Scope::Global, State::Disabled),
            ("proj-plugin", Scope::Project, State::Enabled),
        ]
    );
    assert_eq!(oc[0].main_file, None);
    assert!(oc[0].source.iter().any(|(k, v)| *k == "config" && v.ends_with("opencode.jsonc")));
}
