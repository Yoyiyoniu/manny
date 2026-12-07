use super::*;

#[test]
fn all_tab_lists_every_agent_and_toggles_one_row() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    assert_eq!(a.agent(), None);
    let s = screen(&a);
    for agent in Agent::ALL {
        let tag = format!("· {}", agent.label());
        assert!(s.lines().any(|l| l.contains("● tdd [G]") && l.contains(&tag)), "falta tdd de {agent:?}\n{s}");
    }

    let row = a.rows().iter().position(|r| matches!(r, Row::Item(i) if a.items[*i].agent == Agent::OpenCode)).unwrap();
    a.selected = row;
    press(&mut a, KeyCode::Char(' '));
    let state = |a: &App, agent| a.items.iter().find(|i| i.name == "tdd" && i.agent == agent).map(|i| i.state);
    assert_eq!(state(&a, Agent::OpenCode), Some(State::Disabled), "{}", a.status);
}
