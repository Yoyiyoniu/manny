use std::fs;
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
use super::{Action, App, Focus, Group, Mark, Mode, Row, Selection, TOAST_TIME, Tone};
use crate::agents::CURSOR_CACHE_NOTE;
use crate::model::{Agent, Item, Kind, Scope, State, Toggle};

const SCROLL_PADDING: usize = 5;
const TOAST_H: u16 = 4;
const TOAST_CHROME_W: u16 = 4;
const TOAST_MARGIN_X: u16 = 2;
const TOAST_MARGIN_Y: u16 = 1;
const PREVIEW_W: usize = 28;

impl App {
    pub fn render(&self, f: &mut Frame) {
        let area = f.area();
        f.render_widget(Block::new().style(Style::new().bg(CANVAS).fg(FG)), area);
        let [header, body, foot] = Layout::vertical([Constraint::Length(3), Constraint::Min(0), Constraint::Length(1)]).areas(area);
        // Buscador: 40 % del ancho, al menos 30 columnas y nunca más que la barra entera.
        let search_w = (area.width * 2 / 5).max(30.min(area.width));
        let [crumb, search] = Layout::horizontal([Constraint::Min(0), Constraint::Length(search_w)]).areas(header);
        self.render_crumb(f, crumb.inner(Margin { vertical: 1, horizontal: 0 }));
        self.render_search(f, search);
        let [left, middle] = self.split;
        let panels =
            Layout::horizontal([Constraint::Percentage(left), Constraint::Percentage(middle - left), Constraint::Fill(1)]).areas(body);
        self.panels.set(panels);
        let [agents_area, list_area, detail_area] = panels;
        self.render_agents(f, agents_area);
        self.render_list(f, list_area);
        self.render_detail(f, detail_area);
        self.render_footer(f, foot);
        self.render_selection(f);
        self.render_toast(f, body);
        if let Mode::Confirm(id, action) = &self.mode {
            self.render_confirm(f, id, *action);
        }
    }

