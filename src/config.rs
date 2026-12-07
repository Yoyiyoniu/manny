use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{CstObject, CstRootNode};

use crate::scan::same_path;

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
pub fn add_disable_entry(path: &Path, id: &str) -> Result<(), String> {
    let root = load(path)?;
    let plugins = root_object(&root, path)?
        .array_value("plugins")
        .ok_or_else(|| err(path, "no \"plugins\" array"))?;
    plugins.append(format!("-{id}").into());
    save(path, &root)
}

/// Quita todas las entradas exactas `"-<id>"` del arreglo `plugins`.
pub fn remove_disable_entries(path: &Path, id: &str) -> Result<(), String> {
    let root = load(path)?;
    let entry = format!("-{id}");
    if let Some(plugins) = root_object(&root, path)?.array_value("plugins") {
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
pub fn remove_plugin_entries(path: &Path, id: &str) -> Result<(), String> {
    let root = load(path)?;
    let disabled = format!("-{id}");
    if let Some(plugins) = root_object(&root, path)?.array_value("plugins") {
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
        let same_project = scope == "user"
            || matches!((text(&entry, "projectPath"), project), (Some(pp), Some(p)) if same_path(Path::new(&pp), p));
        if same_scope && same_project {
            el.remove();
        }
    }
    if list.elements().is_empty() {
        prop.remove();
    }
    save(path, &root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const SETTINGS: &str = r#"{
  // mis hooks
  "hooks": { "Stop": [] },
  "permissions": {
    "deny": ["Agent(Explore)"]
  },
  "enabledPlugins": {
    "vercel@claude-plugins-official": true,
    "appwrite@appwrite": true
  },
  "theme": "dark"
}
"#;

    fn changed_lines(a: &str, b: &str) -> Vec<(String, String)> {
        assert_eq!(a.lines().count(), b.lines().count(), "{b}");
        a.lines().zip(b.lines()).filter(|(x, y)| x != y).map(|(x, y)| (x.into(), y.into())).collect()
    }

    #[test]
    fn set_enabled_plugin_changes_only_that_line() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("settings.json");
        fs::write(&p, SETTINGS).unwrap();
        set_enabled_plugin(&p, "vercel@claude-plugins-official", false).unwrap();
        let after = fs::read_to_string(&p).unwrap();
        assert_eq!(
            changed_lines(SETTINGS, &after),
            [(
                r#"    "vercel@claude-plugins-official": true,"#.into(),
                r#"    "vercel@claude-plugins-official": false,"#.into()
            )]
        );
    }

    #[test]
    fn set_enabled_plugin_creates_file_and_object() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join(".claude/settings.local.json");
        set_enabled_plugin(&p, "x@y", false).unwrap();
        let v = fs::read_to_string(&p).unwrap();
        assert!(v.contains(r#""enabledPlugins""#) && v.contains(r#""x@y": false"#), "{v}");

        let q = t.path().join("s.json");
        fs::write(&q, "{\n  \"theme\": \"dark\"\n}\n").unwrap();
        set_enabled_plugin(&q, "x@y", true).unwrap();
        let v = fs::read_to_string(&q).unwrap();
        assert!(v.contains("\"theme\": \"dark\"") && v.contains(r#""x@y": true"#), "{v}");
    }

    const OC: &str = "{\n  // plugins de npm\n  \"plugins\": [\"opencode-foo\"],\n  \"theme\": \"x\",\n}\n";

    #[test]
    fn disable_entry_round_trip_keeps_comments() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("opencode.jsonc");
        fs::write(&p, OC).unwrap();
        add_disable_entry(&p, "opencode-foo").unwrap();
        let v = fs::read_to_string(&p).unwrap();
        assert!(v.contains(r#"["opencode-foo", "-opencode-foo"]"#), "{v}");
        assert!(v.contains("// plugins de npm"));
        remove_disable_entries(&p, "opencode-foo").unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), OC);
    }

    #[test]
    fn invalid_json_is_not_written() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("opencode.json");
        fs::write(&p, "{ \"plugins\": [").unwrap();
        let e = add_disable_entry(&p, "x").unwrap_err();
        assert!(e.contains("opencode.json"), "{e}");
        assert!(set_enabled_plugin(&p, "x", true).is_err());
        assert_eq!(fs::read_to_string(&p).unwrap(), "{ \"plugins\": [");
    }

    #[test]
    fn remove_enabled_plugin_drops_only_that_key() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("settings.json");
        fs::write(&p, SETTINGS).unwrap();
        remove_enabled_plugin(&p, "vercel@claude-plugins-official").unwrap();
        let want = SETTINGS.replace("    \"vercel@claude-plugins-official\": true,\n", "");
        assert_eq!(fs::read_to_string(&p).unwrap(), want);
        let missing = t.path().join("nope.json");
        remove_enabled_plugin(&missing, "x").unwrap();
        assert!(!missing.exists(), "no crea archivos");
    }

    #[test]
    fn remove_plugin_entries_drops_id_and_its_disable_entry() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("opencode.json");
        fs::write(&p, r#"{"plugins": ["opencode-foo", "-opencode-foo", "otro"]}"#).unwrap();
        remove_plugin_entries(&p, "opencode-foo").unwrap();
        // jsonc-parser deja el espacio que seguía a la coma del primer elemento: `[ "otro"]`.
        let compact: String = fs::read_to_string(&p).unwrap().split_whitespace().collect();
        assert_eq!(compact, r#"{"plugins":["otro"]}"#);
    }

    #[test]
    fn remove_installed_plugin_by_scope_and_project() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("installed_plugins.json");
        let json = r#"{
  "version": 2,
  "plugins": {
    "peek@better": [
      { "scope": "user", "installPath": "/c/a" },
      { "scope": "local", "projectPath": "/repo", "installPath": "/c/a" }
    ],
    "otro@x": [{ "scope": "user", "installPath": "/c/b" }]
  }
}
"#;
        fs::write(&p, json).unwrap();
        remove_installed_plugin(&p, "peek@better", "local", Some(Path::new("/otro-repo"))).unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), json, "otro projectPath: no se toca");
        remove_installed_plugin(&p, "peek@better", "user", None).unwrap();
        let v = fs::read_to_string(&p).unwrap();
        assert!(!v.contains(r#""scope": "user", "installPath": "/c/a""#) && v.contains(r#""projectPath": "/repo""#), "{v}");
        remove_installed_plugin(&p, "peek@better", "local", Some(Path::new("/repo"))).unwrap();
        let v = fs::read_to_string(&p).unwrap();
        assert!(!v.contains("peek@better") && v.contains("otro@x"), "{v}");
    }
}
