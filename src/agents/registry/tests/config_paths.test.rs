use super::*;

#[test]
fn jsonc_wins_over_json_and_missing_returns_none() {
    let t = tempfile::tempdir().unwrap();
    assert_eq!(paths::find_config(t.path()), None);
    std::fs::write(t.path().join("agents.json"), "{}").unwrap();
    assert!(paths::find_config(t.path()).unwrap().ends_with("agents.json"));
    std::fs::write(t.path().join("agents.jsonc"), "{}").unwrap();
    assert!(paths::find_config(t.path()).unwrap().ends_with("agents.jsonc"));
}
