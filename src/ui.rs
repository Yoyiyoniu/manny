use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Alignment, Constraint, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Clear, HighlightSpacing, List, ListItem, ListState, Padding, Paragraph, Scrollbar, ScrollbarOrientation,
    ScrollbarState, Wrap,
};
use ratatui::{DefaultTerminal, Frame};

use crate::model::{Agent, Item, Kind, Scope, State, Toggle, tilde};
use crate::scan::{CURSOR_CACHE_NOTE, scan};
use crate::toggle;

// Paleta GitHub Dark (Primer). Las superficies son neutras; el color va en estado y foco.
const CANVAS: Color = Color::Rgb(13, 17, 23); // #0d1117
const OVERLAY: Color = Color::Rgb(22, 27, 34); // #161b22 diálogos
const RAISED: Color = Color::Rgb(33, 38, 45); // #21262d teclas, etiquetas, selección
const BORDER: Color = Color::Rgb(48, 54, 61); // #30363d
const FG: Color = Color::Rgb(230, 237, 243); // #e6edf3
const FG_MUTED: Color = Color::Rgb(145, 152, 161); // #9198a1
const FG_FAINT: Color = Color::Rgb(110, 118, 129); // #6e7681
const ACCENT: Color = Color::Rgb(47, 129, 247); // #2f81f7 foco, selección, enlaces
const TAB_LINE: Color = Color::Rgb(247, 129, 102); // #f78166 pestaña activa
const GREEN: Color = Color::Rgb(63, 185, 80); // #3fb950
const GREEN_BG: Color = Color::Rgb(35, 134, 54); // #238636
const RED: Color = Color::Rgb(248, 81, 73); // #f85149
const RED_BG: Color = Color::Rgb(218, 54, 51); // #da3633
const YELLOW: Color = Color::Rgb(210, 153, 34); // #d29922
const WHITE: Color = Color::Rgb(255, 255, 255);

const MUTED: Style = Style::new().fg(FG_MUTED);
const DIMMED: Style = Style::new().fg(FG_FAINT).add_modifier(Modifier::DIM);
const BOLD: Style = Style::new().fg(FG).add_modifier(Modifier::BOLD);
const TEXT: Style = Style::new().fg(FG);
/// Ancho de la columna de claves en el detalle.
const KEY_W: usize = 11;

/// Texto con relleno de un espacio a cada lado sobre un fondo: contadores, etiquetas y teclas.
fn pill(text: impl std::fmt::Display, bg: Color, fg: Color) -> Span<'static> {
    Span::styled(format!(" {text} "), Style::new().bg(bg).fg(fg))
}

fn counter(n: usize) -> Span<'static> {
    pill(n, BORDER, FG)
}

fn key(k: &str) -> Span<'static> {
    pill(k, RAISED, FG)
}

/// Ajuste por palabras a `width` columnas; una palabra más larga que la línea se corta.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out: Vec<String> = vec![];
    let mut line = String::new();
    for word in text.split_whitespace() {
        let mut chars: Vec<char> = word.chars().collect();
        let used = line.chars().count();
        if used > 0 && used + 1 + chars.len() <= width {
            line.push(' ');
            line.extend(chars);
            continue;
        }
        if used > 0 {
            out.push(std::mem::take(&mut line));
        }
        while chars.len() > width {
            out.push(chars.drain(..width).collect());
        }
        line = chars.into_iter().collect();
    }
    out.push(line);
    out
}

/// Corta en trozos de `width` caracteres sin tocar los espacios (para el visor de archivos).
fn chunks(text: &str, width: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return vec![String::new()];
    }
    chars.chunks(width.max(1)).map(|c| c.iter().collect()).collect()
}

/// Color del mensaje de estado del pie.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tone {
    Ok,
    Warn,
    Err,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Focus {
    List,
    Detail,
}

#[derive(Clone, PartialEq, Debug)]
enum Mode {
    Normal,
    Search,
    /// Id del elemento y lo que se confirma.
    Confirm(String, Action),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Toggle,
    Delete,
}

/// Una fila visible de la lista: cabecera de grupo, elemento o hijo de plugin.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Row {
    Header(Kind, usize),
    Item(usize),
    Child(usize, usize),
}

