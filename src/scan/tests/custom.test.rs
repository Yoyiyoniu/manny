use super::*;
use crate::agents::{AgentDef, from_defs};
use crate::model::Agent;

#[test]
fn custom_agent_definitions_are_scanned_from_their_own_bases() {
    let f = fx();
    skill(&f.home.join(".mine/skills"), "hello");
    let def = AgentDef {
        agent: Agent::Custom(0),
        id: "mine".into(),
        label: "Mine".into(),
        color: "#123456".into(),
        global_base: ".mine".into(),
        project_base: ".mine".into(),
        locations: vec![crate::agents::Location { kind: Kind::Skill, sub: "skills".into(), via: None, recursive: false }],
        plugins: None,
        disabled: false,
    };
    let scan = scan_with(&f.home, None, &from_defs(vec![def]));
    assert!(scan.warnings.is_empty(), "{:?}", scan.warnings);
    assert_eq!(scan.items.len(), 1);
    assert_eq!(scan.items[0].agent, Agent::Custom(0));
    assert_eq!(scan.items[0].name, "hello");
}
