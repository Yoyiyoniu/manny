use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{CstObject, CstRootNode};

use crate::scan::same_path;

/// Escribe `enabledPlugins[key] = on`, creando archivo y objeto si faltan. Solo cambia ese nodo.
pub fn set_enabled_plugin(path: &Path, key: &str, on: bool) -> Result<(), String> {
    let root = load(path)?;
    let plugins = root_object(&root, path)?.object_value_or_set("enabledPlugins");
    match plugins.get(key) {
        Some(prop) => prop.set_value(on.into()),
        None => {
            plugins.append(key, on.into());
        }
    }
    save(path, &root)
}

/// Agrega `"-<id>"` al final del arreglo `plugins`.
pub fn add_disable_entry(path: &Path, key: &str, id: &str) -> Result<(), String> {
    let root = load(path)?;
    let plugins = root_object(&root, path)?.array_value(key).ok_or_else(|| err(path, format!("no \"{key}\" array")))?;
    plugins.append(format!("-{id}").into());
    save(path, &root)
}

/// Quita todas las entradas exactas `"-<id>"` del arreglo `plugins`.
pub fn remove_disable_entries(path: &Path, key: &str, id: &str) -> Result<(), String> {
    let root = load(path)?;
    let entry = format!("-{id}");
    if let Some(plugins) = root_object(&root, path)?.array_value(key) {
        for el in plugins.elements() {
            if el.as_string_lit().and_then(|s| s.decoded_value().ok()).as_deref() == Some(entry.as_str()) {
                el.remove();
            }
        }
    }
    save(path, &root)
}

/// Quita `enabledPlugins[key]`. Sin archivo o sin clave no hace nada.
pub fn remove_enabled_plugin(path: &Path, key: &str) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let root = load(path)?;
    if let Some(prop) = root_object(&root, path)?.object_value("enabledPlugins").and_then(|ep| ep.get(key)) {
        prop.remove();
        save(path, &root)?;
    }
    Ok(())
}

/// Quita del arreglo `plugins` todas las entradas `<id>` y `-<id>`.
pub fn remove_plugin_entries(path: &Path, key: &str, id: &str) -> Result<(), String> {
    let root = load(path)?;
    let disabled = format!("-{id}");
    if let Some(plugins) = root_object(&root, path)?.array_value(key) {
        for el in plugins.elements() {
            let value = el.as_string_lit().and_then(|s| s.decoded_value().ok());
            if value.as_deref().is_some_and(|v| v == id || v == disabled) {
                el.remove();
            }
        }
    }
    save(path, &root)
}

/// Quita de `installed_plugins.json` la entrada de `key` con ese scope (y `projectPath`,
/// en `project`/`local`). Si el arreglo queda vacío, quita la clave.
pub fn remove_installed_plugin(path: &Path, key: &str, scope: &str, project: Option<&Path>) -> Result<(), String> {
    let root = load(path)?;
    let Some(prop) = root_object(&root, path)?.object_value("plugins").and_then(|p| p.get(key)) else { return Ok(()) };
    let Some(list) = prop.value().and_then(|v| v.as_array()) else { return Ok(()) };
    let text = |o: &CstObject, k: &str| o.get(k)?.value()?.as_string_lit()?.decoded_value().ok();
    for el in list.elements() {
        let Some(entry) = el.as_object() else { continue };
        let same_scope = text(&entry, "scope").as_deref() == Some(scope);
        let same_project =
            scope == "user" || matches!((text(&entry, "projectPath"), project), (Some(pp), Some(p)) if same_path(Path::new(&pp), p));
        if same_scope && same_project {
            el.remove();
        }
    }
    if list.elements().is_empty() {
        prop.remove();
    }
    save(path, &root)
}

fn err(path: &Path, e: impl std::fmt::Display) -> String {
    format!("{}: {e}", path.display())
}

/// Lee y parsea; archivo ausente = documento vacío. JSON inválido aborta sin escribir.
fn load(path: &Path) -> Result<CstRootNode, String> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        Err(e) => return Err(err(path, e)),
    };
    CstRootNode::parse(&text, &ParseOptions::default()).map_err(|e| err(path, e))
}

fn root_object(root: &CstRootNode, path: &Path) -> Result<CstObject, String> {
    match root.value() {
        None => Ok(root.object_value_or_set()),
        Some(_) => root.object_value().ok_or_else(|| err(path, "top-level value is not an object")),
    }
}

fn save(path: &Path, root: &CstRootNode) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| err(dir, e))?;
    }
    fs::write(path, root.to_string()).map_err(|e| err(path, e))
}

#[cfg(test)]
mod tests;