pub struct App {
    home: PathBuf,
    project: Option<PathBuf>,
    items: Vec<Item>,
    tab: usize,
    collapsed: HashSet<(Agent, Kind)>,
    expanded: HashSet<String>,
    selected: usize,
    focus: Focus,
    mode: Mode,
    filter: String,
    detail_scroll: u16,
    status: String,
    tone: Tone,
    warning: String,
    /// Papelera freedesktop donde van los elementos eliminados.
    trash: PathBuf,
    pub quit: bool,
    /// Archivo que el bucle principal debe abrir en $EDITOR.
    pub open: Option<PathBuf>,
}

impl App {
    pub fn new(home: PathBuf, project: Option<PathBuf>) -> App {
        let collapsed = Agent::ALL
            .iter()
            .flat_map(|a| [Kind::Plugin, Kind::Agent, Kind::Command].map(|k| (*a, k)))
            .collect();
        let trash = home.join(".local/share/Trash");
        let mut app = App {
            trash,
            home,
            project,
            items: vec![],
            tab: 0,
            collapsed,
            expanded: HashSet::new(),
            selected: 0,
            focus: Focus::List,
            mode: Mode::Normal,
            filter: String::new(),
            detail_scroll: 0,
            status: String::new(),
            tone: Tone::Ok,
            warning: String::new(),
            quit: false,
            open: None,
        };
        app.reload();
        app
    }

    /// Reescanea y conserva la selección por identidad; si el elemento ya no está, la misma posición.
    fn reload(&mut self) {
        let keep = self.selected_id();
        let s = scan(&self.home, self.project.as_deref());
        self.items = s.items;
        self.warning = match s.warnings.as_slice() {
            [] => String::new(),
            [w] => w.clone(),
            [w, rest @ ..] => format!("{w} (+{} more)", rest.len()),
        };
        let rows = self.rows();
        let found = keep.and_then(|id| rows.iter().position(|r| self.row_id(*r) == id));
        self.selected = found.unwrap_or(self.selected.min(rows.len().saturating_sub(1)));
    }

    fn agent(&self) -> Agent {
        Agent::ALL[self.tab]
    }

    fn matches(&self, item: &Item) -> bool {
        let f = self.filter.to_lowercase();
        f.is_empty()
            || item.name.to_lowercase().contains(&f)
            || item.description.as_ref().is_some_and(|d| d.to_lowercase().contains(&f))
    }

    fn rows_for(&self, agent: Agent) -> Vec<Row> {
        let filtering = !self.filter.is_empty();
        let mut out = vec![];
        for kind in Kind::ALL {
            let idx: Vec<usize> = (0..self.items.len())
                .filter(|&n| {
                    let i = &self.items[n];
                    i.agent == agent && i.kind == kind && self.matches(i)
                })
                .collect();
            if filtering && idx.is_empty() {
                continue;
            }
            out.push(Row::Header(kind, idx.len()));
            if !filtering && self.collapsed.contains(&(agent, kind)) {
                continue;
            }
            for i in idx {
                out.push(Row::Item(i));
                if self.expanded.contains(&self.items[i].id) {
                    out.extend((0..self.items[i].children.len()).map(|c| Row::Child(i, c)));
                }
            }
        }
        out
    }

    fn rows(&self) -> Vec<Row> {
        self.rows_for(self.agent())
    }

    fn row_id(&self, r: Row) -> String {
        match r {
            Row::Header(k, _) => format!("header:{k:?}"),
            Row::Item(i) => self.items[i].id.clone(),
            Row::Child(i, c) => self.items[i].children[c].id.clone(),
        }
    }

    fn selected_id(&self) -> Option<String> {
        self.rows().get(self.selected).map(|r| self.row_id(*r))
    }

