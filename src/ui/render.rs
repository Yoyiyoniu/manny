use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Margin, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Clear, HighlightSpacing, List, ListItem, ListState, Padding, Paragraph, Scrollbar, ScrollbarOrientation,
    ScrollbarState, Wrap,
};

use super::text::{chunks, wrap};
use super::theme::*;
use super::{Action, App, Focus, Mode, Row, Tone, tab_agents};
use crate::agents::CURSOR_CACHE_NOTE;
use crate::model::{Agent, Item, Kind, Scope, State, Toggle};

pub(super) const HEADER_H: u16 = 3;
pub(super) const TABS_H: u16 = 2;
const SCROLL_PADDING: usize = 5;

impl App {
    pub fn render(&self, f: &mut Frame) {
        let area = f.area();
        f.render_widget(Block::new().style(Style::new().bg(CANVAS).fg(FG)), area);
        let [header, tabs, body, foot] =
            Layout::vertical([Constraint::Length(HEADER_H), Constraint::Length(TABS_H), Constraint::Min(0), Constraint::Length(1)])
                .areas(area);
        // Buscador: 40 % del ancho, al menos 30 columnas y nunca más que la barra entera.
        let search_w = (area.width * 2 / 5).max(30.min(area.width));
        let [crumb, search] = Layout::horizontal([Constraint::Min(0), Constraint::Length(search_w)]).areas(header);
        self.render_crumb(f, crumb.inner(Margin { vertical: 1, horizontal: 0 }));
        self.render_search(f, search);
        self.render_tabs(f, tabs);
        let [list_area, detail_area] = Layout::horizontal([Constraint::Percentage(40), Constraint::Percentage(60)]).areas(body);
        self.render_list(f, list_area);
        self.render_detail(f, detail_area);
        self.render_footer(f, foot);
        if let Mode::Confirm(id, action) = &self.mode {
            self.render_confirm(f, id, *action);
        }
    }

    /// `manny / <proyecto>`, como el `owner / repo` de GitHub.
    fn render_crumb(&self, f: &mut Frame, area: Rect) {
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
    fn render_search(&self, f: &mut Frame, area: Rect) {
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
            let total = self.items.iter().filter(|i| self.matches(i)).count();
            let cursor = Span::styled(if searching { "▏" } else { "" }, Style::new().fg(ACCENT));
            (Line::from(vec![Span::styled(self.filter.clone(), TEXT), cursor]), Line::styled(format!("{total} results"), MUTED))
        };
        f.render_widget(query, inner);
        f.render_widget(Paragraph::new(hint).alignment(Alignment::Right), inner);
    }

    /// Pestañas con contador y la activa subrayada en coral sobre una línea de borde.
    fn render_tabs(&self, f: &mut Frame, area: Rect) {
        let (spans, ranges) = self.tab_spans();
        let active = &ranges[self.tab];
        let [labels, line] = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(area);
        f.render_widget(Line::from(spans), labels);
        let rest = (area.width as usize).saturating_sub(active.end);
        let underline = Line::from(vec![
            Span::styled("─".repeat(active.start), Style::new().fg(BORDER)),
            Span::styled("━".repeat(active.len()), Style::new().fg(TAB_LINE)),
            Span::styled("─".repeat(rest), Style::new().fg(BORDER)),
        ]);
        f.render_widget(underline, line);
    }

    pub(super) fn tab_spans(&self) -> (Vec<Span<'static>>, Vec<Range<usize>>) {
        let mut spans = vec![Span::raw(" ")];
        let mut ranges = vec![];
        for (i, agent) in tab_agents().enumerate() {
            let n = self.items.iter().filter(|it| agent.is_none_or(|a| it.agent == a) && self.matches(it)).count();
            let start: usize = spans.iter().map(Span::width).sum();
            let on = i == self.tab;
            let label = agent.map_or("All", Agent::label);
            spans.push(Span::styled(format!(" {label} "), if on { BOLD.bg(RAISED) } else { MUTED }));
            spans.push(if on { counter(n) } else { pill(n, RAISED, FG_MUTED) });
            ranges.push(start..spans.iter().map(Span::width).sum());
            spans.push(Span::raw("   "));
        }
        (spans, ranges)
    }

