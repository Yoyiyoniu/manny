use super::*;

#[test]
fn all_tab_groups_by_name_and_toggles_one_agent() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    assert_eq!(a.agent(), None);
    let s = screen(&a);
    assert!(s.lines().any(|l| l.contains("● tdd [G]")), "falta el grupo tdd\n{s}");

    select(&mut a, "tdd");
    press(&mut a, KeyCode::Char(' '));
    let members = a.members(&a.groups[selected_group(&a)]);
    a.detail_sel = members.iter().position(|&m| a.items[m].agent == agent("opencode")).unwrap();
    press(&mut a, KeyCode::Char(' '));
    press(&mut a, KeyCode::Enter);
    let state = |a: &App, agent| a.items.iter().find(|i| i.name == "tdd" && i.agent == agent).map(|i| i.state);
    assert_eq!(state(&a, agent("opencode")), Some(State::Disabled), "{}", a.status);
    assert_eq!(state(&a, agent("claude")), Some(State::Disabled), "el path compartido se apaga para todos");
}
