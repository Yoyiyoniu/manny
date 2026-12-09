use super::*;

#[test]
fn every_location_row_is_scanned_with_agent_kind_scope_and_via() {
    let [claude, opencode, cursor] = ["claude", "opencode", "cursor"].map(agent);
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

    let got = rows(&scan(&f.home, Some(&f.proj), &builtin()).items);
    let mut want: Vec<Row> = vec![];
    for (scope, tag) in [(Global, "g"), (Project, "p")] {
        let n = |s: &str| format!("{s}-{tag}");
        want.extend([
            (claude, Skill, scope, None, n("cl")),
            (claude, Ag, scope, None, "x".into()),
            (claude, Command, scope, None, n("clc")),
            (opencode, Skill, scope, None, n("oc")),
            (opencode, Ag, scope, None, "x".into()),
            (opencode, Command, scope, None, n("occ")),
            (opencode, Plugin, scope, None, n("ocp")),
            (opencode, Skill, scope, Some("via .claude".into()), n("cl")),
            (opencode, Skill, scope, Some("via .agents".into()), n("ag")),
            (cursor, Skill, scope, None, n("cu")),
            (cursor, Ag, scope, None, "x".into()),
            (cursor, Command, scope, None, n("cuc")),
            (cursor, Skill, scope, Some("via .agents".into()), n("ag")),
            (cursor, Skill, scope, Some("via .claude".into()), n("cl")),
            (cursor, Skill, scope, Some("via .codex".into()), n("cx")),
            (cursor, Ag, scope, Some("via .claude".into()), "x".into()),
        ]);
    }
    want.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    assert_eq!(got, want);
}
