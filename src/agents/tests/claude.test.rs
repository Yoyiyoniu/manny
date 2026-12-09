use super::*;

#[test]
fn claude_plugins_filtered_by_scope_and_project_path() {
    let f = fx();
    installed(&f, &claude_plugins(&f));
    let items = scan(&f.home, Some(&f.proj), &builtin()).items;
    let v = find(&items, agent("claude"), "vercel@claude-plugins-official");
    assert_eq!((v.kind, v.scope), (Kind::Plugin, Scope::Global));
    assert_eq!(find(&items, agent("claude"), "mine@team").scope, Scope::Project);
    assert!(!items.iter().any(|i| i.name == "peek@better"));
    assert!(v.source.contains(&("marketplace", "claude-plugins-official".into())));
    assert!(v.source.contains(&("version", "1.0.0".into())));
}

#[test]
fn invalid_installed_plugins_warns_with_path() {
    let f = fx();
    installed(&f, "{ nope");
    let s = scan(&f.home, None, &builtin());
    assert!(!s.items.iter().any(|i| i.kind == Kind::Plugin));
    assert!(s.warnings.iter().any(|w| w.contains("installed_plugins.json")), "{:?}", s.warnings);
}

#[test]
fn claude_plugin_state_follows_precedence_and_defaults_off() {
    let f = fx();
    installed(&f, &claude_plugins(&f));
    let key = "vercel@claude-plugins-official";
    let state = |f: &Fx| find(&scan(&f.home, Some(&f.proj), &builtin()).items, agent("claude"), key).state;
    assert_eq!(state(&f), State::Disabled, "sin entrada = apagado");
    write(&f.home.join(".claude/settings.json"), &format!(r#"{{"enabledPlugins": {{"{key}": false}}}}"#));
    assert_eq!(state(&f), State::Disabled);
    write(&f.proj.join(".claude/settings.json"), &format!(r#"{{"enabledPlugins": {{"{key}": true}}}}"#));
    assert_eq!(state(&f), State::Enabled, "proyecto gana a usuario");
    write(&f.proj.join(".claude/settings.local.json"), &format!(r#"{{"enabledPlugins": {{"{key}": false}}}}"#));
    assert_eq!(state(&f), State::Disabled, "local gana a proyecto");
    let only_user = find(&scan(&f.home, None, &builtin()).items, agent("claude"), key).state;
    assert_eq!(only_user, State::Disabled);
}

#[test]
fn plugin_children_are_read_only_and_missing_install_path_is_noted() {
    let f = fx();
    installed(&f, &claude_plugins(&f));
    write(&f.home.join("cache/a/agents/code-simplifier.md"), "---\nname: code-simplifier\n---\n");
    write(&f.home.join(".claude/settings.json"), r#"{"enabledPlugins": {"vercel@claude-plugins-official": true}}"#);
    let items = scan(&f.home, Some(&f.proj), &builtin()).items;
    let v = find(&items, agent("claude"), "vercel@claude-plugins-official");
    assert_eq!(v.children.len(), 1);
    let c = &v.children[0];
    assert_eq!((c.name.as_str(), c.kind, c.state), ("code-simplifier", Kind::Agent, State::Enabled));
    assert_eq!(c.toggle, Toggle::None("part of plugin vercel@claude-plugins-official; toggle the plugin".into()));
    let mine = find(&items, agent("claude"), "mine@team");
    assert!(mine.children.is_empty());
    assert!(mine.notes.contains(&"installPath missing".to_string()));
}
