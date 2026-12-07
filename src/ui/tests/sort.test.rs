use super::*;

#[test]
fn s_cycles_the_sort_and_keeps_the_selection() {
    let f = fx();
    for name in ["b-on", "a-off"] {
        skill(&f.home.join(".claude/skills"), name);
    }
    let mut a = app(&f);
    a.tab = 1;
    select(&mut a, "a-off");
    press(&mut a, KeyCode::Char(' '));
    let names = |a: &App| a.rows().iter().filter_map(|r| a.item_at(Some(*r)).map(|i| i.name.clone())).collect::<Vec<_>>();
    assert_eq!(names(&a), ["a-off", "b-on"]);

    press(&mut a, KeyCode::Char('s'));
    assert_eq!(names(&a), ["b-on", "a-off"], "habilitados primero");
    assert_eq!(a.item_at(a.rows().get(a.selected).copied()).map(|i| i.name.as_str()), Some("a-off"));
    assert!(screen(&a).contains("sort: state"), "{}", screen(&a));

    press(&mut a, KeyCode::Char('s'));
    press(&mut a, KeyCode::Char('s'));
    assert!(screen(&a).contains("sort: name"));
}
