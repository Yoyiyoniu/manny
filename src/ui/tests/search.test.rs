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
    // aws-cdk se ve en las tres pestañas (via .claude) y aws-iam en Cursor.
    let s = screen(&a);
    assert!(s.contains("aws▏") && s.contains("4 results"), "{s}");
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
