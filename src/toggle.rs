use std::fs;
use std::path::{Path, PathBuf};

use crate::agents::claude_plugin_state;
use crate::config;
use crate::model::{Item, Scope, State, Toggle, tilde};
use crate::scan::PARK;
use crate::trash;

/// Todas las bases con carpeta `.disabled/`, globales y de proyecto.
pub fn bases(home: &Path, project: Option<&Path>) -> Vec<PathBuf> {
    bases_with(home, project, &crate::agents::current())
}

pub(crate) fn bases_with(home: &Path, project: Option<&Path>, registry: &crate::agents::Registry) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = registry.base_dirs(Scope::Global).into_iter().map(|b| home.join(b)).collect();
    if let Some(p) = project {
        v.extend(registry.base_dirs(Scope::Project).into_iter().map(|b| p.join(b)));
    }
    v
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

/// Elimina `item`: sus archivos van a la papelera (todo o nada) y los plugins por config salen de su config.
pub fn delete(item: &Item, home: &Path, project: Option<&Path>, trash_dir: Option<&Path>) -> Result<(), String> {
    match &item.toggle {
        Toggle::Files(members) => trash_all(members, trash_dir),
        // Un symlink roto no es grupo: solo se manda el link, no lo que apuntaba.
        Toggle::None(_) if item.state == State::Broken => trash_all(std::slice::from_ref(&item.path), trash_dir),
        Toggle::None(reason) => Err(reason.clone()),
        Toggle::ClaudePlugin { settings, key, scope } => {
            // Primero el settings (el que más fácil está roto a mano): si falla, no queda nada a medias.
            config::remove_enabled_plugin(settings, key)?;
            config::remove_installed_plugin(&home.join(".claude/plugins/installed_plugins.json"), key, scope, project)
        }
        Toggle::ConfigPlugin { config: file, key, id } => config::remove_plugin_entries(file, key, id),
    }
}

/// Activa o desactiva `item`. `Ok(Some(msg))` = hecho, con un aviso para la barra.
pub fn apply(item: &Item, home: &Path, project: Option<&Path>) -> Result<Option<String>, String> {
    let enable = item.state == State::Disabled;
    match &item.toggle {
        Toggle::None(reason) => Err(reason.clone()),
        Toggle::Files(members) => {
            let b = bases(home, project);
            let pairs: Vec<(PathBuf, PathBuf)> =
                members.iter().filter_map(|m| Some((m.clone(), if enable { unpark(m, &b) } else { park(m, &b) }?))).collect();
            move_all(&pairs, home).map(|()| None)
        }
        Toggle::ClaudePlugin { settings, key, .. } => {
            config::set_enabled_plugin(settings, key, enable)?;
            let registry = crate::agents::current();
            let def = registry.def(item.agent).ok_or_else(|| format!("unknown agent: {:?}", item.agent))?;
            let (now, winner) = claude_plugin_state(home, project, key, def);
            let by = winner.map(|w| tilde(&w, home)).unwrap_or_default();
            Ok((now != enable).then(|| format!("still {} by {by}", if now { "enabled" } else { "disabled" })))
        }
        Toggle::ConfigPlugin { config: file, key, id } => {
            if enable {
                config::remove_disable_entries(file, key, id)?;
            } else {
                config::add_disable_entry(file, key, id)?;
            }
            Ok(None)
        }
    }
}

/// La base con el prefijo más largo que contiene `path`, y el resto de la ruta.
fn split<'a>(path: &'a Path, bases: &'a [PathBuf]) -> Option<(&'a Path, &'a Path)> {
    bases
        .iter()
        .filter_map(|b| Some((b.as_path(), path.strip_prefix(b).ok()?)))
        .filter(|(_, rest)| !rest.as_os_str().is_empty())
        .max_by_key(|(b, _)| b.as_os_str().len())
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

/// Manda todas las rutas a la papelera o ninguna: si una falla, devuelve las anteriores.
fn trash_all(paths: &[PathBuf], trash_dir: Option<&Path>) -> Result<(), String> {
    for p in paths {
        fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    let mut done: Vec<trash::Trashed> = vec![];
    for p in paths {
        match trash::trash(p, trash_dir) {
            Ok(t) => done.push(t),
            Err(mut msg) => {
                for t in done.iter().rev() {
                    if let Err(e) = trash::untrash(t) {
                        msg += &format!("; {e}");
                    }
                }
                return Err(msg);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
