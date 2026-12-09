use std::path::PathBuf;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Padding, Paragraph, Wrap};

use super::super::theme::{
    BOLD, BORDER, FG, FG_FAINT, GREEN, GREEN_BG, MUTED, OVERLAY, RED, RED_BG, TEXT, WHITE, YELLOW, agent_color, key, pill,
};
use super::super::{Action, App, Selection, TOAST_TIME};
use super::state_marker;
use crate::agents::CURSOR_CACHE_NOTE;
use crate::agents::installed_plugins;
use crate::model::{State, Toggle};

const TOAST_H: u16 = 4;
const TOAST_CHROME_W: u16 = 4;
const TOAST_MARGIN_X: u16 = 2;
const TOAST_MARGIN_Y: u16 = 1;
const PREVIEW_W: usize = 28;

impl App {
    pub(super) fn render_toast(&self, f: &mut Frame, body: Rect) {
        let (Some((copied, _)), Some(left)) = (&self.toast, self.toast_left()) else { return };
        let title = Line::from(vec![
            Span::styled("✓ ", Style::new().fg(GREEN).add_modifier(Modifier::BOLD)),
            Span::styled("Copied to clipboard", BOLD),
        ]);
        let detail = Line::from(vec![
            Span::raw("  "),
            Span::styled(format!("“{}”", preview(copied)), MUTED),
            Span::styled(format!("  {}", copied_size(copied)), Style::new().fg(FG_FAINT)),
        ]);
        let width = u16::try_from(title.width().max(detail.width())).unwrap_or(u16::MAX).saturating_add(TOAST_CHROME_W).min(body.width);
        let area = Rect {
            x: body.right().saturating_sub(width + TOAST_MARGIN_X),
            y: body.bottom().saturating_sub(TOAST_H + TOAST_MARGIN_Y),
            width,
            height: TOAST_H,
        }
        .intersection(body);
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(BORDER))
            .style(Style::new().bg(OVERLAY))
            .padding(Padding::horizontal(1));
        f.render_widget(Clear, area);
        f.render_widget(Paragraph::new(vec![title, detail]).block(block), area);

        let track = area.width.saturating_sub(2);
        let remaining = (f64::from(track) * left.as_secs_f64() / TOAST_TIME.as_secs_f64()).ceil() as u16;
        let bottom = area.bottom().saturating_sub(1);
        let start = area.x + 1;
        for x in start..start + remaining.min(track) {
            f.buffer_mut()[(x, bottom)].set_symbol("━").set_fg(GREEN);
        }
    }

    pub(super) fn render_selection(&self, f: &mut Frame) {
        let Some(Selection { area, anchor, head }) = self.selection.filter(|s| s.anchor != s.head) else {
            self.selected_text.take();
            return;
        };
        let (start, end) = if (anchor.y, anchor.x) <= (head.y, head.x) { (anchor, head) } else { (head, anchor) };
        let buffer = f.buffer_mut();
        let lines: Vec<String> = (start.y..=end.y)
            .map(|y| {
                let from = if y == start.y { start.x } else { area.x };
                let to = if y == end.y { end.x } else { area.right() - 1 };
                let mut line = String::new();
                for x in from..=to {
                    let cell = &mut buffer[(x, y)];
                    line.push_str(cell.symbol());
                    cell.modifier.insert(Modifier::REVERSED);
                }
                line.trim_end().to_string()
            })
            .collect();
        self.selected_text.replace(lines.join("\n"));
    }

    pub(super) fn render_confirm(&self, f: &mut Frame, id: &str, action: Action) {
        let Some(it) = self.resolve_item(id, action) else { return };
        let delete = action == Action::Delete;
        let enable = !delete && it.state == State::Disabled;
        let verb = match (delete, enable) {
            (true, _) => "Delete",
            (false, true) => "Enable",
            (false, false) => "Disable",
        };
        let title = Style::new().fg(if delete { RED } else { FG }).add_modifier(Modifier::BOLD);
        let mut lines = vec![Line::styled(format!("{verb} {}?", it.name), title), Line::default()];
        let installed = self.registry.def(it.agent).map(|def| installed_plugins(&self.home, def)).unwrap_or_default();
        let (label, paths): (&str, Vec<&PathBuf>) = match (&it.toggle, delete) {
            (Toggle::Files(m), true) => ("moves to the system trash", m.iter().collect()),
            (Toggle::None(_), true) => ("moves to the system trash", vec![&it.path]),
            (Toggle::ClaudePlugin { settings, .. }, true) => ("removes it from", vec![&installed, settings]),
            (Toggle::Files(m), false) => ("moves", m.iter().collect()),
            (Toggle::ClaudePlugin { settings, .. }, false) => ("edits", vec![settings]),
            (Toggle::ConfigPlugin { config, .. }, true) => ("removes it from", vec![config]),
            (Toggle::ConfigPlugin { config, .. }, false) => ("edits", vec![config]),
            (Toggle::None(_), false) => ("", vec![]),
        };
        lines.push(Line::styled(label, MUTED));
        lines.extend(paths.into_iter().map(|p| Line::styled(format!("  {}", self.path_text(p)), TEXT)));
        if !delete {
            let affected = self.affected(&it);
            if affected.len() > 1 {
                lines.push(Line::default());
                lines.push(Line::styled("affects", MUTED));
                for a in affected {
                    let (marker, marker_style) = state_marker(a.state, agent_color(&self.registry, a.agent));
                    let mut spans = vec![
                        Span::raw("  "),
                        Span::styled(marker, marker_style),
                        Span::styled(
                            format!(" {:<11}", self.registry.label(a.agent)),
                            Style::new().fg(agent_color(&self.registry, a.agent)),
                        ),
                    ];
                    if let Some(v) = &a.via {
                        spans.push(Span::styled(format!(" {v}"), MUTED));
                    }
                    lines.push(Line::from(spans));
                }
            }
        }
        if it.notes.iter().any(|n| n == CURSOR_CACHE_NOTE) && !delete {
            lines.push(Line::default());
            lines.push(Line::styled(CURSOR_CACHE_NOTE, Style::new().fg(YELLOW)));
        }
        lines.push(Line::default());
        lines.push(Line::from(vec![
            pill("Enter", if enable { GREEN_BG } else { RED_BG }, WHITE),
            Span::styled(format!(" {}   ", verb.to_lowercase()), MUTED),
            key("Esc"),
            Span::styled(" cancel", MUTED),
        ]));
        let area = f.area();
        let w = area.width * 4 / 5;
        let h = u16::try_from(lines.len()).unwrap_or(u16::MAX).saturating_add(4).min(area.height);
        let rect = Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h };
        let block = self.panel(true).padding(Padding::uniform(1)).style(Style::new().bg(OVERLAY));
        f.render_widget(Clear, rect);
        f.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: false }), rect);
    }
}

fn preview(copied: &str) -> String {
    let flat = copied.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.char_indices().nth(PREVIEW_W) {
        Some((cut, _)) => format!("{}…", &flat[..cut]),
        None => flat,
    }
}

fn copied_size(copied: &str) -> String {
    let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    let chars = plural(copied.chars().count(), "character");
    match copied.lines().count() {
        0 | 1 => chars,
        lines => format!("{} · {chars}", plural(lines, "line")),
    }
}
