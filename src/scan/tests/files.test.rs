use super::*;

#[test]
fn skills_need_skill_md_and_commands_use_relative_names() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    fs::create_dir_all(f.home.join(".claude/skills/vacia")).unwrap();
    write(&f.proj.join(".claude/commands/frontend/component.md"), "");
    write(&f.home.join(".claude/agents/reviewer.md"), "no frontmatter");
    let items = scan(&f.home, Some(&f.proj), &builtin()).items;
    assert_eq!(find(&items, agent("claude"), "tdd").scope, Scope::Global);
    let c = find(&items, agent("claude"), "frontend/component");
    assert_eq!((c.kind, c.scope), (Kind::Command, Scope::Project));
    assert_eq!(find(&items, agent("claude"), "reviewer").kind, Kind::Agent);
    assert!(!items.iter().any(|i| i.name == "vacia"));
}

#[test]
fn command_name_strips_only_one_md_extension() {
    let f = fx();
    write(&f.home.join(".claude/commands/notes.md.md"), "");
    find(&scan(&f.home, None, &builtin()).items, agent("claude"), "notes.md");
}

#[test]
fn frontmatter_folded_description_and_invalid_yaml() {
    let f = fx();
    write(
        &f.home.join(".claude/skills/fold/SKILL.md"),
        "---\nname: fold\ndescription: >\n  linea uno\n  linea dos\nversion: 1.2\n---\nbody\n",
    );
    write(&f.home.join(".claude/agents/bad.md"), "---\nname: [unclosed\n---\n");
    let items = scan(&f.home, None, &builtin()).items;
    let s = find(&items, agent("claude"), "fold");
    assert_eq!(s.description.as_deref(), Some("linea uno linea dos"));
    assert_eq!(s.version.as_deref(), Some("1.2"));
    let b = find(&items, agent("claude"), "bad");
    assert_eq!(b.description, None);
    assert!(b.notes.contains(&"invalid frontmatter".to_string()));
}

#[test]
fn missing_dirs_are_silent_and_broken_links_are_listed() {
    let f = fx();
    symlink("/nonexistent/x", &f.home.join(".claude/skills/x"));
    let s = scan(&f.home, Some(&f.proj), &builtin());
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
    let x = find(&s.items, agent("claude"), "x");
    assert_eq!(x.state, State::Broken);
    assert_eq!(x.toggle, crate::model::Toggle::None("broken link".into()));
}

#[cfg(unix)]
#[test]
fn unreadable_dir_warns_and_keeps_scanning() {
    use std::os::unix::fs::PermissionsExt;
    let f = fx();
    skill(&f.home.join(".claude/skills"), "ok");
    let locked = f.home.join(".cursor/skills");
    fs::create_dir_all(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let s = scan(&f.home, None, &builtin());
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(s.warnings.iter().any(|w| w.contains(".cursor/skills")), "{:?}", s.warnings);
    find(&s.items, agent("claude"), "ok");
}
