use super::{App, Group, Mark, Row, Sort, tab_agents};
use crate::model::{Agent, Item, Kind, State};

impl App {
    fn members_for(&self, g: &Group, agent: Option<Agent>) -> Vec<usize> {
        g.members.iter().copied().filter(|&m| agent.is_none_or(|a| self.items[m].agent == a)).collect()
    }

    pub(super) fn members(&self, g: &Group) -> Vec<usize> {
        let mut members = self.members_for(g, self.agent());
        members.sort_by_key(|&m| match self.items[m].state {
            State::Enabled => 0,
            State::Disabled => 1,
            State::Broken => 2,
        });
        members
    }

    pub(super) fn mark(&self, members: &[usize]) -> Mark {
        let count = |state: State| members.iter().filter(|&&m| self.items[m].state == state).count();
        let (on, off) = (count(State::Enabled), count(State::Disabled));
        if on + off < members.len() {
            Mark::Broken
        } else if off == 0 {
            Mark::On
        } else if on == 0 {
            Mark::Off
        } else {
            Mark::Mixed
        }
    }

    pub(super) fn rows(&self) -> Vec<Row> {
        let agent = self.agent();
        let filtering = !self.filter.is_empty();
        let mut out = vec![];
        for kind in Kind::ALL {
            let mut groups: Vec<(usize, Vec<usize>)> = (0..self.groups.len())
                .filter(|&g| self.groups[g].kind == kind)
                .map(|g| (g, self.members(&self.groups[g])))
                .filter(|(g, members)| !members.is_empty() && self.group_matches(&self.groups[*g]))
                .collect();
            groups.sort_by_cached_key(|(g, members)| self.group_sort_key(&self.groups[*g], members));
            let mut items: Vec<usize> = if kind == Kind::Plugin {
                (0..self.items.len())
                    .filter(|&n| {
                        let i = &self.items[n];
                        i.kind == Kind::Plugin && self.in_tab(i) && self.matches(i)
                    })
                    .collect()
            } else {
                vec![]
            };
            items.sort_by_cached_key(|&n| self.sort_key(&self.items[n]));
            let count = groups.len() + items.len();
            if filtering && count == 0 {
                continue;
            }
            out.push(Row::Header(kind, count));
            if !filtering && self.collapsed.contains(&(agent, kind)) {
                continue;
            }
            out.extend(groups.into_iter().map(|(g, _)| Row::Group(g)));
            for i in items {
                out.push(Row::Item(i));
                if self.expanded.contains(&self.items[i].id) {
                    out.extend((0..self.items[i].children.len()).map(|c| Row::Child(i, c)));
                }
            }
        }
        out
    }

    fn sort_key(&self, item: &Item) -> (u8, String) {
        let rank = match self.sort {
            Sort::Name => 0,
            Sort::State => item.state as u8,
            Sort::Scope => item.scope as u8,
        };
        (rank, item.name.to_lowercase())
    }

    fn group_sort_key(&self, g: &Group, members: &[usize]) -> (u8, String) {
        let rank = match self.sort {
            Sort::Name => 0,
            Sort::State => match self.mark(members) {
                Mark::On => 0,
                Mark::Mixed => 1,
                Mark::Off => 2,
                Mark::Broken => 3,
            },
            Sort::Scope => members.iter().map(|&m| self.items[m].scope as u8).min().unwrap_or(0),
        };
        (rank, g.name.to_lowercase())
    }

    pub(super) fn tab_counts(&self) -> Vec<(Option<Agent>, usize)> {
        let n = self.registry.len();
        let mut counts = vec![0usize; n + 1];
        for g in &self.groups {
            let mut agents = vec![false; n];
            let mut any = false;
            for &m in &g.members {
                let it = &self.items[m];
                if self.matches(it) {
                    any = true;
                    if let Some(slot) = agents.get_mut(it.agent.index()) {
                        *slot = true;
                    }
                }
            }
            if any {
                counts[0] += 1;
                for (i, hit) in agents.iter().enumerate() {
                    counts[i + 1] += usize::from(*hit);
                }
            }
        }
        for it in self.items.iter().filter(|i| i.kind == Kind::Plugin && self.matches(i)) {
            counts[0] += 1;
            if let Some(slot) = counts.get_mut(it.agent.index() + 1) {
                *slot += 1;
            }
        }
        tab_agents(&self.registry).zip(counts).collect()
    }
}
