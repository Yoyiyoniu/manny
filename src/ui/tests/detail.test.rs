use super::*;

#[test]
fn file_viewer_has_header_and_line_numbers() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    select(&mut a, "tdd");
    press(&mut a, KeyCode::Char('r'));
    let s = screen_sized(&a, 140, 60);
    for want in ["SKILL.md · 5 lines", "1  ---", "5  # tdd"] {
        assert!(s.contains(want), "{want}\n{s}");
    }
}

#[test]
fn detail_shows_metadata_source_and_paths() {
    let f = fx();
    skill(&f.home.join(".agents/skills"), "remotion");
    symlink("../../.agents/skills/remotion", &f.home.join(".claude/skills/remotion"));
    write(
        &f.home.join(".agents/.skill-lock.json"),
        r#"{"skills": {"remotion": {"source": "remotion-dev/skills", "sourceUrl": "https://x.dev/r.git"}}}"#,
    );
    let mut a = app(&f);
    select(&mut a, "remotion");
    let s = screen_sized(&a, 140, 60);
    for want in ["remotion", "d remotion", "~/.claude/skills/remotion", "~/.agents/skills/remotion", "remotion-dev/skills"] {
        assert!(s.contains(want), "falta {want:?}\n{s}");
    }
}

#[test]
fn detail_of_config_plugin_shows_config_path_without_content() {
    let f = fx();
    write(&f.home.join(".config/opencode/opencode.jsonc"), "{\"plugins\": [\"opencode-foo\"]}");
    let mut a = app(&f);
    a.tab = 2;
    select(&mut a, "opencode-foo");
    let s = screen(&a);
    assert!(s.contains("~/.config/opencode/opencode.jsonc"), "{s}");
    assert!(!s.contains("{\"plugins\""), "sin contenido de archivo\n{s}");
}

#[test]
fn plugin_tile_summary_counts_only_plugins() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    a.kind = Kind::Plugin;
    a.focus = Focus::Kinds;
    let s = screen(&a);
    assert!(s.contains("● 0 enabled"), "{s}");
}

