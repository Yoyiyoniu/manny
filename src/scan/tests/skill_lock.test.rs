use super::*;

#[test]
fn skill_lock_source_is_attached() {
    let f = fx();
    skill(&f.home.join(".agents/skills"), "remotion");
    symlink("../../.agents/skills/remotion", &f.home.join(".claude/skills/remotion"));
    write(
        &f.home.join(".agents/.skill-lock.json"),
        r#"{"skills": {"remotion": {"source": "remotion-dev/skills", "sourceUrl": "https://github.com/remotion-dev/skills.git"}}}"#,
    );
    let items = scan(&f.home, None, &builtin()).items;
    let r = find(&items, agent("claude"), "remotion");
    assert!(r.source.contains(&("source", "remotion-dev/skills".into())));
    assert!(r.source.contains(&("sourceUrl", "https://github.com/remotion-dev/skills.git".into())));
}
