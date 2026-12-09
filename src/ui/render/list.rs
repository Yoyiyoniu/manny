use ratatui::Frame;
use ratatui::layout::{Margin, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{HighlightSpacing, List, ListItem, ListState, Scrollbar, ScrollbarOrientation, ScrollbarState};

use super::super::{App, Focus, Group, Mark, Row};
use super::state_marker;
use crate::model::{Item, State};
use crate::ui::theme::{ACCENT, BOLD, BORDER, DIMMED, FG_FAINT, FG_MUTED, GREEN, MUTED, RAISED, RED, TEXT, YELLOW, agent_color, counter};

const SCROLL_PADDING: usize = 5;

impl App {
    pub(super) fn render_list(&self, f: &mut Frame, area: Rect, rows: &[Row]) {
        let filtering = !self.filter.is_empty();
        let list_items: Vec<ListItem> = rows
            .iter()
            .map(|r| match *r {
                Row::Header(k, n) => {
                    let open = filtering || !self.collapsed.contains(&(self.agent(), k));
                    ListItem::new(Line::from(vec![
                        Span::styled(if open { "▾ " } else { "▸ " }, MUTED),
                        Span::styled(k.group(), BOLD),
                        Span::raw(" "),
                        counter(n),
                    ]))
                }
                Row::Group(g) => {
                    let group = &self.groups[g];
                    let members = self.members(group);
                    ListItem::new(Line::from(self.group_row_spans(group, &members)))
                }
                Row::Item(i) => {
                    let it = &self.items[i];
                    let mut spans = row_spans(it, "  ", agent_color(&self.registry, it.agent));
                    if !it.children.is_empty() {
                        spans.push(Span::styled(if self.expanded.contains(&it.id) { " ▾" } else { " ▸" }, MUTED));
                    }
                    if self.agent().is_none() {
                        spans.push(Span::styled(
                            format!(" · {}", self.registry.label(it.agent)),
                            Style::new().fg(agent_color(&self.registry, it.agent)),
                        ));
                    }
                    ListItem::new(Line::from(spans))
                }
                Row::Child(i, c) => {
                    let it = &self.items[i].children[c];
                    let mut spans = row_spans(it, "    ", agent_color(&self.registry, it.agent));
                    spans.push(Span::styled(format!(" {}", it.kind.label()), MUTED));
                    ListItem::new(Line::from(spans))
                }
            })
            .collect();
        let focused = self.focus == Focus::List;
        let bar = Span::styled("▌", Style::new().fg(if focused { ACCENT } else { FG_FAINT }));
        let sort = Line::styled(format!(" sort: {} (s) ", self.sort.label()), MUTED).right_aligned();
        let list = List::new(list_items)
            .block(self.panel(focused).title_top(sort))
            .highlight_style(Style::new().bg(RAISED))
            .highlight_symbol(Line::from(bar))
            .highlight_spacing(HighlightSpacing::Always)
            .scroll_padding(SCROLL_PADDING);
        let mut state = ListState::default().with_selected(Some(self.selected)).with_offset(self.list_offset.get());
        f.render_stateful_widget(list, area, &mut state);
        self.list_offset.set(state.offset());

        // Barra de desplazamiento dentro del borde, solo si las filas no caben en el panel.
        let inner = area.inner(Margin { vertical: 1, horizontal: 0 });
        self.list_area.set(inner);
        if rows.len() > inner.height as usize {
            let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .track_symbol(Some("│"))
                .track_style(Style::new().fg(BORDER))
                .thumb_symbol("┃")
                .thumb_style(Style::new().fg(FG_MUTED));
            let mut scrollbar_state = ScrollbarState::new(rows.len()).position(self.selected);
            f.render_stateful_widget(scrollbar, inner, &mut scrollbar_state);
        }
    }

    fn group_row_spans(&self, g: &Group, members: &[usize]) -> Vec<Span<'static>> {
        let mark = self.mark(members);
        let (marker, marker_style) = match mark {
            Mark::On => ("●", Style::new().fg(GREEN)),
            Mark::Off => ("○", DIMMED),
            Mark::Mixed => ("◐", Style::new().fg(YELLOW)),
            Mark::Broken => ("✗", Style::new().fg(RED)),
        };
        let text = if mark == Mark::Off { DIMMED } else { TEXT };
        let mut spans = vec![Span::raw("  "), Span::styled(marker, marker_style), Span::styled(format!(" {}", g.name), text)];
        spans.extend(self.group_scopes(members).into_iter().map(|s| Span::styled(format!(" {}", s.tag()), MUTED)));
        if members.len() > 1 {
            spans.push(Span::styled(format!("  ×{}", members.len()), MUTED));
        }
        spans
    }
}

/// Marcador de estado, nombre, alcance y `via`. Las filas desactivadas van atenuadas.
fn row_spans(it: &Item, indent: &'static str, color: Color) -> Vec<Span<'static>> {
    let (marker, marker_style) = state_marker(it.state, color);
    let text = if it.state == State::Disabled { DIMMED } else { TEXT };
    let mut spans = vec![
        Span::raw(indent),
        Span::styled(marker, marker_style),
        Span::styled(format!(" {}", it.name), text),
        Span::styled(format!(" {}", it.scope.tag()), MUTED),
    ];
    spans.extend(it.via.as_ref().map(|v| Span::styled(format!(" {v}"), MUTED)));
    spans
}
