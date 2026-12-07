mod input;
mod render;
mod text;
mod theme;

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::io::{self, stdout};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crossterm::event::{self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event};
use crossterm::execute;
use crossterm::style::Print;
use ratatui::DefaultTerminal;
use ratatui::layout::{Position, Rect};

use self::input::DEFAULT_POINTER;
use crate::model::{Agent, Item, Kind, tilde};
use crate::scan::scan;

const TOAST_TIME: Duration = Duration::from_secs(2);
const TOAST_TICK: Duration = Duration::from_millis(50);

/// Color del mensaje de estado del pie.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tone {
    Ok,
    Warn,
    Err,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Focus {
    Agents,
    List,
    Detail,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Sort {
    Name,
    State,
    Scope,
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

#[derive(Clone, Copy, PartialEq, Debug)]
struct Selection {
    area: Rect,
    anchor: Position,
    head: Position,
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
    panels: Cell<[Rect; 3]>,
    clear_search: Cell<Option<Rect>>,
    split: [u16; 2],
    dragging: Option<usize>,
    pointer: &'static str,
    selection: Option<Selection>,
    selected_text: RefCell<String>,
    sort: Sort,
    status: String,
    tone: Tone,
    warning: String,
    /// Papelera freedesktop donde van los elementos eliminados.
    trash: PathBuf,
    pub quit: bool,
    /// Archivo que el bucle principal debe abrir en $EDITOR.
    pub open: Option<PathBuf>,
    pub clipboard: Option<String>,
    pub paste_requested: bool,
    toast: Option<(String, Instant)>,
}

impl Sort {
    fn label(self) -> &'static str {
        match self {
            Sort::Name => "name",
            Sort::State => "state",
            Sort::Scope => "scope",
        }
    }

    fn next(self) -> Sort {
        match self {
            Sort::Name => Sort::State,
            Sort::State => Sort::Scope,
            Sort::Scope => Sort::Name,
        }
    }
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
            panels: Cell::new([Rect::ZERO; 3]),
            clear_search: Cell::new(None),
            split: [20, 55],
            dragging: None,
            pointer: DEFAULT_POINTER,
            selection: None,
            selected_text: RefCell::default(),
            clipboard: None,
            paste_requested: false,
            toast: None,
            sort: Sort::Name,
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
        self.reselect(keep);
    }

    fn reselect(&mut self, keep: Option<String>) {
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
            let mut idx: Vec<usize> = (0..self.items.len())
                .filter(|&n| {
                    let i = &self.items[n];
                    self.in_tab(i) && i.kind == kind && self.matches(i)
                })
                .collect();
            idx.sort_by_cached_key(|&n| self.sort_key(&self.items[n]));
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

    fn sort_key(&self, item: &Item) -> (u8, String) {
        let rank = match self.sort {
            Sort::Name => 0,
            Sort::State => item.state as u8,
            Sort::Scope => item.scope as u8,
        };
        (rank, item.name.to_lowercase())
    }

    fn toast_left(&self) -> Option<Duration> {
        let (_, shown) = self.toast.as_ref()?;
        Some(TOAST_TIME.saturating_sub(shown.elapsed())).filter(|left| !left.is_zero())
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
    let result = execute!(stdout(), EnableMouseCapture, EnableBracketedPaste).and_then(|()| event_loop(&mut terminal, &mut app));
    restore();
    result
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    let mut shown = DEFAULT_POINTER;
    while !app.quit {
        terminal.draw(|f| app.render(f))?;
        if let Some(left) = app.toast_left()
            && !event::poll(left.min(TOAST_TICK))?
        {
            continue;
        }
        match event::read()? {
            Event::Key(key) => app.on_key(key),
            Event::Mouse(mouse) => app.on_mouse(mouse),
            Event::Paste(text) => app.on_paste(&text),
            _ => {}
        }
        if std::mem::take(&mut app.paste_requested) {
            match read_clipboard() {
                Ok(text) => app.on_paste(&text),
                Err(e) => app.say(Tone::Err, e),
            }
        }
        if let Some(text) = app.clipboard.take() {
            send_clipboard(&text)?;
        }
        if app.pointer != shown {
            shown = app.pointer;
            set_pointer(shown)?;
        }
        if let Some(file) = app.open.take() {
            open_editor(terminal, app, &file)?;
            shown = DEFAULT_POINTER;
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
    execute!(stdout(), EnableMouseCapture, EnableBracketedPaste)?;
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

fn read_clipboard() -> Result<String, String> {
    const READERS: [(&str, &[&str]); 3] =
        [("wl-paste", &["--no-newline"]), ("xclip", &["-selection", "clipboard", "-o"]), ("xsel", &["--clipboard", "--output"])];
    READERS
        .iter()
        .find_map(|(program, args)| Command::new(program).args(*args).output().ok().filter(|out| out.status.success()))
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .ok_or_else(|| "nothing to paste: the clipboard is empty or wl-paste, xclip and xsel are missing".into())
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes
        .chunks(3)
        .flat_map(|chunk| {
            let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
            (0..4).map(move |i| if i <= chunk.len() { ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' })
        })
        .collect()
}

fn send_clipboard(text: &str) -> io::Result<()> {
    execute!(stdout(), Print(format!("\x1b]52;c;{}\x1b\\", base64(text.as_bytes()))))
}

fn set_pointer(shape: &str) -> io::Result<()> {
    execute!(stdout(), Print(format!("\x1b]22;{shape}\x1b\\")))
}

fn restore() {
    let _ = set_pointer(DEFAULT_POINTER);
    let _ = execute!(stdout(), DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
}

#[cfg(test)]
mod tests;
