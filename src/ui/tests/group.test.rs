use super::*;

#[test]
fn exact_name_groups_across_agents_and_keeps_case_apart() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "accessibility");
    skill(&f.home.join(".cursor/skills"), "accessibility");
    skill(&f.home.join(".cursor/skills"), "Accessibility");
    let a = app(&f);
    let count = |name: &str| a.groups.iter().filter(|g| g.name == name).count();
    assert_eq!(count("accessibility"), 1);
    assert_eq!(count("Accessibility"), 1);
    let g = a.groups.iter().find(|g| g.name == "accessibility").unwrap();
    assert!(g.members.len() > 1);
}

#[test]
fn group_row_shows_badges_and_location_count() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let s = screen(&app(&f));
    assert!(s.contains("● tdd [G]  ×3"), "{s}");
}

#[test]
fn mixed_group_is_marked_half() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "dup");
    skill(&f.home.join(".agents/skills"), "dup");
    let mut a = app(&f);
    select_member(&mut a, "dup", Agent::Claude);
    press(&mut a, KeyCode::Right);
    press(&mut a, KeyCode::Char(' '));
    assert!(screen(&a).contains("◐ dup [G]"), "{}", screen(&a));
}

#[test]
fn detail_selection_bar_matches_the_agent_color() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    select(&mut a, "tdd");
    press(&mut a, KeyCode::Right);
    let bar = |a: &App| {
        let b = draw(a);
        let detail = a.panels.get()[2];
        let at = (detail.x..detail.right())
            .flat_map(|x| (detail.y..detail.bottom()).map(move |y| (x, y)))
            .find(|&(x, y)| b[(x, y)].symbol() == "▌")
            .unwrap();
        b[(at.0, at.1)].fg
    };
    let claude = bar(&a);
    assert_eq!(claude, crate::ui::theme::agent_color(Agent::Claude));
    press(&mut a, KeyCode::Down);
    let opencode = bar(&a);
    assert_eq!(opencode, crate::ui::theme::agent_color(Agent::OpenCode));
    assert_ne!(claude, opencode);
}

#[test]
fn detail_lists_agents_without_the_skill_as_not_installed() {
    let f = fx();
    skill(&f.home.join(".cursor/skills"), "cursor-only");
    let mut a = app(&f);
    select(&mut a, "cursor-only");
    press(&mut a, KeyCode::Right);
    let s = screen(&a);
    assert!(s.contains("– Claude Code  not installed") && s.contains("– OpenCode  not installed"), "{s}");
}

#[test]
fn toggling_one_location_leaves_the_other_copy() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "dup");
    skill(&f.home.join(".agents/skills"), "dup");
    let mut a = app(&f);
    select_member(&mut a, "dup", Agent::Claude);
    press(&mut a, KeyCode::Right);
    press(&mut a, KeyCode::Char(' '));
    assert!(!f.home.join(".claude/skills/dup").exists());
    assert!(f.home.join(".agents/skills/dup").exists());
}

#[test]
fn agent_tab_lists_only_that_agents_locations() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    a.tab = 3;
    select(&mut a, "tdd");
    let members = a.members(&a.groups[selected_group(&a)]);
    assert_eq!(members.len(), 1);
    assert!(members.iter().all(|&m| a.items[m].agent == Agent::Cursor));
}
