use super::*;

#[test]
fn exact_name_groups_across_agents_and_keeps_case_apart() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "accessibility");
    skill(&f.home.join(".cursor/skills"), "accessibility");
    skill(&f.home.join(".cursor/skills"), "Accessibility");
    if std::fs::read_dir(f.home.join(".cursor/skills")).unwrap().count() < 2 {
        return;
    }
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
    let a = app(&f);
    let n = a.groups.iter().find(|g| g.name == "tdd").unwrap().members.len();
    let s = screen(&a);
    assert!(s.contains(&format!("● tdd [G]  ×{n}")), "{s}");
}

#[test]
fn mixed_group_is_marked_half() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "dup");
    skill(&f.home.join(".agents/skills"), "dup");
    let mut a = app(&f);
    select_member(&mut a, "dup", agent("claude"));
    press(&mut a, KeyCode::Right);
    press(&mut a, KeyCode::Char('t'));
    press(&mut a, KeyCode::Enter);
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
    assert_eq!(claude, crate::ui::theme::agent_color(&builtin(), agent("claude")));
    press(&mut a, KeyCode::Down);
    let opencode = bar(&a);
    assert_eq!(opencode, crate::ui::theme::agent_color(&builtin(), agent("opencode")));
    assert_ne!(claude, opencode);
}

#[test]
fn enabled_dot_uses_the_agent_color() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    select(&mut a, "tdd");
    press(&mut a, KeyCode::Right);
    let s = screen(&a);
    let detail = a.panels.get()[2];
    let (x, y) = s
        .lines()
        .enumerate()
        .find_map(|(y, l)| {
            let col = l[..l.find("Claude Code")?].chars().count() as u16;
            (col >= detail.x).then_some((col, y as u16))
        })
        .unwrap();
    let b = draw(&a);
    assert_eq!(b[(x - 4, y)].symbol(), "●");
    assert_eq!(b[(x - 4, y)].fg, crate::ui::theme::agent_color(&builtin(), agent("claude")));
}

#[test]
fn detail_lists_enabled_locations_first() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "dup");
    skill(&f.home.join(".agents/skills"), "dup");
    let mut a = app(&f);
    select(&mut a, "dup");
    let Row::Group(g) = a.rows()[a.selected] else { panic!() };
    let members = a.members(&a.groups[g]);
    a.detail_sel = members.iter().position(|&m| a.items[m].agent == agent("claude")).unwrap();
    press(&mut a, KeyCode::Right);
    press(&mut a, KeyCode::Char('t'));
    press(&mut a, KeyCode::Enter);
    let Row::Group(g) = a.rows()[a.selected] else { panic!() };
    let ranks: Vec<u8> = a
        .members(&a.groups[g])
        .iter()
        .map(|&m| match a.items[m].state {
            State::Enabled => 0,
            State::Disabled => 1,
            State::Broken => 2,
        })
        .collect();
    assert!(ranks.windows(2).all(|w| w[0] <= w[1]), "{ranks:?}");
    assert_eq!((ranks[0], ranks[ranks.len() - 1]), (0, 1));
}

#[test]
fn affected_lists_the_agents_sharing_the_path() {
    let f = fx();
    skill(&f.home.join(".agents/skills"), "find-skills");
    symlink("../../.agents/skills/find-skills", &f.home.join(".claude/skills/find-skills"));
    symlink("../../.agents/skills/find-skills", &f.home.join(".cursor/skills/find-skills"));
    let mut a = app(&f);
    select(&mut a, "find-skills");
    let Row::Group(g) = a.rows()[a.selected] else { panic!() };
    let item = a.items[a.members(&a.groups[g])[0]].clone();
    let affected: Vec<Agent> = a.affected(&item).iter().map(|i| i.agent).collect();
    for agent in a.registry.agents.iter().map(|d| d.agent) {
        assert!(affected.contains(&agent), "falta {agent:?}");
    }
}

#[test]
fn detail_lists_agents_without_the_skill_as_not_installed() {
    let f = fx();
    skill(&f.home.join(".cursor/skills"), "cursor-only");
    let mut a = app(&f);
    select(&mut a, "cursor-only");
    press(&mut a, KeyCode::Right);
    let s = screen(&a);
    assert!(s.contains("– 󰛄 Claude Code  not installed") && s.contains("– 󰅩 OpenCode  not installed"), "{s}");
}

#[test]
fn toggling_one_location_leaves_the_other_copy() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "dup");
    skill(&f.home.join(".agents/skills"), "dup");
    let mut a = app(&f);
    select_member(&mut a, "dup", agent("claude"));
    press(&mut a, KeyCode::Right);
    press(&mut a, KeyCode::Char('t'));
    press(&mut a, KeyCode::Enter);
    assert!(!f.home.join(".claude/skills/dup").exists());
    assert!(f.home.join(".agents/skills/dup").exists());
}

#[test]
fn c_copies_the_path_of_the_selected_location() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "dup");
    skill(&f.home.join(".agents/skills"), "dup");
    let mut a = app(&f);
    select_member(&mut a, "dup", agent("claude"));
    press(&mut a, KeyCode::Right);
    press(&mut a, KeyCode::Char('c'));
    let path = f.home.join(".claude/skills/dup").display().to_string();
    assert_eq!(a.clipboard.as_deref(), Some(path.as_str()));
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
    assert!(members.iter().all(|&m| a.items[m].agent == agent("cursor")));
}

fn long_skill(f: &Fx, name: &str) {
    let body: String = (0..80).map(|n| format!("line {n}\n")).collect();
    write(
        &f.home.join(format!(".claude/skills/{name}/SKILL.md")),
        &format!("---\nname: {name}\ndescription: d\n---\n{body}end of skill\n"),
    );
}

#[test]
fn down_past_the_last_agent_scrolls_the_group_detail() {
    let f = fx();
    long_skill(&f, "tdd");
    let mut a = app(&f);
    select(&mut a, "tdd");
    press(&mut a, KeyCode::Right);
    draw(&a);
    let last = a.members(&a.groups[selected_group(&a)]).len() - 1;
    for _ in 0..last + 3 {
        press(&mut a, KeyCode::Down);
    }
    assert_eq!((a.detail_sel, a.detail_scroll), (last, 3));
    for _ in 0..3 {
        press(&mut a, KeyCode::Up);
    }
    assert_eq!((a.detail_sel, a.detail_scroll), (last, 0));
    press(&mut a, KeyCode::Up);
    assert_eq!(a.detail_sel, last.saturating_sub(1));
}

#[test]
fn group_detail_scroll_stops_at_the_end_of_the_content() {
    let f = fx();
    long_skill(&f, "tdd");
    let mut a = app(&f);
    select(&mut a, "tdd");
    press(&mut a, KeyCode::Right);
    draw(&a);
    for _ in 0..50 {
        press(&mut a, KeyCode::PageDown);
    }
    assert!(screen(&a).contains("end of skill"), "{}", screen(&a));
    let bottom = a.detail_scroll;
    press(&mut a, KeyCode::Up);
    assert_eq!(a.detail_scroll, bottom - 1);
}
