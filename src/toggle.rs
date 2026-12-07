use std::fs;
use std::path::{Path, PathBuf};

use crate::config;
use crate::model::{Item, State, Toggle, tilde};
use crate::scan::{GLOBAL_BASES, PARK, PROJECT_BASES, claude_plugin_state};
use crate::trash;

/// Las diez bases con carpeta `.disabled/` (cinco globales y cinco de proyecto).
pub fn bases(home: &Path, project: Option<&Path>) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = GLOBAL_BASES.iter().map(|b| home.join(b)).collect();
    if let Some(p) = project {
        v.extend(PROJECT_BASES.iter().map(|b| p.join(b)));
    }
    v
}

/// La base con el prefijo más largo que contiene `path`, y el resto de la ruta.
fn split<'a>(path: &'a Path, bases: &'a [PathBuf]) -> Option<(&'a Path, &'a Path)> {
    bases
        .iter()
        .filter_map(|b| Some((b.as_path(), path.strip_prefix(b).ok()?)))
        .filter(|(_, rest)| !rest.as_os_str().is_empty())
        .max_by_key(|(b, _)| b.as_os_str().len())
}

/// `<base>/<rel>` → `<base>/.disabled/<rel>`. `None` si no está en una base o ya está estacionado.
pub fn park(path: &Path, bases: &[PathBuf]) -> Option<PathBuf> {
    let (base, rest) = split(path, bases)?;
    (!rest.starts_with(PARK)).then(|| base.join(PARK).join(rest))
}

/// `<base>/.disabled/<rel>` → `<base>/<rel>`. `None` si no está estacionado.
pub fn unpark(path: &Path, bases: &[PathBuf]) -> Option<PathBuf> {
    let (base, rest) = split(path, bases)?;
    let rest = rest.strip_prefix(PARK).ok()?;
    (!rest.as_os_str().is_empty()).then(|| base.join(rest))
}

/// Mueve todos los pares o ninguno: prevalida conflictos y deshace en orden inverso si un rename falla.
fn move_all(pairs: &[(PathBuf, PathBuf)], home: &Path) -> Result<(), String> {
    let t = |p: &Path| tilde(p, home);
    for (src, dst) in pairs {
        if fs::symlink_metadata(dst).is_ok() {
            return Err(format!("conflict: {} already exists (from {})", t(dst), t(src)));
        }
    }
    for (_, dst) in pairs {
        if let Some(dir) = dst.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", t(dir)))?;
        }
    }
    let mut done: Vec<&(PathBuf, PathBuf)> = vec![];
    for pair in pairs {
        let (src, dst) = pair;
        if let Err(e) = fs::rename(src, dst) {
            let mut msg = format!("{}: {e}", t(src));
            for (s, d) in done.iter().rev() {
                if let Err(e) = fs::rename(d, s) {
                    msg += &format!("; could not restore {} (now at {}): {e}", t(s), t(d));
                }
            }
            return Err(msg);
        }
        done.push(pair);
    }
    Ok(())
}

/// Elimina `item`: sus archivos van a la papelera (todo o nada) y los plugins por config salen de su config.
pub fn delete(item: &Item, home: &Path, project: Option<&Path>, trash_dir: &Path) -> Result<(), String> {
    match &item.toggle {
        Toggle::Files(members) => trash_all(members, trash_dir, home),
        // Un symlink roto no es grupo: solo se manda el link, no lo que apuntaba.
        Toggle::None(_) if item.state == State::Broken => trash_all(std::slice::from_ref(&item.path), trash_dir, home),
        Toggle::None(reason) => Err(reason.clone()),
        Toggle::ClaudePlugin { settings, key, scope } => {
            // Primero el settings (el que más fácil está roto a mano): si falla, no queda nada a medias.
            config::remove_enabled_plugin(settings, key)?;
            config::remove_installed_plugin(&home.join(".claude/plugins/installed_plugins.json"), key, scope, project)
        }
        Toggle::OpencodePlugin { config: file, id } => config::remove_plugin_entries(file, id),
    }
}