    fn render_toast(&self, f: &mut Frame, body: Rect) {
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
        let width = (title.width().max(detail.width()) as u16 + TOAST_CHROME_W).min(body.width);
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

    fn render_selection(&self, f: &mut Frame) {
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
            let total = self.tab_count(None);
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

    fn render_agents(&self, f: &mut Frame, area: Rect) {
        let focused = self.focus == Focus::Agents;
        let rows: Vec<ListItem> = self
            .tab_counts()
            .into_iter()
            .map(|(agent, n)| {
                let label = agent.map_or("All", Agent::label);
                let style = match agent {
                    Some(a) => Style::new().fg(agent_color(a)).add_modifier(Modifier::BOLD),
                    None => BOLD,
                };
                ListItem::new(Line::from(vec![Span::styled(label, style), Span::raw(" "), counter(n)]))
            })
            .collect();
        let bar_color = self.agent().map_or(ACCENT, agent_color);
        let bar_style = Style::new().fg(bar_color);
        let bar = Span::styled("▌", if focused { bar_style } else { bar_style.add_modifier(Modifier::DIM) });
        let list = List::new(rows)
            .block(self.panel(focused))
            .highlight_style(Style::new().bg(RAISED))
            .highlight_symbol(Line::from(bar))
            .highlight_spacing(HighlightSpacing::Always);
        f.render_stateful_widget(list, area, &mut ListState::default().with_selected(Some(self.tab)));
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
                Row::Group(g) => {
                    let group = &self.groups[g];
                    let members = self.members(group);
                    ListItem::new(Line::from(self.group_row_spans(group, &members)))
                }
                Row::Item(i) => {
                    let it = &self.items[i];
                    let mut spans = row_spans(it, "  ");
                    if !it.children.is_empty() {
                        spans.push(Span::styled(if self.expanded.contains(&it.id) { " ▾" } else { " ▸" }, MUTED));
                    }
                    if self.agent().is_none() {
                        spans.push(Span::styled(format!(" · {}", it.agent.label()), Style::new().fg(agent_color(it.agent))));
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

    fn group_scopes(&self, members: &[usize]) -> Vec<Scope> {
        let mut scopes: Vec<Scope> = members.iter().map(|&m| self.items[m].scope).collect();
        scopes.sort_by_key(|s| *s as u8);
        scopes.dedup();
        scopes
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
        self.kv(&mut out, "agent", it.agent.label(), Style::new().fg(agent_color(it.agent)), w);
        self.kv(&mut out, "type", it.kind.label(), TEXT, w);
        self.kv(&mut out, "scope", it.scope.label(), TEXT, w);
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
        let (mut on, mut off, mut mixed, mut broken, mut total) = (0, 0, 0, 0, 0);
        for g in self.groups.iter().filter(|g| g.kind == kind) {
            let members = self.members(g);
            if members.is_empty() || !self.group_matches(g) {
                continue;
            }
            total += 1;
            match self.mark(&members) {
                Mark::On => on += 1,
                Mark::Off => off += 1,
                Mark::Mixed => mixed += 1,
                Mark::Broken => broken += 1,
            }
        }
        if kind == Kind::Plugin {
            for i in self.items.iter().filter(|i| i.kind == Kind::Plugin && self.in_tab(i) && self.matches(i)) {
                total += 1;
                match i.state {
                    State::Enabled => on += 1,
                    State::Disabled => off += 1,
                    State::Broken => broken += 1,
                }
            }
        }
        let mut stats = vec![
            Span::styled("●", Style::new().fg(GREEN)),
            Span::styled(format!(" {on} enabled   "), MUTED),
            Span::styled("○", DIMMED),
            Span::styled(format!(" {off} disabled"), MUTED),
        ];
        if mixed > 0 {
            stats.push(Span::styled("   ◐", Style::new().fg(YELLOW)));
            stats.push(Span::styled(format!(" {mixed} mixed"), MUTED));
        }
        if broken > 0 {
            stats.push(Span::styled("   ✗", Style::new().fg(RED)));
            stats.push(Span::styled(format!(" {broken} broken"), MUTED));
        }
        vec![Line::from(vec![Span::styled(kind.group(), BOLD), Span::raw(" "), counter(total)]), Line::default(), Line::from(stats)]
    }

    fn group_detail(&self, g: &Group, w: usize) -> Vec<Line<'static>> {
        let members = self.members(g);
        let mut out = vec![Line::styled(g.name.clone(), BOLD)];
        if let Some(d) = members.iter().find_map(|&m| self.items[m].description.clone()) {
            out.extend(wrap(&d, w).into_iter().map(|l| Line::styled(l, MUTED)));
        }

        Self::section(&mut out, "Details", w);
        let mut versions: Vec<String> = members.iter().filter_map(|&m| self.items[m].version.clone()).collect();
        versions.sort();
        versions.dedup();
        if !versions.is_empty() {
            self.kv(&mut out, "version", &versions.join(", "), TEXT, w);
        }
        self.kv(&mut out, "type", g.kind.label(), TEXT, w);
        let scope = self.group_scopes(&members).into_iter().map(Scope::label).collect::<Vec<_>>().join(", ");
        self.kv(&mut out, "scope", &scope, TEXT, w);
        let on = members.iter().filter(|&&m| self.items[m].state == State::Enabled).count();
        let off = members.iter().filter(|&&m| self.items[m].state == State::Disabled).count();
        let broken = members.len() - on - off;
        let badge = match self.mark(&members) {
            Mark::On => pill("● enabled", GREEN_BG, WHITE),
            Mark::Off => pill("○ disabled", FG_FAINT, WHITE),
            Mark::Mixed => pill("◐ mixed", RAISED, YELLOW),
            Mark::Broken => pill("✗ broken", RED_BG, WHITE),
        };
        let mut state = vec![Span::styled(format!("{:<KEY_W$}", "state"), MUTED), badge];
        state.push(Span::styled(format!("  {on} enabled · {off} disabled"), MUTED));
        if broken > 0 {
            state.push(Span::styled(format!(" · {broken} broken"), Style::new().fg(RED)));
        }
        out.push(Line::from(state));
        self.kv(&mut out, "locations", &members.len().to_string(), TEXT, w);

        Self::section(&mut out, "Agents", w);
        let sel = self.detail_sel.min(members.len().saturating_sub(1));
        for (i, &m) in members.iter().enumerate() {
            let it = &self.items[m];
            let selected = i == sel;
            let (marker, marker_style) = state_marker(it.state, it.agent);
            let bar = if selected { Span::styled("▌", Style::new().fg(agent_color(it.agent))) } else { Span::raw(" ") };
            let mut line = vec![
                Span::raw(" "),
                bar,
                Span::styled(marker, marker_style),
                Span::styled(
                    format!(" {:<11}", it.agent.label()),
                    Style::new().fg(agent_color(it.agent)).add_modifier(if selected { Modifier::BOLD } else { Modifier::empty() }),
                ),
            ];
            if let Some(v) = it.via {
                line.push(Span::styled(format!(" {v:<10}"), MUTED));
            }
            out.push(Line::from(line));
            for p in &it.paths {
                out.push(Line::from(vec![Span::raw("       "), Span::styled(self.path_text(p), if selected { TEXT } else { MUTED })]));
            }
        }
        if self.agent().is_none() {
            for agent in Agent::ALL {
                if !g.members.iter().any(|&m| self.items[m].agent == agent) {
                    out.push(Line::from(vec![
                        Span::raw("  "),
                        Span::styled("–", DIMMED),
                        Span::styled(format!(" {}  not installed", agent.label()), Style::new().fg(FG_FAINT)),
                    ]));
                }
            }
        }

        let mut sources: Vec<(&'static str, String)> = members.iter().flat_map(|&m| self.items[m].source.iter().cloned()).collect();
        sources.sort();
        sources.dedup();
        if !sources.is_empty() {
            Self::section(&mut out, "Source", w);
            for (k, v) in &sources {
                let (v, style) = match v.as_str() {
                    v if v.starts_with('/') => (self.path_text(Path::new(v)), TEXT),
                    v if v.starts_with("http") => (v.to_string(), Style::new().fg(ACCENT).add_modifier(Modifier::UNDERLINED)),
                    v => (v.to_string(), TEXT),
                };
                self.kv(&mut out, k, &v, style, w);
            }
        }
        let mut notes: Vec<String> = members.iter().flat_map(|&m| self.items[m].notes.iter().cloned()).collect();
        notes.sort();
        notes.dedup();
        if !notes.is_empty() {
            Self::section(&mut out, "Notes", w);
            for n in &notes {
                out.extend(wrap(n, w).into_iter().map(|l| Line::styled(l, Style::new().fg(YELLOW))));
            }
        }
        if let Some(&m) = members.get(sel)
            && let Some(file) = &self.items[m].main_file
        {
            Self::section(&mut out, "File", w);
            out.extend(self.viewer(file, w));
        }
        out
    }

    fn render_detail(&self, f: &mut Frame, area: Rect) {
        let block = self.panel(self.focus == Focus::Detail).padding(Padding::horizontal(1));
        let w = block.inner(area).width as usize;
        let lines = match self.rows().get(self.selected).copied() {
            Some(Row::Header(k, _)) => self.group_lines(k),
            Some(Row::Group(g)) => self.group_detail(&self.groups[g], w),
            r => self.item_at(r).map(|it| self.detail_lines(it, w)).unwrap_or_default(),
        };
        f.render_widget(Paragraph::new(lines).block(block).scroll((self.detail_scroll, 0)), area);
    }

    fn render_footer(&self, f: &mut Frame, area: Rect) {
        let keys: &[(&str, &str)] = match (&self.mode, self.focus) {
            (Mode::Search, _) => &[("Enter", "keep"), ("Esc", "clear"), ("Ctrl+V", "paste")],
            (Mode::Confirm(..), _) => &[("Enter", "confirm"), ("Esc", "cancel")],
            (Mode::Normal, Focus::Detail) => &[
                ("↑↓", "agent"),
                ("Space", "toggle"),
                ("a", "all"),
                ("Enter", "open"),
                ("PgUp/PgDn", "scroll"),
                ("←", "back"),
                ("q", "quit"),
            ],
            (Mode::Normal, Focus::Agents) => &[("↑↓", "agent"), ("→", "list"), ("q", "quit")],
            (Mode::Normal, Focus::List) => &[
                ("Tab", "agent"),
                ("Enter", "open"),
                ("→", "detail"),
                ("Space", "manage"),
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
        if !delete {
            let affected = self.affected(&it);
            if affected.len() > 1 {
                lines.push(Line::default());
                lines.push(Line::styled("affects", MUTED));
                for a in affected {
                    let (marker, marker_style) = state_marker(a.state, a.agent);
                    let mut spans = vec![
                        Span::raw("  "),
                        Span::styled(marker, marker_style),
                        Span::styled(format!(" {:<11}", a.agent.label()), Style::new().fg(agent_color(a.agent))),
                    ];
                    if let Some(v) = a.via {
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
        let h = (lines.len() as u16 + 4).min(area.height);
        let rect = Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h };
        let block = self.panel(true).padding(Padding::uniform(1)).style(Style::new().bg(OVERLAY));
        f.render_widget(Clear, rect);
        f.render_widget(Paragraph::new(lines).block(block).wrap(Wrap { trim: false }), rect);
    }
}

/// Marcador de estado, nombre, alcance y `via`. Las filas desactivadas van atenuadas.
fn row_spans(it: &Item, indent: &'static str) -> Vec<Span<'static>> {
    let (marker, marker_style) = state_marker(it.state, it.agent);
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

fn state_marker(state: State, agent: Agent) -> (&'static str, Style) {
    match state {
        State::Enabled => ("●", Style::new().fg(agent_color(agent))),
        State::Disabled => ("○", DIMMED),
        State::Broken => ("✗", Style::new().fg(RED)),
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
