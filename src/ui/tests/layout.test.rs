use super::*;

#[test]
fn starts_on_all_with_tabs_groups_and_markers() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let a = App::new(f.home.clone(), Some(f.home.join("proj")), builtin());
    let s = screen(&a);
    for want in ["All  1 ", "Claude Code", "OpenCode", "Cursor", "▾ Skills  1 ", "● tdd [G]", "▸ Plugins  0 ", " Space ", "manage"] {
        assert!(s.contains(want), "falta {want:?} en\n{s}");
    }
    assert!(s.contains("manny / ~/proj"), "raíz de proyecto en la barra\n{s}");
    assert_eq!(a.tab, 0);
    assert_eq!(a.selected, 0);
}

#[test]
fn no_project_is_shown() {
    let f = fx();
    assert!(screen(&App::new(f.home.clone(), None, builtin())).contains("manny / no project"));
}

#[test]
fn breadcrumb_and_tab_counters_without_search() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let s = screen(&App::new(f.home.clone(), Some(f.home.join("proj")), builtin()));
    assert!(s.contains("manny / ~/proj"), "{s}");
    // tdd también es visible en OpenCode y Cursor (via .claude).
    for want in ["Claude Code  1 ", "OpenCode  1 ", "Cursor  1 "] {
        assert!(s.contains(want), "{want}\n{s}");
    }
}

#[test]
fn paints_github_canvas_background() {
    let f = fx();
    let b = draw(&app(&f));
    assert_eq!(b[(50, 15)].bg, CANVAS, "celda vacía del cuerpo");
    assert_eq!(b[(119, 29)].bg, CANVAS, "pie");
}

#[test]
fn each_agent_has_its_own_color() {
    let f = fx();
    let a = app(&f);
    let b = draw(&a);
    let agents = a.panels.get()[0];
    let color = |row: u16| b[(agents.x + 2, agents.y + 1 + row)].fg;
    let colors = [color(1), color(2), color(3)];
    assert_ne!(colors[0], colors[1]);
    assert_ne!(colors[1], colors[2]);
    assert_ne!(colors[0], colors[2]);
}

#[test]
fn the_selection_bar_uses_the_agent_color() {
    let f = fx();
    let mut a = app(&f);
    a.tab = 3;
    let b = draw(&a);
    let agents = a.panels.get()[0];
    assert_eq!(b[(agents.x + 1, agents.y + 4)].symbol(), "▌");
    assert_eq!(b[(agents.x + 1, agents.y + 4)].fg, super::theme::WHITE);
}

#[test]
fn active_tab_is_raised_and_others_are_flat() {
    let f = fx();
    let a = app(&f);
    let b = draw(&a);
    let agents = a.panels.get()[0];
    let label = |row: u16| (agents.x + 2, agents.y + 1 + row);
    assert_eq!(b[label(0)].symbol(), "A");
    assert_eq!(b[label(0)].bg, RAISED);
    assert_eq!(b[label(3)].symbol(), "C");
    assert_eq!(b[label(3)].bg, CANVAS);
}

#[test]
fn status_message_takes_the_whole_footer() {
    let f = fx();
    let mut a = app(&f);
    a.say(Tone::Err, "conflict: ~/.claude/skills/tdd already exists (from ~/.claude/.disabled/skills/tdd)".into());
    let s = screen(&a);
    assert!(s.contains("(from ~/.claude/.disabled/skills/tdd)"), "{s}");
}

#[test]
fn footer_keys_fit_the_width() {
    let f = fx();
    let a = app(&f);
    let s = screen(&a);
    let foot = s.lines().last().unwrap();
    assert!(foot.contains(" Del ") && foot.contains("delete") && foot.contains("quit"), "{foot}");
    let b = draw_sized(&a, 60, 20);
    assert_eq!(b[(59, 19)].bg, CANVAS, "a 60 columnas las teclas que no caben se omiten");
}
