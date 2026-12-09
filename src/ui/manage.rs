use std::path::PathBuf;

use super::{Action, App, Group};
use crate::model::{Item, State, Toggle};

impl App {
    pub(super) fn group_matches(&self, g: &Group) -> bool {
        g.members.iter().any(|&m| self.matches(&self.items[m]))
    }

    pub(super) fn toggle_union(&self, g: &Group) -> Option<Item> {
        let members = self.members(g);
        let state = if members.iter().any(|&m| self.items[m].state == State::Disabled) { State::Disabled } else { State::Enabled };
        let mut paths: Vec<PathBuf> = vec![];
        for &m in &members {
            let it = &self.items[m];
            if it.state == state
                && let Toggle::Files(p) = &it.toggle
            {
                paths.extend(p.iter().cloned());
            }
        }
        paths.sort();
        paths.dedup();
        let first = *members.first()?;
        (!paths.is_empty()).then(|| self.group_item(g, first, state, paths.clone(), Toggle::Files(paths)))
    }

    fn delete_union(&self, g: &Group) -> Item {
        let members = self.members(g);
        let mut paths: Vec<PathBuf> = vec![];
        for &m in &members {
            let it = &self.items[m];
            match &it.toggle {
                Toggle::Files(p) => paths.extend(p.iter().cloned()),
                Toggle::None(_) if it.state == State::Broken => paths.push(it.path.clone()),
                Toggle::None(_) | Toggle::ClaudePlugin { .. } | Toggle::ConfigPlugin { .. } => {}
            }
        }
        paths.sort();
        paths.dedup();
        let first = members.first().copied().unwrap_or(g.members[0]);
        let toggle = if paths.is_empty() { Toggle::None("nothing to delete".into()) } else { Toggle::Files(paths.clone()) };
        self.group_item(g, first, self.items[first].state, paths, toggle)
    }

    fn group_item(&self, g: &Group, first: usize, state: State, paths: Vec<PathBuf>, toggle: Toggle) -> Item {
        let it = &self.items[first];
        Item {
            id: g.id.clone(),
            agent: it.agent,
            kind: g.kind,
            scope: it.scope,
            name: g.name.clone(),
            description: None,
            version: None,
            path: it.path.clone(),
            paths,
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

    pub(super) fn resolve_item(&self, id: &str, action: Action) -> Option<Item> {
        if let Some(it) = self.items.iter().find(|i| i.id == id) {
            return Some(it.clone());
        }
        let g = self.groups.iter().find(|g| g.id == id)?;
        match action {
            Action::Toggle => self.toggle_union(g),
            Action::Delete => Some(self.delete_union(g)),
        }
    }
}
