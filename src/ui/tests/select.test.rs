use super::*;

#[test]
fn base64_pads_like_the_standard() {
    assert_eq!([base64(b"Man"), base64(b"Ma"), base64(b"M"), base64(b"")], ["TWFu", "TWE=", "TQ==", ""]);
    assert_eq!(base64("ñ".as_bytes()), "w7E=");
}

#[test]
fn dragging_over_text_highlights_and_copies_it_on_release() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    a.tab = 1;
    select(&mut a, "tdd");
    draw(&a);
    let detail = a.panels.get()[2];
    let (x, y) = (detail.x + 2, detail.y + 1);

    mouse(&mut a, MouseEventKind::Down(MouseButton::Left), x, y);
    mouse(&mut a, MouseEventKind::Drag(MouseButton::Left), detail.right() + 20, y);
    let b = draw(&a);
    assert!(b[(x, y)].modifier.contains(Modifier::REVERSED), "se resalta mientras se arrastra");
    mouse(&mut a, MouseEventKind::Up(MouseButton::Left), detail.right() + 20, y);

    assert_eq!(a.clipboard.as_deref(), Some("tdd"), "se copia sin salirse del panel");
    let s = screen(&a);
    assert!(s.contains("✓ Copied to clipboard"), "toast de copiado\n{s}");
    assert!(s.contains("“tdd”  3 characters"), "vista previa y tamaño\n{s}");

    if let Some((_, shown)) = a.toast.as_mut() {
        *shown -= TOAST_TIME;
    }
    assert!(!screen(&a).contains("Copied"), "el toast desaparece al pasar su tiempo");

    mouse(&mut a, MouseEventKind::Down(MouseButton::Left), x, y);
    mouse(&mut a, MouseEventKind::Up(MouseButton::Left), x, y);
    assert_eq!(a.selection, None, "un clic sin arrastrar no selecciona");
}

#[test]
fn toast_previews_long_or_multiline_text_in_one_line() {
    let f = fx();
    let mut a = app(&f);
    a.toast = Some(("first line of a long copied paragraph\nsecond".into(), Instant::now()));
    let s = screen(&a);
    assert!(s.contains("“first line of a long copied …”  2 lines · 44 characters"), "{s}");

    a.toast = Some(("x".into(), Instant::now()));
    assert!(screen(&a).contains("“x”  1 character "), "singular");
}

#[test]
fn toast_timer_shrinks_as_time_passes() {
    let f = fx();
    let mut a = app(&f);
    let timer = |a: &App| screen(a).matches('━').count();
    a.toast = Some(("tdd".into(), std::time::Instant::now()));
    let full = timer(&a);
    if let Some((_, shown)) = a.toast.as_mut() {
        *shown -= TOAST_TIME / 2;
    }
    let half = timer(&a);
    assert!(full > 0 && half < full && half >= full / 2 - 1, "full {full}, half {half}");
}
