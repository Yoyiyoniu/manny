use super::*;

#[test]
fn delete_shared_skill_trashes_the_whole_group() {
    let f = fx();
    shared(&f);
    del(&f, agent("claude"), "find-skills").unwrap();
    for base in [".agents", ".claude", ".cursor"] {
        assert!(fs::symlink_metadata(f.home.join(base).join("skills/find-skills")).is_err(), "{base}");
    }
    #[cfg(unix)]
    assert_eq!(trashed(&f), ["find-skills", "find-skills.2", "find-skills.3"]);
    assert!(!scan(&f.home, None, &builtin()).items.iter().any(|i| i.name == "find-skills"));
}

#[test]
fn delete_parked_items_and_broken_links() {
    let f = fx();
    skill(&f.home.join(".claude/.disabled/skills"), "tdd");
    symlink("/nonexistent/x", &f.home.join(".claude/skills/rota"));
    del(&f, agent("claude"), "tdd").unwrap();
    del(&f, agent("claude"), "rota").unwrap();
    assert!(!f.home.join(".claude/.disabled/skills/tdd").exists());
    assert!(fs::symlink_metadata(f.home.join(".claude/skills/rota")).is_err());
    #[cfg(unix)]
    assert_eq!(trashed(&f), ["rota", "tdd"]);
}

#[test]
fn delete_local_plugins_trashes_their_folder() {
    let f = fx();
    write(&f.home.join(".cursor/plugins/local/123/plugin.json"), r#"{"name": "my-local"}"#);
    del(&f, agent("cursor"), "my-local").unwrap();
    assert!(!f.home.join(".cursor/plugins/local/123").exists());
    #[cfg(unix)]
    assert_eq!(trashed(&f), ["123"]);
}

#[test]
fn delete_claude_plugin_edits_config_and_keeps_install_path() {
    let f = fx();
    claude_user_plugin(&f);
    del(&f, agent("claude"), "vercel@o").unwrap();
    assert!(!fs::read_to_string(f.home.join(".claude/plugins/installed_plugins.json")).unwrap().contains("vercel@o"));
    assert!(!fs::read_to_string(f.home.join(".claude/settings.json")).unwrap().contains("vercel@o"));
    assert!(f.home.join("cache/a").is_dir(), "installPath no se toca");
    #[cfg(unix)]
    assert!(trashed(&f).is_empty());
}

#[test]
fn delete_claude_plugin_with_broken_settings_changes_nothing() {
    let f = fx();
    claude_user_plugin(&f);
    let installed = f.home.join(".claude/plugins/installed_plugins.json");
    let before = fs::read_to_string(&installed).unwrap();
    let items = scan(&f.home, None, &builtin()).items;
    let item = find(&items, agent("claude"), "vercel@o").clone();
    fs::write(f.home.join(".claude/settings.json"), "{ roto").unwrap();
    assert!(delete(&item, &f.home, None, Some(&f.home.join(".local/share/Trash")), &builtin()).is_err());
    assert_eq!(fs::read_to_string(&installed).unwrap(), before, "installed_plugins.json intacto");
}

#[test]
fn delete_opencode_config_plugin() {
    let f = fx();
    let cfg = f.home.join(".config/opencode/opencode.json");
    write(&cfg, r#"{"plugins": ["otro", "opencode-foo", "-opencode-foo"]}"#);
    del(&f, agent("opencode"), "opencode-foo").unwrap();
    assert_eq!(fs::read_to_string(&cfg).unwrap(), r#"{"plugins": ["otro"]}"#);
}

#[cfg(unix)]
#[test]
fn failed_delete_puts_everything_back() {
    use std::os::unix::fs::PermissionsExt;
    let f = fx();
    shared(&f);
    let items = scan(&f.home, None, &builtin()).items;
    let item = find(&items, agent("claude"), "find-skills").clone();
    // Se mueven en orden .agents, .claude, .cursor: el tercero falla.
    let locked = f.home.join(".cursor/skills");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let bin = crate::trash::default_dir(&f.home).unwrap();
    let r = delete(&item, &f.home, None, Some(&bin), &builtin());
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(r.is_err());
    for base in [".agents", ".claude", ".cursor"] {
        assert!(f.home.join(base).join("skills/find-skills/SKILL.md").is_file(), "{base} restaurado");
    }
    assert!(trashed(&f).is_empty());
    #[cfg(all(unix, not(target_os = "macos")))]
    assert_eq!(fs::read_dir(bin.join("info")).unwrap().count(), 0, "sin .trashinfo huérfanos");
}

#[test]
fn delete_claude_plugin_follows_an_overridden_global_base() {
    let f = fx();
    let config = f.home.join(".config/manny/agents.json");
    write(&config, r#"{"agents":[{"id":"claude","globalBase":".myclaude","projectBase":".myclaude","locations":[],"plugins":"claude"}]}"#);
    let installed = f.home.join(".myclaude/plugins/installed_plugins.json");
    write(&installed, r#"{"plugins": {"x@o": [{"scope": "user", "installPath": ""}]}}"#);
    write(&f.home.join(".myclaude/settings.json"), r#"{"enabledPlugins": {"x@o": true}}"#);
    let registry = crate::agents::load_from(Some(&config), None);
    let items = scan(&f.home, None, &registry).items;
    let item = find(&items, agent("claude"), "x@o").clone();
    delete(&item, &f.home, None, None, &registry).unwrap();
    assert!(!fs::read_to_string(&installed).unwrap().contains("x@o"));
}
