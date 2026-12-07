use super::*;

#[test]
fn search_filters_every_tab_and_esc_clears() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "aws-cdk");
    skill(&f.home.join(".claude/skills"), "remotion");
    skill(&f.home.join(".cursor/skills"), "aws-iam");
    let mut a = app(&f);
    ctrl_f(&mut a);
    typed(&mut a, "AWS");
    let s = screen(&a);
    // OpenCode y Cursor también ven ~/.claude/skills (via .claude).
    for want in ["Claude Code  1 ", "OpenCode  1 ", "Cursor  2 "] {
        assert!(s.contains(want), "{want}\n{s}");
    }
    assert!(!s.contains("remotion"));
    press(&mut a, KeyCode::Enter);
    assert_eq!(a.mode, Mode::Normal);
    assert_eq!(a.filter, "AWS", "Enter conserva el filtro");
    press(&mut a, KeyCode::Esc);
    assert!(screen(&a).contains("remotion"));
}

#[test]
fn search_folds_case_beyond_ascii() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "AÑEJO");
    let mut a = app(&f);
    a.filter = "añE".into();
    let item = a.items.iter().find(|i| i.name == "AÑEJO").unwrap();
    assert!(a.matches(item));
}

#[test]
fn slash_no_longer_opens_search() {
    let f = fx();
    let mut a = app(&f);
    press(&mut a, KeyCode::Char('/'));
    assert_eq!(a.mode, Mode::Normal);
}

#[test]
fn search_bar_shows_hint_then_query_and_results() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "aws-cdk");
    skill(&f.home.join(".cursor/skills"), "aws-iam");
    let mut a = app(&f);
    let s = screen(&a);
    assert!(s.contains("Search all agents") && s.contains("Ctrl+F"), "{s}");
    ctrl_f(&mut a);
    typed(&mut a, "aws");
    // aws-cdk se ve en las tres pestañas (via .claude) y aws-iam en Cursor: dos grupos.
    let s = screen(&a);
    assert!(s.contains("aws▏") && s.contains("2 results"), "{s}");
}

#[test]
fn q_while_searching_is_text_not_quit() {
    let f = fx();
    let mut a = app(&f);
    ctrl_f(&mut a);
    typed(&mut a, "q");
    assert!(!a.quit);
    press(&mut a, KeyCode::Esc);
    press(&mut a, KeyCode::Char('q'));
    assert!(a.quit);
}

#[test]
fn clicking_the_x_clears_the_search() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    assert!(!screen(&a).contains('✕'), "sin filtro no hay X");
    ctrl_f(&mut a);
    typed(&mut a, "td");
    let s = screen(&a);
    let (row, line) = s.lines().enumerate().find(|(_, l)| l.contains('✕')).unwrap();
    let column = line[..line.find('✕').unwrap()].chars().count() as u16;

    mouse(&mut a, MouseEventKind::Down(MouseButton::Left), column, row as u16);
    assert_eq!((a.filter.as_str(), &a.mode), ("", &Mode::Normal));
    assert!(!screen(&a).contains('✕'));
}

#[test]
fn pasting_goes_into_the_search_as_one_line() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    a.on_paste("q\ttd ");
    assert_eq!((a.filter.as_str(), &a.mode, a.quit), ("q td", &Mode::Search, false), "pegar fuera de la búsqueda la abre");

    a.on_paste("\nmore");
    assert_eq!(a.filter, "q tdmore");

    a.on_paste("\x1b[31m!\x07");
    assert_eq!(a.filter, "q tdmore[31m!", "sin caracteres de control que lleguen a la terminal");
}

#[test]
fn ctrl_v_asks_to_paste_except_in_a_confirmation() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    let ctrl_v = |a: &mut App| a.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::CONTROL));
    ctrl_v(&mut a);
    assert!(a.paste_requested);
    assert!(a.filter.is_empty(), "la v no se escribe");

    a.paste_requested = false;
    a.mode = Mode::Confirm(a.items[0].id.clone(), Action::Delete);
    ctrl_v(&mut a);
    assert!(!a.paste_requested);
}
