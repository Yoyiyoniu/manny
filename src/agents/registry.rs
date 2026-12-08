mod merge;
mod parse;
mod paths;

use std::path::Path;
use std::sync::{Arc, OnceLock, RwLock};

use super::{AgentDef, PluginSpec};
use crate::model::Agent;

pub struct Registry {
    pub agents: Vec<AgentDef>,
    pub warnings: Vec<String>,
}

static CURRENT: RwLock<Option<Arc<Registry>>> = RwLock::new(None);
static DEFAULT: OnceLock<Arc<Registry>> = OnceLock::new();

pub fn builtin() -> Registry {
    let mut warnings = vec![];
    let defs = parse::agents(include_str!("registry/builtin.json"), Path::new("builtin.json"), &mut warnings);
    Registry { agents: defs, warnings }
}

pub fn load(home: &Path, project: Option<&Path>) -> Registry {
    let project_config = project.map(paths::project);
    load_from(Some(&paths::global(home)), project_config.as_deref())
}

pub(crate) fn load_from(global: Option<&Path>, project_config: Option<&Path>) -> Registry {
    let mut warnings = vec![];
    let mut defs = parse::agents(include_str!("registry/builtin.json"), Path::new("builtin.json"), &mut warnings);
    for path in global.into_iter().chain(project_config) {
        if let Ok(text) = std::fs::read_to_string(path) {
            defs.extend(parse::agents(&text, path, &mut warnings));
        }
    }
    merge::apply(defs, warnings)
}

pub fn init(home: &Path, project: Option<&Path>) {
    set(load(home, project));
}

#[cfg(test)]
pub fn from_defs(defs: Vec<AgentDef>) -> Registry {
    merge::apply(defs, vec![])
}

pub fn set(registry: Registry) {
    if let Ok(mut current) = CURRENT.write() {
        *current = Some(Arc::new(registry));
    }
}

pub fn current() -> Arc<Registry> {
    CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| DEFAULT.get_or_init(|| Arc::new(builtin())).clone())
}

pub fn base_dirs(scope: crate::model::Scope) -> Vec<String> {
    let registry = current();
    let mut dirs: Vec<String> = registry.agents.iter().map(|d| d.base(scope).to_string()).collect();
    for def in registry.agents.iter() {
        for l in &def.locations {
            if let Some(via) = &l.via
                && !dirs.contains(via)
            {
                dirs.push(via.clone());
            }
        }
    }
    dirs
}

impl Registry {
    pub fn len(&self) -> usize {
        self.agents.len()
    }

    pub fn position(&self, agent: Agent) -> Option<usize> {
        self.agents.iter().position(|d| d.agent == agent)
    }

    pub fn label(&self, agent: Agent) -> String {
        self.agents.iter().find(|d| d.agent == agent).map_or_else(|| format!("{agent:?}"), |d| d.label.clone())
    }

    pub fn color(&self, agent: Agent) -> Option<&str> {
        self.agents.iter().find(|d| d.agent == agent).map(|d| d.color.as_str())
    }

    pub fn scan_plugins(&self, def: &AgentDef, home: &Path, project: Option<&Path>, warnings: &mut Vec<String>) -> Vec<crate::model::Item> {
        match &def.plugins {
            Some(PluginSpec::Claude) => super::claude::claude_plugins(home, project, warnings),
            Some(PluginSpec::Opencode) => super::opencode::opencode_plugins(home, project, warnings),
            Some(PluginSpec::Cursor) => super::cursor::cursor_plugins(home, project, warnings),
            Some(spec) => super::generic::scan(def, spec, home, project, warnings),
            None => vec![],
        }
    }
}

#[cfg(test)]
mod tests;
