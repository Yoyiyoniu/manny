use super::*;

#[test]
fn space_opens_the_agents_panel_and_toggles_the_selected_location() {
    let f = fx();
    write(&f.home.join(".claude/agents/reviewer.md"), "");
    let mut a = app(&f);
    a.collapsed.clear();
    select(&mut a, "reviewer");
    press(&mut a, KeyCode::Char(' '));
    assert_eq!((a.focus, a.mode.clone()), (Focus::Detail, Mode::Normal));
    press(&mut a, KeyCode::Char(' '));
    assert!(matches!(a.mode, Mode::Confirm(_, Action::Toggle)));
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Normal);
    assert!(f.home.join(".claude/.disabled/agents/reviewer.md").is_file());
    let m = a.members(&a.groups[selected_group(&a)])[0];
    assert_eq!((a.items[m].name.as_str(), a.items[m].state), ("reviewer", State::Disabled));
}

#[test]
fn shared_skill_asks_for_confirmation() {
    let f = fx();
    skill(&f.home.join(".agents/skills"), "find-skills");
    symlink("../../.agents/skills/find-skills", &f.home.join(".claude/skills/find-skills"));
    symlink("../../.agents/skills/find-skills", &f.home.join(".cursor/skills/find-skills"));
    let mut a = app(&f);
    select(&mut a, "find-skills");
    press(&mut a, KeyCode::Char(' '));
    press(&mut a, KeyCode::Char(' '));
    assert!(matches!(a.mode, Mode::Confirm(_, Action::Toggle)));
    let s = screen(&a);
    for p in ["~/.agents/skills/find-skills", "~/.claude/skills/find-skills", "~/.cursor/skills/find-skills"] {
        assert!(s.contains(p), "{p}\n{s}");
    }
    assert!(s.contains("affects"), "agentes afectados\n{s}");
    assert!(f.home.join(".claude/skills/find-skills").exists(), "nada se mueve antes de confirmar");
    press(&mut a, KeyCode::Esc);
    assert_eq!(a.mode, Mode::Normal);
    assert!(f.home.join(".claude/skills/find-skills").exists());
    press(&mut a, KeyCode::Char(' '));
    press(&mut a, KeyCode::Enter);
    assert!(!f.home.join(".claude/skills/find-skills").exists());
}

#[test]
fn all_toggles_every_location_of_the_group() {
    let f = fx();
    skill(&f.home.join(".agents/skills"), "find-skills");
    symlink("../../.agents/skills/find-skills", &f.home.join(".claude/skills/find-skills"));
    let mut a = app(&f);
    select(&mut a, "find-skills");
    press(&mut a, KeyCode::Char(' '));
    press(&mut a, KeyCode::Char('a'));
    assert!(matches!(a.mode, Mode::Confirm(_, Action::Toggle)));
    assert!(screen(&a).contains("~/.agents/skills/find-skills"), "{}", screen(&a));
    press(&mut a, KeyCode::Enter);
    assert!(!f.home.join(".agents/skills/find-skills").exists());
    assert!(!f.home.join(".claude/skills/find-skills").exists());
}

#[test]
fn cursor_cache_plugin_confirmation_repeats_the_note() {
    let f = fx();
    std::fs::create_dir_all(f.home.join(".cursor/plugins/cache/cursor-public/figma/abc")).unwrap();
    let mut a = app(&f);
    a.tab = 3;
    a.collapsed.clear();
    select(&mut a, "figma");
    press(&mut a, KeyCode::Char(' '));
    assert!(screen(&a).contains("Cursor may re-download"), "{}", screen(&a));
}
