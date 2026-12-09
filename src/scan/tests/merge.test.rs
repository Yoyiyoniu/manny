use super::*;

#[test]
fn parked_items_are_disabled_and_sorted_with_the_rest() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "zeta");
    skill(&f.home.join(".claude/.disabled/skills"), "tdd");
    skill(&f.home.join(".claude/skills"), "alpha");
    let items = scan(&f.home, None, &builtin()).items;
    let names: Vec<_> = items.iter().filter(|i| i.agent == agent("claude")).map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["alpha", "tdd", "zeta"]);
    assert_eq!(find(&items, agent("claude"), "tdd").state, State::Disabled);
    assert_eq!(find(&items, agent("claude"), "alpha").state, State::Enabled);
}

#[test]
fn rows_resolving_to_same_real_path_merge_within_a_tab() {
    let f = fx();
    skill(&f.home.join(".agents/skills"), "remotion");
    symlink("../../.agents/skills/remotion", &f.home.join(".cursor/skills/remotion"));
    let items = scan(&f.home, None, &builtin()).items;
    let cursor: Vec<_> = items.iter().filter(|i| i.agent == agent("cursor")).collect();
    assert_eq!(cursor.len(), 1);
    let r = cursor[0];
    assert_eq!(r.path, f.home.join(".cursor/skills/remotion"));
    assert_eq!(r.via, None);
    assert_eq!(r.real, Some(f.home.join(".agents/skills/remotion")));
    assert!(r.paths.contains(&f.home.join(".agents/skills/remotion")));
    assert_eq!(r.paths.len(), 2);
}
