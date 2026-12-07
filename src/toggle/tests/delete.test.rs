use super::*;

#[test]
fn delete_shared_skill_trashes_the_whole_group() {
    let f = fx();
    shared(&f);
    del(&f, Agent::Claude, "find-skills").unwrap();
    for base in [".agents", ".claude", ".cursor"] {
        assert!(fs::symlink_metadata(f.home.join(base).join("skills/find-skills")).is_err(), "{base}");
    }
    #[cfg(unix)]
    assert_eq!(trashed(&f), ["find-skills", "find-skills.2", "find-skills.3"]);
    assert!(!scan(&f.home, None).items.iter().any(|i| i.name == "find-skills"));
}

#[test]
fn delete_parked_items_and_broken_links() {
    let f = fx();
    skill(&f.home.join(".claude/.disabled/skills"), "tdd");
    symlink("/nonexistent/x", &f.home.join(".claude/skills/rota"));
    del(&f, Agent::Claude, "tdd").unwrap();
    del(&f, Agent::Claude, "rota").unwrap();
    assert!(!f.home.join(".claude/.disabled/skills/tdd").exists());
    assert!(fs::symlink_metadata(f.home.join(".claude/skills/rota")).is_err());
    #[cfg(unix)]
    assert_eq!(trashed(&f), ["rota", "tdd"]);
}

#[test]
fn delete_local_plugins_trashes_their_folder() {
    let f = fx();
    write(&f.home.join(".cursor/plugins/local/123/plugin.json"), r#"{"name": "my-local"}"#);
    del(&f, Agent::Cursor, "my-local").unwrap();
    assert!(!f.home.join(".cursor/plugins/local/123").exists());
    #[cfg(unix)]
    assert_eq!(trashed(&f), ["123"]);
}

#[test]
fn delete_claude_plugin_edits_config_and_keeps_install_path() {
    let f = fx();
    claude_user_plugin(&f);
    del(&f, Agent::Claude, "vercel@o").unwrap();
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
    let items = scan(&f.home, None).items;
    let item = find(&items, Agent::Claude, "vercel@o").clone();
    fs::write(f.home.join(".claude/settings.json"), "{ roto").unwrap();
    assert!(delete(&item, &f.home, None, Some(&f.home.join(".local/share/Trash"))).is_err());
    assert_eq!(fs::read_to_string(&installed).unwrap(), before, "installed_plugins.json intacto");
}

#[test]
fn delete_opencode_config_plugin() {
    let f = fx();
    let cfg = f.home.join(".config/opencode/opencode.json");
    write(&cfg, r#"{"plugins": ["otro", "opencode-foo", "-opencode-foo"]}"#);
    del(&f, Agent::OpenCode, "opencode-foo").unwrap();
    assert_eq!(fs::read_to_string(&cfg).unwrap(), r#"{"plugins": ["otro"]}"#);
}

#[cfg(unix)]
#[test]
fn failed_delete_puts_everything_back() {
    use std::os::unix::fs::PermissionsExt;
    let f = fx();
    shared(&f);
    let items = scan(&f.home, None).items;
    let item = find(&items, Agent::Claude, "find-skills").clone();
    // Se mueven en orden .agents, .claude, .cursor: el tercero falla.
    let locked = f.home.join(".cursor/skills");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let bin = crate::trash::default_dir(&f.home).unwrap();
    let r = delete(&item, &f.home, None, Some(&bin));
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(r.is_err());
    for base in [".agents", ".claude", ".cursor"] {
        assert!(f.home.join(base).join("skills/find-skills/SKILL.md").is_file(), "{base} restaurado");
    }
    assert!(trashed(&f).is_empty());
    #[cfg(all(unix, not(target_os = "macos")))]
    assert_eq!(fs::read_dir(bin.join("info")).unwrap().count(), 0, "sin .trashinfo huérfanos");
}
