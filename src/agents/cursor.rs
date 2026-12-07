use std::fs;
use std::path::{Path, PathBuf};

use super::{AgentDef, Location, VIA_AGENTS, VIA_CLAUDE, VIA_CODEX};
use crate::model::{Agent, Item, Kind, State, Toggle};
use crate::scan::{PARK, children, plugin_item, read_dir_sorted, read_manifest, roots};

pub const CURSOR_CACHE_NOTE: &str = "Cursor may re-download this plugin; disabling moves its folder";

pub const CURSOR: AgentDef = AgentDef {
    agent: Agent::Cursor,
    global_base: ".cursor",
    project_base: ".cursor",
    locations: &[
        Location::own(Kind::Skill, "skills"),
        Location::own(Kind::Agent, "agents"),
        Location::own(Kind::Command, "commands"),
        Location::shared(Kind::Skill, "skills", VIA_AGENTS),
        Location::shared(Kind::Skill, "skills", VIA_CLAUDE),
        Location::shared(Kind::Skill, "skills", VIA_CODEX),
        Location::shared(Kind::Agent, "agents", VIA_CLAUDE),
    ],
    plugins: cursor_plugins,
};

/// Plugins de Cursor: `plugins/local/<id>` y `plugins/cache/<marketplace>/<plugin>`.
fn cursor_plugins(home: &Path, project: Option<&Path>, warnings: &mut Vec<String>) -> Vec<Item> {
    let mut items = vec![];
    for (scope, root) in roots(home, project) {
        let base = root.join(CURSOR.base(scope));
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
