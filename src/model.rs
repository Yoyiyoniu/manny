use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Agent {
    Claude,
    OpenCode,
    Cursor,
}

/// El orden de las variantes es el orden de los grupos en la lista.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Kind {
    Skill,
    Plugin,
    Agent,
    Command,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Scope {
    Global,
    Project,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Enabled,
    Disabled,
    Broken,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Toggle {
    /// Rutas actuales de todos los miembros que se mueven juntos.
    Files(Vec<PathBuf>),
    /// `scope` es el de `installed_plugins.json` (`user`, `project` o `local`).
    ClaudePlugin {
        settings: PathBuf,
        key: String,
        scope: String,
    },
    OpencodePlugin {
        config: PathBuf,
        id: String,
    },
    /// No se puede alternar; el texto es el motivo que se muestra.
    None(String),
}

#[derive(Clone, Debug)]
pub struct Item {
    /// Identidad estable entre reescaneos (no cambia al estacionar).
    pub id: String,
    pub agent: Agent,
    pub kind: Kind,
    pub scope: Scope,
    pub name: String,
    pub description: Option<String>,
    pub version: Option<String>,
    /// Ruta principal: la propia del agente si la hay.
    pub path: PathBuf,
    /// Todas las rutas fusionadas en esta fila (incluye `path`).
    pub paths: Vec<PathBuf>,
    /// Ruta real cuando `path` es un symlink.
    pub real: Option<PathBuf>,
    pub via: Option<&'static str>,
    pub state: State,
    pub toggle: Toggle,
    pub children: Vec<Item>,
    /// Pares clave/valor del origen (lockfile, marketplace, cache/local, config).
    pub source: Vec<(&'static str, String)>,
    pub notes: Vec<String>,
    /// Archivo cuyo contenido se muestra y se abre en $EDITOR.
    pub main_file: Option<PathBuf>,
}

impl Agent {
    pub const ALL: [Agent; 3] = [Agent::Claude, Agent::OpenCode, Agent::Cursor];

    pub fn label(self) -> &'static str {
        match self {
            Agent::Claude => "Claude Code",
            Agent::OpenCode => "OpenCode",
            Agent::Cursor => "Cursor",
        }
    }
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Skill, Kind::Plugin, Kind::Agent, Kind::Command];

    pub fn group(self) -> &'static str {
        match self {
            Kind::Skill => "Skills",
            Kind::Plugin => "Plugins",
            Kind::Agent => "Agents",
            Kind::Command => "Commands",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Skill => "skill",
            Kind::Plugin => "plugin",
            Kind::Agent => "subagent",
            Kind::Command => "command",
        }
    }
}

impl Scope {
    pub fn tag(self) -> &'static str {
        match self {
            Scope::Global => "[G]",
            Scope::Project => "[P]",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Scope::Global => "global",
            Scope::Project => "project",
        }
    }
}

/// `~/x` en lugar de `/home/u/x`, para mensajes y detalle.
pub fn tilde(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", text(rest)),
        Err(_) => text(path),
    }
}

fn text(path: &Path) -> String {
    #[cfg(windows)]
    {
        let text = path.display().to_string().replace('\\', "/");
        if let Some(rest) = text.strip_prefix("//?/UNC/") {
            return format!("//{rest}");
        }
        text.strip_prefix("//?/").map(str::to_string).unwrap_or(text)
    }
    #[cfg(not(windows))]
    {
        path.display().to_string()
    }
}
