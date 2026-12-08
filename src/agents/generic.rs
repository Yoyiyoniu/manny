use std::fs;
use std::path::{Path, PathBuf};

use jsonc_parser::JsonValue;

use super::{AgentDef, FolderLayout, PluginSpec};
use crate::model::{Item, Scope, State, Toggle};
use crate::scan::{PARK, children, plugin_item, read_dir_sorted, read_manifest, roots, with_json};

pub(crate) fn scan(def: &AgentDef, spec: &PluginSpec, home: &Path, project: Option<&Path>, warnings: &mut Vec<String>) -> Vec<Item> {
    match spec {
        PluginSpec::Folder { sub, layout } => folder(def, sub, *layout, home, project, warnings),
        PluginSpec::Array { file, key } => array(def, file, key, home, project, warnings),
        _ => vec![],
    }
}

fn folder(def: &AgentDef, sub: &str, layout: FolderLayout, home: &Path, project: Option<&Path>, warnings: &mut Vec<String>) -> Vec<Item> {
    let mut items = vec![];
    for (scope, root) in roots(home, project) {
        let base = root.join(def.base(scope));
        for (dir, state) in [(base.join(sub), State::Enabled), (base.join(PARK).join(sub), State::Disabled)] {
            let mut found: Vec<(PathBuf, PathBuf, &str)> = vec![];
            match layout {
                FolderLayout::Flat => {
                    for p in read_dir_sorted(&dir, warnings).into_iter().filter(|p| p.is_dir()) {
                        found.push((p.clone(), p, "local"));
                    }
                }
                FolderLayout::Cache => {
                    for mkt in read_dir_sorted(&dir, warnings).into_iter().filter(|p| p.is_dir()) {
                        for p in read_dir_sorted(&mkt, warnings).into_iter().filter(|p| p.is_dir()) {
                            let newest = read_dir_sorted(&p, warnings)
                                .into_iter()
                                .filter(|v| v.is_dir())
                                .max_by_key(|v| fs::metadata(v).and_then(|m| m.modified()).ok());
                            found.push((p.clone(), newest.unwrap_or(p), "cache"));
                        }
                    }
                }
            }
            for (plugin_dir, content, origin) in found {
                let Some(name) = plugin_dir.file_name().map(|n| n.to_string_lossy().to_string()) else { continue };
                let toggle = Toggle::Files(vec![plugin_dir.clone()]);
                let id = format!("{}:Plugin:{}:{}", def.id, scope.tag(), name);
                let mut item = plugin_item(def.agent, scope, id, name, plugin_dir, state, toggle);
                item.source.push(("origin", origin.into()));
                read_manifest(&mut item, &content, warnings);
                item.children = children(&content, &item, warnings);
                items.push(item);
            }
        }
    }
    items
}

fn array(def: &AgentDef, file: &str, key: &str, home: &Path, project: Option<&Path>, warnings: &mut Vec<String>) -> Vec<Item> {
    let dirs =
        [(Scope::Global, home.join(&def.global_base))].into_iter().chain(project.map(|p| (Scope::Project, p.join(&def.project_base))));
    let mut items = vec![];
    for (scope, dir) in dirs {
        let config = Some(dir.join(file)).filter(|p| p.is_file());
        let Some(config) = config else { continue };
        let entries = with_json(&config, warnings, |v| match v {
            JsonValue::Object(o) => o
                .get_array(key)
                .map(|a| a.iter().filter_map(|e| if let JsonValue::String(s) = e { Some(s.to_string()) } else { None }).collect())
                .unwrap_or_default(),
            _ => vec![],
        })
        .unwrap_or_default();
        let mut state: Vec<(String, bool)> = vec![];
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
            let toggle = Toggle::ConfigPlugin { config: config.clone(), key: key.to_string(), id: id.clone() };
            let item_id = format!("{}:Plugin:{}#{}", def.id, scope.tag(), id);
            let mut item = plugin_item(def.agent, scope, item_id, id.clone(), config.clone(), st, toggle);
            item.source.push(("config", config.display().to_string()));
            items.push(item);
        }
    }
    items
}