    fn item_at(&self, r: Option<Row>) -> Option<&Item> {
        match r? {
            Row::Header(..) => None,
            Row::Item(i) => Some(&self.items[i]),
            Row::Child(i, c) => Some(&self.items[i].children[c]),
        }
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            self.quit = true;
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
                    KeyCode::Esc => {
                        self.filter.clear();
                        self.mode = Mode::Normal;
                    }
                    _ => return,
                }
                self.selected = 0;
                self.detail_scroll = 0;
            }
            Mode::Normal => self.on_normal_key(key.code),
        }
    }

    fn on_normal_key(&mut self, code: KeyCode) {
        self.status.clear();
        let rows = self.rows();
        let row = rows.get(self.selected).copied();
        let detail = self.focus == Focus::Detail;
        match code {
            KeyCode::Up if detail => self.detail_scroll = self.detail_scroll.saturating_sub(1),
            KeyCode::Down if detail => self.detail_scroll = self.detail_scroll.saturating_add(1),
            KeyCode::Up => self.move_to(self.selected.saturating_sub(1)),
            KeyCode::Down => self.move_to((self.selected + 1).min(rows.len().saturating_sub(1))),
            KeyCode::Tab => self.switch_tab(1),
            KeyCode::BackTab => self.switch_tab(Agent::ALL.len() - 1),
            KeyCode::Right if matches!(row, Some(Row::Item(_) | Row::Child(..))) => self.focus = Focus::Detail,
            KeyCode::Left => self.focus = Focus::List,
            KeyCode::Enter => self.enter(row),
            KeyCode::Char(' ') => self.request_toggle(row),
            KeyCode::Delete => self.request_delete(row),
            KeyCode::F(5) => self.reload(),
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Esc if !self.filter.is_empty() => {
                self.filter.clear();
                self.selected = 0;
            }
            _ => {}
        }
    }

    fn move_to(&mut self, i: usize) {
        self.selected = i;
        self.detail_scroll = 0;
    }

    fn switch_tab(&mut self, step: usize) {
        self.tab = (self.tab + step) % Agent::ALL.len();
        self.focus = Focus::List;
        self.move_to(0);
    }

    fn enter(&mut self, row: Option<Row>) {
        match row {
            Some(Row::Header(k, _)) => {
                let group = (self.agent(), k);
                if !self.collapsed.remove(&group) {
                    self.collapsed.insert(group);
                }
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
        let Some(item) = self.item_at(row) else { return };
        let id = item.id.clone();
        match &item.toggle {
            Toggle::None(reason) => self.say(Tone::Warn, reason.clone()),
            Toggle::Files(m) if m.len() > 1 => self.mode = Mode::Confirm(id, Action::Toggle),
            _ if item.kind == Kind::Plugin => self.mode = Mode::Confirm(id, Action::Toggle),
            _ => self.apply(&id),
        }
    }

    fn apply(&mut self, id: &str) {
        let Some(item) = self.items.iter().find(|i| i.id == id).cloned() else { return };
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
            Some(Row::Item(i)) => self.mode = Mode::Confirm(self.items[i].id.clone(), Action::Delete),
            Some(Row::Child(i, _)) => {
                let msg = format!("part of plugin {}; delete the plugin", self.items[i].name);
                self.say(Tone::Warn, msg);
            }
            _ => {}
        }
    }

    fn delete(&mut self, id: &str) {
        let Some(item) = self.items.iter().find(|i| i.id == id).cloned() else { return };
        match toggle::delete(&item, &self.home, self.project.as_deref(), &self.trash) {
            Ok(()) => self.say(Tone::Ok, format!("deleted {}", item.name)),
            Err(e) => self.say(Tone::Err, e),
        }
        self.reload();
    }

    /// Muestra un mensaje en el pie con su tono; reemplaza al anterior.
    fn say(&mut self, tone: Tone, msg: String) {
        self.tone = tone;
        self.status = msg;
    }

    fn path_text(&self, p: &Path) -> String {
        tilde(p, &self.home)
    }

    pub fn render(&self, f: &mut Frame) {
        let area = f.area();
        f.render_widget(Block::new().style(Style::new().bg(CANVAS).fg(FG)), area);
        let [header, tabs, body, foot] =
            Layout::vertical([Constraint::Length(3), Constraint::Length(2), Constraint::Min(0), Constraint::Length(1)]).areas(area);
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

    /// `skills-manager / <proyecto>`, como el `owner / repo` de GitHub.
    fn render_crumb(&self, f: &mut Frame, area: Rect) {
        let project = self.project.as_deref().map_or("no project".into(), |p| self.path_text(p));
        let crumb = Line::from(vec![
            Span::styled(" skills-manager", MUTED),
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
        let mut spans = vec![Span::raw(" ")];
        // Columna de inicio y ancho de la pestaña activa, para trazar su línea coral.
        let mut active = (0, 0);
        for (i, &a) in Agent::ALL.iter().enumerate() {
            let n = self.items.iter().filter(|it| it.agent == a && self.matches(it)).count();
            let start: usize = spans.iter().map(Span::width).sum();
            let on = i == self.tab;
            spans.push(Span::styled(format!(" {} ", a.label()), if on { BOLD.bg(RAISED) } else { MUTED }));
            spans.push(if on { counter(n) } else { pill(n, RAISED, FG_MUTED) });
            if on {
                active = (start, spans.iter().map(Span::width).sum::<usize>() - start);
            }
            spans.push(Span::raw("   "));
        }
        let [labels, line] = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(area);
        f.render_widget(Line::from(spans), labels);
        let rest = (area.width as usize).saturating_sub(active.0 + active.1);
        let underline = Line::from(vec![
            Span::styled("─".repeat(active.0), Style::new().fg(BORDER)),
            Span::styled("━".repeat(active.1), Style::new().fg(TAB_LINE)),
            Span::styled("─".repeat(rest), Style::new().fg(BORDER)),
        ]);
        f.render_widget(underline, line);
    }

    fn panel(&self, focused: bool) -> Block<'static> {
        Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(if focused { ACCENT } else { BORDER }))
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
            .highlight_spacing(HighlightSpacing::Always);
        let mut state = ListState::default().with_selected(Some(self.selected));
        f.render_stateful_widget(list, area, &mut state);

        // Barra de desplazamiento dentro del borde, solo si las filas no caben en el panel.
        let inner = area.inner(Margin { vertical: 1, horizontal: 0 });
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
        let items: Vec<&Item> = self.items.iter().filter(|i| i.agent == self.agent() && i.kind == kind && self.matches(i)).collect();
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

pub fn run(home: PathBuf, project: Option<PathBuf>) -> io::Result<()> {
    let mut app = App::new(home, project);
    // Solo aquí se lee el entorno: los tests nunca deben tocar la papelera real.
    if let Some(data) = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()) {
        app.trash = data.join("Trash");
    }
    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, &mut app);
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    while !app.quit {
        terminal.draw(|f| app.render(f))?;
        if let Event::Key(key) = event::read()? {
            app.on_key(key);
        }
        if let Some(file) = app.open.take() {
            open_editor(terminal, app, &file)?;
        }
    }
    Ok(())
}

/// Suspende la TUI, ejecuta `$EDITOR <archivo>` y la restaura. `$EDITOR` se separa por espacios.
fn open_editor(terminal: &mut DefaultTerminal, app: &mut App, file: &Path) -> io::Result<()> {
    let editor = std::env::var("EDITOR").unwrap_or_default();
    let mut parts = editor.split_whitespace();
    let Some(cmd) = parts.next() else {
        app.say(Tone::Err, "EDITOR is not set".into());
        return Ok(());
    };
    ratatui::restore();
    let status = Command::new(cmd).args(parts).arg(file).status();
    *terminal = ratatui::init();
    terminal.clear()?;
    match status {
        Ok(s) if s.success() => app.status.clear(),
        Ok(s) => app.say(Tone::Err, format!("{cmd} exited with {s}")),
        Err(e) => app.say(Tone::Err, format!("{cmd}: {e}")),
    }
    app.reload();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::State;
    use crate::scan::tests::{Fx, fx, skill, symlink, write};
    use crossterm::event::{KeyCode, KeyModifiers};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::style::Modifier;

    fn press(app: &mut App, code: KeyCode) {
        app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    fn ctrl_f(app: &mut App) {
        app.on_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
    }

    fn typed(app: &mut App, s: &str) {
        s.chars().for_each(|c| press(app, KeyCode::Char(c)));
    }

    fn draw(app: &App) -> ratatui::buffer::Buffer {
        draw_sized(app, 100, 30)
    }

    fn draw_sized(app: &App, w: u16, h: u16) -> ratatui::buffer::Buffer {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| app.render(f)).unwrap();
        t.backend().buffer().clone()
    }

    fn screen(app: &App) -> String {
        let b = draw(app);
        (0..b.area.height)
            .map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn app(f: &Fx) -> App {
        App::new(f.home.clone(), Some(f.proj.clone()))
    }

    /// Selecciona la primera fila cuyo elemento se llama `name`.
    fn select(app: &mut App, name: &str) {
        let rows = app.rows();
        app.selected = rows
            .iter()
            .position(|r| matches!(r, Row::Item(i) if app.items[*i].name == name))
            .unwrap_or_else(|| panic!("{name} not visible"));
    }

    #[test]
    fn starts_on_claude_with_tabs_groups_and_markers() {
        let f = fx();
        skill(&f.home.join(".claude/skills"), "tdd");
        let a = app(&f);
        let s = screen(&a);
        for want in ["Claude Code", "OpenCode", "Cursor", "▾ Skills  1 ", "● tdd [G]", "▸ Plugins  0 ", " Space ", "toggle"] {
            assert!(s.contains(want), "falta {want:?} en\n{s}");
        }
        assert!(s.contains(&f.proj.display().to_string()), "raíz de proyecto en la barra\n{s}");
        assert_eq!(a.tab, 0);
        assert_eq!(a.selected, 0);
    }

    #[test]
    fn no_project_is_shown() {
        let f = fx();
        assert!(screen(&App::new(f.home.clone(), None)).contains("skills-manager / no project"));
    }

    #[test]
    fn breadcrumb_and_tab_counters_without_search() {
        let f = fx();
        skill(&f.home.join(".claude/skills"), "tdd");
        let s = screen(&app(&f));
        assert!(s.contains(&format!("skills-manager / {}", f.proj.display())), "{s}");
        // tdd también es visible en OpenCode y Cursor (via .claude).
        for want in ["Claude Code  1 ", "OpenCode  1 ", "Cursor  1 "] {
            assert!(s.contains(want), "{want}\n{s}");
        }
    }

    #[test]
    fn paints_github_canvas_background() {
        let f = fx();
        let b = draw(&app(&f));
        assert_eq!(b[(50, 15)].bg, CANVAS, "celda vacía del cuerpo");
        assert_eq!(b[(99, 29)].bg, CANVAS, "pie");
    }

    #[test]
    fn file_viewer_has_header_and_line_numbers() {
        let f = fx();
        skill(&f.home.join(".claude/skills"), "tdd");
        let mut a = app(&f);
        select(&mut a, "tdd");
        let s = screen(&a);
        for want in ["SKILL.md · 5 lines", "1  ---", "5  # tdd"] {
            assert!(s.contains(want), "{want}\n{s}");
        }
    }

    #[test]
    fn wrap_breaks_on_words_and_splits_long_words() {
        assert_eq!(wrap("uno dos tres", 7), ["uno dos", "tres"]);
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("", 4), [""]);
    }

    #[test]
    fn disabled_shared_row_is_dimmed_with_via_tag() {
        let f = fx();
        skill(&f.home.join(".agents/.disabled/skills"), "remotion");
        let mut a = app(&f);
        a.tab = 2;
        let b = draw(&a);
        let s = screen(&a);
        let y = s.lines().position(|l| l.contains("○ remotion [G] via .agents")).expect(&s);
        let x = s.lines().nth(y).unwrap().find("remotion").unwrap();
        let x = s.lines().nth(y).unwrap()[..x].chars().count() as u16;
        assert!(b[(x, y as u16)].modifier.contains(Modifier::DIM));
    }

    #[test]
    fn plugins_expand_with_indented_children() {
        let f = fx();
        write(&f.home.join(".config/opencode/plugins/ponytail/skills/review/SKILL.md"), "---\nname: review\n---\n");
        let mut a = app(&f);
        a.tab = 1;
        let header = a.rows().iter().position(|r| matches!(r, Row::Header(Kind::Plugin, _))).unwrap();
        a.selected = header;
        press(&mut a, KeyCode::Enter); // expande el grupo Plugins
        select(&mut a, "ponytail");
        press(&mut a, KeyCode::Enter); // expande el plugin
        assert!(a.rows().iter().any(|r| matches!(r, Row::Child(..))));
        assert!(screen(&a).contains("    ● review"), "{}", screen(&a));
    }

    #[test]
    fn tab_cycles_and_focus_moves_to_detail() {
        let f = fx();
        skill(&f.home.join(".claude/skills"), "tdd");
        let mut a = app(&f);
        press(&mut a, KeyCode::BackTab);
        assert_eq!(a.tab, 2);
        press(&mut a, KeyCode::Tab);
        assert_eq!(a.tab, 0);
        select(&mut a, "tdd");
        let sel = a.selected;
        press(&mut a, KeyCode::Right);
        press(&mut a, KeyCode::Down);
        assert_eq!((a.focus, a.detail_scroll, a.selected), (Focus::Detail, 1, sel));
        press(&mut a, KeyCode::Left);
        assert_eq!(a.focus, Focus::List);
        press(&mut a, KeyCode::Left);
        assert_eq!(a.focus, Focus::List, "← en la lista no hace nada");
    }

    #[test]
    fn detail_shows_metadata_source_and_content() {
        let f = fx();
        skill(&f.home.join(".agents/skills"), "remotion");
        symlink("../../.agents/skills/remotion", &f.home.join(".claude/skills/remotion"));
        write(&f.home.join(".agents/.skill-lock.json"), r#"{"skills": {"remotion": {"source": "remotion-dev/skills", "sourceUrl": "https://x.dev/r.git"}}}"#);
        let mut a = app(&f);
        select(&mut a, "remotion");
        let s = screen(&a);
        for want in ["remotion", "d remotion", "~/.claude/skills/remotion", "~/.agents/skills/remotion", "remotion-dev/skills"] {
            assert!(s.contains(want), "falta {want:?}\n{s}");
        }
        press(&mut a, KeyCode::Right);
        (0..10).for_each(|_| press(&mut a, KeyCode::Down));
        let s = screen(&a);
        assert!(s.contains("name: remotion") && s.contains("# remotion"), "el archivo se alcanza con scroll\n{s}");
    }

    #[test]
    fn detail_of_config_plugin_shows_config_path_without_content() {
        let f = fx();
        write(&f.home.join(".config/opencode/opencode.jsonc"), "{\"plugins\": [\"opencode-foo\"]}");
        let mut a = app(&f);
        a.tab = 1;
        a.collapsed.clear();
        select(&mut a, "opencode-foo");
        let s = screen(&a);
        assert!(s.contains("~/.config/opencode/opencode.jsonc"), "{s}");
        assert!(!s.contains("{\"plugins\""), "sin contenido de archivo\n{s}");
    }

    #[test]
    fn space_toggles_simple_items_immediately_and_keeps_selection() {
        let f = fx();
        write(&f.home.join(".claude/agents/reviewer.md"), "");
        let mut a = app(&f);
        a.collapsed.clear();
        select(&mut a, "reviewer");
        press(&mut a, KeyCode::Char(' '));
        assert_eq!(a.mode, Mode::Normal);
        assert!(f.home.join(".claude/.disabled/agents/reviewer.md").is_file());
        let Row::Item(i) = a.rows()[a.selected] else { panic!() };
        assert_eq!((a.items[i].name.as_str(), a.items[i].state), ("reviewer", State::Disabled));
    }

    #[test]
    fn shared_skill_asks_for_confirmation() {
        let f = fx();
        skill(&f.home.join(".agents/skills"), "find-skills");
        symlink("../../.agents/skills/find-skills", &f.home.join(".claude/skills/find-skills"));
        symlink("../../.agents/skills/find-skills", &f.home.join(".cursor/skills/find-skills"));
        let mut a = app(&f);
        select(&mut a, "find-skills");
        press(&mut a, KeyCode::Char(' '));
        assert!(matches!(a.mode, Mode::Confirm(_, Action::Toggle)));
        let s = screen(&a);
        for p in ["~/.agents/skills/find-skills", "~/.claude/skills/find-skills", "~/.cursor/skills/find-skills"] {
            assert!(s.contains(p), "{p}\n{s}");
        }
        assert!(f.home.join(".claude/skills/find-skills").exists(), "nada se mueve antes de confirmar");
        press(&mut a, KeyCode::Esc);
        assert_eq!(a.mode, Mode::Normal);
        assert!(f.home.join(".claude/skills/find-skills").exists());
        press(&mut a, KeyCode::Char(' '));
        press(&mut a, KeyCode::Enter);
        assert!(!f.home.join(".claude/skills/find-skills").exists());
    }

    #[test]
    fn cursor_cache_plugin_confirmation_repeats_the_note() {
        let f = fx();
        std::fs::create_dir_all(f.home.join(".cursor/plugins/cache/cursor-public/figma/abc")).unwrap();
        let mut a = app(&f);
        a.tab = 2;
        a.collapsed.clear();
        select(&mut a, "figma");
        press(&mut a, KeyCode::Char(' '));
        assert!(screen(&a).contains("Cursor may re-download"), "{}", screen(&a));
    }

    #[test]
    fn enter_on_an_item_requests_the_editor() {
        let f = fx();
        skill(&f.home.join(".claude/skills"), "tdd");
        let mut a = app(&f);
        select(&mut a, "tdd");
        press(&mut a, KeyCode::Enter);
        assert_eq!(a.open, Some(f.home.join(".claude/skills/tdd/SKILL.md")));
    }

    #[test]
    fn search_filters_every_tab_and_esc_clears() {
        let f = fx();
        skill(&f.home.join(".claude/skills"), "aws-cdk");
        skill(&f.home.join(".claude/skills"), "remotion");
        skill(&f.home.join(".cursor/skills"), "aws-iam");
        let mut a = app(&f);
        ctrl_f(&mut a);
        typed(&mut a, "AWS");
        let s = screen(&a);
        // OpenCode y Cursor también ven ~/.claude/skills (via .claude).
        for want in ["Claude Code  1 ", "OpenCode  1 ", "Cursor  2 "] {
            assert!(s.contains(want), "{want}\n{s}");
        }
        assert!(!s.contains("remotion"));
        press(&mut a, KeyCode::Enter);
        assert_eq!(a.mode, Mode::Normal);
        assert_eq!(a.filter, "AWS", "Enter conserva el filtro");
        press(&mut a, KeyCode::Esc);
        assert!(screen(&a).contains("remotion"));
    }

    #[test]
    fn slash_no_longer_opens_search() {
        let f = fx();
        let mut a = app(&f);
        press(&mut a, KeyCode::Char('/'));
        assert_eq!(a.mode, Mode::Normal);
    }

    #[test]
    fn search_bar_shows_hint_then_query_and_results() {
        let f = fx();
        skill(&f.home.join(".claude/skills"), "aws-cdk");
        skill(&f.home.join(".cursor/skills"), "aws-iam");
        let mut a = app(&f);
        let s = screen(&a);
        assert!(s.contains("Search all agents") && s.contains("Ctrl+F"), "{s}");
        ctrl_f(&mut a);
        typed(&mut a, "aws");
        // aws-cdk se ve en las tres pestañas (via .claude) y aws-iam en Cursor.
        let s = screen(&a);
        assert!(s.contains("aws▏") && s.contains("4 results"), "{s}");
    }

    #[test]
    fn active_tab_is_raised_and_others_are_flat() {
        let f = fx();
        let b = draw(&app(&f));
        let s = screen(&app(&f));
        let row = s.lines().position(|l| l.contains("Claude Code") && l.contains("Cursor")).unwrap();
        let line = s.lines().nth(row).unwrap();
        let col = |name: &str| line[..line.find(name).unwrap()].chars().count() as u16;
        assert_eq!(b[(col("Claude Code"), row as u16)].bg, RAISED);
        assert!(b[(col("Claude Code"), row as u16)].modifier.contains(Modifier::BOLD));
        assert_eq!(b[(col("Cursor"), row as u16)].bg, CANVAS);
    }

    #[test]
    fn detail_is_split_in_titled_sections() {
        let f = fx();
        skill(&f.home.join(".agents/skills"), "remotion");
        symlink("../../.agents/skills/remotion", &f.home.join(".claude/skills/remotion"));
        write(&f.home.join(".agents/.skill-lock.json"), r#"{"skills": {"remotion": {"source": "remotion-dev/skills"}}}"#);
        let mut a = app(&f);
        select(&mut a, "remotion");
        let s = screen(&a);
        let at = |h: &str| s.find(&format!("{h} ──")).unwrap_or_else(|| panic!("falta sección {h}\n{s}"));
        assert!(at("Details") < at("Location") && at("Location") < at("Source") && at("Source") < at("File"));
        assert!(!s.contains("Notes ──"), "sección vacía oculta");
    }

    #[test]
    fn status_message_takes_the_whole_footer() {
        let f = fx();
        let mut a = app(&f);
        a.say(Tone::Err, "conflict: ~/.claude/skills/tdd already exists (from ~/.claude/.disabled/skills/tdd)".into());
        let s = screen(&a);
        assert!(s.contains("(from ~/.claude/.disabled/skills/tdd)"), "{s}");
    }

    #[test]
    fn delete_asks_then_moves_to_trash() {
        let f = fx();
        write(&f.home.join(".claude/agents/reviewer.md"), "");
        let mut a = app(&f);
        a.collapsed.clear();
        select(&mut a, "reviewer");
        press(&mut a, KeyCode::Delete);
        assert!(matches!(a.mode, Mode::Confirm(_, Action::Delete)));
        let s = screen(&a);
        assert!(s.contains("Delete reviewer?") && s.contains("~/.claude/agents/reviewer.md"), "{s}");
        press(&mut a, KeyCode::Esc);
        assert!(f.home.join(".claude/agents/reviewer.md").exists(), "Esc no borra");
        press(&mut a, KeyCode::Delete);
        press(&mut a, KeyCode::Enter);
        assert!(!f.home.join(".claude/agents/reviewer.md").exists());
        assert!(f.home.join(".local/share/Trash/files/reviewer.md").exists());
        assert!(!a.items.iter().any(|i| i.name == "reviewer"));
        assert!(screen(&a).contains("deleted reviewer"));
    }

    #[test]
    fn plugin_children_cannot_be_deleted() {
        let f = fx();
        write(&f.home.join(".config/opencode/plugins/ponytail/skills/review/SKILL.md"), "---\nname: review\n---\n");
        let mut a = app(&f);
        a.tab = 1;
        a.collapsed.clear();
        select(&mut a, "ponytail");
        press(&mut a, KeyCode::Enter);
        a.selected = a.rows().iter().position(|r| matches!(r, Row::Child(..))).unwrap();
        press(&mut a, KeyCode::Delete);
        assert_eq!(a.mode, Mode::Normal);
        assert_eq!(a.status, "part of plugin ponytail; delete the plugin");
        assert!(f.home.join(".config/opencode/plugins/ponytail/skills/review/SKILL.md").exists());
    }

    #[test]
    fn footer_keys_fit_the_width() {
        let f = fx();
        let a = app(&f);
        let s = screen(&a);
        let foot = s.lines().last().unwrap();
        assert!(foot.contains(" Del ") && foot.contains("delete") && foot.contains("quit"), "{foot}");
        let b = draw_sized(&a, 60, 20);
        assert_eq!(b[(59, 19)].bg, CANVAS, "a 60 columnas las teclas que no caben se omiten");
    }

    #[test]
    fn q_while_searching_is_text_not_quit() {
        let f = fx();
        let mut a = app(&f);
        ctrl_f(&mut a);
        typed(&mut a, "q");
        assert!(!a.quit);
        press(&mut a, KeyCode::Esc);
        press(&mut a, KeyCode::Char('q'));
        assert!(a.quit);
    }

    #[test]
    fn f5_drops_deleted_items_and_keeps_a_valid_selection() {
        let f = fx();
        skill(&f.home.join(".claude/skills"), "a");
        skill(&f.home.join(".claude/skills"), "b");
        let mut a = app(&f);
        select(&mut a, "b");
        std::fs::remove_dir_all(f.home.join(".claude/skills/b")).unwrap();
        press(&mut a, KeyCode::F(5));
        assert!(!screen(&a).contains(" b [G]"));
        assert!(a.selected < a.rows().len());
    }
}
