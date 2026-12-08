use super::*;

#[test]
fn file_viewer_has_header_and_line_numbers() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    select(&mut a, "tdd");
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
    a.collapsed.clear();
    select(&mut a, "opencode-foo");
    let s = screen(&a);
    assert!(s.contains("~/.config/opencode/opencode.jsonc"), "{s}");
    assert!(!s.contains("{\"plugins\""), "sin contenido de archivo\n{s}");
}

#[test]
fn plugin_header_summary_counts_only_plugins() {
    let f = fx();
    skill(&f.home.join(".claude/skills"), "tdd");
    let mut a = app(&f);
    a.selected = a.rows().iter().position(|r| matches!(r, Row::Header(Kind::Plugin, _))).unwrap();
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
