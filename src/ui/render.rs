mod chrome;
mod detail;
mod kinds;
mod list;
mod overlay;
mod viewer;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Margin};
use ratatui::style::{Color, Style};
use ratatui::widgets::{Block, BorderType};

use super::theme::{ACCENT, BORDER, CANVAS, DIMMED, FG, RED};
use super::{App, Mode};
use crate::model::{Scope, State};

impl App {
    pub fn render(&self, f: &mut Frame) {
        let area = f.area();
        f.render_widget(Block::new().style(Style::new().bg(CANVAS).fg(FG)), area);
        let [header, body, foot] = Layout::vertical([Constraint::Length(3), Constraint::Min(0), Constraint::Length(1)]).areas(area);
        // Buscador: 40 % del ancho, al menos 30 columnas y nunca más que la barra entera.
        let search_w = (area.width * 2 / 5).max(30.min(area.width));
        let [crumb, search] = Layout::horizontal([Constraint::Min(0), Constraint::Length(search_w)]).areas(header);
        self.render_crumb(f, crumb.inner(Margin { vertical: 1, horizontal: 0 }));
        let counts = self.tab_counts();
        self.render_search(f, search, counts[0].1);
        let [left, middle] = self.split;
        let panels =
            Layout::horizontal([Constraint::Percentage(left), Constraint::Percentage(middle - left), Constraint::Fill(1)]).areas(body);
        self.panels.set(panels);
        let [agents_area, list_area, detail_area] = panels;
        let rows = self.rows();
        self.render_agents(f, agents_area, &counts);
        let [kinds_area, list_area] = Layout::vertical([Constraint::Length(kinds::HEIGHT), Constraint::Min(0)]).areas(list_area);
        self.render_kinds(f, kinds_area);
        self.render_list(f, list_area, &rows);
        self.render_detail(f, detail_area, &rows);
        self.render_footer(f, foot);
        self.render_selection(f);
        self.render_toast(f, body);
        if let Mode::Confirm(id, action) = &self.mode {
            self.render_confirm(f, id, *action);
        }
    }

    fn panel(&self, focused: bool) -> Block<'static> {
        Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().fg(if focused { ACCENT } else { BORDER }))
    }

    fn group_scopes(&self, members: &[usize]) -> Vec<Scope> {
        let mut scopes: Vec<Scope> = members.iter().map(|&m| self.items[m].scope).collect();
        scopes.sort_by_key(|s| *s as u8);
        scopes.dedup();
        scopes
    }
}

fn state_marker(state: State, color: Color) -> (&'static str, Style) {
    match state {
        State::Enabled => ("●", Style::new().fg(color)),
        State::Disabled => ("○", DIMMED),
        State::Broken => ("✗", Style::new().fg(RED)),
    }
}
