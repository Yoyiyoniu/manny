use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, List, ListItem, ListState, Paragraph, Tabs, Wrap};
use ratatui::{DefaultTerminal, Frame};

use crate::model::{Agent, Item, Kind, Scope, State, Toggle, tilde};
use crate::scan::{CURSOR_CACHE_NOTE, scan};
use crate::toggle;

/// Un solo acento (activo) y un rojo semántico (roto); el resto es gris.
const ACCENT: Color = Color::Green;
const MUTED: Style = Style::new().fg(Color::DarkGray);
const DIMMED: Style = Style::new().fg(Color::DarkGray).add_modifier(Modifier::DIM);
/// Fondo de la fila seleccionada cuando la lista no tiene el foco (gris oscuro de la paleta indexada).
const SELECTED_BG: Color = Color::Indexed(237);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Focus {
    List,
    Detail,
}

#[derive(Clone, PartialEq, Debug)]
enum Mode {
    Normal,
    Search,
    /// Id del elemento a confirmar.
    Confirm(String),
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
    warning: String,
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
        let mut app = App {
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
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        match self.mode.clone() {
            Mode::Confirm(id) => match key.code {
                KeyCode::Enter => {
                    self.mode = Mode::Normal;
                    self.apply(&id);
                }
                KeyCode::Esc => self.mode = Mode::Normal,
                _ => {}
            },
            Mode::Search => {
                match key.code {
                    KeyCode::Char(c) => self.filter.push(c),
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
            KeyCode::Char('/') => {
                self.mode = Mode::Search;
                self.focus = Focus::List;
            }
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
                let key = (self.agent(), k);
                if !self.collapsed.remove(&key) {
                    self.collapsed.insert(key);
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
                Some(None) => self.status = "nothing to open".into(),
                None => {}
            },
        }
    }

    fn request_toggle(&mut self, row: Option<Row>) {
        let Some(item) = self.item_at(row) else { return };
        let id = item.id.clone();
        match &item.toggle {
            Toggle::None(reason) => self.status = reason.clone(),
            Toggle::Files(m) if m.len() > 1 => self.mode = Mode::Confirm(id),
            _ if item.kind == Kind::Plugin => self.mode = Mode::Confirm(id),
            _ => self.apply(&id),
        }
    }

    fn apply(&mut self, id: &str) {
        let Some(item) = self.items.iter().find(|i| i.id == id).cloned() else { return };
        self.status = match toggle::apply(&item, &self.home, self.project.as_deref()) {
            Ok(Some(msg)) => msg,
            Ok(None) => format!("{} {}", if item.state == State::Disabled { "enabled" } else { "disabled" }, item.name),
            Err(e) => e,
        };
        self.reload();
    }

    fn path_text(&self, p: &Path) -> String {
        tilde(p, &self.home)
    }

    pub fn render(&self, f: &mut Frame) {
        let [top, body, foot] = Layout::vertical([Constraint::Length(1), Constraint::Min(0), Constraint::Length(1)]).areas(f.area());
        let project = self.project.as_deref().map_or("no project".into(), |p| self.path_text(p));
        let [tabs_area, proj_area] =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(project.chars().count() as u16 + 1)]).areas(top);
        let titles = Agent::ALL.iter().map(|&a| {
            if self.filter.is_empty() {
                a.label().to_string()
            } else {
                let n = self.items.iter().filter(|i| i.agent == a && self.matches(i)).count();
                format!("{} ({n})", a.label())
            }
        });
        let tabs = Tabs::new(titles).select(self.tab).style(MUTED).highlight_style(Style::new().fg(Color::Reset)).divider(Span::styled("│", MUTED));
        f.render_widget(tabs, tabs_area);
        f.render_widget(Paragraph::new(project).style(MUTED).alignment(Alignment::Right), proj_area);

        let [list_area, detail_area] = Layout::horizontal([Constraint::Percentage(40), Constraint::Percentage(60)]).areas(body);
        self.render_list(f, list_area);
        self.render_detail(f, detail_area);
        self.render_footer(f, foot);
        if let Mode::Confirm(id) = &self.mode {
            self.render_confirm(f, id);
        }
    }

