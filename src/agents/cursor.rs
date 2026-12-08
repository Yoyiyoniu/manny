use std::fs;
use std::path::{Path, PathBuf};

use super::AgentDef;
use crate::model::{Agent, Item, State, Toggle};
use crate::scan::{PARK, children, plugin_item, read_dir_sorted, read_manifest, roots};

pub const CURSOR_CACHE_NOTE: &str = "Cursor may re-download this plugin; disabling moves its folder";

pub(crate) fn cursor_plugins(home: &Path, project: Option<&Path>, warnings: &mut Vec<String>, def: &AgentDef) -> Vec<Item> {
    let mut items = vec![];
    for (scope, root) in roots(home, project) {
        let base = root.join(def.base(scope));
        for (dir, state) in [(base.join("plugins"), State::Enabled), (base.join(PARK).join("plugins"), State::Disabled)] {
            let mut found: Vec<(PathBuf, PathBuf, &str)> = vec![]; // (carpeta del plugin, carpeta de contenido, origen)
            for p in read_dir_sorted(&dir.join("local"), warnings).into_iter().filter(|p| p.is_dir()) {
                found.push((p.clone(), p, "local"));
            }
            for mkt in read_dir_sorted(&dir.join("cache"), warnings).into_iter().filter(|p| p.is_dir()) {
                for p in read_dir_sorted(&mkt, warnings).into_iter().filter(|p| p.is_dir()) {
                    let newest = read_dir_sorted(&p, warnings)
                        .into_iter()
                        .filter(|v| v.is_dir())
                        .max_by_key(|v| fs::metadata(v).and_then(|m| m.modified()).ok());
                    found.push((p.clone(), newest.unwrap_or(p), "cache"));
                }
            }
            for (plugin_dir, content, origin) in found {
                let Ok(rel) = plugin_dir.strip_prefix(&dir) else { continue };
                let orig = base.join("plugins").join(rel);
                let Some(name) = plugin_dir.file_name().map(|n| n.to_string_lossy().to_string()) else { continue };
                let toggle = Toggle::Files(vec![plugin_dir.clone()]);
                let mut item =
                    plugin_item(Agent::Cursor, scope, format!("Cursor:Plugin:{}", orig.display()), name, plugin_dir, state, toggle);
                item.source.push(("origin", origin.into()));
                if origin == "cache" {
                    item.notes.push(CURSOR_CACHE_NOTE.into());
                }
                read_manifest(&mut item, &content, warnings);
                item.children = children(&content, &item, warnings);
                items.push(item);
            }
        }
    }
    items
}
