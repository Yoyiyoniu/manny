mod input;
mod render;
mod text;
mod theme;

use std::cell::Cell;
use std::collections::HashSet;
use std::io::{self, stdout};
use std::path::{Path, PathBuf};
use std::process::Command;

use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event};
use crossterm::execute;
use ratatui::DefaultTerminal;
use ratatui::layout::Rect;

use crate::model::{Agent, Item, Kind, tilde};
use crate::scan::scan;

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
    collapsed: HashSet<(Option<Agent>, Kind)>,
    expanded: HashSet<String>,
    selected: usize,
    focus: Focus,
    mode: Mode,
    filter: String,
    detail_scroll: u16,
    list_offset: Cell<usize>,
    list_area: Cell<Rect>,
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
        let collapsed = tab_agents().flat_map(|a| [Kind::Plugin, Kind::Agent, Kind::Command].map(|k| (a, k))).collect();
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
            list_offset: Cell::new(0),
            list_area: Cell::new(Rect::ZERO),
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

    fn agent(&self) -> Option<Agent> {
        self.tab.checked_sub(1).map(|i| Agent::ALL[i])
    }

    fn in_tab(&self, item: &Item) -> bool {
        self.agent().is_none_or(|a| item.agent == a)
    }

    fn matches(&self, item: &Item) -> bool {
        let f = self.filter.to_lowercase();
        f.is_empty() || item.name.to_lowercase().contains(&f) || item.description.as_ref().is_some_and(|d| d.to_lowercase().contains(&f))
    }

    fn rows(&self) -> Vec<Row> {
        let agent = self.agent();
        let filtering = !self.filter.is_empty();
        let mut out = vec![];
        for kind in Kind::ALL {
            let idx: Vec<usize> = (0..self.items.len())
                .filter(|&n| {
                    let i = &self.items[n];
                    self.in_tab(i) && i.kind == kind && self.matches(i)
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

    fn path_text(&self, p: &Path) -> String {
        tilde(p, &self.home)
    }
}

pub fn run(home: PathBuf, project: Option<PathBuf>) -> io::Result<()> {
    let mut app = App::new(home, project);
    // Solo aquí se lee el entorno: los tests nunca deben tocar la papelera real.
    if let Some(data) = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()) {
        app.trash = data.join("Trash");
    }
    let mut terminal = ratatui::init();
    let result = execute!(stdout(), EnableMouseCapture).and_then(|()| event_loop(&mut terminal, &mut app));
    restore();
    result
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    while !app.quit {
        terminal.draw(|f| app.render(f))?;
        match event::read()? {
            Event::Key(key) => app.on_key(key),
            Event::Mouse(mouse) => app.on_mouse(mouse),
            _ => {}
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
    restore();
    let status = Command::new(cmd).args(parts).arg(file).status();
    *terminal = ratatui::init();
    execute!(stdout(), EnableMouseCapture)?;
    terminal.clear()?;
    match status {
        Ok(s) if s.success() => app.status.clear(),
        Ok(s) => app.say(Tone::Err, format!("{cmd} exited with {s}")),
        Err(e) => app.say(Tone::Err, format!("{cmd}: {e}")),
    }
    app.reload();
    Ok(())
}

fn tab_agents() -> impl Iterator<Item = Option<Agent>> {
    [None].into_iter().chain(Agent::ALL.map(Some))
}

fn restore() {
    let _ = execute!(stdout(), DisableMouseCapture);
    ratatui::restore();
}

#[cfg(test)]
mod tests;