    fn panel(&self, focused: bool) -> Block<'static> {
        Block::bordered().border_style(if focused { Style::new().fg(Color::Gray) } else { MUTED })
    }

    fn render_list(&self, f: &mut Frame, area: Rect) {
        let filtering = !self.filter.is_empty();
        let lines: Vec<ListItem> = self
            .rows()
            .into_iter()
            .map(|r| match r {
                Row::Header(k, n) => {
                    let open = filtering || !self.collapsed.contains(&(self.agent(), k));
                    ListItem::new(Line::from(vec![
                        Span::styled(if open { "▾ " } else { "▸ " }, MUTED),
                        Span::raw(k.group()),
                        Span::styled(format!(" ({n})"), MUTED),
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
        let highlight = if focused { Style::new().add_modifier(Modifier::REVERSED) } else { Style::new().bg(SELECTED_BG) };
        let list = List::new(lines).block(self.panel(focused)).highlight_style(highlight);
        let mut state = ListState::default().with_selected(Some(self.selected));
        f.render_stateful_widget(list, area, &mut state);
    }

    fn detail_lines(&self, it: &Item) -> Vec<Line<'static>> {
        let kv = |k: &str, v: String| Line::from(vec![Span::styled(format!("{k:<12}"), MUTED), Span::raw(v)]);
        let mut out = vec![kv("name", it.name.clone())];
        out.extend(it.description.clone().map(|d| kv("description", d)));
        out.extend(it.version.clone().map(|v| kv("version", v)));
        out.push(kv("agent", it.agent.label().into()));
        out.push(kv("type", it.kind.label().into()));
        out.push(kv("scope", if it.scope == Scope::Global { "global" } else { "project" }.into()));
        let state = match it.state {
            State::Enabled => "enabled",
            State::Disabled => "disabled",
            State::Broken => "broken link",
        };
        out.push(kv("state", state.into()));
        out.push(kv("path", self.path_text(&it.path)));
        if let Some(real) = it.real.as_ref().filter(|r| **r != it.path) {
            out.push(kv("real path", self.path_text(real)));
        }
        for p in it.paths.iter().filter(|p| **p != it.path && Some(*p) != it.real.as_ref()) {
            out.push(kv("also", self.path_text(p)));
        }
        for (k, v) in &it.source {
            let v = if v.starts_with('/') { self.path_text(Path::new(v)) } else { v.clone() };
            out.push(kv(k, v));
        }
        out.extend(it.notes.iter().map(|n| kv("note", n.clone())));
        if let Some(file) = &it.main_file {
            out.push(Line::styled("─".repeat(40), MUTED));
            match fs::read_to_string(file) {
                Ok(text) => out.extend(text.lines().map(|l| Line::raw(l.to_string()))),
                Err(e) => out.push(Line::styled(format!("{}: {e}", self.path_text(file)), MUTED)),
            }
        }
        out
    }

    fn render_detail(&self, f: &mut Frame, area: Rect) {
        let lines = self.item_at(self.rows().get(self.selected).copied()).map(|it| self.detail_lines(it)).unwrap_or_default();
        let p = Paragraph::new(lines)
            .block(self.panel(self.focus == Focus::Detail))
            .wrap(Wrap { trim: false })
            .scroll((self.detail_scroll, 0));
        f.render_widget(p, area);
    }

    fn render_footer(&self, f: &mut Frame, area: Rect) {
        let keys: &[(&str, &str)] = match (&self.mode, self.focus) {
            (Mode::Search, _) => &[("Enter", "keep"), ("Esc", "clear")],
            (Mode::Confirm(_), _) => &[("Enter", "confirm"), ("Esc", "cancel")],
            (Mode::Normal, Focus::Detail) => &[("↑↓", "scroll"), ("←", "back"), ("q", "quit")],
            (Mode::Normal, Focus::List) => &[
                ("↑↓", "move"),
                ("Tab", "agent"),
                ("Enter", "open"),
                ("→", "detail"),
                ("Space", "toggle"),
                ("/", "search"),
                ("F5", "refresh"),
                ("q", "quit"),
            ],
        };
        let mut spans = vec![];
        if self.mode == Mode::Search || !self.filter.is_empty() {
            spans.push(Span::raw(format!("/{}", self.filter)));
            spans.push(Span::styled(if self.mode == Mode::Search { "▏  " } else { "  " }, MUTED));
        }
        for (k, label) in keys {
            spans.push(Span::raw(*k));
            spans.push(Span::styled(format!(" {label}  "), MUTED));
        }
        let hints = Line::from(spans);
        let [left, right] = Layout::horizontal([Constraint::Length(hints.width() as u16), Constraint::Min(0)]).areas(area);
        f.render_widget(hints, left);
        let msg = if self.status.is_empty() { &self.warning } else { &self.status };
        f.render_widget(Paragraph::new(msg.as_str()).alignment(Alignment::Right), right);
    }

    fn render_confirm(&self, f: &mut Frame, id: &str) {
        let Some(it) = self.items.iter().find(|i| i.id == id) else { return };
        let verb = if it.state == State::Disabled { "Enable" } else { "Disable" };
        let mut lines = vec![Line::raw(format!("{verb} {}?", it.name)), Line::default()];
        let (label, paths): (&str, Vec<&PathBuf>) = match &it.toggle {
            Toggle::Files(m) => ("moves", m.iter().collect()),
            Toggle::ClaudePlugin { settings, .. } => ("edits", vec![settings]),
            Toggle::OpencodePlugin { config, .. } => ("edits", vec![config]),
            Toggle::None(_) => ("", vec![]),
        };
        lines.push(Line::styled(label, MUTED));
        lines.extend(paths.into_iter().map(|p| Line::raw(format!("  {}", self.path_text(p)))));
        if it.notes.iter().any(|n| n == CURSOR_CACHE_NOTE) {
            lines.push(Line::default());
            lines.push(Line::raw(CURSOR_CACHE_NOTE));
        }
        lines.push(Line::default());
        lines.push(Line::from(vec![Span::raw("Enter"), Span::styled(" confirm  ", MUTED), Span::raw("Esc"), Span::styled(" cancel", MUTED)]));
        let area = f.area();
        let w = area.width * 4 / 5;
        let h = (lines.len() as u16 + 2).min(area.height);
        let rect = Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h };
        f.render_widget(Clear, rect);
        f.render_widget(Paragraph::new(lines).block(self.panel(true)).wrap(Wrap { trim: false }), rect);
    }
}

/// Marcador de estado, nombre, alcance y `via`. Las filas desactivadas van atenuadas.
fn row_spans(it: &Item, indent: &'static str) -> Vec<Span<'static>> {
    let (marker, marker_style) = match it.state {
        State::Enabled => ("●", Style::new().fg(ACCENT)),
        State::Disabled => ("○", DIMMED),
        State::Broken => ("✗", Style::new().fg(Color::Red)),
    };
    let text = if it.state == State::Disabled { DIMMED } else { Style::new() };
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
        app.status = "EDITOR is not set".into();
        return Ok(());
    };
    ratatui::restore();
    let status = Command::new(cmd).args(parts).arg(file).status();
    *terminal = ratatui::init();
    terminal.clear()?;
    app.status = match status {
        Ok(s) if s.success() => String::new(),
        Ok(s) => format!("{cmd} exited with {s}"),
        Err(e) => format!("{cmd}: {e}"),
    };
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

    fn typed(app: &mut App, s: &str) {
        s.chars().for_each(|c| press(app, KeyCode::Char(c)));
    }

    fn draw(app: &App) -> ratatui::buffer::Buffer {
        let mut t = Terminal::new(TestBackend::new(100, 30)).unwrap();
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
        for want in ["Claude Code", "OpenCode", "Cursor", "Skills (1)", "● tdd [G]", "Plugins (0)", "Space toggle"] {
            assert!(s.contains(want), "falta {want:?} en\n{s}");
        }
        assert!(s.contains(&f.proj.display().to_string()), "raíz de proyecto en la barra\n{s}");
        assert_eq!(a.tab, 0);
        assert_eq!(a.selected, 0);
    }

    #[test]
    fn no_project_is_shown() {
        let f = fx();
        assert!(screen(&App::new(f.home.clone(), None)).contains("no project"));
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
        for want in ["name", "d remotion", "~/.claude/skills/remotion", "~/.agents/skills/remotion", "remotion-dev/skills", "# remotion"] {
            assert!(s.contains(want), "falta {want:?}\n{s}");
        }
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
        assert!(matches!(a.mode, Mode::Confirm(_)));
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
        press(&mut a, KeyCode::Char('/'));
        typed(&mut a, "AWS");
        let s = screen(&a);
        // OpenCode y Cursor también ven ~/.claude/skills (via .claude).
        for want in ["Claude Code (1)", "OpenCode (1)", "Cursor (2)"] {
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
    fn q_while_searching_is_text_not_quit() {
        let f = fx();
        let mut a = app(&f);
        press(&mut a, KeyCode::Char('/'));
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
