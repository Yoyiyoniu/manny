use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;

use super::render::{HEADER_H, TABS_H};
use super::{Action, App, Focus, Mode, Row, Tone};
use crate::model::{Agent, Kind, State, Toggle};
use crate::toggle;

const WHEEL_STEP: usize = 5;

impl App {
    pub fn on_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        // Ctrl+F abre la búsqueda desde la lista; dentro de ella no hace nada.
        if ctrl && key.code == KeyCode::Char('f') {
            if self.mode == Mode::Normal {
                self.mode = Mode::Search;
                self.focus = Focus::List;
            }
            return;
        }
        match self.mode.clone() {
            Mode::Confirm(id, action) => match key.code {
                KeyCode::Enter => {
                    self.mode = Mode::Normal;
                    match action {
                        Action::Toggle => self.apply(&id),
                        Action::Delete => self.delete(&id),
                    }
                }
                KeyCode::Esc => self.mode = Mode::Normal,
                _ => {}
            },
            Mode::Search => {
                match key.code {
                    // Ctrl+letra no escribe en el filtro.
                    KeyCode::Char(c) if !ctrl => self.filter.push(c),
                    KeyCode::Backspace => {
                        self.filter.pop();
                    }
                    KeyCode::Enter => self.mode = Mode::Normal,
                    KeyCode::Esc => {
                        self.filter.clear();
                        self.mode = Mode::Normal;
                    }
                    _ => return,
                }
                self.selected = 0;
                self.detail_scroll = 0;
            }
            Mode::Normal => self.on_normal_key(key.code),
        }
    }

    pub fn on_mouse(&mut self, mouse: MouseEvent) {
        if matches!(self.mode, Mode::Confirm(..)) {
            return;
        }
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) if (HEADER_H..HEADER_H + TABS_H).contains(&mouse.row) => {
                let (_, ranges) = self.tab_spans();
                if let Some(tab) = ranges.iter().position(|r| r.contains(&(mouse.column as usize))) {
                    self.set_tab(tab);
                }
            }
            MouseEventKind::Down(MouseButton::Left) => self.click_row(mouse.column, mouse.row),
            MouseEventKind::ScrollDown => self.wheel(true),
            MouseEventKind::ScrollUp => self.wheel(false),
            _ => {}
        }
    }

    fn click_row(&mut self, column: u16, row: u16) {
        let area = self.list_area.get();
        if !area.contains(Position::new(column, row)) {
            return;
        }
        let rows = self.rows();
        let index = self.list_offset.get() + (row - area.y) as usize;
        let Some(&clicked) = rows.get(index) else { return };
        self.status.clear();
        self.focus = Focus::List;
        self.move_to(index);
        if matches!(clicked, Row::Header(..)) {
            self.enter(Some(clicked));
        }
    }

    fn wheel(&mut self, down: bool) {
        if self.focus == Focus::Detail {
            let step = WHEEL_STEP as u16;
            self.detail_scroll = if down { self.detail_scroll.saturating_add(step) } else { self.detail_scroll.saturating_sub(step) };
            return;
        }
        let len = self.rows().len();
        let offset = self.list_offset.get();
        if down {
            self.list_offset.set((offset + WHEEL_STEP).min(len.saturating_sub(self.list_area.get().height as usize)));
            self.move_to((self.selected + WHEEL_STEP).min(len.saturating_sub(1)));
        } else {
            self.list_offset.set(offset.saturating_sub(WHEEL_STEP));
            self.move_to(self.selected.saturating_sub(WHEEL_STEP));
        }
    }

    fn on_normal_key(&mut self, code: KeyCode) {
        self.status.clear();
        let rows = self.rows();
        let row = rows.get(self.selected).copied();
        let detail = self.focus == Focus::Detail;
        match code {
            KeyCode::Up if detail => self.detail_scroll = self.detail_scroll.saturating_sub(1),
            KeyCode::Down if detail => self.detail_scroll = self.detail_scroll.saturating_add(1),
            KeyCode::Up => self.move_to(self.selected.saturating_sub(1)),
            KeyCode::Down => self.move_to((self.selected + 1).min(rows.len().saturating_sub(1))),
            KeyCode::Tab => self.switch_tab(1),
            KeyCode::BackTab => self.switch_tab(Agent::ALL.len() - 1),
            KeyCode::Right if matches!(row, Some(Row::Item(_) | Row::Child(..))) => self.focus = Focus::Detail,
            KeyCode::Left => self.focus = Focus::List,
            KeyCode::Enter => self.enter(row),
            KeyCode::Char(' ') => self.request_toggle(row),
            KeyCode::Delete => self.request_delete(row),
            KeyCode::F(5) => self.reload(),
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Esc if !self.filter.is_empty() => {
                self.filter.clear();
                self.selected = 0;
            }
            _ => {}
        }
    }

    fn move_to(&mut self, i: usize) {
        self.selected = i;
        self.detail_scroll = 0;
    }

    fn switch_tab(&mut self, step: usize) {
        self.set_tab((self.tab + step) % Agent::ALL.len());
    }

    fn set_tab(&mut self, tab: usize) {
        self.tab = tab;
        self.focus = Focus::List;
        self.move_to(0);
    }

    fn enter(&mut self, row: Option<Row>) {
        match row {
            Some(Row::Header(k, _)) => {
                let group = (self.agent(), k);
                if !self.collapsed.remove(&group) {
                    self.collapsed.insert(group);
                }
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
        let Some(item) = self.item_at(row) else { return };
        let id = item.id.clone();
        match &item.toggle {
            Toggle::None(reason) => self.say(Tone::Warn, reason.clone()),
            Toggle::Files(m) if m.len() > 1 => self.mode = Mode::Confirm(id, Action::Toggle),
            _ if item.kind == Kind::Plugin => self.mode = Mode::Confirm(id, Action::Toggle),
            _ => self.apply(&id),
        }
    }

    fn apply(&mut self, id: &str) {
        let Some(item) = self.items.iter().find(|i| i.id == id).cloned() else { return };
        let (tone, msg) = match toggle::apply(&item, &self.home, self.project.as_deref()) {
            Ok(Some(msg)) => (Tone::Warn, msg),
            Ok(None) => (Tone::Ok, format!("{} {}", if item.state == State::Disabled { "enabled" } else { "disabled" }, item.name)),
            Err(e) => (Tone::Err, e),
        };
        self.say(tone, msg);
        self.reload();
    }

    /// Eliminar siempre pasa por el diálogo; los hijos de plugin solo salen con su plugin.
    fn request_delete(&mut self, row: Option<Row>) {
        match row {
            Some(Row::Item(i)) => self.mode = Mode::Confirm(self.items[i].id.clone(), Action::Delete),
            Some(Row::Child(i, _)) => {
                let msg = format!("part of plugin {}; delete the plugin", self.items[i].name);
                self.say(Tone::Warn, msg);
            }
            _ => {}
        }
    }

    fn delete(&mut self, id: &str) {
        let Some(item) = self.items.iter().find(|i| i.id == id).cloned() else { return };
        match toggle::delete(&item, &self.home, self.project.as_deref(), &self.trash) {
            Ok(()) => self.say(Tone::Ok, format!("deleted {}", item.name)),
            Err(e) => self.say(Tone::Err, e),
        }
        self.reload();
    }

    /// Muestra un mensaje en el pie con su tono; reemplaza al anterior.
    pub(super) fn say(&mut self, tone: Tone, msg: String) {
        self.tone = tone;
        self.status = msg;
    }
}
