mod merge;
mod parse;
mod paths;

use std::path::Path;

use super::{AgentDef, PluginSpec};
use crate::model::Agent;

pub struct Registry {
    pub agents: Vec<AgentDef>,
    pub warnings: Vec<String>,
}

#[cfg(test)]
pub fn builtin() -> Registry {
    let mut warnings = vec![];
    let defs = builtin_defs(&mut warnings);
    merge::apply(defs, warnings)
}

pub fn load(home: &Path, project: Option<&Path>) -> Registry {
    let global = paths::global(home);
    let project_config = project.and_then(paths::project);
    load_from(global.as_deref(), project_config.as_deref()).installed(home, project)
}

pub(crate) fn load_from(global: Option<&Path>, project_config: Option<&Path>) -> Registry {
    let mut warnings = vec![];
    let mut defs = builtin_defs(&mut warnings);
    for path in global.into_iter().chain(project_config) {
        match std::fs::read_to_string(path) {
            Ok(text) => defs.extend(parse::agents(&text, path, &mut warnings)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => warnings.push(format!("{}: {e}", path.display())),
        }
    }
    merge::apply(defs, warnings)
}

#[cfg(test)]
pub fn from_defs(defs: Vec<AgentDef>) -> Registry {
    merge::apply(defs, vec![])
}

impl Registry {
    fn installed(mut self, home: &Path, project: Option<&Path>) -> Self {
        self.agents.retain(|def| is_installed(def, home, project));
        merge::number(&mut self.agents);
        self
    }

    pub fn base_dirs(&self, scope: crate::model::Scope) -> Vec<&str> {
        let mut dirs: Vec<&str> = self.agents.iter().map(|d| d.base(scope)).collect();
        for def in &self.agents {
            for l in &def.locations {
                if let Some(via) = &l.via
                    && !dirs.contains(&via.as_str())
                {
                    dirs.push(via);
                }
            }
        }
        dirs
    }

    pub fn len(&self) -> usize {
        self.agents.len()
    }

    pub fn def(&self, agent: Agent) -> Option<&AgentDef> {
        self.agents.iter().find(|d| d.agent == agent)
    }

    pub fn label(&self, agent: Agent) -> String {
        self.agents.iter().find(|d| d.agent == agent).map_or_else(|| format!("{agent:?}"), |d| d.label.clone())
    }

    pub fn color(&self, agent: Agent) -> Option<&str> {
        self.agents.iter().find(|d| d.agent == agent).and_then(|d| d.color.as_deref())
    }

    pub fn scan_plugins(&self, def: &AgentDef, home: &Path, project: Option<&Path>, warnings: &mut Vec<String>) -> Vec<crate::model::Item> {
        match &def.plugins {
            Some(PluginSpec::Claude) => super::claude::claude_plugins(home, project, warnings, def),
            Some(PluginSpec::Opencode) => super::opencode::opencode_plugins(home, project, warnings, def),
            Some(PluginSpec::Cursor) => super::cursor::cursor_plugins(home, project, warnings, def),
            Some(spec) => super::generic::scan(def, spec, home, project, warnings),
            None => vec![],
        }
    }
}

fn builtin_defs(warnings: &mut Vec<String>) -> Vec<AgentDef> {
    parse::agents(include_str!("registry/builtin.json"), Path::new("builtin.json"), warnings)
}

fn is_installed(def: &AgentDef, home: &Path, project: Option<&Path>) -> bool {
    let exists = |p: &str| home.join(p).exists() || project.is_some_and(|root| root.join(p).exists());
    if def.detect.is_empty() { exists(&def.global_base) || exists(&def.project_base) } else { def.detect.iter().any(|p| exists(p)) }
}

#[cfg(test)]
mod tests;
