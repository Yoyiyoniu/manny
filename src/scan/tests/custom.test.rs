use super::*;
use crate::agents::{AgentDef, from_defs, load_from};
use crate::model::Agent;

#[test]
fn custom_agent_definitions_are_scanned_from_their_own_bases() {
    let f = fx();
    skill(&f.home.join(".mine/skills"), "hello");
    let def = AgentDef {
        agent: Agent(0),
        id: "mine".into(),
        label: "Mine".into(),
        color: Some("#123456".into()),
        icon: None,
        global_base: ".mine".into(),
        project_base: ".mine".into(),
        locations: vec![crate::agents::Location { kind: Kind::Skill, sub: "skills".into(), via: None, recursive: false }],
        plugins: None,
        detect: vec![],
        disabled: false,
    };
    let scan = scan(&f.home, None, &from_defs(vec![def]));
    assert!(scan.warnings.is_empty(), "{:?}", scan.warnings);
    assert_eq!(scan.items.len(), 1);
    assert_eq!(scan.items[0].agent, Agent(0));
    assert_eq!(scan.items[0].name, "hello");
}

#[test]
fn builtin_plugin_scanners_follow_overridden_bases() {
    let f = fx();
    let config = f.home.join(".config/manny/agents.json");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(
        &config,
        r#"{"agents":[{"id":"claude","globalBase":".myclaude","projectBase":".myclaude","locations":[],"plugins":"claude"}]}"#,
    )
    .unwrap();
    let plugins = f.home.join(".myclaude/plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    std::fs::write(plugins.join("installed_plugins.json"), r#"{"plugins":{"x@local":[{"scope":"user","installPath":""}]}}"#).unwrap();

    let registry = load_from(Some(&config), None);
    let scan = scan(&f.home, None, &registry);
    assert!(scan.items.iter().any(|i| i.agent == agent("claude") && i.kind == Kind::Plugin && i.name == "x@local"));
}
