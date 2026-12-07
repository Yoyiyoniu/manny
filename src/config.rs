use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{CstObject, CstRootNode};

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
}
