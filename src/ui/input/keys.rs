use std::time::Instant;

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
        let kinds = self.focus == Focus::Kinds;
        let tile = Kind::ALL.iter().position(|&k| k == self.kind).unwrap_or(0);
        match code {
            KeyCode::Up if agents => self.move_agent(false),
            KeyCode::Down if agents => self.move_agent(true),
            KeyCode::Right | KeyCode::Enter if agents => self.focus = Focus::Kinds,
            KeyCode::Char('t') | KeyCode::Char('c') | KeyCode::Delete if agents || kinds => {}
            KeyCode::Left if kinds && tile % 2 == 0 => self.focus = Focus::Agents,
            KeyCode::Down if kinds && tile >= 2 => self.focus = Focus::List,
            KeyCode::Enter if kinds => self.focus = Focus::List,
            KeyCode::Left if kinds => self.set_kind(Kind::ALL[tile - 1]),
            KeyCode::Right if kinds && tile % 2 == 0 => self.set_kind(Kind::ALL[tile + 1]),
            KeyCode::Up if kinds && tile >= 2 => self.set_kind(Kind::ALL[tile - 2]),
            KeyCode::Down if kinds => self.set_kind(Kind::ALL[tile + 2]),
            KeyCode::Up | KeyCode::Right if kinds => {}
            KeyCode::Up if !detail && self.selected == 0 => self.focus = Focus::Kinds,
            KeyCode::Up if detail => self.detail_move(false),
            KeyCode::Down if detail => self.detail_move(true),
            KeyCode::PageUp if detail => self.scroll_detail(false, 10),
            KeyCode::PageDown if detail => self.scroll_detail(true, 10),
            KeyCode::Up => self.move_to(self.selected.saturating_sub(1)),
            KeyCode::Down => self.move_to((self.selected + 1).min(rows.len().saturating_sub(1))),
            KeyCode::Tab => self.switch_tab(1),
            KeyCode::BackTab => self.switch_tab(tab_agents(&self.registry).count() - 1),
            KeyCode::Right if matches!(row, Some(Row::Group(_) | Row::Item(_) | Row::Child(..))) => self.focus = Focus::Detail,
            KeyCode::Left => self.focus = if detail { Focus::List } else { Focus::Agents },
            KeyCode::Enter if detail => {}
            KeyCode::Enter => self.enter(row),
            KeyCode::Char('t') if matches!(row, Some(Row::Group(_))) => self.toggle_detail(row),
            KeyCode::Char('t') => self.request_toggle(row),
            KeyCode::Char('c') => self.copy_path(row),
            KeyCode::Char('r') => {
                self.raw_markdown = !self.raw_markdown;
                self.detail_scroll = 0;
            }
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
        let last = match self.rows().get(self.selected).copied() {
            Some(Row::Group(g)) => self.members(&self.groups[g]).len().saturating_sub(1),
            _ => 0,
        };
        let scrolls = if down { self.detail_sel >= last } else { self.detail_scroll.min(self.detail_max.get()) > 0 };
        if scrolls {
            self.scroll_detail(down, 1);
        } else {
            self.detail_sel = if down { self.detail_sel + 1 } else { self.detail_sel.saturating_sub(1) };
        }
    }

    pub(super) fn scroll_detail(&mut self, down: bool, step: u16) {
        let at = self.detail_scroll.min(self.detail_max.get());
        self.detail_scroll = if down { at.saturating_add(step).min(self.detail_max.get()) } else { at.saturating_sub(step) };
    }

    fn selected_member(&self, g: usize) -> Option<usize> {
        let members = self.members(&self.groups[g]);
        members.get(self.detail_sel.min(members.len().saturating_sub(1))).copied()
    }

    fn toggle_detail(&mut self, row: Option<Row>) {
        let Some(Row::Group(g)) = row else { return };
        if let Some(m) = self.selected_member(g) {
            self.request_toggle_item(toggle_request(&self.items[m]));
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

    fn copy_path(&mut self, row: Option<Row>) {
        let path = match row {
            Some(Row::Group(g)) => self.selected_member(g).map(|m| self.items[m].path.clone()),
            r => self.item_at(r).map(|i| i.path.clone()),
        };
        if let Some(path) = path {
            let text = path.display().to_string();
            self.toast = Some((text.clone(), Instant::now()));
            self.clipboard = Some(text);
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

    pub(super) fn set_kind(&mut self, kind: Kind) {
        self.kind = kind;
        self.move_to(0);
    }

    pub(super) fn move_agent(&mut self, down: bool) {
        let last = tab_agents(&self.registry).count() - 1;
        self.set_tab(if down { (self.tab + 1).min(last) } else { self.tab.saturating_sub(1) });
    }

    pub(super) fn enter(&mut self, row: Option<Row>) {
        match row {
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
            _ => {}
        }
    }

    fn request_toggle(&mut self, row: Option<Row>) {
        let Some(request) = self.item_at(row).map(toggle_request) else { return };
        self.request_toggle_item(request);
    }

    fn request_toggle_item(&mut self, request: Result<String, String>) {
        match request {
            Ok(id) => self.mode = Mode::Confirm(id, Action::Toggle),
            Err(reason) => self.say(Tone::Warn, reason),
        }
    }
}

fn toggle_request(item: &Item) -> Result<String, String> {
    match &item.toggle {
        Toggle::None(reason) => Err(reason.clone()),
        Toggle::Files(_) | Toggle::ClaudePlugin { .. } | Toggle::ConfigPlugin { .. } => Ok(item.id.clone()),
    }
}
