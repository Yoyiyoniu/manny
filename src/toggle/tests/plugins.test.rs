use super::*;

#[test]
fn claude_plugin_toggle_writes_its_scope_settings() {
    let f = fx();
    claude_user_plugin(&f);
    let items = scan(&f.home, Some(&f.proj)).items;
    assert_eq!(apply(find(&items, Agent::Claude, "vercel@o"), &f.home, Some(&f.proj)), Ok(None));
    assert!(fs::read_to_string(f.home.join(".claude/settings.json")).unwrap().contains("\"vercel@o\": false"));
}

#[test]
fn claude_plugin_still_enabled_by_higher_precedence_file() {
    let f = fx();
    claude_user_plugin(&f);
    write(&f.proj.join(".claude/settings.json"), r#"{"enabledPlugins": {"vercel@o": true}}"#);
    let items = scan(&f.home, Some(&f.proj)).items;
    let msg = apply(find(&items, Agent::Claude, "vercel@o"), &f.home, Some(&f.proj)).unwrap();
    assert_eq!(msg, Some(format!("still enabled by {}", tilde(&f.proj.join(".claude/settings.json"), &f.home))));
}

#[test]
fn opencode_config_plugin_toggle() {
    let f = fx();
    let cfg = f.home.join(".config/opencode/opencode.json");
    write(&cfg, r#"{"plugins": ["opencode-foo"]}"#);
    let items = scan(&f.home, None).items;
    apply(find(&items, Agent::OpenCode, "opencode-foo"), &f.home, None).unwrap();
    assert_eq!(fs::read_to_string(&cfg).unwrap(), r#"{"plugins": ["opencode-foo", "-opencode-foo"]}"#);
    let items = scan(&f.home, None).items;
    apply(find(&items, Agent::OpenCode, "opencode-foo"), &f.home, None).unwrap();
    assert_eq!(fs::read_to_string(&cfg).unwrap(), r#"{"plugins": ["opencode-foo"]}"#);
}

#[test]
fn plugin_children_cannot_be_toggled() {
    let f = fx();
    claude_user_plugin(&f);
    write(&f.home.join("cache/a/skills/frontend-design/SKILL.md"), "");
    let items = scan(&f.home, None).items;
    let child = &find(&items, Agent::Claude, "vercel@o").children[0];
    let e = apply(child, &f.home, None).unwrap_err();
    assert_eq!(e, "part of plugin vercel@o; toggle the plugin");
    assert!(f.home.join("cache/a/skills/frontend-design/SKILL.md").is_file());
}
