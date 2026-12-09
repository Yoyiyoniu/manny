use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph};

use super::super::{App, Focus};
use crate::model::Kind;
use crate::ui::theme::{ACCENT, BORDER, FG_FAINT, MUTED, RAISED, TEXT, counter};

const TILE_HEIGHT: u16 = 3;
pub(super) const HEIGHT: u16 = 2 * TILE_HEIGHT;

impl App {
    pub(super) fn render_kinds(&self, f: &mut Frame, area: Rect) {
        let [top, bottom] = Layout::vertical([Constraint::Length(TILE_HEIGHT); 2]).areas(area);
        let [skill, plugin] = Layout::horizontal([Constraint::Fill(1); 2]).areas(top);
        let [agent, command] = Layout::horizontal([Constraint::Fill(1); 2]).areas(bottom);
        let tiles = [skill, plugin, agent, command];
        self.tiles.set(tiles);
        let focused = self.focus == Focus::Kinds;
        for (kind, tile) in Kind::ALL.into_iter().zip(tiles) {
            let selected = kind == self.kind;
            let border = match (selected, focused) {
                (true, true) => ACCENT,
                (true, false) => FG_FAINT,
                _ => BORDER,
            };
            let mut block = Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().fg(border));
            if selected {
                block = block.style(Style::new().bg(RAISED));
            }
            let style = if selected { TEXT } else { MUTED };
            let line = Line::from(vec![
                Span::styled(kind.icon(), style),
                Span::raw(" "),
                Span::styled(kind.group(), style),
                Span::raw(" "),
                counter(self.kind_count(kind)),
            ]);
            f.render_widget(Paragraph::new(line).alignment(Alignment::Center).block(block), tile);
        }
    }
}
