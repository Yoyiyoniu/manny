use super::*;

#[test]
fn disabled_shared_row_is_dimmed_and_detail_lists_the_via() {
    let f = fx();
    skill(&f.home.join(".agents/.disabled/skills"), "remotion");
    let mut a = app(&f);
    a.tab = 3;
    select(&mut a, "remotion");
    let b = draw(&a);
    let s = screen(&a);
    let y = s.lines().position(|l| l.contains("○ remotion [G]")).expect(&s);
    let x = s.lines().nth(y).unwrap().find("remotion").unwrap();
    let x = s.lines().nth(y).unwrap()[..x].chars().count() as u16;
    assert!(b[(x, y as u16)].modifier.contains(Modifier::DIM));
    press(&mut a, KeyCode::Right);
    assert!(screen(&a).contains("via .agents"), "{}", screen(&a));
}

#[test]
fn plugins_expand_with_indented_children() {
    let f = fx();
    write(&f.home.join(".config/opencode/plugins/ponytail/skills/review/SKILL.md"), "---\nname: review\n---\n");
    let mut a = app(&f);
    a.tab = 2;
    let header = a.rows().iter().position(|r| matches!(r, Row::Header(Kind::Plugin, _))).unwrap();
    a.selected = header;
    press(&mut a, KeyCode::Enter); // expande el grupo Plugins
    select(&mut a, "ponytail");
    press(&mut a, KeyCode::Enter); // expande el plugin
    assert!(a.rows().iter().any(|r| matches!(r, Row::Child(..))));
    assert!(screen(&a).contains("    ● review"), "{}", screen(&a));
}

#[test]
fn tab_cycles_and_focus_moves_to_detail() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    press(&mut a, KeyCode::BackTab);
    assert_eq!(a.tab, a.registry.len());
    press(&mut a, KeyCode::Tab);
    assert_eq!(a.tab, 0);
    select(&mut a, "tdd");
    let sel = a.selected;
    press(&mut a, KeyCode::Right);
    press(&mut a, KeyCode::Down);
    assert_eq!((a.focus, a.detail_sel, a.selected), (Focus::Detail, 1, sel));
    press(&mut a, KeyCode::Left);
    assert_eq!(a.focus, Focus::List);
    press(&mut a, KeyCode::Left);
    assert_eq!(a.focus, Focus::Agents);
    press(&mut a, KeyCode::Down);
    assert_eq!((a.tab, a.focus), (1, Focus::Agents));
    press(&mut a, KeyCode::Right);
    assert_eq!(a.focus, Focus::List);
}

#[test]
fn enter_opens_the_detail() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    select(&mut a, "tdd");
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.focus, Focus::Detail);
}

#[test]
fn c_copies_the_path_from_the_list_and_the_detail() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    select(&mut a, "tdd");
    press(&mut a, KeyCode::Char('c'));
    let path = f.home.join(".claude/skills/tdd").display().to_string();
    assert_eq!(a.clipboard.as_deref(), Some(path.as_str()));
    assert!(screen(&a).contains("Copied to clipboard"), "{}", screen(&a));
    a.clipboard = None;
    press(&mut a, KeyCode::Right);
    press(&mut a, KeyCode::Char('c'));
    assert_eq!(a.clipboard.as_deref(), Some(path.as_str()));
}

#[test]
fn space_does_nothing() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    select(&mut a, "tdd");
    press(&mut a, KeyCode::Char(' '));
    assert_eq!(a.clipboard, None);
    assert_eq!((a.focus, a.mode.clone()), (Focus::List, Mode::Normal));
}
