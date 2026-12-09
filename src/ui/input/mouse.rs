use std::time::Instant;

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Margin, Position, Rect};

use super::super::{App, Focus, Mode, Selection, tab_agents};
use super::DEFAULT_POINTER;
use crate::model::Kind;

const WHEEL_STEP: usize = 5;
const MIN_PANEL: u16 = 10;
const CLICK_POINTER: &str = "pointer";
const RESIZE_POINTER: &str = "ew-resize";

impl App {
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
            || self.tile_at(at).is_some()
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
        } else if self.tile_at(at).is_some() {
            self.focus = Focus::Kinds;
        } else if list.contains(at) {
            self.focus = Focus::List;
        } else if detail.contains(at) {
            self.focus = Focus::Detail;
        }
    }

    fn on_clear_search(&self, column: u16, row: u16) -> bool {
        self.clear_search.get().is_some_and(|button| button.contains(Position::new(column, row)))
    }

    fn agent_row_at(&self, at: Position) -> Option<usize> {
        let agents = self.panels.get()[0];
        let tab = at.y.checked_sub(agents.y + 1)? as usize;
        (agents.contains(at) && tab < tab_agents(&self.registry).count()).then_some(tab)
    }

    fn tile_at(&self, at: Position) -> Option<usize> {
        self.tiles.get().iter().position(|tile| tile.contains(at))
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
        } else if let Some(tile) = self.tile_at(at) {
            self.focus = Focus::Kinds;
            self.set_kind(Kind::ALL[tile]);
        } else if list.contains(at) {
            self.focus = Focus::List;
            self.click_row(at);
        } else if detail.contains(at) {
            self.focus = Focus::Detail;
        }
    }

    fn click_row(&mut self, at: Position) {
        if let Some(index) = self.list_row_at(at) {
            self.move_to(index);
        }
    }

    fn wheel(&mut self, down: bool) {
        self.selection = None;
        match self.focus {
            Focus::Agents => self.move_agent(down),
            Focus::Kinds => {}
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
}
