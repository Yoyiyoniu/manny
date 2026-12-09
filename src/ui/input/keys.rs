use crossterm::event::KeyCode;

use super::super::{Action, App, Focus, Mode, Row, Tone, tab_agents};
use crate::model::{Item, Kind, Toggle};

impl App {
    pub(super) fn on_normal_key(&mut self, code: KeyCode) {
        self.status.clear();
        let rows = self.rows();
        let row = rows.get(self.selected).copied();
        let detail = self.focus == Focus::Detail;
        let agents = self.focus == Focus::Agents;
        match code {
            KeyCode::Up if agents => self.move_agent(false),
            KeyCode::Down if agents => self.move_agent(true),
            KeyCode::Right | KeyCode::Enter if agents => self.focus = Focus::List,
            KeyCode::Char(' ') | KeyCode::Delete if agents => {}
            KeyCode::Up if detail => self.detail_move(false),
            KeyCode::Down if detail => self.detail_move(true),
            KeyCode::PageUp if detail => self.detail_scroll = self.detail_scroll.saturating_sub(10),
            KeyCode::PageDown if detail => self.detail_scroll = self.detail_scroll.saturating_add(10),
            KeyCode::Up => self.move_to(self.selected.saturating_sub(1)),
            KeyCode::Down => self.move_to((self.selected + 1).min(rows.len().saturating_sub(1))),
            KeyCode::Tab => self.switch_tab(1),
            KeyCode::BackTab => self.switch_tab(tab_agents(&self.registry).count() - 1),
            KeyCode::Right if matches!(row, Some(Row::Group(_) | Row::Item(_) | Row::Child(..))) => self.focus = Focus::Detail,
            KeyCode::Left => self.focus = if detail { Focus::List } else { Focus::Agents },
            KeyCode::Enter if detail => self.enter_detail(),
            KeyCode::Enter => self.enter(row),
            KeyCode::Char(' ') if detail => self.toggle_detail(row),
            KeyCode::Char(' ') if matches!(row, Some(Row::Group(_))) => {
                self.focus = Focus::Detail;
                self.detail_sel = 0;
            }
            KeyCode::Char(' ') => self.request_toggle(row),
            KeyCode::Char('a') if detail => self.toggle_all(row),
            KeyCode::Delete if detail => self.request_delete_detail(row),
            KeyCode::Delete => self.request_delete(row),
            KeyCode::Char('s') => {
                let keep = self.selected_id();
                self.sort = self.sort.next();
                self.reselect(keep);
            }
            KeyCode::F(5) => self.reload(),
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Esc if !self.filter.is_empty() => self.clear_filter(),
            _ => {}
        }
    }

    pub(super) fn move_to(&mut self, i: usize) {
        self.selected = i;
        self.detail_sel = 0;
        self.detail_scroll = 0;
    }

    fn detail_move(&mut self, down: bool) {
        let Some(Row::Group(g)) = self.rows().get(self.selected).copied() else {
            self.detail_scroll = if down { self.detail_scroll.saturating_add(1) } else { self.detail_scroll.saturating_sub(1) };
            return;
        };
        let last = self.members(&self.groups[g]).len().saturating_sub(1);
        self.detail_sel = if down { (self.detail_sel + 1).min(last) } else { self.detail_sel.saturating_sub(1) };
    }

    fn selected_member(&self, g: usize) -> Option<usize> {
        let members = self.members(&self.groups[g]);
        members.get(self.detail_sel.min(members.len().saturating_sub(1))).copied()
    }

    fn toggle_detail(&mut self, row: Option<Row>) {
        let Some(Row::Group(g)) = row else { return };
        if let Some(m) = self.selected_member(g) {
            let item = self.items[m].clone();
            self.request_toggle_item(&item);
        }
    }

    fn toggle_all(&mut self, row: Option<Row>) {
        let Some(Row::Group(g)) = row else { return };
        let id = self.groups[g].id.clone();
        if self.toggle_union(&self.groups[g]).is_some() {
            self.mode = Mode::Confirm(id, Action::Toggle);
        } else {
            self.say(Tone::Warn, "nothing to toggle".into());
        }
    }

    fn enter_detail(&mut self) {
        let Some(Row::Group(g)) = self.rows().get(self.selected).copied() else { return };
        match self.selected_member(g).and_then(|m| self.items[m].main_file.clone()) {
            Some(file) => self.open = Some(file),
            None => self.say(Tone::Warn, "nothing to open".into()),
        }
    }

    fn request_delete_detail(&mut self, row: Option<Row>) {
        let Some(Row::Group(g)) = row else { return };
        if let Some(m) = self.selected_member(g) {
            self.mode = Mode::Confirm(self.items[m].id.clone(), Action::Delete);
        }
    }

    fn switch_tab(&mut self, step: usize) {
        self.set_tab((self.tab + step) % tab_agents(&self.registry).count());
    }

    pub(super) fn set_tab(&mut self, tab: usize) {
        self.tab = tab;
        if self.focus == Focus::Detail {
            self.focus = Focus::List;
        }
        self.move_to(0);
    }

    pub(super) fn move_agent(&mut self, down: bool) {
        let last = tab_agents(&self.registry).count() - 1;
        self.set_tab(if down { (self.tab + 1).min(last) } else { self.tab.saturating_sub(1) });
    }

    pub(super) fn enter(&mut self, row: Option<Row>) {
        match row {
            Some(Row::Header(k, _)) => {
                let group = (self.agent(), k);
                if !self.collapsed.remove(&group) {
                    self.collapsed.insert(group);
                }
            }
            Some(Row::Group(_)) => {
                self.focus = Focus::Detail;
                self.detail_sel = 0;
            }
            Some(Row::Item(i)) if self.items[i].kind == Kind::Plugin => {
                let id = self.items[i].id.clone();
                if !self.expanded.remove(&id) {
                    self.expanded.insert(id);
                }
            }
            r => match self.item_at(r).map(|i| i.main_file.clone()) {
                Some(Some(file)) => self.open = Some(file),
                Some(None) => self.say(Tone::Warn, "nothing to open".into()),
                None => {}
            },
        }
    }

    fn request_toggle(&mut self, row: Option<Row>) {
        let Some(item) = self.item_at(row).cloned() else { return };
        self.request_toggle_item(&item);
    }

    fn request_toggle_item(&mut self, item: &Item) {
        match &item.toggle {
            Toggle::None(reason) => self.say(Tone::Warn, reason.clone()),
            _ => self.mode = Mode::Confirm(item.id.clone(), Action::Toggle),
        }
    }
}
