use super::*;

#[test]
fn seed_writes_the_starter_agents_once() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("manny");
    seed_config(&dir).unwrap();
    let file = dir.join("agents.jsonc");
    let registry = load_from(Some(&file), None);
    assert!(registry.warnings.is_empty(), "{:?}", registry.warnings);
    for id in ["gemini", "copilot", "windsurf", "cline", "roo", "kiro"] {
        assert!(registry.agents.iter().any(|d| d.id == id), "{id}");
    }
    std::fs::write(&file, "{ \"agents\": [] }").unwrap();
    seed_config(&dir).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ \"agents\": [] }");
}

#[test]
fn seed_keeps_an_existing_agents_json() {
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("agents.json"), "{}").unwrap();
    seed_config(t.path()).unwrap();
    assert!(!t.path().join("agents.jsonc").exists());
}
