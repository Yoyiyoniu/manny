use super::*;
use crate::model::Agent;

#[test]
fn load_merges_global_over_builtin_and_project_over_global() {
    let f = crate::fixtures::fx();
    let global = f.home.join(".config/manny/agents.json");
    std::fs::create_dir_all(global.parent().unwrap()).unwrap();
    std::fs::write(
        &global,
        config(r#"{"id":"gemini","label":"Gemini Global","globalBase":".g2","projectBase":".g2","locations":[]},{"id":"mine","globalBase":".mine","projectBase":".mine","locations":[]}"#),
    )
    .unwrap();
    let project = f.proj.join(".manny/agents.json");
    std::fs::create_dir_all(project.parent().unwrap()).unwrap();
    std::fs::write(&project, config(r#"{"id":"mine","label":"Mine Project","globalBase":".mine","projectBase":".mine","locations":[]}"#))
        .unwrap();

    let registry = super::super::load_from(Some(&global), Some(&project));
    let gemini = registry.agents.iter().find(|d| d.id == "gemini").unwrap();
    assert_eq!(gemini.label, "Gemini Global");
    assert_eq!(gemini.global_base, ".g2");
    let mine = registry.agents.iter().find(|d| d.id == "mine").unwrap();
    assert_eq!(mine.label, "Mine Project");
    assert_eq!(mine.agent, Agent::Custom(0));
    assert_eq!(registry.len(), 10);
}

#[test]
fn disabled_entry_removes_a_builtin() {
    let registry = super::super::merge::apply(
        vec![one("claude"), {
            let mut d = one("claude");
            d.disabled = true;
            d
        }],
        vec![],
    );
    assert!(!registry.agents.iter().any(|d| d.id == "claude"));
}

#[test]
fn custom_agents_get_sequential_indices() {
    let registry = super::super::merge::apply(vec![one("a"), one("b")], vec![]);
    assert_eq!(registry.agents[0].agent, Agent::Custom(0));
    assert_eq!(registry.agents[1].agent, Agent::Custom(1));
    assert_eq!(registry.position(Agent::Custom(1)), Some(1));
}
