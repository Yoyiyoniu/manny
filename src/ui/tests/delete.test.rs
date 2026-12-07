use super::*;

#[test]
fn delete_asks_then_moves_to_trash() {
    let f = fx();
    write(&f.home.join(".claude/agents/reviewer.md"), "");
    let mut a = app(&f);
    a.collapsed.clear();
    select(&mut a, "reviewer");
    press(&mut a, KeyCode::Delete);
    assert!(matches!(a.mode, Mode::Confirm(_, Action::Delete)));
    let s = screen(&a);
    assert!(s.contains("Delete reviewer?") && s.contains("~/.claude/agents/reviewer.md"), "{s}");
    press(&mut a, KeyCode::Esc);
    assert!(f.home.join(".claude/agents/reviewer.md").exists(), "Esc no borra");
    press(&mut a, KeyCode::Delete);
    press(&mut a, KeyCode::Enter);
    assert!(!f.home.join(".claude/agents/reviewer.md").exists());
    #[cfg(all(unix, not(target_os = "macos")))]
    assert!(f.home.join(".local/share/Trash/files/reviewer.md").exists());
    #[cfg(target_os = "macos")]
    assert!(f.home.join(".Trash/reviewer.md").exists());
    assert!(!a.items.iter().any(|i| i.name == "reviewer"));
    assert!(screen(&a).contains("deleted reviewer"));
}

#[test]
fn plugin_children_cannot_be_deleted() {
    let f = fx();
    write(&f.home.join(".config/opencode/plugins/ponytail/skills/review/SKILL.md"), "---\nname: review\n---\n");
    let mut a = app(&f);
    a.tab = 2;
    a.collapsed.clear();
    select(&mut a, "ponytail");
    press(&mut a, KeyCode::Enter);
    a.selected = a.rows().iter().position(|r| matches!(r, Row::Child(..))).unwrap();
    press(&mut a, KeyCode::Delete);
    assert_eq!(a.mode, Mode::Normal);
    assert_eq!(a.status, "part of plugin ponytail; delete the plugin");
    assert!(f.home.join(".config/opencode/plugins/ponytail/skills/review/SKILL.md").exists());
}

#[test]
fn f5_drops_deleted_items_and_keeps_a_valid_selection() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "a");
    skill(&f.home.join(".claude/skills"), "b");
    let mut a = app(&f);
    select(&mut a, "b");
    std::fs::remove_dir_all(f.home.join(".claude/skills/b")).unwrap();
    press(&mut a, KeyCode::F(5));
    assert!(!screen(&a).contains(" b [G]"));
    assert!(a.selected < a.rows().len());
}