/// Manda todas las rutas a la papelera o ninguna: si una falla, devuelve las anteriores.
fn trash_all(paths: &[PathBuf], trash_dir: &Path, home: &Path) -> Result<(), String> {
    let mut done = vec![];
    for p in paths {
        match trash::trash(p, trash_dir) {
            Ok(t) => done.push(t),
            Err(mut msg) => {
                for t in done.iter().rev() {
                    if let Err(e) = trash::untrash(t) {
                        msg += &format!("; could not restore {} (now at {}): {e}", tilde(&t.original, home), tilde(&t.file, home));
                    }
                }
                return Err(msg);
            }
        }
    }
    Ok(())
}

/// Activa o desactiva `item`. `Ok(Some(msg))` = hecho, con un aviso para la barra.
pub fn apply(item: &Item, home: &Path, project: Option<&Path>) -> Result<Option<String>, String> {
    let enable = item.state == State::Disabled;
    match &item.toggle {
        Toggle::None(reason) => Err(reason.clone()),
        Toggle::Files(members) => {
            let b = bases(home, project);
            let pairs: Vec<(PathBuf, PathBuf)> = members
                .iter()
                .filter_map(|m| Some((m.clone(), if enable { unpark(m, &b) } else { park(m, &b) }?)))
                .collect();
            move_all(&pairs, home).map(|()| None)
        }
        Toggle::ClaudePlugin { settings, key, .. } => {
            config::set_enabled_plugin(settings, key, enable)?;
            let (now, winner) = claude_plugin_state(home, project, key);
            let by = winner.map(|w| tilde(&w, home)).unwrap_or_default();
            Ok((now != enable).then(|| format!("still {} by {by}", if now { "enabled" } else { "disabled" })))
        }
        Toggle::OpencodePlugin { config: file, id } => {
            if enable {
                config::remove_disable_entries(file, id)?;
            } else {
                config::add_disable_entry(file, id)?;
            }
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Agent, State};
    use crate::scan::scan;
    use crate::scan::tests::{find, fx, skill, symlink, write};
    use std::fs;

    #[test]
    fn park_and_unpark_round_trip_in_all_ten_bases() {
        let (home, proj) = (Path::new("/h"), Path::new("/h/repo"));
        let b = bases(home, Some(proj));
        assert_eq!(b.len(), 10);
        for base in [".claude", ".config/opencode", ".cursor", ".agents", ".codex"] {
            let p = home.join(base).join("skills/x");
            let parked = home.join(base).join(".disabled/skills/x");
            assert_eq!(park(&p, &b), Some(parked.clone()));
            assert_eq!(unpark(&parked, &b), Some(p.clone()));
            assert_eq!(park(&parked, &b), None, "ya estacionado");
            assert_eq!(unpark(&p, &b), None, "no estacionado");
        }
        for base in [".claude", ".opencode", ".cursor", ".agents", ".codex"] {
            let p = proj.join(base).join("commands/deploy.md");
            let parked = proj.join(base).join(".disabled/commands/deploy.md");
            assert_eq!(park(&p, &b), Some(parked.clone()));
            assert_eq!(unpark(&parked, &b), Some(p));
        }
        assert_eq!(park(Path::new("/otro/x"), &b), None);
    }

    /// ~/.agents/skills/find-skills + symlinks desde Claude y Cursor.
    fn shared(f: &crate::scan::tests::Fx) {
        skill(&f.home.join(".agents/skills"), "find-skills");
        symlink("../../.agents/skills/find-skills", &f.home.join(".claude/skills/find-skills"));
        symlink("../../.agents/skills/find-skills", &f.home.join(".cursor/skills/find-skills"));
    }

    #[test]
    fn shared_skill_group_moves_real_dir_and_every_link() {
        let f = fx();
        shared(&f);
        let items = scan(&f.home, None).items;
        apply(find(&items, Agent::Claude, "find-skills"), &f.home, None).unwrap();
        for base in [".agents", ".claude", ".cursor"] {
            assert!(!f.home.join(base).join("skills/find-skills").exists());
            let parked = f.home.join(base).join(".disabled/skills/find-skills");
            assert!(fs::symlink_metadata(&parked).is_ok(), "{parked:?}");
        }
        assert_eq!(
            fs::read_link(f.home.join(".claude/.disabled/skills/find-skills")).unwrap(),
            Path::new("../../.agents/skills/find-skills"),
            "el texto del symlink no cambia"
        );

        // El grupo estacionado se reconoce como grupo, no como symlink roto.
        let items = scan(&f.home, None).items;
        let c = find(&items, Agent::Claude, "find-skills");
        assert_eq!(c.state, State::Disabled);
        assert_eq!(c.description.as_deref(), Some("d find-skills"));

        apply(find(&items, Agent::Cursor, "find-skills"), &f.home, None).unwrap();
        for base in [".agents", ".claude", ".cursor"] {
            assert!(f.home.join(base).join("skills/find-skills/SKILL.md").is_file(), "{base}");
        }
    }

    #[test]
    fn link_to_folder_outside_bases_moves_only_links() {
        let f = fx();
        skill(&f.home.join("dev/mis-skills"), "x");
        symlink("../../dev/mis-skills/x", &f.home.join(".claude/skills/x"));
        let items = scan(&f.home, None).items;
        apply(find(&items, Agent::Claude, "x"), &f.home, None).unwrap();
        assert!(f.home.join("dev/mis-skills/x/SKILL.md").is_file());
        assert!(fs::symlink_metadata(f.home.join(".claude/.disabled/skills/x")).is_ok());
    }

    #[test]
    fn simple_items_move_to_parking_and_back() {
        let f = fx();
        write(&f.home.join(".claude/agents/reviewer.md"), "");
        write(&f.proj.join(".opencode/commands/deploy.md"), "");
        let items = scan(&f.home, Some(&f.proj)).items;
        apply(find(&items, Agent::Claude, "reviewer"), &f.home, Some(&f.proj)).unwrap();
        apply(find(&items, Agent::OpenCode, "deploy"), &f.home, Some(&f.proj)).unwrap();
        assert!(f.home.join(".claude/.disabled/agents/reviewer.md").is_file());
        assert!(!f.home.join(".claude/agents/reviewer.md").exists());
        assert!(f.proj.join(".opencode/.disabled/commands/deploy.md").is_file());

        let items = scan(&f.home, Some(&f.proj)).items;
        apply(find(&items, Agent::Claude, "reviewer"), &f.home, Some(&f.proj)).unwrap();
        assert!(f.home.join(".claude/agents/reviewer.md").is_file());
    }

    #[test]
    fn conflict_aborts_without_moving() {
        let f = fx();
        skill(&f.home.join(".claude/.disabled/skills"), "tdd");
        let items = scan(&f.home, None).items;
        let parked = find(&items, Agent::Claude, "tdd").clone();
        skill(&f.home.join(".claude/skills"), "tdd");
        let e = apply(&parked, &f.home, None).unwrap_err();
        assert_eq!(e, "conflict: ~/.claude/skills/tdd already exists (from ~/.claude/.disabled/skills/tdd)");
        assert!(f.home.join(".claude/.disabled/skills/tdd/SKILL.md").is_file());
    }

    #[test]
    fn failed_move_rolls_back_previous_ones() {
        use std::os::unix::fs::PermissionsExt;
        let f = fx();
        shared(&f);
        let items = scan(&f.home, None).items;
        let item = find(&items, Agent::Claude, "find-skills").clone();
        // Se mueve en orden .agents, .claude, .cursor: el tercero falla.
        let locked = f.home.join(".cursor/skills");
        fs::create_dir_all(f.home.join(".cursor/.disabled/skills")).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
        let r = apply(&item, &f.home, None);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(r.is_err());
        for base in [".agents", ".claude", ".cursor"] {
            assert!(f.home.join(base).join("skills/find-skills/SKILL.md").is_file(), "{base} restaurado");
            assert!(fs::symlink_metadata(f.home.join(base).join(".disabled/skills/find-skills")).is_err());
        }
    }

    fn claude_user_plugin(f: &crate::scan::tests::Fx) {
        let a = f.home.join("cache/a");
        fs::create_dir_all(&a).unwrap();
        write(
            &f.home.join(".claude/plugins/installed_plugins.json"),
            &format!(r#"{{"plugins": {{"vercel@o": [{{"scope": "user", "installPath": "{}"}}]}}}}"#, a.display()),
        );
        write(&f.home.join(".claude/settings.json"), "{\n  \"enabledPlugins\": {\n    \"vercel@o\": true\n  }\n}\n");
    }

    #[test]
    fn claude_plugin_toggle_writes_its_scope_settings() {
        let f = fx();
        claude_user_plugin(&f);
        let items = scan(&f.home, Some(&f.proj)).items;
        assert_eq!(apply(find(&items, Agent::Claude, "vercel@o"), &f.home, Some(&f.proj)), Ok(None));
        assert!(fs::read_to_string(f.home.join(".claude/settings.json")).unwrap().contains("\"vercel@o\": false"));
    }

    #[test]
    fn claude_plugin_still_enabled_by_higher_precedence_file() {
        let f = fx();
        claude_user_plugin(&f);
        write(&f.proj.join(".claude/settings.json"), r#"{"enabledPlugins": {"vercel@o": true}}"#);
        let items = scan(&f.home, Some(&f.proj)).items;
        let msg = apply(find(&items, Agent::Claude, "vercel@o"), &f.home, Some(&f.proj)).unwrap();
        assert_eq!(msg, Some(format!("still enabled by {}", f.proj.join(".claude/settings.json").display())));
    }

    #[test]
    fn opencode_config_plugin_toggle() {
        let f = fx();
        let cfg = f.home.join(".config/opencode/opencode.json");
        write(&cfg, r#"{"plugins": ["opencode-foo"]}"#);
        let items = scan(&f.home, None).items;
        apply(find(&items, Agent::OpenCode, "opencode-foo"), &f.home, None).unwrap();
        assert_eq!(fs::read_to_string(&cfg).unwrap(), r#"{"plugins": ["opencode-foo", "-opencode-foo"]}"#);
        let items = scan(&f.home, None).items;
        apply(find(&items, Agent::OpenCode, "opencode-foo"), &f.home, None).unwrap();
        assert_eq!(fs::read_to_string(&cfg).unwrap(), r#"{"plugins": ["opencode-foo"]}"#);
    }

    fn trashed(f: &crate::scan::tests::Fx) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(f.home.join(".local/share/Trash/files"))
            .map(|rd| rd.map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    fn del(f: &crate::scan::tests::Fx, agent: Agent, name: &str) -> Result<(), String> {
        let items = scan(&f.home, Some(&f.proj)).items;
        delete(find(&items, agent, name), &f.home, Some(&f.proj), &f.home.join(".local/share/Trash"))
    }

    #[test]
    fn delete_shared_skill_trashes_the_whole_group() {
        let f = fx();
        shared(&f);
        del(&f, Agent::Claude, "find-skills").unwrap();
        for base in [".agents", ".claude", ".cursor"] {
            assert!(fs::symlink_metadata(f.home.join(base).join("skills/find-skills")).is_err(), "{base}");
        }
        assert_eq!(trashed(&f), ["find-skills", "find-skills.2", "find-skills.3"]);
        assert!(!scan(&f.home, None).items.iter().any(|i| i.name == "find-skills"));
    }

    #[test]
    fn delete_parked_items_and_broken_links() {
        let f = fx();
        skill(&f.home.join(".claude/.disabled/skills"), "tdd");
        symlink("/nonexistent/x", &f.home.join(".claude/skills/rota"));
        del(&f, Agent::Claude, "tdd").unwrap();
        del(&f, Agent::Claude, "rota").unwrap();
        assert!(!f.home.join(".claude/.disabled/skills/tdd").exists());
        assert!(fs::symlink_metadata(f.home.join(".claude/skills/rota")).is_err());
        assert_eq!(trashed(&f), ["rota", "tdd"]);
    }

    #[test]
    fn delete_local_plugins_trashes_their_folder() {
        let f = fx();
        write(&f.home.join(".cursor/plugins/local/123/plugin.json"), r#"{"name": "my-local"}"#);
        del(&f, Agent::Cursor, "my-local").unwrap();
        assert!(!f.home.join(".cursor/plugins/local/123").exists());
        assert_eq!(trashed(&f), ["123"]);
    }

    #[test]
    fn delete_claude_plugin_edits_config_and_keeps_install_path() {
        let f = fx();
        claude_user_plugin(&f);
        del(&f, Agent::Claude, "vercel@o").unwrap();
        assert!(!fs::read_to_string(f.home.join(".claude/plugins/installed_plugins.json")).unwrap().contains("vercel@o"));
        assert!(!fs::read_to_string(f.home.join(".claude/settings.json")).unwrap().contains("vercel@o"));
        assert!(f.home.join("cache/a").is_dir(), "installPath no se toca");
        assert!(trashed(&f).is_empty());
    }

    #[test]
    fn delete_claude_plugin_with_broken_settings_changes_nothing() {
        let f = fx();
        claude_user_plugin(&f);
        let installed = f.home.join(".claude/plugins/installed_plugins.json");
        let before = fs::read_to_string(&installed).unwrap();
        let items = scan(&f.home, None).items;
        let item = find(&items, Agent::Claude, "vercel@o").clone();
        fs::write(f.home.join(".claude/settings.json"), "{ roto").unwrap();
        assert!(delete(&item, &f.home, None, &f.home.join(".local/share/Trash")).is_err());
        assert_eq!(fs::read_to_string(&installed).unwrap(), before, "installed_plugins.json intacto");
    }

    #[test]
    fn delete_opencode_config_plugin() {
        let f = fx();
        let cfg = f.home.join(".config/opencode/opencode.json");
        write(&cfg, r#"{"plugins": ["otro", "opencode-foo", "-opencode-foo"]}"#);
        del(&f, Agent::OpenCode, "opencode-foo").unwrap();
        assert_eq!(fs::read_to_string(&cfg).unwrap(), r#"{"plugins": ["otro"]}"#);
    }

    #[test]
    fn failed_delete_puts_everything_back() {
        use std::os::unix::fs::PermissionsExt;
        let f = fx();
        shared(&f);
        let items = scan(&f.home, None).items;
        let item = find(&items, Agent::Claude, "find-skills").clone();
        // Se mueven en orden .agents, .claude, .cursor: el tercero falla.
        let locked = f.home.join(".cursor/skills");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
        let bin = f.home.join(".local/share/Trash");
        let r = delete(&item, &f.home, None, &bin);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(r.is_err());
        for base in [".agents", ".claude", ".cursor"] {
            assert!(f.home.join(base).join("skills/find-skills/SKILL.md").is_file(), "{base} restaurado");
        }
        assert!(trashed(&f).is_empty());
        assert_eq!(fs::read_dir(bin.join("info")).unwrap().count(), 0, "sin .trashinfo huérfanos");
    }

    #[test]
    fn plugin_children_cannot_be_toggled() {
        let f = fx();
        claude_user_plugin(&f);
        write(&f.home.join("cache/a/skills/frontend-design/SKILL.md"), "");
        let items = scan(&f.home, None).items;
        let child = &find(&items, Agent::Claude, "vercel@o").children[0];
        let e = apply(child, &f.home, None).unwrap_err();
        assert_eq!(e, "part of plugin vercel@o; toggle the plugin");
        assert!(f.home.join("cache/a/skills/frontend-design/SKILL.md").is_file());
    }
}
