use std::path::Path;

use jsonc_parser::{JsonValue, ParseOptions, parse_to_value};

use super::super::{AgentDef, FolderLayout, Location, PluginSpec};
use crate::model::{Agent, Kind};

fn agent_for(id: &str) -> Agent {
    match id {
        "claude" => Agent::Claude,
        "opencode" => Agent::OpenCode,
        "cursor" => Agent::Cursor,
        "gemini" => Agent::Gemini,
        "copilot" => Agent::Copilot,
        "windsurf" => Agent::Windsurf,
        "cline" => Agent::Cline,
        "roo" => Agent::Roo,
        "kiro" => Agent::Kiro,
        _ => Agent::Custom(0),
    }
}

fn kind(s: &str) -> Option<Kind> {
    match s {
        "skill" => Some(Kind::Skill),
        "plugin" => Some(Kind::Plugin),
        "agent" => Some(Kind::Agent),
        "command" => Some(Kind::Command),
        _ => None,
    }
}

fn field(v: &JsonValue, key: &str) -> Option<String> {
    match v {
        JsonValue::Object(o) => o.get_string(key).map(|s| s.to_string()),
        _ => None,
    }
}

fn boolean(v: &JsonValue, key: &str) -> bool {
    matches!(v, JsonValue::Object(o) if o.get_boolean(key) == Some(true))
}

fn strings(v: &JsonValue, key: &str) -> Vec<String> {
    let JsonValue::Object(o) = v else { return vec![] };
    let Some(JsonValue::Array(a)) = o.get(key) else { return vec![] };
    a.iter()
        .filter_map(|e| match e {
            JsonValue::String(s) => Some(s.to_string()),
            _ => None,
        })
        .collect()
}

fn locations(v: &JsonValue, path: &Path, warnings: &mut Vec<String>) -> Vec<Location> {
    let JsonValue::Object(o) = v else { return vec![] };
    let Some(JsonValue::Array(entries)) = o.get("locations") else { return vec![] };
    let mut out = vec![];
    for e in entries.iter() {
        let Some(k) = field(e, "kind").and_then(|s| kind(&s)) else {
            warnings.push(format!("{}: unknown location kind", path.display()));
            continue;
        };
        let Some(sub) = field(e, "sub") else {
            warnings.push(format!("{}: location without sub", path.display()));
            continue;
        };
        out.push(Location { kind: k, sub, via: field(e, "via").filter(|s| !s.is_empty()), recursive: boolean(e, "recursive") });
    }
    out
}

fn plugins(v: &JsonValue, path: &Path, warnings: &mut Vec<String>) -> Option<PluginSpec> {
    match v {
        JsonValue::String(s) => match s.as_ref() {
            "claude" => Some(PluginSpec::Claude),
            "opencode" => Some(PluginSpec::Opencode),
            "cursor" => Some(PluginSpec::Cursor),
            other => {
                warnings.push(format!("{}: unknown plugin scanner {other}", path.display()));
                None
            }
        },
        JsonValue::Object(_) => {
            let spec = field(v, "kind").unwrap_or_default();
            match spec.as_str() {
                "folder" => Some(PluginSpec::Folder {
                    sub: field(v, "sub").unwrap_or_else(|| "plugins".into()),
                    layout: if field(v, "layout").as_deref() == Some("cache") { FolderLayout::Cache } else { FolderLayout::Flat },
                }),
                "array" => Some(PluginSpec::Array {
                    file: field(v, "file").unwrap_or_else(|| "config.json".into()),
                    key: field(v, "key").unwrap_or_else(|| "plugins".into()),
                }),
                other => {
                    warnings.push(format!("{}: unknown plugin kind {other}", path.display()));
                    None
                }
            }
        }
        _ => None,
    }
}

pub(super) fn agents(text: &str, path: &Path, warnings: &mut Vec<String>) -> Vec<AgentDef> {
    let value = match parse_to_value(text, &ParseOptions::default()) {
        Ok(Some(v)) => v,
        Ok(None) => return vec![],
        Err(e) => {
            warnings.push(format!("{}: {e}", path.display()));
            return vec![];
        }
    };
    let JsonValue::Object(root) = &value else {
        warnings.push(format!("{}: expected an object", path.display()));
        return vec![];
    };
    let Some(JsonValue::Array(entries)) = root.get("agents") else {
        warnings.push(format!("{}: no \"agents\" array", path.display()));
        return vec![];
    };
    let mut out = vec![];
    for e in entries.iter() {
        let Some(id) = field(e, "id") else {
            warnings.push(format!("{}: agent without id", path.display()));
            continue;
        };
        if boolean(e, "disabled") {
            let label = field(e, "label").unwrap_or_else(|| id.clone());
            out.push(AgentDef {
                agent: agent_for(&id),
                id,
                label,
                color: "#ffffff".into(),
                global_base: String::new(),
                project_base: String::new(),
                locations: vec![],
                plugins: None,
                detect: vec![],
                disabled: true,
            });
            continue;
        }
        let Some(global_base) = field(e, "globalBase") else {
            warnings.push(format!("{}: {id} has no globalBase", path.display()));
            continue;
        };
        let Some(project_base) = field(e, "projectBase") else {
            warnings.push(format!("{}: {id} has no projectBase", path.display()));
            continue;
        };
        let disabled = boolean(e, "disabled");
        let plugins = match e {
            JsonValue::Object(o) => o.get("plugins").and_then(|v| plugins(v, path, warnings)),
            _ => None,
        };
        let label = field(e, "label").filter(|s| !s.is_empty()).unwrap_or_else(|| id.clone());
        out.push(AgentDef {
            agent: agent_for(&id),
            id,
            label,
            color: field(e, "color").unwrap_or_else(|| "#ffffff".into()),
            global_base,
            project_base,
            locations: locations(e, path, warnings),
            plugins,
            detect: strings(e, "detect"),
            disabled,
        });
    }
    out
}
