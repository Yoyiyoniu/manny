mod input;
mod render;
mod text;
mod theme;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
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
use crate::model::{Agent, Item, Kind, State, Toggle, tilde};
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
    Group(usize),
    Item(usize),
    Child(usize, usize),
}

#[derive(Clone, Debug)]
struct Group {
    id: String,
    kind: Kind,
    name: String,
    members: Vec<usize>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mark {
    On,
    Off,
    Mixed,
    Broken,
}

fn group_items(items: &[Item]) -> Vec<Group> {
    let mut out: Vec<Group> = vec![];
    let mut by_key: HashMap<(Kind, String), usize> = HashMap::new();
    for (i, item) in items.iter().enumerate() {
        if item.kind == Kind::Plugin {
            continue;
        }
        let key = (item.kind, item.name.clone());
        match by_key.get(&key) {
            Some(&g) => out[g].members.push(i),
            None => {
                by_key.insert(key, out.len());
                out.push(Group {
                    id: format!("group:{:?}:{}", item.kind, item.name),
                    kind: item.kind,
                    name: item.name.clone(),
                    members: vec![i],
                });
            }
        }
    }
    out
}

pub struct App {
    home: PathBuf,
    project: Option<PathBuf>,
    items: Vec<Item>,
    groups: Vec<Group>,
    tab: usize,
    collapsed: HashSet<(Option<Agent>, Kind)>,
    expanded: HashSet<String>,
    selected: usize,
    detail_sel: usize,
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
            groups: vec![],
            tab: 0,
            collapsed,
            expanded: HashSet::new(),
            selected: 0,
            detail_sel: 0,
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
        self.groups = group_items(&self.items);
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

    fn members_for(&self, g: &Group, agent: Option<Agent>) -> Vec<usize> {
        g.members.iter().copied().filter(|&m| agent.is_none_or(|a| self.items[m].agent == a)).collect()
    }

    fn members(&self, g: &Group) -> Vec<usize> {
        let mut members = self.members_for(g, self.agent());
        members.sort_by_key(|&m| match self.items[m].state {
            State::Enabled => 0,
            State::Disabled => 1,
            State::Broken => 2,
        });
        members
    }

    fn affected(&self, item: &Item) -> Vec<&Item> {
        match &item.toggle {
            Toggle::Files(moved) => {
                self.items.iter().filter(|i| matches!(&i.toggle, Toggle::Files(p) if p.iter().any(|x| moved.contains(x)))).collect()
            }
            _ => self.items.iter().filter(|i| i.id == item.id).collect(),
        }
    }

    fn group_matches(&self, g: &Group) -> bool {
        g.members.iter().any(|&m| self.matches(&self.items[m]))
    }

    fn mark(&self, members: &[usize]) -> Mark {
        let count = |state: State| members.iter().filter(|&&m| self.items[m].state == state).count();
        let (on, off) = (count(State::Enabled), count(State::Disabled));
        if on + off < members.len() {
            Mark::Broken
        } else if off == 0 {
            Mark::On
        } else if on == 0 {
            Mark::Off
        } else {
            Mark::Mixed
        }
    }

