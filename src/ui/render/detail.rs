use std::path::Path;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Padding, Paragraph};

use super::super::text::{chunks, wrap};
use super::super::theme::{
    ACCENT, BOLD, BORDER, DIMMED, FG_FAINT, GREEN, GREEN_BG, KEY_W, MUTED, RAISED, RED, RED_BG, TEXT, WHITE, YELLOW, agent_color, counter,
    pill,
};
use super::super::{App, Focus, Group, Mark, Row};
use super::state_marker;
use crate::model::{Item, Kind, Scope, State};

const DETAILS_TITLE: &str = "\u{f02fd} Details";
const FILE_TITLE: &str = "\u{f0214} File";

impl App {
    /// Clave en la columna izquierda y el valor ajustado con sangría colgante.
    fn kv(&self, out: &mut Vec<Line<'static>>, k: &str, v: &str, value_style: Style, w: usize) {
        for (n, part) in chunks(v, w.saturating_sub(KEY_W)).into_iter().enumerate() {
            let label = if n == 0 { key_label(k) } else { " ".repeat(KEY_W) };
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

        Self::section(&mut out, DETAILS_TITLE, w);
        if let Some(v) = &it.version {
            self.kv(&mut out, "version", v, TEXT, w);
        }
        self.kv(
            &mut out,
            "agent",
            &format!("{} {}", self.registry.icon(it.agent), self.registry.label(it.agent)),
            Style::new().fg(agent_color(&self.registry, it.agent)),
            w,
        );
        self.kv(&mut out, "type", &format!("{} {}", it.kind.icon(), it.kind.label()), TEXT, w);
        self.kv(&mut out, "scope", it.scope.label(), TEXT, w);
        let state = match it.state {
            State::Enabled => pill("● enabled", GREEN_BG, WHITE),
            State::Disabled => pill("○ disabled", FG_FAINT, WHITE),
            State::Broken => pill("✗ broken link", RED_BG, WHITE),
        };
        out.push(Line::from(vec![Span::styled(key_label("state"), MUTED), state]));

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
            Self::section(&mut out, FILE_TITLE, w);
            out.extend(self.viewer(file, w));
        }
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

        Self::section(&mut out, DETAILS_TITLE, w);
        let mut versions: Vec<String> = members.iter().filter_map(|&m| self.items[m].version.clone()).collect();
        versions.sort();
        versions.dedup();
        if !versions.is_empty() {
            self.kv(&mut out, "version", &versions.join(", "), TEXT, w);
        }
        self.kv(&mut out, "type", &format!("{} {}", g.kind.icon(), g.kind.label()), TEXT, w);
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
        let mut state = vec![Span::styled(key_label("state"), MUTED), badge];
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
            let color = agent_color(&self.registry, it.agent);
            let (marker, marker_style) = state_marker(it.state, color);
            let bar = if selected { Span::styled("▌", Style::new().fg(color)) } else { Span::raw(" ") };
            let name_modifier = if selected { Modifier::BOLD } else { Modifier::empty() };
            let mut line = vec![
                Span::raw(" "),
                bar,
                Span::styled(marker, marker_style),
                Span::styled(
                    format!(" {} {:<11}", self.registry.icon(it.agent), self.registry.label(it.agent)),
                    Style::new().fg(color).add_modifier(name_modifier),
                ),
            ];
            if let Some(v) = &it.via {
                line.push(Span::styled(format!(" {v:<10}"), MUTED));
            }
            out.push(Line::from(line));
            for p in &it.paths {
                out.push(Line::from(vec![Span::raw("       "), Span::styled(self.path_text(p), if selected { TEXT } else { MUTED })]));
            }
        }
        if self.agent().is_none() {
            for agent in self.registry.agents.iter().map(|d| d.agent) {
                if !g.members.iter().any(|&m| self.items[m].agent == agent) {
                    out.push(Line::from(vec![
                        Span::raw("  "),
                        Span::styled("–", DIMMED),
                        Span::styled(
                            format!(" {} {}  not installed", self.registry.icon(agent), self.registry.label(agent)),
                            Style::new().fg(FG_FAINT),
                        ),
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
            Self::section(&mut out, FILE_TITLE, w);
            out.extend(self.viewer(file, w));
        }
        out
    }

    pub(super) fn render_detail(&self, f: &mut Frame, area: Rect, rows: &[Row]) {
        let block = self.panel(self.focus == Focus::Detail).padding(Padding::horizontal(1));
        let w = block.inner(area).width as usize;
        let lines = match rows.get(self.selected).copied() {
            _ if self.focus == Focus::Kinds => self.group_lines(self.kind),
            Some(Row::Group(g)) => self.group_detail(&self.groups[g], w),
            r => self.item_at(r).map(|it| self.detail_lines(it, w)).unwrap_or_default(),
        };
        let max = u16::try_from(lines.len()).unwrap_or(u16::MAX).saturating_sub(block.inner(area).height);
        self.detail_max.set(max);
        f.render_widget(Paragraph::new(lines).block(block).scroll((self.detail_scroll.min(max), 0)), area);
    }
}

fn key_label(k: &str) -> String {
    let icon = match k {
        "version" => "\u{f04fc} ",
        "agent" => "\u{f06a9} ",
        "type" => "\u{f0831} ",
        "scope" => "\u{f04fe} ",
        "state" => "\u{f0521} ",
        "locations" => "\u{f034e} ",
        _ => "",
    };
    format!("{:<KEY_W$}", format!("{icon}{k}"))
}