#[test]
fn detail_is_split_in_titled_sections() {
    let f = fx();
    skill(&f.home.join(".agents/skills"), "remotion");
    symlink("../../.agents/skills/remotion", &f.home.join(".claude/skills/remotion"));
    write(&f.home.join(".agents/.skill-lock.json"), r#"{"skills": {"remotion": {"source": "remotion-dev/skills"}}}"#);
    let mut a = app(&f);
    select(&mut a, "remotion");
    let s = screen_sized(&a, 140, 60);
    let at = |h: &str| s.find(&format!("{h} ──")).unwrap_or_else(|| panic!("falta sección {h}\n{s}"));
    assert!(at("Details") < at("Agents") && at("Agents") < at("Source") && at("Source") < at("File"));
    assert!(!s.contains("Notes ──"), "sección vacía oculta");
}

#[test]
fn markdown_is_rendered_and_r_shows_the_raw_file() {
    let f = fx();
    write(&f.home.join(".claude/skills/fmt/SKILL.md"), "---\nname: fmt\ndescription: d\n---\n# Title here\n\nsome **bold words** end\n");
    let mut a = app(&f);
    select(&mut a, "fmt");
    let s = screen_sized(&a, 140, 60);
    assert!(s.contains("Title here") && s.contains("some bold words end"), "{s}");
    assert!(!s.contains("# Title here") && !s.contains("**bold") && !s.contains("5  #"), "{s}");
    press(&mut a, KeyCode::Char('r'));
    let s = screen_sized(&a, 140, 60);
    assert!(s.contains("5  # Title here") && s.contains("**bold words**"), "{s}");
}

#[test]
fn typescript_fences_are_highlighted() {
    let f = fx();
    write(&f.home.join(".claude/skills/ts/SKILL.md"), "# ts\n\n```typescript\nconst client = new Client();\n```\n");
    let mut a = app(&f);
    select(&mut a, "ts");
    let b = draw_sized(&a, 140, 60);
    let s = screen_sized(&a, 140, 60);
    let (y, l) = s.lines().enumerate().find(|(_, l)| l.contains("const client")).unwrap();
    let x = l[..l.find("const client").unwrap()].chars().count() as u16;
    assert_ne!(b[(x, y as u16)].fg, crate::ui::theme::FG, "{s}");
}

#[test]
fn code_blocks_are_boxed_with_their_language_and_a_background() {
    let f = fx();
    write(&f.home.join(".claude/skills/py/SKILL.md"), "# py\n\n```python\nimport sys\n```\n");
    let mut a = app(&f);
    select(&mut a, "py");
    let b = draw_sized(&a, 140, 60);
    let s = screen_sized(&a, 140, 60);
    assert!(s.contains("╭─ python ") && !s.contains("```"), "{s}");
    let (y, l) = s.lines().enumerate().find(|(_, l)| l.contains("import sys")).unwrap();
    let x = l[..l.find("import sys").unwrap()].chars().count() as u16;
    assert_eq!(b[(x, y as u16)].bg, crate::ui::theme::OVERLAY, "{s}");
    assert!(s.lines().nth(y + 1).unwrap().contains("╰─"), "{s}");
}

#[test]
fn code_rows_use_the_whole_card_width() {
    let f = fx();
    let file = f.home.join(".claude/skills/sh/SKILL.md");
    write(&file, "# sh\n\n```\nzq1\n```\n");
    let mut a = app(&f);
    select(&mut a, "sh");
    let s = screen_sized(&a, 140, 60);
    let lines: Vec<&str> = s.lines().collect();
    let row = lines.iter().position(|l| l.contains("zq1")).unwrap();
    let edge: Vec<char> = lines[row - 1].chars().collect();
    let start = edge.iter().rposition(|&c| c == '╭').unwrap();
    let card = edge[start..].iter().position(|&c| c == '╮').unwrap() + 1;
    let long = "y".repeat(card - 2);
    write(&file, &format!("# sh\n\n```\n{long}\n```\n"));
    a.reload();
    let s = screen_sized(&a, 140, 60);
    assert!(s.contains(&long), "{s}");
}

#[test]
fn code_without_language_is_highlighted_as_shell_without_a_label() {
    let f = fx();
    write(&f.home.join(".claude/skills/sh/SKILL.md"), "# sh\n\n```\npython3 audit.py ./metadata   # audits name\n```\n\ntail text\n");
    let mut a = app(&f);
    select(&mut a, "sh");
    let b = draw_sized(&a, 140, 60);
    let s = screen_sized(&a, 140, 60);
    let (y, l) = s.lines().enumerate().find(|(_, l)| l.contains("# audits name")).unwrap();
    let x = l[..l.find("# audits name").unwrap()].chars().count() as u16;
    assert_ne!(b[(x, y as u16)].fg, crate::ui::theme::FG, "{s}");
    assert!(!s.contains("bash") && s.contains("tail text"), "{s}");
}

#[test]
fn code_inside_a_quote_does_not_leak_the_fence_marker() {
    let f = fx();
    write(&f.home.join(".claude/skills/q/SKILL.md"), "# q\n\n> ```python\n> import sys\n> ```\n");
    let mut a = app(&f);
    select(&mut a, "q");
    let s = screen_sized(&a, 140, 60);
    assert!(s.contains("import sys") && !s.contains('\u{E000}'), "{s}");
}

#[test]
fn code_card_bottom_edge_has_the_card_background() {
    let f = fx();
    write(&f.home.join(".claude/skills/py/SKILL.md"), "# py\n\n```python\nimport sys\n```\n");
    let mut a = app(&f);
    select(&mut a, "py");
    let b = draw_sized(&a, 140, 60);
    let s = screen_sized(&a, 140, 60);
    let lines: Vec<&str> = s.lines().collect();
    let row = lines.iter().position(|l| l.contains("import sys")).unwrap() + 1;
    let x = lines[row].chars().collect::<Vec<_>>().iter().rposition(|&c| c == '╰').unwrap() as u16;
    assert_eq!(b[(x, row as u16)].bg, crate::ui::theme::OVERLAY, "{s}");
}

#[test]
fn inline_triple_backticks_do_not_open_a_fence() {
    let f = fx();
    write(&f.home.join(".claude/skills/il/SKILL.md"), "# il\n\n```js``` is fun\n\n```\necho hi\n```\n\nafter the block\n");
    let mut a = app(&f);
    select(&mut a, "il");
    let s = screen_sized(&a, 140, 60);
    let lines: Vec<&str> = s.lines().collect();
    let after = lines.iter().position(|l| l.contains("after the block")).unwrap();
    assert!(lines[after - 2].contains('╰'), "{s}");
}
