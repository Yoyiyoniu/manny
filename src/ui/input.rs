use std::time::Instant;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Margin, Position, Rect};

use super::{Action, App, Focus, Mode, Row, Selection, Tone, tab_agents};
use crate::model::{Item, Kind, State, Toggle};
use crate::toggle;

const WHEEL_STEP: usize = 5;
const MIN_PANEL: u16 = 10;
pub(super) const DEFAULT_POINTER: &str = "default";
const CLICK_POINTER: &str = "pointer";
const RESIZE_POINTER: &str = "ew-resize";

impl App {
    pub fn on_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }
        self.selection = None;
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        if ctrl && key.code == KeyCode::Char('v') {
            self.paste_requested = !matches!(self.mode, Mode::Confirm(..));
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
                    KeyCode::Esc => self.clear_filter(),
                    _ => return,
                }
                self.selected = 0;
                self.detail_scroll = 0;
            }
            Mode::Normal => self.on_normal_key(key.code),
        }
    }

    pub fn on_paste(&mut self, text: &str) {
        if matches!(self.mode, Mode::Confirm(..)) {
            return;
        }
        self.mode = Mode::Search;
        self.focus = Focus::List;
        let printable = text.replace(char::is_control, " ");
        let words: Vec<&str> = printable.split_whitespace().collect();
        self.filter.push_str(&words.join(" "));
        self.move_to(0);
    }

    pub fn on_mouse(&mut self, mouse: MouseEvent) {
        if matches!(self.mode, Mode::Confirm(..)) {
            self.pointer = DEFAULT_POINTER;
            return;
        }
        let (column, row) = (mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::Moved => {
                self.pointer = self.pointer_at(column, row);
                self.focus_at(column, row);
            }
            MouseEventKind::Down(MouseButton::Left) if self.on_clear_search(column, row) => self.clear_filter(),
            MouseEventKind::Down(MouseButton::Left) => {
                self.selection = None;
                self.dragging = self.separator_at(column, row);
                if self.dragging.is_none() {
                    self.click(column, row);
                    self.start_selection(Position::new(column, row));
                }
            }
            MouseEventKind::Drag(MouseButton::Left) => match (self.dragging, self.selection.as_mut()) {
                (Some(separator), _) => self.drag(separator, column),
                (None, Some(selection)) => {
                    let area = selection.area;
                    selection.head = Position::new(column.clamp(area.x, area.right() - 1), row.clamp(area.y, area.bottom() - 1));
                }
                (None, None) => {}
            },
            MouseEventKind::Up(MouseButton::Left) => {
                self.dragging = None;
                self.copy_selection();
            }
            MouseEventKind::ScrollDown => self.wheel(true),
            MouseEventKind::ScrollUp => self.wheel(false),
            _ => {}
        }
    }

    fn pointer_at(&self, column: u16, row: u16) -> &'static str {
        if self.separator_at(column, row).is_some() {
            return RESIZE_POINTER;
        }
        if self.on_clear_search(column, row) {
            return CLICK_POINTER;
        }
        let at = Position::new(column, row);
        let [agents, list, detail] = self.panels.get();
        let clickable = self.agent_row_at(at).is_some()
            || self.list_row_at(at).is_some()
            || [(agents, Focus::Agents), (list, Focus::List), (detail, Focus::Detail)]
                .into_iter()
                .any(|(panel, focus)| panel.contains(at) && self.focus != focus);
        if clickable { CLICK_POINTER } else { DEFAULT_POINTER }
    }

    fn focus_at(&mut self, column: u16, row: u16) {
        let at = Position::new(column, row);
        let [agents, list, detail] = self.panels.get();
        if agents.contains(at) {
            self.focus = Focus::Agents;
        } else if list.contains(at) {
            self.focus = Focus::List;
        } else if detail.contains(at) {
            self.focus = Focus::Detail;
        }
    }

    fn on_clear_search(&self, column: u16, row: u16) -> bool {
        self.clear_search.get().is_some_and(|button| button.contains(Position::new(column, row)))
    }

    fn clear_filter(&mut self) {
        self.filter.clear();
        self.mode = Mode::Normal;
        self.move_to(0);
    }

    fn agent_row_at(&self, at: Position) -> Option<usize> {
        let agents = self.panels.get()[0];
        let tab = at.y.checked_sub(agents.y + 1)? as usize;
        (agents.contains(at) && tab < tab_agents().count()).then_some(tab)
    }

    fn list_row_at(&self, at: Position) -> Option<usize> {
        let area = self.list_area.get();
        let index = self.list_offset.get() + at.y.checked_sub(area.y)? as usize;
        (area.contains(at) && index < self.rows().len()).then_some(index)
    }

    fn start_selection(&mut self, at: Position) {
        let inner = |panel: Rect| panel.inner(Margin { horizontal: 1, vertical: 1 });
        let area = self.panels.get().into_iter().map(inner).find(|area| area.contains(at));
        self.selection = area.map(|area| Selection { area, anchor: at, head: at });
    }

    fn copy_selection(&mut self) {
        if self.selection.is_none_or(|s| s.anchor == s.head) {
            self.selection = None;
            return;
        }
        let text = self.selected_text.borrow().clone();
        if !text.is_empty() {
            self.toast = Some((text.clone(), Instant::now()));
            self.clipboard = Some(text);
        }
    }

    fn separator_at(&self, column: u16, row: u16) -> Option<usize> {
        let panels = self.panels.get();
        (0..2).find(|&i| {
            let edge = panels[i].right();
            (panels[i].y..panels[i].bottom()).contains(&row) && (column + 1 == edge || column == edge)
        })
    }

    fn drag(&mut self, separator: usize, column: u16) {
        let [agents, _, detail] = self.panels.get();
        let body = agents.union(detail);
        if body.width == 0 {
            return;
        }
        let percent = (u32::from(column.saturating_sub(body.x)) * 100 / u32::from(body.width)) as u16;
        let [left, middle] = self.split;
        self.split[separator] = match separator {
            0 => percent.clamp(MIN_PANEL, middle - MIN_PANEL),
            _ => percent.clamp(left + MIN_PANEL, 100 - MIN_PANEL),
        };
    }

    fn click(&mut self, column: u16, row: u16) {
        let at = Position::new(column, row);
        let [agents, list, detail] = self.panels.get();
        self.status.clear();
        if agents.contains(at) {
            self.focus = Focus::Agents;
            if let Some(tab) = self.agent_row_at(at) {
                self.set_tab(tab);
            }
        } else if list.contains(at) {
            self.focus = Focus::List;
            self.click_row(at);
        } else if detail.contains(at) {
            self.focus = Focus::Detail;
        }
    }

    fn click_row(&mut self, at: Position) {
        let Some(index) = self.list_row_at(at) else { return };
        let clicked = self.rows()[index];
        self.move_to(index);
        if matches!(clicked, Row::Header(..)) {
            self.enter(Some(clicked));
        }
    }

    fn wheel(&mut self, down: bool) {
        self.selection = None;
        match self.focus {
            Focus::Agents => self.move_agent(down),
            Focus::Detail => {
                let step = WHEEL_STEP as u16;
                self.detail_scroll = if down { self.detail_scroll.saturating_add(step) } else { self.detail_scroll.saturating_sub(step) };
            }
            Focus::List => {
                let last = self.rows().len().saturating_sub(1);
                self.move_to(if down { (self.selected + WHEEL_STEP).min(last) } else { self.selected.saturating_sub(WHEEL_STEP) });
            }
        }
    }

    fn on_normal_key(&mut self, code: KeyCode) {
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
            KeyCode::BackTab => self.switch_tab(tab_agents().count() - 1),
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

    fn move_to(&mut self, i: usize) {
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
        self.set_tab((self.tab + step) % tab_agents().count());
    }

    fn set_tab(&mut self, tab: usize) {
        self.tab = tab;
        if self.focus == Focus::Detail {
            self.focus = Focus::List;
        }
        self.move_to(0);
    }

    fn move_agent(&mut self, down: bool) {
        let last = tab_agents().count() - 1;
        self.set_tab(if down { (self.tab + 1).min(last) } else { self.tab.saturating_sub(1) });
    }

    fn enter(&mut self, row: Option<Row>) {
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
        let id = item.id.clone();
        match &item.toggle {
            Toggle::None(reason) => self.say(Tone::Warn, reason.clone()),
            Toggle::Files(m) if m.len() > 1 => self.mode = Mode::Confirm(id, Action::Toggle),
            _ if item.kind == Kind::Plugin => self.mode = Mode::Confirm(id, Action::Toggle),
            _ => self.apply(&id),
        }
    }

    fn apply(&mut self, id: &str) {
        let Some(item) = self.resolve_item(id, Action::Toggle) else { return };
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
            Some(Row::Group(g)) => self.mode = Mode::Confirm(self.groups[g].id.clone(), Action::Delete),
            Some(Row::Item(i)) => self.mode = Mode::Confirm(self.items[i].id.clone(), Action::Delete),
            Some(Row::Child(i, _)) => {
                let msg = format!("part of plugin {}; delete the plugin", self.items[i].name);
                self.say(Tone::Warn, msg);
            }
            _ => {}
        }
    }

    fn delete(&mut self, id: &str) {
        let Some(item) = self.resolve_item(id, Action::Delete) else { return };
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
