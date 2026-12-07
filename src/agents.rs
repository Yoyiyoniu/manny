mod claude;
mod cursor;
mod opencode;

use std::path::Path;

use crate::model::{Agent, Item, Kind, Scope};

pub use claude::claude_plugin_state;
pub use cursor::CURSOR_CACHE_NOTE;

pub const REGISTRY: &[&AgentDef] = &[&claude::CLAUDE, &opencode::OPENCODE, &cursor::CURSOR];
pub const SHARED_BASES: [&str; 2] = [".agents", ".codex"];

pub const VIA_CLAUDE: SharedBase = SharedBase { dir: ".claude", label: "via .claude" };
pub const VIA_AGENTS: SharedBase = SharedBase { dir: ".agents", label: "via .agents" };
pub const VIA_CODEX: SharedBase = SharedBase { dir: ".codex", label: "via .codex" };

pub type PluginScanner = fn(&Path, Option<&Path>, &mut Vec<String>) -> Vec<Item>;

pub struct AgentDef {
    pub agent: Agent,
    pub global_base: &'static str,
    pub project_base: &'static str,
    pub locations: &'static [Location],
    pub plugins: PluginScanner,
}

pub struct Location {
    pub kind: Kind,
    pub sub: &'static str,
    pub shared_base: Option<SharedBase>,
    pub recursive: bool,
}

#[derive(Clone, Copy)]
pub struct SharedBase {
    pub dir: &'static str,
    pub label: &'static str,
}

impl AgentDef {
    pub fn base(&self, scope: Scope) -> &'static str {
        match scope {
            Scope::Global => self.global_base,
            Scope::Project => self.project_base,
        }
    }
}

impl Location {
    pub const fn own(kind: Kind, sub: &'static str) -> Self {
        Location { kind, sub, shared_base: None, recursive: false }
    }

    pub const fn shared(kind: Kind, sub: &'static str, base: SharedBase) -> Self {
        Location { kind, sub, shared_base: Some(base), recursive: false }
    }

    pub const fn recursive(self) -> Self {
        Location { recursive: true, ..self }
    }

    pub fn base(&self, owner: &AgentDef, scope: Scope) -> &'static str {
        self.shared_base.map_or(owner.base(scope), |s| s.dir)
    }

    pub fn via(&self) -> Option<&'static str> {
        self.shared_base.map(|s| s.label)
    }
}

pub fn base_dirs(scope: Scope) -> Vec<&'static str> {
    let mut dirs: Vec<&'static str> = REGISTRY.iter().map(|def| def.base(scope)).collect();
    for shared in SHARED_BASES {
        if !dirs.contains(&shared) {
            dirs.push(shared);
        }
    }
    dirs
}

#[cfg(test)]
mod tests;
