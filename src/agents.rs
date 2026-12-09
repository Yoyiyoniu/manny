mod claude;
mod cursor;
mod generic;
mod opencode;
mod registry;

use crate::model::{Agent, Kind, Scope};

pub use claude::{claude_plugin_state, installed_plugins};
pub use cursor::CURSOR_CACHE_NOTE;
pub use registry::{Registry, load};
#[cfg(test)]
pub(crate) use registry::{builtin, from_defs, load_from};

pub struct AgentDef {
    pub agent: Agent,
    pub id: String,
    pub label: String,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub global_base: String,
    pub project_base: String,
    pub locations: Vec<Location>,
    pub plugins: Option<PluginSpec>,
    pub detect: Vec<String>,
    pub disabled: bool,
}

pub struct Location {
    pub kind: Kind,
    pub sub: String,
    pub via: Option<String>,
    pub recursive: bool,
}

pub enum PluginSpec {
    Claude,
    Opencode,
    Cursor,
    Folder { sub: String, layout: FolderLayout },
    Array { file: String, key: String },
}

#[derive(Clone, Copy)]
pub enum FolderLayout {
    Flat,
    Cache,
}

impl AgentDef {
    pub fn base(&self, scope: Scope) -> &str {
        match scope {
            Scope::Global => &self.global_base,
            Scope::Project => &self.project_base,
        }
    }
}

impl Location {
    pub fn base<'a>(&'a self, owner: &'a AgentDef, scope: Scope) -> &'a str {
        match &self.via {
            Some(via) => via,
            None => owner.base(scope),
        }
    }

    pub fn via(&self) -> Option<String> {
        self.via.as_ref().map(|dir| format!("via {dir}"))
    }
}

#[cfg(test)]
mod tests;
