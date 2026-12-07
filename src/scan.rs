use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use jsonc_parser::{JsonValue, ParseOptions, parse_to_value};
use yaml_rust2::{Yaml, YamlLoader};

use crate::model::{Agent, Item, Kind, Scope, State, Toggle};
use crate::toggle::{bases as all_bases, park, unpark};

pub struct Scan {
    pub items: Vec<Item>,
    pub warnings: Vec<String>,
}

/// Un directorio que lee un agente: `<raíz>/<base>/<sub>`, con base distinta en global y proyecto.
struct Loc {
    agent: Agent,
    kind: Kind,
    gbase: &'static str,
    pbase: &'static str,
    sub: &'static str,
    via: Option<&'static str>,
}

const fn loc(agent: Agent, kind: Kind, gbase: &'static str, pbase: &'static str, sub: &'static str, via: Option<&'static str>) -> Loc {
    Loc { agent, kind, gbase, pbase, sub, via }
}

const OC_G: &str = ".config/opencode";
const OC_P: &str = ".opencode";
const VIA_CLAUDE: Option<&str> = Some("via .claude");
const VIA_AGENTS: Option<&str> = Some("via .agents");
const VIA_CODEX: Option<&str> = Some("via .codex");

const LOCATIONS: &[Loc] = &[
    loc(Agent::Claude, Kind::Skill, ".claude", ".claude", "skills", None),
    loc(Agent::Claude, Kind::Agent, ".claude", ".claude", "agents", None),
    loc(Agent::Claude, Kind::Command, ".claude", ".claude", "commands", None),
    loc(Agent::OpenCode, Kind::Skill, OC_G, OC_P, "skills", None),
    loc(Agent::OpenCode, Kind::Agent, OC_G, OC_P, "agents", None),
    loc(Agent::OpenCode, Kind::Command, OC_G, OC_P, "commands", None),
    loc(Agent::OpenCode, Kind::Plugin, OC_G, OC_P, "plugins", None),
    loc(Agent::OpenCode, Kind::Skill, ".claude", ".claude", "skills", VIA_CLAUDE),
    loc(Agent::OpenCode, Kind::Skill, ".agents", ".agents", "skills", VIA_AGENTS),
    loc(Agent::Cursor, Kind::Skill, ".cursor", ".cursor", "skills", None),
    loc(Agent::Cursor, Kind::Agent, ".cursor", ".cursor", "agents", None),
    loc(Agent::Cursor, Kind::Command, ".cursor", ".cursor", "commands", None),
    loc(Agent::Cursor, Kind::Skill, ".agents", ".agents", "skills", VIA_AGENTS),
    loc(Agent::Cursor, Kind::Skill, ".claude", ".claude", "skills", VIA_CLAUDE),
    loc(Agent::Cursor, Kind::Skill, ".codex", ".codex", "skills", VIA_CODEX),
    loc(Agent::Cursor, Kind::Agent, ".claude", ".claude", "agents", VIA_CLAUDE),
];

/// Bases que pueden tener carpeta `.disabled/`, en orden de la tabla de estacionamiento.
pub const GLOBAL_BASES: [&str; 5] = [".claude", OC_G, ".cursor", ".agents", ".codex"];
pub const PROJECT_BASES: [&str; 5] = [".claude", OC_P, ".cursor", ".agents", ".codex"];
pub const PARK: &str = ".disabled";

/// Lo que se encontró en disco antes de convertirlo en `Item`.
struct Entry {
    path: PathBuf,
    /// Ruta activa equivalente (igual a `path` si no está estacionado).
    orig: PathBuf,
    name: String,
    state: State,
    main_file: Option<PathBuf>,
    real: Option<PathBuf>,
}

