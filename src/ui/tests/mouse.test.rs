use super::*;

fn mouse(app: &mut App, kind: MouseEventKind, column: u16, row: u16) {
    app.on_mouse(MouseEvent { kind, column, row, modifiers: KeyModifiers::NONE });
}

#[test]
fn clicking_a_tab_switches_to_it() {
    let f = fx();
    let mut a = app(&f);
    let s = screen(&a);
    let line = s.lines().nth(3).unwrap();
    let col = line[..line.find("Cursor").unwrap()].chars().count() as u16;
    mouse(&mut a, MouseEventKind::Down(MouseButton::Left), col, 3);
    assert_eq!(a.agent(), Some(Agent::Cursor));
}

#[test]
fn going_down_keeps_the_next_five_rows_in_view() {
    let f = fx();
    for n in 0..30 {
        skill(&f.home.join(".claude/skills"), &format!("s{n:02}"));
    }
    let mut a = app(&f);
    a.tab = 1;
    draw(&a);
    let height = a.list_area.get().height as usize;
    let last = a.rows().len() - 1;

    for _ in 0..height {
        press(&mut a, KeyCode::Down);
        draw(&a);
        assert!(a.selected + 5 < a.list_offset.get() + height, "faltan las 5 siguientes bajo la fila {}", a.selected);
    }

    mouse(&mut a, MouseEventKind::ScrollDown, 10, 10);
    assert_eq!(a.selected, height + 5);

    for _ in 0..10 {
        mouse(&mut a, MouseEventKind::ScrollDown, 10, 10);
        draw(&a);
    }
    assert_eq!((a.list_offset.get(), a.selected), (last + 1 - height, last));

    press(&mut a, KeyCode::Up);
    draw(&a);
    assert_eq!(a.list_offset.get(), last + 1 - height, "la vista se queda abajo al subir con flechas");
}

#[test]
fn clicking_a_row_selects_it_and_clicking_a_header_folds_it() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    draw(&a);
    let top = a.list_area.get().y;

    mouse(&mut a, MouseEventKind::Down(MouseButton::Left), 5, top + 1);
    assert_eq!(a.item_at(a.rows().get(a.selected).copied()).map(|i| i.name.as_str()), Some("tdd"));

    mouse(&mut a, MouseEventKind::Down(MouseButton::Left), 5, top);
    assert_eq!(a.selected, 0);
    assert!(!screen(&a).contains("tdd [G]"), "el grupo Skills se pliega\n{}", screen(&a));
}
