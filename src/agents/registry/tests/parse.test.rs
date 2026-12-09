use super::*;
use crate::fixtures::agent;

#[test]
fn builtin_defs_are_complete_and_unique() {
    let registry = builtin();
    assert_eq!(registry.agents.len(), 3);
    let ids: Vec<&str> = registry.agents.iter().map(|d| d.id.as_str()).collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(ids.len(), sorted.len());
    for id in ["claude", "opencode", "cursor"] {
        assert!(ids.contains(&id), "{id}");
    }
    assert_eq!(registry.label(agent("opencode")), "OpenCode");
    assert!(registry.color(agent("cursor")).is_some_and(|c| c == "#ffffff"));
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

#[test]
fn icon_comes_from_config_or_defaults_to_robot() {
    let defs = super::super::parse::agents(
        &config(r#"{"id":"a","icon":"A","globalBase":".a","projectBase":".a"},{"id":"b","globalBase":".b","projectBase":".b"}"#),
        Path::new("test.json"),
        &mut vec![],
    );
    let registry = from_defs(defs);
    assert_eq!(registry.icon(registry.agents[0].agent), "A");
    assert_eq!(registry.icon(registry.agents[1].agent), "\u{f06a9}");
}
