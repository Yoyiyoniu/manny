mod files;
mod merge;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use jsonc_parser::JsonValue;

use crate::agents::{Registry, current};
use crate::model::{Item, Kind, Scope, State};
use crate::toggle::bases_with;
use files::{entries_of, file_item};
use merge::{link_groups, merge, merge_key, sort};

pub(crate) use files::{children, plugin_item, read_dir_sorted, read_manifest, str_field, with_json};
pub use merge::same_path;

pub const PARK: &str = ".disabled";

pub struct Scan {
    pub items: Vec<Item>,
    pub warnings: Vec<String>,
}

pub fn roots(home: &Path, project: Option<&Path>) -> Vec<(Scope, PathBuf)> {
    [(Scope::Global, home.to_path_buf())].into_iter().chain(project.map(|p| (Scope::Project, p.to_path_buf()))).collect()
}

pub fn scan(home: &Path, project: Option<&Path>) -> Scan {
    scan_with(home, project, &current())
}

pub fn scan_with(home: &Path, project: Option<&Path>, registry: &Registry) -> Scan {
    let mut warnings = registry.warnings.clone();
    let bases = bases_with(home, project, registry);
    // (clave de fusión, item) por agente
    let mut found: Vec<(PathBuf, Item)> = vec![];
    for def in &registry.agents {
        for l in &def.locations {
            for (scope, root) in roots(home, project) {
                let base = root.join(l.base(def, scope));
                for (dir, state) in [(base.join(&l.sub), State::Enabled), (base.join(PARK).join(&l.sub), State::Disabled)] {
                    for e in entries_of(&dir, &base.join(&l.sub), l.kind, l.recursive, state, &bases, &mut warnings) {
                        let is_dir = e.path.is_dir();
                        if let Some(mut item) = file_item(def.agent, l.kind, l.via(), scope, e, &mut warnings) {
                            if l.kind == Kind::Plugin && is_dir {
                                item.children = children(&item.path, &item, &mut warnings);
                            }
                            let key = merge_key(&item);
                            found.push((key, item));
                        }
                    }
                }
            }
        }
    }
    let mut items = merge(found);
    link_groups(&mut items, &bases);
    for def in &registry.agents {
        items.extend(registry.scan_plugins(def, home, project, &mut warnings));
    }
    attach_lock_sources(&mut items, home, &mut warnings);
    sort(&mut items, registry);
    Scan { items, warnings }
}

/// `source`/`sourceUrl` de `~/.agents/.skill-lock.json` para skills que viven en `~/.agents/skills`.
fn attach_lock_sources(items: &mut [Item], home: &Path, warnings: &mut Vec<String>) {
    let lock = with_json(&home.join(".agents/.skill-lock.json"), warnings, |v| {
        let mut out: HashMap<String, (Option<String>, Option<String>)> = HashMap::new();
        if let JsonValue::Object(o) = v
            && let Some(skills) = o.get_object("skills")
        {
            for (name, e) in skills.clone().into_iter() {
                out.insert(name.to_string(), (str_field(&e, "source"), str_field(&e, "sourceUrl")));
            }
        }
        out
    })
    .unwrap_or_default();
    let dirs = [home.join(".agents/skills"), home.join(".agents").join(PARK).join("skills")];
    for item in items.iter_mut().filter(|i| i.kind == Kind::Skill) {
        let candidates = item.paths.iter().chain(item.real.iter());
        let hit =
            candidates.filter(|p| p.parent().is_some_and(|d| dirs.iter().any(|x| x == d))).find_map(|p| lock.get(p.file_name()?.to_str()?));
        if let Some((source, url)) = hit {
            item.source.extend(source.clone().map(|s| ("source", s)));
            item.source.extend(url.clone().map(|s| ("sourceUrl", s)));
        }
    }
}

#[cfg(test)]
mod tests;
