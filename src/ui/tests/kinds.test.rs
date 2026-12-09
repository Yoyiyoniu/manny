use super::*;

#[test]
fn arrows_walk_the_grid_and_leave_it_at_the_edges() {
    let f = fx();
    let mut a = app(&f);
    a.focus = Focus::Kinds;
    press(&mut a, KeyCode::Up);
    assert_eq!((a.focus, a.kind), (Focus::Kinds, Kind::Skill));
    press(&mut a, KeyCode::Right);
    press(&mut a, KeyCode::Right);
    assert_eq!(a.kind, Kind::Plugin);
    press(&mut a, KeyCode::Down);
    assert_eq!(a.kind, Kind::Command);
    press(&mut a, KeyCode::Left);
    assert_eq!(a.kind, Kind::Agent);
    press(&mut a, KeyCode::Left);
    assert_eq!(a.focus, Focus::Agents);
    press(&mut a, KeyCode::Right);
    press(&mut a, KeyCode::Down);
    assert_eq!((a.focus, a.kind), (Focus::List, Kind::Agent));
    press(&mut a, KeyCode::Up);
    assert_eq!(a.focus, Focus::Kinds);
}

#[test]
fn list_shows_only_the_selected_kind() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    write(&f.home.join(".claude/agents/reviewer.md"), "");
    let mut a = app(&f);
    let s = screen(&a);
    assert!(s.contains("tdd") && !s.contains("reviewer"), "{s}");
    a.kind = Kind::Agent;
    let s = screen(&a);
    assert!(s.contains("reviewer") && !s.contains("tdd"), "{s}");
}

#[test]
fn clicking_a_tile_selects_its_kind() {
    let f = fx();
    let mut a = app(&f);
    draw(&a);
    let tile = a.tiles.get()[3];
    mouse(&mut a, MouseEventKind::Down(MouseButton::Left), tile.x + 2, tile.y + 1);
    assert_eq!((a.focus, a.kind), (Focus::Kinds, Kind::Command));
}

#[test]
fn search_jumps_to_a_kind_with_results() {
    let f = fx();
    write(&f.home.join(".claude/agents/reviewer.md"), "");
    let mut a = app(&f);
    ctrl_f(&mut a);
    typed(&mut a, "review");
    assert_eq!(a.kind, Kind::Agent);
}