    fn rows(&self) -> Vec<Row> {
        let agent = self.agent();
        let filtering = !self.filter.is_empty();
        let mut out = vec![];
        for kind in Kind::ALL {
            let mut groups: Vec<usize> = (0..self.groups.len())
                .filter(|&g| {
                    let group = &self.groups[g];
                    group.kind == kind && !self.members(group).is_empty() && self.group_matches(group)
                })
                .collect();
            groups.sort_by_cached_key(|&g| self.group_sort_key(&self.groups[g]));
            let mut items: Vec<usize> = if kind == Kind::Plugin {
                (0..self.items.len())
                    .filter(|&n| {
                        let i = &self.items[n];
                        i.kind == Kind::Plugin && self.in_tab(i) && self.matches(i)
                    })
                    .collect()
            } else {
                vec![]
            };
            items.sort_by_cached_key(|&n| self.sort_key(&self.items[n]));
            let count = groups.len() + items.len();
            if filtering && count == 0 {
                continue;
            }
            out.push(Row::Header(kind, count));
            if !filtering && self.collapsed.contains(&(agent, kind)) {
                continue;
            }
            out.extend(groups.into_iter().map(Row::Group));
            for i in items {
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

    fn group_sort_key(&self, g: &Group) -> (u8, String) {
        let members = self.members(g);
        let rank = match self.sort {
            Sort::Name => 0,
            Sort::State => match self.mark(&members) {
                Mark::On => 0,
                Mark::Mixed => 1,
                Mark::Off => 2,
                Mark::Broken => 3,
            },
            Sort::Scope => members.iter().map(|&m| self.items[m].scope as u8).min().unwrap_or(0),
        };
        (rank, g.name.to_lowercase())
    }

    fn tab_count(&self, agent: Option<Agent>) -> usize {
        let groups = self.groups.iter().filter(|g| self.members_for(g, agent).iter().any(|&m| self.matches(&self.items[m]))).count();
        let plugins = self.items.iter().filter(|i| i.kind == Kind::Plugin && agent.is_none_or(|a| i.agent == a) && self.matches(i)).count();
        groups + plugins
    }

    fn tab_counts(&self) -> Vec<(Option<Agent>, usize)> {
        tab_agents().map(|agent| (agent, self.tab_count(agent))).collect()
    }

    fn toggle_union(&self, g: &Group) -> Option<Item> {
        let members = self.members(g);
        let state = if members.iter().any(|&m| self.items[m].state == State::Disabled) { State::Disabled } else { State::Enabled };
        let mut paths: Vec<PathBuf> = vec![];
        for &m in &members {
            let it = &self.items[m];
            if it.state == state
                && let Toggle::Files(p) = &it.toggle
            {
                paths.extend(p.iter().cloned());
            }
        }
        paths.sort();
        paths.dedup();
        let first = *members.first()?;
        (!paths.is_empty()).then(|| self.group_item(g, first, state, paths.clone(), Toggle::Files(paths)))
    }

    fn delete_union(&self, g: &Group) -> Item {
        let members = self.members(g);
        let mut paths: Vec<PathBuf> = vec![];
        for &m in &members {
            let it = &self.items[m];
            match &it.toggle {
                Toggle::Files(p) => paths.extend(p.iter().cloned()),
                Toggle::None(_) if it.state == State::Broken => paths.push(it.path.clone()),
                _ => {}
            }
        }
        paths.sort();
        paths.dedup();
        let first = members.first().copied().unwrap_or(g.members[0]);
        let toggle = if paths.is_empty() { Toggle::None("nothing to delete".into()) } else { Toggle::Files(paths.clone()) };
        self.group_item(g, first, self.items[first].state, paths, toggle)
    }

    fn group_item(&self, g: &Group, first: usize, state: State, paths: Vec<PathBuf>, toggle: Toggle) -> Item {
        let it = &self.items[first];
        Item {
            id: g.id.clone(),
            agent: it.agent,
            kind: g.kind,
            scope: it.scope,
            name: g.name.clone(),
            description: None,
            version: None,
            path: it.path.clone(),
            paths,
            real: None,
            via: None,
            state,
            toggle,
            children: vec![],
            source: vec![],
            notes: vec![],
            main_file: None,
        }
    }

    fn resolve_item(&self, id: &str, action: Action) -> Option<Item> {
        if let Some(it) = self.items.iter().find(|i| i.id == id) {
            return Some(it.clone());
        }
        let g = self.groups.iter().find(|g| g.id == id)?;
        match action {
            Action::Toggle => self.toggle_union(g),
            Action::Delete => Some(self.delete_union(g)),
        }
    }

    fn toast_left(&self) -> Option<Duration> {
        let (_, shown) = self.toast.as_ref()?;
        Some(TOAST_TIME.saturating_sub(shown.elapsed())).filter(|left| !left.is_zero())
    }

    fn row_id(&self, r: Row) -> String {
        match r {
            Row::Header(k, _) => format!("header:{k:?}"),
            Row::Group(g) => self.groups[g].id.clone(),
            Row::Item(i) => self.items[i].id.clone(),
            Row::Child(i, c) => self.items[i].children[c].id.clone(),
        }
    }

    fn selected_id(&self) -> Option<String> {
        self.rows().get(self.selected).map(|r| self.row_id(*r))
    }

    fn item_at(&self, r: Option<Row>) -> Option<&Item> {
        match r? {
            Row::Header(..) | Row::Group(_) => None,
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
