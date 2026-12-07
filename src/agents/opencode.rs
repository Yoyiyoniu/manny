use std::path::Path;

use jsonc_parser::JsonValue;

use super::{AgentDef, Location, VIA_AGENTS, VIA_CLAUDE};
use crate::model::{Agent, Item, Kind, Scope, State, Toggle};
use crate::scan::{plugin_item, with_json};

pub const OPENCODE: AgentDef = AgentDef {
    agent: Agent::OpenCode,
    global_base: ".config/opencode",
    project_base: ".opencode",
    locations: &[
        Location::own(Kind::Skill, "skills"),
        Location::own(Kind::Agent, "agents"),
        Location::own(Kind::Command, "commands"),
        Location::own(Kind::Plugin, "plugins"),
        Location::shared(Kind::Skill, "skills", VIA_CLAUDE),
        Location::shared(Kind::Skill, "skills", VIA_AGENTS),
    ],
    plugins: opencode_config_plugins,
};

/// Plugins del arreglo `plugins` de opencode.jsonc (o .json). El último `id`/`-id` decide el estado.
fn opencode_config_plugins(home: &Path, project: Option<&Path>, warnings: &mut Vec<String>) -> Vec<Item> {
    let dirs = [(Scope::Global, home.join(OPENCODE.global_base))].into_iter().chain(project.map(|p| (Scope::Project, p.to_path_buf())));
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
            let toggle = Toggle::OpencodePlugin { config: config.clone(), id: id.clone() };
            let mut item =
                plugin_item(Agent::OpenCode, scope, format!("OpenCode:Plugin:{}#{id}", config.display()), id, config.clone(), st, toggle);
            item.source.push(("config", config.display().to_string()));
            items.push(item);
        }
    }
    items
}
