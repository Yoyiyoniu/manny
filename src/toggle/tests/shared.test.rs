use super::*;

#[test]
fn shared_skill_group_moves_real_dir_and_every_link() {
    let f = fx();
    shared(&f);
    let items = scan(&f.home, None, &builtin()).items;
    apply(find(&items, agent("claude"), "find-skills"), &f.home, None, &builtin()).unwrap();
    for base in [".agents", ".claude", ".cursor"] {
        assert!(!f.home.join(base).join("skills/find-skills").exists());
        let parked = f.home.join(base).join(".disabled/skills/find-skills");
        assert!(fs::symlink_metadata(&parked).is_ok(), "{parked:?}");
    }
    assert_eq!(
        fs::read_link(f.home.join(".claude/.disabled/skills/find-skills")).unwrap(),
        Path::new("../../.agents/skills/find-skills"),
        "el texto del symlink no cambia"
    );

    // El grupo estacionado se reconoce como grupo, no como symlink roto.
    let items = scan(&f.home, None, &builtin()).items;
    let c = find(&items, agent("claude"), "find-skills");
    assert_eq!(c.state, State::Disabled);
    assert_eq!(c.description.as_deref(), Some("d find-skills"));

    apply(find(&items, agent("cursor"), "find-skills"), &f.home, None, &builtin()).unwrap();
    for base in [".agents", ".claude", ".cursor"] {
        assert!(f.home.join(base).join("skills/find-skills/SKILL.md").is_file(), "{base}");
    }
}

#[test]
fn link_to_folder_outside_bases_moves_only_links() {
    let f = fx();
    skill(&f.home.join("dev/mis-skills"), "x");
    symlink("../../dev/mis-skills/x", &f.home.join(".claude/skills/x"));
    let items = scan(&f.home, None, &builtin()).items;
    apply(find(&items, agent("claude"), "x"), &f.home, None, &builtin()).unwrap();
    assert!(f.home.join("dev/mis-skills/x/SKILL.md").is_file());
    assert!(fs::symlink_metadata(f.home.join(".claude/.disabled/skills/x")).is_ok());
}