    fn panel(&self, focused: bool) -> Block<'static> {
        Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().fg(if focused { ACCENT } else { BORDER }))
    }

    fn render_list(&self, f: &mut Frame, area: Rect) {
        let filtering = !self.filter.is_empty();
        let rows = self.rows();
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
                Row::Item(i) => {
                    let it = &self.items[i];
                    let mut spans = row_spans(it, "  ");
                    if !it.children.is_empty() {
                        spans.push(Span::styled(if self.expanded.contains(&it.id) { " ▾" } else { " ▸" }, MUTED));
                    }
                    if self.agent().is_none() {
                        spans.push(Span::styled(format!(" · {}", it.agent.label()), MUTED));
                    }
                    ListItem::new(Line::from(spans))
                }
                Row::Child(i, c) => {
                    let it = &self.items[i].children[c];
                    let mut spans = row_spans(it, "    ");
                    spans.push(Span::styled(format!(" {}", it.kind.label()), MUTED));
                    ListItem::new(Line::from(spans))
                }
            })
            .collect();
        let focused = self.focus == Focus::List;
        let bar = Span::styled("▌", Style::new().fg(if focused { ACCENT } else { FG_FAINT }));
        let list = List::new(list_items)
            .block(self.panel(focused))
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

    /// Clave en la columna izquierda y el valor ajustado con sangría colgante.
    fn kv(&self, out: &mut Vec<Line<'static>>, k: &str, v: &str, value_style: Style, w: usize) {
        for (n, part) in chunks(v, w.saturating_sub(KEY_W)).into_iter().enumerate() {
            let label = if n == 0 { format!("{k:<KEY_W$}") } else { " ".repeat(KEY_W) };
            out.push(Line::from(vec![Span::styled(label, MUTED), Span::styled(part, value_style)]));
        }
    }

    /// Título de sección seguido de una regla horizontal hasta el borde: `Details ─────`.
    fn section(out: &mut Vec<Line<'static>>, title: &str, w: usize) {
        out.push(Line::default());
        out.push(Line::from(vec![
            Span::styled(title.to_string(), BOLD),
            Span::styled(format!(" {}", "─".repeat(w.saturating_sub(title.chars().count() + 1))), Style::new().fg(BORDER)),
        ]));
    }

    fn detail_lines(&self, it: &Item, w: usize) -> Vec<Line<'static>> {
        let mut out = vec![Line::styled(it.name.clone(), BOLD)];
        if let Some(d) = &it.description {
            out.extend(wrap(d, w).into_iter().map(|l| Line::styled(l, MUTED)));
        }

        Self::section(&mut out, "Details", w);
        if let Some(v) = &it.version {
            self.kv(&mut out, "version", v, TEXT, w);
        }
        self.kv(&mut out, "agent", it.agent.label(), TEXT, w);
        self.kv(&mut out, "type", it.kind.label(), TEXT, w);
        self.kv(&mut out, "scope", if it.scope == Scope::Global { "global" } else { "project" }, TEXT, w);
        let state = match it.state {
            State::Enabled => pill("● enabled", GREEN_BG, WHITE),
            State::Disabled => pill("○ disabled", FG_FAINT, WHITE),
            State::Broken => pill("✗ broken link", RED_BG, WHITE),
        };
        out.push(Line::from(vec![Span::styled(format!("{:<KEY_W$}", "state"), MUTED), state]));

        Self::section(&mut out, "Location", w);
        self.kv(&mut out, "path", &self.path_text(&it.path), TEXT, w);
        if let Some(real) = it.real.as_ref().filter(|r| **r != it.path) {
            self.kv(&mut out, "real path", &self.path_text(real), TEXT, w);
        }
        for p in it.paths.iter().filter(|p| **p != it.path && Some(*p) != it.real.as_ref()) {
            self.kv(&mut out, "also", &self.path_text(p), TEXT, w);
        }

        if !it.source.is_empty() {
            Self::section(&mut out, "Source", w);
            for (k, v) in &it.source {
                let (v, style) = match v {
                    v if v.starts_with('/') => (self.path_text(Path::new(v)), TEXT),
                    v if v.starts_with("http") => (v.clone(), Style::new().fg(ACCENT).add_modifier(Modifier::UNDERLINED)),
                    v => (v.clone(), TEXT),
                };
                self.kv(&mut out, k, &v, style, w);
            }
        }
        if !it.notes.is_empty() {
            Self::section(&mut out, "Notes", w);
            for n in &it.notes {
                out.extend(wrap(n, w).into_iter().map(|l| Line::styled(l, Style::new().fg(YELLOW))));
            }
        }
        if let Some(file) = &it.main_file {
            Self::section(&mut out, "File", w);
            out.extend(self.viewer(file, w));
        }
        out
    }

    /// Visor tipo blob de GitHub: cabecera con nombre y líneas, números de línea y frontmatter atenuado.
    fn viewer(&self, file: &Path, w: usize) -> Vec<Line<'static>> {
        let border = Style::new().fg(BORDER);
        let text = match fs::read_to_string(file) {
            Ok(t) => t,
            Err(e) => return vec![Line::styled(format!("{}: {e}", self.path_text(file)), Style::new().fg(RED))],
        };
        let lines: Vec<&str> = text.lines().collect();
        let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let title = format!(" {name} · {} lines ", lines.len());
        // "╭─" y "╮" ocupan 3 columnas fuera del título.
        let fill = w.saturating_sub(title.chars().count() + 3);
        let mut out = vec![Line::from(vec![
            Span::styled("╭─", border),
            Span::styled(title, BOLD),
            Span::styled(format!("{}╮", "─".repeat(fill)), border),
        ])];
        let gutter = lines.len().to_string().len();
        // El texto ocupa lo que dejan "│ ", el número, "  " y " │".
        let text_w = w.saturating_sub(gutter + 6).max(1);
        // Frontmatter YAML: el bloque entre dos `---` de la primera línea se atenúa.
        let mut in_frontmatter = lines.first().is_some_and(|l| l.trim_end() == "---");
        for (i, l) in lines.iter().enumerate() {
            let style = if in_frontmatter { MUTED } else { TEXT };
            if i > 0 && in_frontmatter && l.trim_end() == "---" {
                in_frontmatter = false;
            }
            for (n, part) in chunks(l, text_w).into_iter().enumerate() {
                let num = if n == 0 { format!("{:>gutter$}", i + 1) } else { " ".repeat(gutter) };
                let pad = text_w.saturating_sub(part.chars().count());
                out.push(Line::from(vec![
                    Span::styled("│ ", border),
                    Span::styled(num, Style::new().fg(FG_FAINT)),
                    Span::raw("  "),
                    Span::styled(part, style),
                    Span::raw(" ".repeat(pad)),
                    Span::styled(" │", border),
                ]));
            }
        }
        out.push(Line::styled(format!("╰{}╯", "─".repeat(w.saturating_sub(2))), border));
        out
    }

    /// Resumen de un grupo cuando la fila seleccionada es su cabecera.
    fn group_lines(&self, kind: Kind) -> Vec<Line<'static>> {
        let items: Vec<&Item> = self.items.iter().filter(|i| self.in_tab(i) && i.kind == kind && self.matches(i)).collect();
        let on = items.iter().filter(|i| i.state == State::Enabled).count();
        let off = items.iter().filter(|i| i.state == State::Disabled).count();
        // Lo que no está habilitado ni deshabilitado es un enlace roto.
        let broken = items.len() - on - off;
        let mut stats = vec![
            Span::styled("●", Style::new().fg(GREEN)),
            Span::styled(format!(" {on} enabled   "), MUTED),
            Span::styled("○", DIMMED),
            Span::styled(format!(" {off} disabled"), MUTED),
        ];
        if broken > 0 {
            stats.push(Span::styled("   ✗", Style::new().fg(RED)));
            stats.push(Span::styled(format!(" {broken} broken"), MUTED));
        }
        vec![Line::from(vec![Span::styled(kind.group(), BOLD), Span::raw(" "), counter(items.len())]), Line::default(), Line::from(stats)]
    }

    fn render_detail(&self, f: &mut Frame, area: Rect) {
        let block = self.panel(self.focus == Focus::Detail).padding(Padding::horizontal(1));
        let w = block.inner(area).width as usize;
        let lines = match self.rows().get(self.selected).copied() {
            Some(Row::Header(k, _)) => self.group_lines(k),
            r => self.item_at(r).map(|it| self.detail_lines(it, w)).unwrap_or_default(),
        };
        f.render_widget(Paragraph::new(lines).block(block).scroll((self.detail_scroll, 0)), area);
    }

    fn render_footer(&self, f: &mut Frame, area: Rect) {
        let keys: &[(&str, &str)] = match (&self.mode, self.focus) {
            (Mode::Search, _) => &[("Enter", "keep"), ("Esc", "clear")],
            (Mode::Confirm(..), _) => &[("Enter", "confirm"), ("Esc", "cancel")],
            (Mode::Normal, Focus::Detail) => &[("↑↓", "scroll"), ("←", "back"), ("q", "quit")],
            (Mode::Normal, Focus::List) => &[
                ("Tab", "agent"),
                ("Enter", "open"),
                ("→", "detail"),
                ("Space", "toggle"),
                ("Del", "delete"),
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
        let [left, right] = Layout::horizontal([Constraint::Length(hints.width() as u16), Constraint::Min(0)]).areas(area);
        f.render_widget(hints, left);
        let warning = Line::styled(format!("{} ", self.warning), Style::new().fg(YELLOW));
        f.render_widget(Paragraph::new(warning).alignment(Alignment::Right), right);
    }

    fn render_confirm(&self, f: &mut Frame, id: &str, action: Action) {
        let Some(it) = self.items.iter().find(|i| i.id == id) else { return };
        let delete = action == Action::Delete;
        let enable = !delete && it.state == State::Disabled;
        let verb = match (delete, enable) {
            (true, _) => "Delete",
            (false, true) => "Enable",
            (false, false) => "Disable",
        };
        let title = Style::new().fg(if delete { RED } else { FG }).add_modifier(Modifier::BOLD);
        let mut lines = vec![Line::styled(format!("{verb} {}?", it.name), title), Line::default()];
        let installed = self.home.join(".claude/plugins/installed_plugins.json");
        let (label, paths): (&str, Vec<&PathBuf>) = match (&it.toggle, delete) {
            (Toggle::Files(m), true) => ("moves to the system trash", m.iter().collect()),
            (Toggle::None(_), true) => ("moves to the system trash", vec![&it.path]),
            (Toggle::ClaudePlugin { settings, .. }, true) => ("removes it from", vec![&installed, settings]),
            (Toggle::Files(m), false) => ("moves", m.iter().collect()),
            (Toggle::ClaudePlugin { settings, .. }, false) => ("edits", vec![settings]),
            (Toggle::OpencodePlugin { config, .. }, true) => ("removes it from", vec![config]),
            (Toggle::OpencodePlugin { config, .. }, false) => ("edits", vec![config]),
            (Toggle::None(_), false) => ("", vec![]),
        };
        lines.push(Line::styled(label, MUTED));
        lines.extend(paths.into_iter().map(|p| Line::styled(format!("  {}", self.path_text(p)), TEXT)));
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
        let h = (lines.len() as u16 + 4).min(area.height);
        let rect = Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h };
        let block = self.panel(true).padding(Padding::uniform(1)).style(Style::new().bg(OVERLAY));
        f.render_widget(Clear, rect);
        f.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: false }), rect);
    }
}

/// Marcador de estado, nombre, alcance y `via`. Las filas desactivadas van atenuadas.
fn row_spans(it: &Item, indent: &'static str) -> Vec<Span<'static>> {
    let (marker, marker_style) = match it.state {
        State::Enabled => ("●", Style::new().fg(GREEN)),
        State::Disabled => ("○", DIMMED),
        State::Broken => ("✗", Style::new().fg(RED)),
    };
    let text = if it.state == State::Disabled { DIMMED } else { TEXT };
    let mut spans = vec![
        Span::raw(indent),
        Span::styled(marker, marker_style),
        Span::styled(format!(" {}", it.name), text),
        Span::styled(format!(" {}", it.scope.tag()), MUTED),
    ];
    spans.extend(it.via.map(|v| Span::styled(format!(" {v}"), MUTED)));
    spans
}
