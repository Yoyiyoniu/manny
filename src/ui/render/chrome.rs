use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, HighlightSpacing, List, ListItem, ListState, Padding, Paragraph};

use super::super::{App, Focus, Mode, Tone};
use crate::model::Agent;
use crate::ui::theme::{ACCENT, BOLD, BORDER, FG_FAINT, GREEN, MUTED, RAISED, RED, TEXT, YELLOW, agent_color, counter, key};

const ALL_ICON: &str = "\u{f003b}";

impl App {
    /// `manny / <proyecto>`, como el `owner / repo` de GitHub.
    pub(super) fn render_crumb(&self, f: &mut Frame, area: Rect) {
        let project = self.project.as_deref().map_or("no project".into(), |p| self.path_text(p));
        let crumb = Line::from(vec![
            Span::styled(" manny", MUTED),
            Span::styled(" / ", MUTED),
            Span::styled(project, BOLD),
            Span::styled(format!("  v{}", env!("CARGO_PKG_VERSION")), Style::new().fg(FG_FAINT)),
        ]);
        f.render_widget(crumb, area);
    }

    /// Siempre visible: texto de ayuda sin filtro; el filtro y el total de coincidencias con él.
    pub(super) fn render_search(&self, f: &mut Frame, area: Rect, total: usize) {
        let searching = self.mode == Mode::Search;
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(if searching { ACCENT } else { BORDER }))
            .padding(Padding::horizontal(1));
        let inner = block.inner(area);
        f.render_widget(block, area);
        let (query, hint) = if self.filter.is_empty() && !searching {
            (Line::styled("Search all agents", Style::new().fg(FG_FAINT)), Line::from(key("Ctrl+F")))
        } else {
            let cursor = Span::styled(if searching { "▏" } else { "" }, Style::new().fg(ACCENT));
            let mut hint = vec![Span::styled(format!("{total} results"), MUTED)];
            if !self.filter.is_empty() {
                hint.push(Span::styled("  ✕", BOLD));
            }
            (Line::from(vec![Span::styled(self.filter.clone(), TEXT), cursor]), Line::from(hint))
        };
        let clear = Rect { x: inner.right().saturating_sub(1), y: inner.y, width: 2, height: 1 };
        self.clear_search.set((!self.filter.is_empty()).then_some(clear));
        f.render_widget(query, inner);
        f.render_widget(Paragraph::new(hint).alignment(Alignment::Right), inner);
    }

    pub(super) fn render_agents(&self, f: &mut Frame, area: Rect, counts: &[(Option<Agent>, usize)]) {
        let focused = self.focus == Focus::Agents;
        let rows: Vec<ListItem> = counts
            .iter()
            .map(|&(agent, n)| {
                let label =
                    agent.map_or_else(|| format!("{ALL_ICON} All"), |a| format!("{} {}", self.registry.icon(a), self.registry.label(a)));
                let style = match agent {
                    Some(a) => Style::new().fg(agent_color(&self.registry, a)).add_modifier(Modifier::BOLD),
                    None => BOLD,
                };
                ListItem::new(Line::from(vec![Span::styled(label, style), Span::raw(" "), counter(n)]))
            })
            .collect();
        let bar_color = self.agent().map_or(ACCENT, |a| agent_color(&self.registry, a));
        let bar_style = Style::new().fg(bar_color);
        let bar = Span::styled("▌", if focused { bar_style } else { bar_style.add_modifier(Modifier::DIM) });
        let list = List::new(rows)
            .block(self.panel(focused))
            .highlight_style(Style::new().bg(RAISED))
            .highlight_symbol(Line::from(bar))
            .highlight_spacing(HighlightSpacing::Always);
        f.render_stateful_widget(list, area, &mut ListState::default().with_selected(Some(self.tab)));
    }

    pub(super) fn render_footer(&self, f: &mut Frame, area: Rect) {
        let keys: &[(&str, &str)] = match (&self.mode, self.focus) {
            (Mode::Search, _) => &[("Enter", "keep"), ("Esc", "clear"), ("Ctrl+V", "paste")],
            (Mode::Confirm(..), _) => &[("Enter", "confirm"), ("Esc", "cancel")],
            (Mode::Normal, Focus::Detail) => &[
                ("↑↓", "agent"),
                ("t", "toggle"),
                ("c", "copy"),
                ("a", "all"),
                ("r", "raw"),
                ("PgUp/PgDn", "scroll"),
                ("←", "back"),
                ("q", "quit"),
            ],
            (Mode::Normal, Focus::Agents) => &[("↑↓", "agent"), ("→", "types"), ("q", "quit")],
            (Mode::Normal, Focus::Kinds) => &[("←→↑↓", "type"), ("Enter", "list"), ("q", "quit")],
            (Mode::Normal, Focus::List) => &[
                ("Tab", "agent"),
                ("Enter", "open"),
                ("→", "detail"),
                ("t", "toggle"),
                ("c", "copy"),
                ("Del", "delete"),
                ("r", "raw"),
                ("Ctrl+F", "search"),
                ("q", "quit"),
                ("F5", "refresh"),
            ],
        };
        // Solo las teclas que caben completas, en su orden.
        let mut spans = vec![Span::raw(" ")];
        let mut used = 1;
        for (k, label) in keys {
            let (cap, text) = (key(k), Span::styled(format!(" {label}  "), MUTED));
            used += cap.width() + text.width();
            if used > area.width as usize {
                break;
            }
            spans.extend([cap, text]);
        }
        // Un mensaje de estado ocupa todo el pie hasta la siguiente tecla, para que nunca quede cortado.
        if !self.status.is_empty() {
            let color = match self.tone {
                Tone::Ok => GREEN,
                Tone::Warn => YELLOW,
                Tone::Err => RED,
            };
            f.render_widget(Line::styled(format!(" {}", self.status), Style::new().fg(color)), area);
            return;
        }
        let hints = Line::from(spans);
        let [left, right] =
            Layout::horizontal([Constraint::Length(u16::try_from(hints.width()).unwrap_or(u16::MAX)), Constraint::Min(0)]).areas(area);
        f.render_widget(hints, left);
        let warning = Line::styled(format!("{} ", self.warning), Style::new().fg(YELLOW));
        f.render_widget(Paragraph::new(warning).alignment(Alignment::Right), right);
    }
}
