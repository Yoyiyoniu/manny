use super::*;

#[test]
fn hovering_a_panel_moves_the_focus() {
    let f = fx();
    let mut a = app(&f);
    draw(&a);
    let [agents, list, detail] = a.panels.get();
    mouse(&mut a, MouseEventKind::Moved, detail.x + 1, detail.y + 1);
    assert_eq!(a.focus, Focus::Detail);
    mouse(&mut a, MouseEventKind::Moved, agents.x + 1, agents.y + 1);
    assert_eq!(a.focus, Focus::Agents);
    mouse(&mut a, MouseEventKind::Moved, list.x + 1, list.y + 1);
    assert_eq!(a.focus, Focus::Kinds);
    mouse(&mut a, MouseEventKind::Moved, list.x + 1, list.bottom() - 2);
    assert_eq!(a.focus, Focus::List);
}

#[test]
fn clicking_a_tab_switches_to_it() {
    let f = fx();
    let mut a = app(&f);
    draw(&a);
    let agents = a.panels.get()[0];
    mouse(&mut a, MouseEventKind::Down(MouseButton::Left), agents.x + 2, agents.y + 4);
    assert_eq!((a.agent(), a.focus), (Some(agent("cursor")), Focus::Agents));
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
fn clicking_a_row_selects_it() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "remotion");
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    draw(&a);
    let Rect { x, y: top, .. } = a.list_area.get();
    mouse(&mut a, MouseEventKind::Down(MouseButton::Left), x + 5, top + 1);
    assert_eq!(a.groups[selected_group(&a)].name, "tdd");
}

#[test]
fn clicking_a_panel_gives_it_the_keyboard() {
    let f = fx();
    let mut a = app(&f);
    draw(&a);
    let [agents, list, detail] = a.panels.get();
    for (panel, focus) in [(detail, Focus::Detail), (agents, Focus::Agents), (list, Focus::List)] {
        mouse(&mut a, MouseEventKind::Down(MouseButton::Left), panel.x + 3, panel.bottom() - 2);
        assert_eq!(a.focus, focus);
    }
}

#[test]
fn dragging_a_border_resizes_the_panels_within_limits() {
    let f = fx();
    let mut a = app(&f);
    draw(&a);
    let edge = a.panels.get()[0].right() - 1;
    let y = a.panels.get()[0].y + 5;

    mouse(&mut a, MouseEventKind::Down(MouseButton::Left), edge, y);
    mouse(&mut a, MouseEventKind::Drag(MouseButton::Left), 36, y);
    mouse(&mut a, MouseEventKind::Up(MouseButton::Left), 36, y);
    draw(&a);
    assert_eq!(a.panels.get()[0].width, 36);

    let edge = a.panels.get()[0].right();
    mouse(&mut a, MouseEventKind::Down(MouseButton::Left), edge, y);
    mouse(&mut a, MouseEventKind::Drag(MouseButton::Left), 119, y);
    assert_eq!(a.split[0], a.split[1] - 10, "la lista nunca baja del mínimo");
    mouse(&mut a, MouseEventKind::Up(MouseButton::Left), 119, y);
    mouse(&mut a, MouseEventKind::Drag(MouseButton::Left), 0, y);
    assert_eq!(a.split[0], a.split[1] - 10, "sin botón pulsado no se arrastra");
}

#[test]
fn pointer_shows_what_can_be_clicked_or_dragged() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    draw(&a);
    let [agents, list, detail] = a.panels.get();
    let list_rows = a.list_area.get();
    let mut pointer_at = |column, row| {
        mouse(&mut a, MouseEventKind::Moved, column, row);
        a.pointer
    };
    assert_eq!(pointer_at(agents.right() - 1, agents.y + 5), "ew-resize");
    assert_eq!(pointer_at(agents.x + 2, agents.y + 2), "pointer", "fila de agente");
    assert_eq!(pointer_at(list.x + 5, list.y + 1), "pointer", "tile de tipo");
    assert_eq!(pointer_at(list_rows.x + 5, list_rows.y), "pointer", "fila de la lista");
    assert_eq!(pointer_at(list.x + 5, list.bottom() - 2), "default", "hueco del panel con el foco");
    assert_eq!(pointer_at(detail.x + 5, detail.y + 3), "pointer", "panel sin foco");
    assert_eq!(pointer_at(5, 0), "default", "cabecera");
}
