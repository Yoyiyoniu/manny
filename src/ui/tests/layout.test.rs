use super::*;

#[test]
fn starts_on_all_with_tabs_groups_and_markers() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let a = app(&f);
    let s = screen(&a);
    for want in
        ["All  3 ", "Claude Code", "OpenCode", "Cursor", "▾ Skills  3 ", "● tdd [G] · Claude Code", "▸ Plugins  0 ", " Space ", "toggle"]
    {
        assert!(s.contains(want), "falta {want:?} en\n{s}");
    }
    assert!(s.contains(&f.proj.display().to_string()), "raíz de proyecto en la barra\n{s}");
    assert_eq!(a.tab, 0);
    assert_eq!(a.selected, 0);
}

#[test]
fn no_project_is_shown() {
    let f = fx();
    assert!(screen(&App::new(f.home.clone(), None)).contains("manny / no project"));
}

#[test]
fn breadcrumb_and_tab_counters_without_search() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let s = screen(&app(&f));
    assert!(s.contains(&format!("manny / {}", f.proj.display())), "{s}");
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
    assert_eq!(b[(99, 29)].bg, CANVAS, "pie");
}

#[test]
fn active_tab_is_raised_and_others_are_flat() {
    let f = fx();
    let b = draw(&app(&f));
    let s = screen(&app(&f));
    let row = s.lines().position(|l| l.contains("Claude Code") && l.contains("Cursor")).unwrap();
    let line = s.lines().nth(row).unwrap();
    let col = |name: &str| line[..line.find(name).unwrap()].chars().count() as u16;
    assert_eq!(b[(col("All"), row as u16)].bg, RAISED);
    assert!(b[(col("All"), row as u16)].modifier.contains(Modifier::BOLD));
    assert_eq!(b[(col("Claude Code"), row as u16)].bg, CANVAS);
    assert_eq!(b[(col("Cursor"), row as u16)].bg, CANVAS);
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
