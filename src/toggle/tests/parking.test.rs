use super::*;

#[test]
fn park_and_unpark_round_trip_in_every_base() {
    let (home, proj) = (Path::new("/h"), Path::new("/h/repo"));
    let registry = builtin();
    let b = bases(home, Some(proj), &registry);
    for def in &registry.agents {
        for (scope, root) in [(crate::model::Scope::Global, home), (crate::model::Scope::Project, proj)] {
            let p = root.join(def.base(scope)).join("skills/x");
            let parked = root.join(def.base(scope)).join(".disabled/skills/x");
            assert_eq!(park(&p, &b), Some(parked.clone()), "{}", def.id);
            assert_eq!(unpark(&parked, &b), Some(p.clone()), "{}", def.id);
            assert_eq!(park(&parked, &b), None, "ya estacionado");
            assert_eq!(unpark(&p, &b), None, "no estacionado");
        }
    }
    assert_eq!(park(Path::new("/otro/x"), &b), None);
}

#[test]
fn simple_items_move_to_parking_and_back() {
    let f = fx();
    write(&f.home.join(".claude/agents/reviewer.md"), "");
    write(&f.proj.join(".opencode/commands/deploy.md"), "");
    let items = scan(&f.home, Some(&f.proj), &builtin()).items;
    apply(find(&items, agent("claude"), "reviewer"), &f.home, Some(&f.proj), &builtin()).unwrap();
    apply(find(&items, agent("opencode"), "deploy"), &f.home, Some(&f.proj), &builtin()).unwrap();
    assert!(f.home.join(".claude/.disabled/agents/reviewer.md").is_file());
    assert!(!f.home.join(".claude/agents/reviewer.md").exists());
    assert!(f.proj.join(".opencode/.disabled/commands/deploy.md").is_file());

    let items = scan(&f.home, Some(&f.proj), &builtin()).items;
    apply(find(&items, agent("claude"), "reviewer"), &f.home, Some(&f.proj), &builtin()).unwrap();
    assert!(f.home.join(".claude/agents/reviewer.md").is_file());
}

#[test]
fn conflict_aborts_without_moving() {
    let f = fx();
    skill(&f.home.join(".claude/.disabled/skills"), "tdd");
    let items = scan(&f.home, None, &builtin()).items;
    let parked = find(&items, agent("claude"), "tdd").clone();
    skill(&f.home.join(".claude/skills"), "tdd");
    let e = apply(&parked, &f.home, None, &builtin()).unwrap_err();
    assert_eq!(e, "conflict: ~/.claude/skills/tdd already exists (from ~/.claude/.disabled/skills/tdd)");
    assert!(f.home.join(".claude/.disabled/skills/tdd/SKILL.md").is_file());
}

#[cfg(unix)]
#[test]
fn failed_move_rolls_back_previous_ones() {
    use std::os::unix::fs::PermissionsExt;
    let f = fx();
    shared(&f);
    let items = scan(&f.home, None, &builtin()).items;
    let item = find(&items, agent("claude"), "find-skills").clone();
    // Se mueve en orden .agents, .claude, .cursor: el tercero falla.
    let locked = f.home.join(".cursor/skills");
    fs::create_dir_all(f.home.join(".cursor/.disabled/skills")).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let r = apply(&item, &f.home, None, &builtin());
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(r.is_err());
    for base in [".agents", ".claude", ".cursor"] {
        assert!(f.home.join(base).join("skills/find-skills/SKILL.md").is_file(), "{base} restaurado");
        assert!(fs::symlink_metadata(f.home.join(base).join(".disabled/skills/find-skills")).is_err());
    }
}
