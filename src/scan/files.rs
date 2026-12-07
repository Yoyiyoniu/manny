use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use jsonc_parser::{JsonValue, ParseOptions, parse_to_value};
use yaml_rust2::{Yaml, YamlLoader};

use super::merge::{real_of, sort};
use crate::model::{Agent, Item, Kind, Scope, State, Toggle};

/// Lo que se encontró en disco antes de convertirlo en `Item`.
pub(super) struct Entry {
    pub(super) path: PathBuf,
    /// Ruta activa equivalente (igual a `path` si no está estacionado).
    orig: PathBuf,
    name: String,
    state: State,
    main_file: Option<PathBuf>,
    real: Option<PathBuf>,
}

#[derive(Default)]
struct Frontmatter {
    name: Option<String>,
    description: Option<String>,
    version: Option<String>,
}

/// Parsea un JSON/JSONC y aplica `f`. Archivo ausente = `None` sin aviso; inválido = aviso.
pub(crate) fn with_json<T>(path: &Path, warnings: &mut Vec<String>, f: impl FnOnce(&JsonValue) -> T) -> Option<T> {
    let text = fs::read_to_string(path).ok()?;
    match parse_to_value(&text, &ParseOptions::default()) {
        Ok(Some(v)) => Some(f(&v)),
        Ok(None) => None,
        Err(e) => {
            warnings.push(format!("{}: {e}", path.display()));
            None
        }
    }
}

pub(crate) fn str_field(v: &JsonValue, k: &str) -> Option<String> {
    match v {
        JsonValue::Object(o) => o.get_string(k).map(|s| s.to_string()),
        _ => None,
    }
}

pub(crate) fn plugin_item(agent: Agent, scope: Scope, id: String, name: String, path: PathBuf, state: State, toggle: Toggle) -> Item {
    Item {
        id,
        agent,
        kind: Kind::Plugin,
        scope,
        name,
        description: None,
        version: None,
        paths: vec![path.clone()],
        path,
        real: None,
        via: None,
        state,
        toggle,
        children: vec![],
        source: vec![],
        notes: vec![],
        main_file: None,
    }
}

/// Lee nombre, descripción y versión del manifiesto del plugin, si lo hay.
pub(crate) fn read_manifest(item: &mut Item, dir: &Path, warnings: &mut Vec<String>) {
    let manifests = [".cursor-plugin/plugin.json", ".claude-plugin/plugin.json", "plugin.json"];
    let Some(m) = manifests.iter().map(|f| dir.join(f)).find(|p| p.is_file()) else { return };
    if let Some((name, desc, ver)) =
        with_json(&m, warnings, |v| (str_field(v, "name"), str_field(v, "description"), str_field(v, "version")))
    {
        if let Some(n) = name {
            item.name = n;
        }
        item.description = desc;
        item.version = item.version.take().or(ver);
    }
    item.main_file = Some(m);
}

/// Skills, subagentes y comandos dentro de la carpeta de un plugin, de solo lectura.
pub(crate) fn children(dir: &Path, parent: &Item, warnings: &mut Vec<String>) -> Vec<Item> {
    let reason = format!("part of plugin {}; toggle the plugin", parent.name);
    let mut out = vec![];
    for (kind, sub) in [(Kind::Skill, "skills"), (Kind::Agent, "agents"), (Kind::Command, "commands")] {
        let d = dir.join(sub);
        for e in entries_of(&d, &d, kind, false, parent.state, &[], warnings) {
            if let Some(mut c) = file_item(parent.agent, kind, None, parent.scope, e, warnings) {
                c.id = format!("{}/{}", parent.id, c.path.display());
                c.state = parent.state;
                c.toggle = Toggle::None(reason.clone());
                out.push(c);
            }
        }
    }
    sort(&mut out);
    out
}

pub(crate) fn read_dir_sorted(dir: &Path, warnings: &mut Vec<String>) -> Vec<PathBuf> {
    match fs::read_dir(dir) {
        Ok(rd) => {
            let mut v: Vec<PathBuf> = rd
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
                .collect();
            v.sort();
            v
        }
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => vec![],
        Err(e) => {
            warnings.push(format!("{}: {e}", dir.display()));
            vec![]
        }
    }
}