pub fn scan(home: &Path, project: Option<&Path>) -> Scan {
    let mut warnings = vec![];
    let bases = all_bases(home, project);
    // (clave de fusión, item) por agente
    let mut found: Vec<(PathBuf, Item)> = vec![];
    let roots: Vec<(Scope, &Path)> = [(Scope::Global, home)]
        .into_iter()
        .chain(project.map(|p| (Scope::Project, p)))
        .collect();
    for l in LOCATIONS {
        for &(scope, root) in &roots {
            let base = root.join(if scope == Scope::Global { l.gbase } else { l.pbase });
            for (dir, state) in [(base.join(l.sub), State::Enabled), (base.join(PARK).join(l.sub), State::Disabled)] {
                let recursive = l.agent == Agent::Claude && l.kind == Kind::Command;
                for e in entries_of(&dir, &base.join(l.sub), l.kind, recursive, state, &bases, &mut warnings) {
                    let is_dir = e.path.is_dir();
                    if let Some(mut item) = file_item(l.agent, l.kind, l.via, scope, e, &mut warnings) {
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
    let mut items = merge(found);
    link_groups(&mut items, &bases);
    items.extend(claude_plugins(home, project, &mut warnings));
    items.extend(opencode_config_plugins(home, project, &mut warnings));
    items.extend(cursor_plugins(&roots, &mut warnings));
    attach_lock_sources(&mut items, home, &mut warnings);
    sort(&mut items);
    Scan { items, warnings }
}

/// Parsea un JSON/JSONC y aplica `f`. Archivo ausente = `None` sin aviso; inválido = aviso.
fn with_json<T>(path: &Path, warnings: &mut Vec<String>, f: impl FnOnce(&JsonValue) -> T) -> Option<T> {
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

fn str_field(v: &JsonValue, k: &str) -> Option<String> {
    match v {
        JsonValue::Object(o) => o.get_string(k).map(|s| s.to_string()),
        _ => None,
    }
}

/// Settings de Claude Code por scope de instalación de un plugin.
pub fn claude_settings(scope: &str, home: &Path, project: Option<&Path>) -> Option<PathBuf> {
    match scope {
        "user" => Some(home.join(".claude/settings.json")),
        "project" => project.map(|p| p.join(".claude/settings.json")),
        "local" => project.map(|p| p.join(".claude/settings.local.json")),
        _ => None,
    }
}

/// Estado efectivo de un plugin de Claude y el archivo que lo decide (local > project > user).
/// Sin entrada en ningún archivo = apagado.
pub fn claude_plugin_state(home: &Path, project: Option<&Path>, key: &str) -> (bool, Option<PathBuf>) {
    let files = ["local", "project", "user"].into_iter().filter_map(|s| claude_settings(s, home, project));
    for file in files {
        let found = with_json(&file, &mut vec![], |v| match v {
            JsonValue::Object(o) => o.get_object("enabledPlugins").and_then(|ep| ep.get_boolean(key)),
            _ => None,
        });
        if let Some(Some(on)) = found {
            return (on, Some(file));
        }
    }
    (false, None)
}

fn plugin_item(agent: Agent, scope: Scope, id: String, name: String, path: PathBuf, state: State, toggle: Toggle) -> Item {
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
fn read_manifest(item: &mut Item, dir: &Path, warnings: &mut Vec<String>) {
    let manifests = [".cursor-plugin/plugin.json", ".claude-plugin/plugin.json", "plugin.json"];
    let Some(m) = manifests.iter().map(|f| dir.join(f)).find(|p| p.is_file()) else { return };
    if let Some((name, desc, ver)) = with_json(&m, warnings, |v| (str_field(v, "name"), str_field(v, "description"), str_field(v, "version"))) {
        if let Some(n) = name {
            item.name = n;
        }
        item.description = desc;
        item.version = item.version.take().or(ver);
    }
    item.main_file = Some(m);
}

/// Skills, subagentes y comandos dentro de la carpeta de un plugin, de solo lectura.
fn children(dir: &Path, parent: &Item, warnings: &mut Vec<String>) -> Vec<Item> {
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

fn claude_plugins(home: &Path, project: Option<&Path>, warnings: &mut Vec<String>) -> Vec<Item> {
    let file = home.join(".claude/plugins/installed_plugins.json");
    // (clave, scope, projectPath, installPath, version)
    let entries = with_json(&file, warnings, |v| {
        let mut out = vec![];
        let JsonValue::Object(root) = v else { return out };
        let Some(plugins) = root.get_object("plugins") else { return out };
        for (key, list) in plugins.clone().into_iter() {
            let JsonValue::Array(list) = list else { continue };
            for e in list.into_iter() {
                let f = |k| str_field(&e, k);
                out.push((key.to_string(), f("scope").unwrap_or_default(), f("projectPath"), f("installPath"), f("version")));
            }
        }
        out
    })
    .unwrap_or_default();
    let mut items = vec![];
    for (key, scope_str, project_path, install, version) in entries {
        let scope = match (scope_str.as_str(), project) {
            ("user", _) => Scope::Global,
            ("project" | "local", Some(p)) if project_path.as_deref().is_some_and(|pp| same_path(Path::new(pp), p)) => Scope::Project,
            _ => continue,
        };
        let Some(settings) = claude_settings(&scope_str, home, project) else { continue };
        let (on, _) = claude_plugin_state(home, project, &key);
        let install = PathBuf::from(install.unwrap_or_default());
        let state = if on { State::Enabled } else { State::Disabled };
        let toggle = Toggle::ClaudePlugin { settings, key: key.clone(), scope: scope_str.clone() };
        let mut item = plugin_item(Agent::Claude, scope, format!("Claude:Plugin:{key}:{scope_str}"), key.clone(), install.clone(), state, toggle);
        item.version = version.clone();
        let marketplace = key.split_once('@').map(|(_, m)| m.to_string()).unwrap_or_default();
        item.source.push(("marketplace", marketplace));
        if let Some(v) = version {
            item.source.push(("version", v));
        }
        item.source.push(("installPath", install.display().to_string()));
        if install.is_dir() {
            read_manifest(&mut item, &install, warnings);
            item.name = key;
            item.children = children(&install, &item, warnings);
        } else {
            item.notes.push("installPath missing".into());
        }
        items.push(item);
    }
    items
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    a == b || a.canonicalize().is_ok_and(|a| a == b)
}

/// Plugins del arreglo `plugins` de opencode.jsonc (o .json). El último `id`/`-id` decide el estado.
fn opencode_config_plugins(home: &Path, project: Option<&Path>, warnings: &mut Vec<String>) -> Vec<Item> {
    let dirs = [(Scope::Global, home.join(OC_G))].into_iter().chain(project.map(|p| (Scope::Project, p.to_path_buf())));
    let mut items = vec![];
    for (scope, dir) in dirs {
        let config = ["opencode.jsonc", "opencode.json"].iter().map(|f| dir.join(f)).find(|p| p.is_file());
        let Some(config) = config else { continue };
        let entries = with_json(&config, warnings, |v| match v {
            JsonValue::Object(o) => o
                .get_array("plugins")
                .map(|a| a.iter().filter_map(|e| if let JsonValue::String(s) = e { Some(s.to_string()) } else { None }).collect())
                .unwrap_or_default(),
            _ => vec![],
        })
        .unwrap_or_default();
        let mut state: Vec<(String, bool)> = vec![];
        // Los comodines (`*`, `team.*`) no nombran un plugin concreto: no se listan ni se alternan.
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
            let toggle = Toggle::OpencodePlugin { config: config.clone(), id: id.clone() };
            let mut item = plugin_item(Agent::OpenCode, scope, format!("OpenCode:Plugin:{}#{id}", config.display()), id, config.clone(), st, toggle);
            item.source.push(("config", config.display().to_string()));
            items.push(item);
        }
    }
    items
}

pub const CURSOR_CACHE_NOTE: &str = "Cursor may re-download this plugin; disabling moves its folder";

/// Plugins de Cursor: `plugins/local/<id>` y `plugins/cache/<marketplace>/<plugin>`.
fn cursor_plugins(roots: &[(Scope, &Path)], warnings: &mut Vec<String>) -> Vec<Item> {
    let mut items = vec![];
    for &(scope, root) in roots {
        let base = root.join(".cursor");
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
                let rel = plugin_dir.strip_prefix(&dir).unwrap();
                let orig = base.join("plugins").join(rel);
                let name = plugin_dir.file_name().unwrap().to_string_lossy().to_string();
                let toggle = Toggle::Files(vec![plugin_dir.clone()]);
                let mut item = plugin_item(Agent::Cursor, scope, format!("Cursor:Plugin:{}", orig.display()), name, plugin_dir, state, toggle);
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
        let hit = candidates
            .filter(|p| p.parent().is_some_and(|d| dirs.iter().any(|x| x == d)))
            .find_map(|p| lock.get(p.file_name()?.to_str()?));
        if let Some((source, url)) = hit {
            item.source.extend(source.clone().map(|s| ("source", s)));
            item.source.extend(url.clone().map(|s| ("sourceUrl", s)));
        }
    }
}

/// Ruta real de `p`. Un symlink estacionado se resuelve contra su ruta original
/// y, si ese destino no existe, contra el equivalente estacionado del destino.
fn real_of(p: &Path, bases: &[PathBuf]) -> Option<PathBuf> {
    let orig = unpark(p, bases).filter(|_| is_symlink(p));
    let Some(orig) = orig else { return p.canonicalize().ok() };
    let target = normalize(&orig.parent()?.join(fs::read_link(p).ok()?));
    let target = if target.exists() { target } else { park(&target, bases).filter(|t| t.exists())? };
    target.canonicalize().ok()
}

/// Resuelve `.` y `..` sin tocar el disco.
fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

/// Grupos de elementos compartidos: todas las rutas escaneadas (de todas las pestañas) que
/// resuelven a la misma ruta real, más esa ruta real si está dentro de una base conocida.
fn link_groups(items: &mut [Item], bases: &[PathBuf]) {
    let movable = |i: &Item| matches!(i.toggle, Toggle::Files(_)) && i.state != State::Broken;
    let mut groups: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    for item in items.iter().filter(|i| movable(i)) {
        for p in &item.paths {
            if let Some(k) = real_of(p, bases) {
                groups.entry(k).or_default().push(p.clone());
            }
        }
    }
    for (k, members) in groups.iter_mut() {
        if bases.iter().any(|b| k.starts_with(b)) {
            members.push(k.clone());
        }
        members.sort();
        members.dedup();
    }
    for item in items.iter_mut().filter(|i| movable(i)) {
        let mut m: Vec<PathBuf> = vec![];
        for p in &item.paths {
            match real_of(p, bases) {
                Some(k) => m.extend(groups[&k].iter().cloned()),
                None => m.push(p.clone()),
            }
        }
        m.sort();
        m.dedup();
        item.toggle = Toggle::Files(m);
    }
}

fn merge_key(item: &Item) -> PathBuf {
    item.real.clone().unwrap_or_else(|| item.path.clone())
}

/// Junta en una fila los items del mismo agente que resuelven a la misma ruta real.
fn merge(found: Vec<(PathBuf, Item)>) -> Vec<Item> {
    let mut by_key: HashMap<(Agent, PathBuf), usize> = HashMap::new();
    let mut out: Vec<Item> = vec![];
    for (key, item) in found {
        match by_key.get(&(item.agent, key.clone())) {
            Some(&i) => {
                let row = &mut out[i];
                row.paths.extend(item.paths.iter().cloned());
                if row.via.is_some() && item.via.is_none() {
                    let paths = std::mem::take(&mut row.paths);
                    *row = Item { paths, ..item };
                }
            }
            None => {
                by_key.insert((item.agent, key), out.len());
                out.push(item);
            }
        }
    }
    for row in &mut out {
        row.paths.sort();
        row.paths.dedup();
        if let Toggle::Files(_) = row.toggle {
            row.toggle = Toggle::Files(row.paths.clone());
        }
    }
    out
}

pub fn sort(items: &mut [Item]) {
    let agent_ix = |a: Agent| Agent::ALL.iter().position(|x| *x == a);
    items.sort_by(|a, b| {
        (agent_ix(a.agent), a.kind, a.name.to_lowercase()).cmp(&(agent_ix(b.agent), b.kind, b.name.to_lowercase()))
    });
}

fn read_dir_sorted(dir: &Path, warnings: &mut Vec<String>) -> Vec<PathBuf> {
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

fn is_symlink(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

/// Entradas de un directorio de la tabla. `orig_dir` es el directorio activo equivalente.
fn entries_of(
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
        let file_name = path.file_name().unwrap().to_string_lossy().to_string();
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
                let stem = path.file_stem().unwrap().to_string_lossy().to_string();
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

/// Archivo principal de un plugin local de OpenCode (carpeta).
fn plugin_main(dir: &Path) -> Option<PathBuf> {
    ["package.json", "index.ts", "index.js", "index.mjs"].iter().map(|f| dir.join(f)).find(|p| p.is_file())
}

fn file_item(agent: Agent, kind: Kind, via: Option<&'static str>, scope: Scope, e: Entry, warnings: &mut Vec<String>) -> Option<Item> {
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

#[derive(Default)]
struct Frontmatter {
    name: Option<String>,
    description: Option<String>,
    version: Option<String>,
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

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::model::{Agent, Kind, Scope, State};
    use std::fs;
    use std::path::PathBuf;

    pub fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub fn skill(dir: &Path, name: &str) -> PathBuf {
        let d = dir.join(name);
        write(&d.join("SKILL.md"), &format!("---\nname: {name}\ndescription: d {name}\n---\n# {name}\n"));
        d
    }

    pub fn symlink(target: &str, link: &Path) {
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(target, link).unwrap();
    }

    pub struct Fx {
        pub _t: tempfile::TempDir,
        pub home: PathBuf,
        pub proj: PathBuf,
    }

    pub fn fx() -> Fx {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().canonicalize().unwrap();
        let (home, proj) = (root.join("home"), root.join("proj"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&proj).unwrap();
        Fx { _t: t, home, proj }
    }

    pub fn find<'a>(items: &'a [Item], agent: Agent, name: &str) -> &'a Item {
        items
            .iter()
            .find(|i| i.agent == agent && i.name == name)
            .unwrap_or_else(|| panic!("{name} not found in {agent:?}"))
    }

    type Row = (Agent, Kind, Scope, Option<&'static str>, String);

    fn rows(items: &[Item]) -> Vec<Row> {
        let mut v: Vec<Row> = items
            .iter()
            .map(|i| (i.agent, i.kind, i.scope, i.via, i.name.clone()))
            .collect();
        v.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        v
    }

    #[test]
    fn every_location_row_is_scanned_with_agent_kind_scope_and_via() {
        use Agent::*;
        use Kind::{Agent as Ag, Command, Plugin, Skill};
        use Scope::*;
        let f = fx();
        let md = |p: &Path| write(p, "---\nname: x\n---\n");
        for (root, tag, oc) in [(&f.home, "g", ".config/opencode"), (&f.proj, "p", ".opencode")] {
            skill(&root.join(".claude/skills"), &format!("cl-{tag}"));
            md(&root.join(format!(".claude/agents/cla-{tag}.md")));
            write(&root.join(format!(".claude/commands/clc-{tag}.md")), "");
            skill(&root.join(oc).join("skills"), &format!("oc-{tag}"));
            md(&root.join(oc).join(format!("agents/oca-{tag}.md")));
            write(&root.join(oc).join(format!("commands/occ-{tag}.md")), "");
            fs::create_dir_all(root.join(oc).join(format!("plugins/ocp-{tag}"))).unwrap();
            skill(&root.join(".cursor/skills"), &format!("cu-{tag}"));
            md(&root.join(format!(".cursor/agents/cua-{tag}.md")));
            write(&root.join(format!(".cursor/commands/cuc-{tag}.md")), "");
            skill(&root.join(".agents/skills"), &format!("ag-{tag}"));
            skill(&root.join(".codex/skills"), &format!("cx-{tag}"));
        }
        // Carpetas V1 en singular: se ignoran.
        skill(&f.home.join(".config/opencode/skill"), "srs-ieee");

        let got = rows(&scan(&f.home, Some(&f.proj)).items);
        let mut want: Vec<Row> = vec![];
        for (scope, tag) in [(Global, "g"), (Project, "p")] {
            let n = |s: &str| format!("{s}-{tag}");
            want.extend([
                (Claude, Skill, scope, None, n("cl")),
                (Claude, Ag, scope, None, "x".into()),
                (Claude, Command, scope, None, n("clc")),
                (OpenCode, Skill, scope, None, n("oc")),
                (OpenCode, Ag, scope, None, "x".into()),
                (OpenCode, Command, scope, None, n("occ")),
                (OpenCode, Plugin, scope, None, n("ocp")),
                (OpenCode, Skill, scope, Some("via .claude"), n("cl")),
                (OpenCode, Skill, scope, Some("via .agents"), n("ag")),
                (Cursor, Skill, scope, None, n("cu")),
                (Cursor, Ag, scope, None, "x".into()),
                (Cursor, Command, scope, None, n("cuc")),
                (Cursor, Skill, scope, Some("via .agents"), n("ag")),
                (Cursor, Skill, scope, Some("via .claude"), n("cl")),
                (Cursor, Skill, scope, Some("via .codex"), n("cx")),
                (Cursor, Ag, scope, Some("via .claude"), "x".into()),
            ]);
        }
        want.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        assert_eq!(got, want);
    }

    #[test]
    fn skills_need_skill_md_and_commands_use_relative_names() {
        let f = fx();
        skill(&f.home.join(".claude/skills"), "tdd");
        fs::create_dir_all(f.home.join(".claude/skills/vacia")).unwrap();
        write(&f.proj.join(".claude/commands/frontend/component.md"), "");
        write(&f.home.join(".claude/agents/reviewer.md"), "no frontmatter");
        let items = scan(&f.home, Some(&f.proj)).items;
        assert_eq!(find(&items, Agent::Claude, "tdd").scope, Scope::Global);
        let c = find(&items, Agent::Claude, "frontend/component");
        assert_eq!((c.kind, c.scope), (Kind::Command, Scope::Project));
        assert_eq!(find(&items, Agent::Claude, "reviewer").kind, Kind::Agent);
        assert!(!items.iter().any(|i| i.name == "vacia"));
    }

    #[test]
    fn command_name_strips_only_one_md_extension() {
        let f = fx();
        write(&f.home.join(".claude/commands/notes.md.md"), "");
        find(&scan(&f.home, None).items, Agent::Claude, "notes.md");
    }

    #[test]
    fn frontmatter_folded_description_and_invalid_yaml() {
        let f = fx();
        write(
            &f.home.join(".claude/skills/fold/SKILL.md"),
            "---\nname: fold\ndescription: >\n  linea uno\n  linea dos\nversion: 1.2\n---\nbody\n",
        );
        write(&f.home.join(".claude/agents/bad.md"), "---\nname: [unclosed\n---\n");
        let items = scan(&f.home, None).items;
        let s = find(&items, Agent::Claude, "fold");
        assert_eq!(s.description.as_deref(), Some("linea uno linea dos"));
        assert_eq!(s.version.as_deref(), Some("1.2"));
        let b = find(&items, Agent::Claude, "bad");
        assert_eq!(b.description, None);
        assert!(b.notes.contains(&"invalid frontmatter".to_string()));
    }

    #[test]
    fn parked_items_are_disabled_and_sorted_with_the_rest() {
        let f = fx();
        skill(&f.home.join(".claude/skills"), "zeta");
        skill(&f.home.join(".claude/.disabled/skills"), "tdd");
        skill(&f.home.join(".claude/skills"), "alpha");
        let items = scan(&f.home, None).items;
        let names: Vec<_> = items.iter().filter(|i| i.agent == Agent::Claude).map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["alpha", "tdd", "zeta"]);
        assert_eq!(find(&items, Agent::Claude, "tdd").state, State::Disabled);
        assert_eq!(find(&items, Agent::Claude, "alpha").state, State::Enabled);
    }

    #[test]
    fn rows_resolving_to_same_real_path_merge_within_a_tab() {
        let f = fx();
        skill(&f.home.join(".agents/skills"), "remotion");
        symlink("../../.agents/skills/remotion", &f.home.join(".cursor/skills/remotion"));
        let items = scan(&f.home, None).items;
        let cursor: Vec<_> = items.iter().filter(|i| i.agent == Agent::Cursor).collect();
        assert_eq!(cursor.len(), 1);
        let r = cursor[0];
        assert_eq!(r.path, f.home.join(".cursor/skills/remotion"));
        assert_eq!(r.via, None);
        assert_eq!(r.real, Some(f.home.join(".agents/skills/remotion")));
        assert!(r.paths.contains(&f.home.join(".agents/skills/remotion")));
        assert_eq!(r.paths.len(), 2);
    }

    #[test]
    fn missing_dirs_are_silent_and_broken_links_are_listed() {
        let f = fx();
        symlink("/nonexistent/x", &f.home.join(".claude/skills/x"));
        let s = scan(&f.home, Some(&f.proj));
        assert!(s.warnings.is_empty(), "{:?}", s.warnings);
        let x = find(&s.items, Agent::Claude, "x");
        assert_eq!(x.state, State::Broken);
        assert_eq!(x.toggle, crate::model::Toggle::None("broken link".into()));
    }

    fn installed(f: &Fx, json: &str) {
        write(&f.home.join(".claude/plugins/installed_plugins.json"), json);
    }

    fn claude_plugins(f: &Fx) -> String {
        let a = f.home.join("cache/a").display().to_string();
        let b = f.home.join("cache/b").display().to_string();
        let c = f.home.join("cache/c").display().to_string();
        format!(
            r#"{{"version": 2, "plugins": {{
              "vercel@claude-plugins-official": [{{"scope": "user", "installPath": "{a}", "version": "1.0.0"}}],
              "peek@better": [{{"scope": "local", "projectPath": "/otro/proyecto", "installPath": "{b}"}}],
              "mine@team": [{{"scope": "project", "projectPath": "{}", "installPath": "{c}"}}]
            }}}}"#,
            f.proj.display()
        )
    }

    #[test]
    fn claude_plugins_filtered_by_scope_and_project_path() {
        let f = fx();
        installed(&f, &claude_plugins(&f));
        let items = scan(&f.home, Some(&f.proj)).items;
        let v = find(&items, Agent::Claude, "vercel@claude-plugins-official");
        assert_eq!((v.kind, v.scope), (Kind::Plugin, Scope::Global));
        assert_eq!(find(&items, Agent::Claude, "mine@team").scope, Scope::Project);
        assert!(!items.iter().any(|i| i.name == "peek@better"));
        assert!(v.source.contains(&("marketplace", "claude-plugins-official".into())));
        assert!(v.source.contains(&("version", "1.0.0".into())));
    }

    #[test]
    fn invalid_installed_plugins_warns_with_path() {
        let f = fx();
        installed(&f, "{ nope");
        let s = scan(&f.home, None);
        assert!(!s.items.iter().any(|i| i.kind == Kind::Plugin));
        assert!(s.warnings.iter().any(|w| w.contains("installed_plugins.json")), "{:?}", s.warnings);
    }

    #[test]
    fn claude_plugin_state_follows_precedence_and_defaults_off() {
        let f = fx();
        installed(&f, &claude_plugins(&f));
        let key = "vercel@claude-plugins-official";
        let state = |f: &Fx| find(&scan(&f.home, Some(&f.proj)).items, Agent::Claude, key).state;
        assert_eq!(state(&f), State::Disabled, "sin entrada = apagado");
        write(&f.home.join(".claude/settings.json"), &format!(r#"{{"enabledPlugins": {{"{key}": false}}}}"#));
        assert_eq!(state(&f), State::Disabled);
        write(&f.proj.join(".claude/settings.json"), &format!(r#"{{"enabledPlugins": {{"{key}": true}}}}"#));
        assert_eq!(state(&f), State::Enabled, "proyecto gana a usuario");
        write(&f.proj.join(".claude/settings.local.json"), &format!(r#"{{"enabledPlugins": {{"{key}": false}}}}"#));
        assert_eq!(state(&f), State::Disabled, "local gana a proyecto");
        let only_user = find(&scan(&f.home, None).items, Agent::Claude, key).state;
        assert_eq!(only_user, State::Disabled);
    }

    #[test]
    fn opencode_config_plugins() {
        let f = fx();
        write(&f.home.join(".config/opencode/opencode.json"), r#"{"plugins": ["ignored-because-jsonc-wins"]}"#);
        write(
            &f.home.join(".config/opencode/opencode.jsonc"),
            "{\n  // comentario\n  \"plugins\": [\"*\", \"team.*\", \"opencode-foo\", \"opencode-bar\", \"-opencode-foo\",],\n}\n",
        );
        write(&f.proj.join("opencode.json"), r#"{"plugins": ["proj-plugin"]}"#);
        let items = scan(&f.home, Some(&f.proj)).items;
        let oc: Vec<_> = items.iter().filter(|i| i.agent == Agent::OpenCode && i.kind == Kind::Plugin).collect();
        let names: Vec<_> = oc.iter().map(|i| (i.name.as_str(), i.scope, i.state)).collect();
        assert_eq!(
            names,
            [
                ("opencode-bar", Scope::Global, State::Enabled),
                ("opencode-foo", Scope::Global, State::Disabled),
                ("proj-plugin", Scope::Project, State::Enabled),
            ]
        );
        assert_eq!(oc[0].main_file, None);
        assert!(oc[0].source.iter().any(|(k, v)| *k == "config" && v.ends_with("opencode.jsonc")));
    }

    #[test]
    fn cursor_plugins_from_cache_and_local() {
        let f = fx();
        let old = f.home.join(".cursor/plugins/cache/cursor-public/figma/aaa");
        let new = f.home.join(".cursor/plugins/cache/cursor-public/figma/bbb");
        write(&old.join("agents/old.md"), "");
        std::thread::sleep(std::time::Duration::from_millis(20));
        write(&new.join(".cursor-plugin/plugin.json"), r#"{"name": "figma", "description": "Figma tools"}"#);
        skill(&new.join("skills"), "figma-use");
        write(&f.home.join(".cursor/plugins/local/123-abc/plugin.json"), r#"{"name": "my-local"}"#);
        fs::create_dir_all(f.home.join(".cursor/plugins/local/no-manifest")).unwrap();
        let items = scan(&f.home, None).items;
        let fig = find(&items, Agent::Cursor, "figma");
        assert!(fig.source.contains(&("origin", "cache".into())));
        assert_eq!(fig.description.as_deref(), Some("Figma tools"));
        assert_eq!(fig.toggle, Toggle::Files(vec![f.home.join(".cursor/plugins/cache/cursor-public/figma")]));
        let kids: Vec<_> = fig.children.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(kids, ["figma-use"], "hijos de la versión más reciente");
        assert!(find(&items, Agent::Cursor, "my-local").source.contains(&("origin", "local".into())));
        find(&items, Agent::Cursor, "no-manifest");
    }

    #[test]
    fn plugin_children_are_read_only_and_missing_install_path_is_noted() {
        let f = fx();
        installed(&f, &claude_plugins(&f));
        write(&f.home.join("cache/a/agents/code-simplifier.md"), "---\nname: code-simplifier\n---\n");
        write(&f.home.join(".claude/settings.json"), r#"{"enabledPlugins": {"vercel@claude-plugins-official": true}}"#);
        let items = scan(&f.home, Some(&f.proj)).items;
        let v = find(&items, Agent::Claude, "vercel@claude-plugins-official");
        assert_eq!(v.children.len(), 1);
        let c = &v.children[0];
        assert_eq!((c.name.as_str(), c.kind, c.state), ("code-simplifier", Kind::Agent, State::Enabled));
        assert_eq!(c.toggle, Toggle::None("part of plugin vercel@claude-plugins-official; toggle the plugin".into()));
        let mine = find(&items, Agent::Claude, "mine@team");
        assert!(mine.children.is_empty());
        assert!(mine.notes.contains(&"installPath missing".to_string()));
    }

    #[test]
    fn skill_lock_source_is_attached() {
        let f = fx();
        skill(&f.home.join(".agents/skills"), "remotion");
        symlink("../../.agents/skills/remotion", &f.home.join(".claude/skills/remotion"));
        write(
            &f.home.join(".agents/.skill-lock.json"),
            r#"{"skills": {"remotion": {"source": "remotion-dev/skills", "sourceUrl": "https://github.com/remotion-dev/skills.git"}}}"#,
        );
        let items = scan(&f.home, None).items;
        let r = find(&items, Agent::Claude, "remotion");
        assert!(r.source.contains(&("source", "remotion-dev/skills".into())));
        assert!(r.source.contains(&("sourceUrl", "https://github.com/remotion-dev/skills.git".into())));
    }

    #[test]
    fn unreadable_dir_warns_and_keeps_scanning() {
        use std::os::unix::fs::PermissionsExt;
        let f = fx();
        skill(&f.home.join(".claude/skills"), "ok");
        let locked = f.home.join(".cursor/skills");
        fs::create_dir_all(&locked).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let s = scan(&f.home, None);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(s.warnings.iter().any(|w| w.contains(".cursor/skills")), "{:?}", s.warnings);
        find(&s.items, Agent::Claude, "ok");
    }
}
