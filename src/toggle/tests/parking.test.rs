use super::*;

#[test]
fn park_and_unpark_round_trip_in_all_ten_bases() {
    let (home, proj) = (Path::new("/h"), Path::new("/h/repo"));
    let b = bases(home, Some(proj));
    assert_eq!(b.len(), 10);
    for base in [".claude", ".config/opencode", ".cursor", ".agents", ".codex"] {
        let p = home.join(base).join("skills/x");
        let parked = home.join(base).join(".disabled/skills/x");
        assert_eq!(park(&p, &b), Some(parked.clone()));
        assert_eq!(unpark(&parked, &b), Some(p.clone()));
        assert_eq!(park(&parked, &b), None, "ya estacionado");
        assert_eq!(unpark(&p, &b), None, "no estacionado");
    }
    for base in [".claude", ".opencode", ".cursor", ".agents", ".codex"] {
        let p = proj.join(base).join("commands/deploy.md");
        let parked = proj.join(base).join(".disabled/commands/deploy.md");
        assert_eq!(park(&p, &b), Some(parked.clone()));
        assert_eq!(unpark(&parked, &b), Some(p));
    }
    assert_eq!(park(Path::new("/otro/x"), &b), None);
}

#[test]
fn simple_items_move_to_parking_and_back() {
    let f = fx();
    write(&f.home.join(".claude/agents/reviewer.md"), "");
    write(&f.proj.join(".opencode/commands/deploy.md"), "");
    let items = scan(&f.home, Some(&f.proj)).items;
    apply(find(&items, Agent::Claude, "reviewer"), &f.home, Some(&f.proj)).unwrap();
    apply(find(&items, Agent::OpenCode, "deploy"), &f.home, Some(&f.proj)).unwrap();
    assert!(f.home.join(".claude/.disabled/agents/reviewer.md").is_file());
    assert!(!f.home.join(".claude/agents/reviewer.md").exists());
    assert!(f.proj.join(".opencode/.disabled/commands/deploy.md").is_file());

    let items = scan(&f.home, Some(&f.proj)).items;
    apply(find(&items, Agent::Claude, "reviewer"), &f.home, Some(&f.proj)).unwrap();
    assert!(f.home.join(".claude/agents/reviewer.md").is_file());
}

#[test]
fn conflict_aborts_without_moving() {
    let f = fx();
    skill(&f.home.join(".claude/.disabled/skills"), "tdd");
    let items = scan(&f.home, None).items;
    let parked = find(&items, Agent::Claude, "tdd").clone();
    skill(&f.home.join(".claude/skills"), "tdd");
    let e = apply(&parked, &f.home, None).unwrap_err();
    assert_eq!(e, "conflict: ~/.claude/skills/tdd already exists (from ~/.claude/.disabled/skills/tdd)");
    assert!(f.home.join(".claude/.disabled/skills/tdd/SKILL.md").is_file());
}

#[cfg(unix)]
#[test]
fn failed_move_rolls_back_previous_ones() {
    use std::os::unix::fs::PermissionsExt;
    let f = fx();
    shared(&f);
    let items = scan(&f.home, None).items;
    let item = find(&items, Agent::Claude, "find-skills").clone();
    // Se mueve en orden .agents, .claude, .cursor: el tercero falla.
    let locked = f.home.join(".cursor/skills");
    fs::create_dir_all(f.home.join(".cursor/.disabled/skills")).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    let r = apply(&item, &f.home, None);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(r.is_err());
    for base in [".agents", ".claude", ".cursor"] {
        assert!(f.home.join(base).join("skills/find-skills/SKILL.md").is_file(), "{base} restaurado");
        assert!(fs::symlink_metadata(f.home.join(base).join(".disabled/skills/find-skills")).is_err());
    }
}
