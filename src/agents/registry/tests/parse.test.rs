use super::*;
use crate::model::Agent;

#[test]
fn builtin_defs_are_complete_and_unique() {
    let registry = builtin();
    assert_eq!(registry.agents.len(), 9);
    let ids: Vec<&str> = registry.agents.iter().map(|d| d.id.as_str()).collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(ids.len(), sorted.len());
    for id in ["claude", "opencode", "cursor", "gemini", "copilot", "windsurf", "cline", "roo", "kiro"] {
        assert!(ids.contains(&id), "{id}");
    }
    assert_eq!(registry.label(Agent::Gemini), "Gemini CLI");
    assert!(registry.color(Agent::Cursor).is_some_and(|c| c == "#ffffff"));
}

#[test]
fn parses_locations_recursive_via_and_plugins() {
    let defs = super::super::parse::agents(
        r#"{"agents":[{"id":"x","globalBase":".x","projectBase":".x","locations":[
            {"kind":"skill","sub":"skills","via":".agents"},
            {"kind":"command","sub":"commands","recursive":true}
        ],"plugins":{"kind":"folder","sub":"plugins","layout":"cache"}}]}"#,
        Path::new("test.json"),
        &mut vec![],
    );
    let def = &defs[0];
    assert_eq!(def.locations.len(), 2);
    assert_eq!(def.locations[0].via.as_deref(), Some(".agents"));
    assert!(def.locations[1].recursive);
    assert!(matches!(def.plugins, Some(crate::agents::PluginSpec::Folder { .. })));
}

#[test]
fn parses_detect_paths() {
    let defs = super::super::parse::agents(
        r#"{"agents":[{"id":"x","globalBase":".x","projectBase":".x","detect":[".x",".config/x"]}]}"#,
        Path::new("test.json"),
        &mut vec![],
    );
    assert_eq!(defs[0].detect, [".x", ".config/x"]);
}

#[test]
fn invalid_json_is_reported_and_ignored() {
    let mut warnings = vec![];
    let defs = super::super::parse::agents("{ roto", Path::new("bad.json"), &mut warnings);
    assert!(defs.is_empty());
    assert_eq!(warnings.len(), 1);
}
