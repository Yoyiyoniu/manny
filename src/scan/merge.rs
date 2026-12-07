use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use super::files::is_symlink;
use crate::model::{Agent, Item, State, Toggle};
use crate::toggle::{park, unpark};

pub fn same_path(a: &Path, b: &Path) -> bool {
    a == b || a.canonicalize().is_ok_and(|a| a == b)
}

pub(super) fn sort(items: &mut [Item]) {
    let agent_ix = |a: Agent| Agent::ALL.iter().position(|x| *x == a);
    items.sort_by_key(|i| (agent_ix(i.agent), i.kind, i.name.to_lowercase()));
}

/// Ruta real de `p`. Un symlink estacionado se resuelve contra su ruta original
/// y, si ese destino no existe, contra el equivalente estacionado del destino.
pub(super) fn real_of(p: &Path, bases: &[PathBuf]) -> Option<PathBuf> {
    let orig = unpark(p, bases).filter(|_| is_symlink(p));
    let Some(orig) = orig else { return p.canonicalize().ok() };
    let target = normalize(&orig.parent()?.join(fs::read_link(p).ok()?));
    let target = if target.exists() { target } else { park(&target, bases).filter(|t| t.exists())? };
    target.canonicalize().ok()
}

/// Grupos de elementos compartidos: todas las rutas escaneadas (de todas las pestañas) que
/// resuelven a la misma ruta real, más esa ruta real si está dentro de una base conocida.
pub(super) fn link_groups(items: &mut [Item], bases: &[PathBuf]) {
    let movable = |i: &Item| matches!(i.toggle, Toggle::Files(_)) && i.state != State::Broken;
    let mut resolved: HashMap<PathBuf, Option<PathBuf>> = HashMap::new();
    for item in items.iter().filter(|i| movable(i)) {
        for p in &item.paths {
            resolved.entry(p.clone()).or_insert_with(|| real_of(p, bases));
        }
    }
    let mut groups: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    for item in items.iter().filter(|i| movable(i)) {
        for p in &item.paths {
            if let Some(Some(k)) = resolved.get(p) {
                groups.entry(k.clone()).or_default().push(p.clone());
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
            match resolved.get(p).cloned().flatten() {
                Some(k) => m.extend(groups[&k].iter().cloned()),
                None => m.push(p.clone()),
            }
        }
        m.sort();
        m.dedup();
        item.toggle = Toggle::Files(m);
    }
}

pub(super) fn merge_key(item: &Item) -> PathBuf {
    item.real.clone().unwrap_or_else(|| item.path.clone())
}

/// Junta en una fila los items del mismo agente que resuelven a la misma ruta real.
pub(super) fn merge(found: Vec<(PathBuf, Item)>) -> Vec<Item> {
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
