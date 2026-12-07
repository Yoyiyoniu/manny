use std::path::{Path, PathBuf};

use jsonc_parser::JsonValue;

use super::{AgentDef, Location};
use crate::model::{Agent, Item, Kind, Scope, State, Toggle};
use crate::scan::{children, plugin_item, read_manifest, same_path, str_field, with_json};

pub const CLAUDE: AgentDef = AgentDef {
    agent: Agent::Claude,
    global_base: ".claude",
    project_base: ".claude",
    locations: &[
        Location::own(Kind::Skill, "skills"),
        Location::own(Kind::Agent, "agents"),
        Location::own(Kind::Command, "commands").recursive(),
    ],
    plugins: claude_plugins,
};

/// Settings de Claude Code por scope de instalación de un plugin.
pub fn claude_settings(scope: &str, home: &Path, project: Option<&Path>) -> Option<PathBuf> {
    match scope {
        "user" => Some(home.join(".claude/settings.json")),
        "project" => project.map(|p| p.join(".claude/settings.json")),
        "local" => project.map(|p| p.join(".claude/settings.local.json")),
        _ => None,
    }
}

/// Estado efectivo de un plugin de Claude y el archivo que lo decide (local > project > user).
/// Sin entrada en ningún archivo = apagado.
pub fn claude_plugin_state(home: &Path, project: Option<&Path>, key: &str) -> (bool, Option<PathBuf>) {
    let files = ["local", "project", "user"].into_iter().filter_map(|s| claude_settings(s, home, project));
    for file in files {
        let found = with_json(&file, &mut vec![], |v| match v {
            JsonValue::Object(o) => o.get_object("enabledPlugins").and_then(|ep| ep.get_boolean(key)),
            _ => None,
        });
        if let Some(Some(on)) = found {
            return (on, Some(file));
        }
    }
    (false, None)
}

fn claude_plugins(home: &Path, project: Option<&Path>, warnings: &mut Vec<String>) -> Vec<Item> {
    let file = home.join(".claude/plugins/installed_plugins.json");
    // (clave, scope, projectPath, installPath, version)
    let entries = with_json(&file, warnings, |v| {
        let mut out = vec![];
        let JsonValue::Object(root) = v else { return out };
        let Some(plugins) = root.get_object("plugins") else { return out };
        for (key, list) in plugins.clone().into_iter() {
            let JsonValue::Array(list) = list else { continue };
            for e in list.into_iter() {
                let f = |k| str_field(&e, k);
                out.push((key.to_string(), f("scope").unwrap_or_default(), f("projectPath"), f("installPath"), f("version")));
            }
        }
        out
    })
    .unwrap_or_default();
    let mut items = vec![];
    for (key, scope_str, project_path, install, version) in entries {
        let scope = match (scope_str.as_str(), project) {
            ("user", _) => Scope::Global,
            ("project" | "local", Some(p)) if project_path.as_deref().is_some_and(|pp| same_path(Path::new(pp), p)) => Scope::Project,
            _ => continue,
        };
        let Some(settings) = claude_settings(&scope_str, home, project) else { continue };
        let (on, _) = claude_plugin_state(home, project, &key);
        let install = PathBuf::from(install.unwrap_or_default());
        let state = if on { State::Enabled } else { State::Disabled };
        let toggle = Toggle::ClaudePlugin { settings, key: key.clone(), scope: scope_str.clone() };
        let mut item =
            plugin_item(Agent::Claude, scope, format!("Claude:Plugin:{key}:{scope_str}"), key.clone(), install.clone(), state, toggle);
        item.version = version.clone();
        let marketplace = key.split_once('@').map(|(_, m)| m.to_string()).unwrap_or_default();
        item.source.push(("marketplace", marketplace));
        if let Some(v) = version {
            item.source.push(("version", v));
        }
        item.source.push(("installPath", install.display().to_string()));
        if install.is_dir() {
            read_manifest(&mut item, &install, warnings);
            item.name = key;
            item.children = children(&install, &item, warnings);
        } else {
            item.notes.push("installPath missing".into());
        }
        items.push(item);
    }
    items
}
