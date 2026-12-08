use super::*;

#[test]
fn every_location_row_is_scanned_with_agent_kind_scope_and_via() {
    use Agent::*;
    use Kind::{Agent as Ag, Command, Plugin, Skill};
    use Scope::*;
    let f = fx();
    let md = |p: &Path| write(p, "---\nname: x\n---\n");
    for (root, tag, oc) in [(&f.home, "g", ".config/opencode"), (&f.proj, "p", ".opencode")] {
        skill(&root.join(".claude/skills"), &format!("cl-{tag}"));
        md(&root.join(format!(".claude/agents/cla-{tag}.md")));
        write(&root.join(format!(".claude/commands/clc-{tag}.md")), "");
        skill(&root.join(oc).join("skills"), &format!("oc-{tag}"));
        md(&root.join(oc).join(format!("agents/oca-{tag}.md")));
        write(&root.join(oc).join(format!("commands/occ-{tag}.md")), "");
        fs::create_dir_all(root.join(oc).join(format!("plugins/ocp-{tag}"))).unwrap();
        skill(&root.join(".cursor/skills"), &format!("cu-{tag}"));
        md(&root.join(format!(".cursor/agents/cua-{tag}.md")));
        write(&root.join(format!(".cursor/commands/cuc-{tag}.md")), "");
        skill(&root.join(".agents/skills"), &format!("ag-{tag}"));
        skill(&root.join(".codex/skills"), &format!("cx-{tag}"));
    }
    // Carpetas V1 en singular: se ignoran.
    skill(&f.home.join(".config/opencode/skill"), "srs-ieee");

    let got = rows(&scan(&f.home, Some(&f.proj)).items);
    let mut want: Vec<Row> = vec![];
    for (scope, tag) in [(Global, "g"), (Project, "p")] {
        let n = |s: &str| format!("{s}-{tag}");
        want.extend([
            (Claude, Skill, scope, None, n("cl")),
            (Claude, Ag, scope, None, "x".into()),
            (Claude, Command, scope, None, n("clc")),
            (OpenCode, Skill, scope, None, n("oc")),
            (OpenCode, Ag, scope, None, "x".into()),
            (OpenCode, Command, scope, None, n("occ")),
            (OpenCode, Plugin, scope, None, n("ocp")),
            (OpenCode, Skill, scope, Some("via .claude".into()), n("cl")),
            (OpenCode, Skill, scope, Some("via .agents".into()), n("ag")),
            (Cursor, Skill, scope, None, n("cu")),
            (Cursor, Ag, scope, None, "x".into()),
            (Cursor, Command, scope, None, n("cuc")),
            (Cursor, Skill, scope, Some("via .agents".into()), n("ag")),
            (Cursor, Skill, scope, Some("via .claude".into()), n("cl")),
            (Cursor, Skill, scope, Some("via .codex".into()), n("cx")),
            (Cursor, Ag, scope, Some("via .claude".into()), "x".into()),
            (Gemini, Skill, scope, Some("via .agents".into()), n("ag")),
            (Copilot, Skill, scope, Some("via .agents".into()), n("ag")),
            (Copilot, Skill, scope, Some("via .claude".into()), n("cl")),
            (Windsurf, Skill, scope, Some("via .agents".into()), n("ag")),
            (Cline, Skill, scope, Some("via .agents".into()), n("ag")),
            (Cline, Skill, scope, Some("via .claude".into()), n("cl")),
            (Roo, Skill, scope, Some("via .agents".into()), n("ag")),
            (Kiro, Skill, scope, Some("via .agents".into()), n("ag")),
        ]);
    }
    want.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    assert_eq!(got, want);
}
