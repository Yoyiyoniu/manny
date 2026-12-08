use std::path::Path;

use jsonc_parser::JsonValue;

use super::AgentDef;
use crate::model::{Agent, Item, Scope, State, Toggle};
use crate::scan::{plugin_item, with_json};

pub(crate) fn opencode_plugins(home: &Path, project: Option<&Path>, warnings: &mut Vec<String>, def: &AgentDef) -> Vec<Item> {
    let dirs =
        [(Scope::Global, home.join(&def.global_base))].into_iter().chain(project.map(|p| (Scope::Project, p.join(&def.project_base))));
    let mut items = vec![];
    for (scope, dir) in dirs {
        let config = ["opencode.jsonc", "opencode.json"].iter().map(|f| dir.join(f)).find(|p| p.is_file());
        let Some(config) = config else { continue };
        let entries = with_json(&config, warnings, |v| match v {
            JsonValue::Object(o) => o
                .get_array("plugins")
                .map(|a| a.iter().filter_map(|e| if let JsonValue::String(s) = e { Some(s.to_string()) } else { None }).collect())
                .unwrap_or_default(),
            _ => vec![],
        })
        .unwrap_or_default();
        let mut state: Vec<(String, bool)> = vec![];
        // Los comodines (`*`, `team.*`) no nombran un plugin concreto: no se listan ni se alternan.
        for e in entries.iter().filter(|e| !e.ends_with('*')) {
            let (id, on) = match e.strip_prefix('-') {
                Some(id) => (id, false),
                None => (e.as_str(), true),
            };
            match state.iter_mut().find(|(i, _)| i == id) {
                Some(slot) => slot.1 = on,
                None if on => state.push((id.to_string(), true)),
                None => {}
            }
        }
        for (id, on) in state {
            let st = if on { State::Enabled } else { State::Disabled };
            let toggle = Toggle::ConfigPlugin { config: config.clone(), key: "plugins".into(), id: id.clone() };
            let mut item =
                plugin_item(Agent::OpenCode, scope, format!("OpenCode:Plugin:{}#{id}", config.display()), id, config.clone(), st, toggle);
            item.source.push(("config", config.display().to_string()));
            items.push(item);
        }
    }
    items
}