pub(super) fn is_symlink(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

/// Entradas de un directorio de la tabla. `orig_dir` es el directorio activo equivalente.
pub(super) fn entries_of(
    dir: &Path,
    orig_dir: &Path,
    kind: Kind,
    recursive: bool,
    state: State,
    bases: &[PathBuf],
    warnings: &mut Vec<String>,
) -> Vec<Entry> {
    let mut out = vec![];
    for path in read_dir_sorted(dir, warnings) {
        let Some(file_name) = path.file_name().map(|n| n.to_string_lossy().to_string()) else { continue };
        let orig = orig_dir.join(&file_name);
        let link = is_symlink(&path);
        let real = if link { real_of(&path, bases) } else { None };
        let alive = !link || real.is_some();
        // Contenido a leer: el destino real si es symlink (un symlink estacionado no resuelve en su sitio).
        let content = real.clone().unwrap_or_else(|| path.clone());
        let entry = |name: String, main_file: Option<PathBuf>, st: State| Entry {
            path: path.clone(),
            orig: orig.clone(),
            name,
            state: st,
            main_file,
            real: real.clone(),
        };
        if link && !alive {
            let name = file_name.strip_suffix(".md").unwrap_or(&file_name).to_string();
            out.push(entry(name, None, State::Broken));
            continue;
        }
        match kind {
            Kind::Skill if content.join("SKILL.md").is_file() => out.push(entry(file_name, Some(content.join("SKILL.md")), state)),
            Kind::Skill => {}
            Kind::Plugin => {
                let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
                let main = if content.is_dir() { plugin_main(&content) } else { Some(content.clone()) };
                out.push(entry(stem, main, state));
            }
            Kind::Agent | Kind::Command if path.is_dir() && recursive => {
                for mut e in entries_of(&path, &orig, kind, true, state, bases, warnings) {
                    e.name = format!("{file_name}/{}", e.name);
                    out.push(e);
                }
            }
            Kind::Agent | Kind::Command if file_name.ends_with(".md") && content.is_file() => {
                out.push(entry(file_name.strip_suffix(".md").unwrap_or(&file_name).to_string(), Some(content.clone()), state))
            }
            Kind::Agent | Kind::Command => {}
        }
    }
    out
}

pub(super) fn file_item(
    agent: Agent,
    kind: Kind,
    via: Option<&'static str>,
    scope: Scope,
    e: Entry,
    warnings: &mut Vec<String>,
) -> Option<Item> {
    let mut fm = Frontmatter::default();
    let mut notes = vec![];
    if let Some(f) = e.main_file.as_ref().filter(|f| f.extension().is_some_and(|x| x == "md")) {
        match fs::read_to_string(f) {
            Ok(text) => match parse_frontmatter(&text) {
                Ok(parsed) => fm = parsed,
                Err(()) => notes.push("invalid frontmatter".to_string()),
            },
            Err(err) => {
                warnings.push(format!("{}: {err}", f.display()));
                return None;
            }
        }
    }
    let name = match kind {
        Kind::Command => e.name,
        _ => fm.name.unwrap_or(e.name),
    };
    let toggle = if e.state == State::Broken { Toggle::None("broken link".into()) } else { Toggle::Files(vec![e.path.clone()]) };
    Some(Item {
        id: format!("{agent:?}:{kind:?}:{}", e.orig.display()),
        agent,
        kind,
        scope,
        name,
        description: fm.description,
        version: fm.version,
        paths: vec![e.path.clone()],
        path: e.path,
        real: e.real,
        via,
        state: e.state,
        toggle,
        children: vec![],
        source: vec![],
        notes,
        main_file: e.main_file,
    })
}

/// Archivo principal de un plugin local de OpenCode (carpeta).
fn plugin_main(dir: &Path) -> Option<PathBuf> {
    ["package.json", "index.ts", "index.js", "index.mjs"].iter().map(|f| dir.join(f)).find(|p| p.is_file())
}

/// Bloque YAML entre la primera línea `---` y la siguiente. Sin bloque = campos vacíos.
fn parse_frontmatter(text: &str) -> Result<Frontmatter, ()> {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return Ok(Frontmatter::default());
    }
    let block: Vec<&str> = lines.take_while(|l| l.trim_end() != "---").collect();
    let docs = YamlLoader::load_from_str(&block.join("\n")).map_err(|_| ())?;
    let Some(doc) = docs.first() else { return Ok(Frontmatter::default()) };
    let field = |k: &str| match &doc[k] {
        Yaml::String(s) => Some(s.trim().to_string()),
        Yaml::Integer(n) => Some(n.to_string()),
        Yaml::Real(r) => Some(r.clone()),
        _ => None,
    };
    Ok(Frontmatter { name: field("name"), description: field("description"), version: field("version") })
}
