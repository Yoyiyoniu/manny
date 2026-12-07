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
    press(&mut a, KeyCode::Char(' '));
    press(&mut a, KeyCode::Enter);
    let names = |a: &App| {
        a.rows()
            .iter()
            .filter_map(|r| match *r {
                Row::Group(g) => Some(a.groups[g].name.clone()),
                Row::Item(i) => Some(a.items[i].name.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&a), ["a-off", "b-on"]);

    press(&mut a, KeyCode::Char('s'));
    assert_eq!(names(&a), ["b-on", "a-off"], "habilitados primero");
    assert_eq!(a.groups[selected_group(&a)].name, "a-off");
    assert!(screen(&a).contains("sort: state"), "{}", screen(&a));

    press(&mut a, KeyCode::Char('s'));
    press(&mut a, KeyCode::Char('s'));
    assert!(screen(&a).contains("sort: name"));
}
