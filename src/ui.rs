mod input;
mod manage;
mod render;
mod rows;
mod run;
mod state;
mod text;
mod theme;

pub use run::run;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use ratatui::layout::{Position, Rect};
use ratatui::text::Line;

use crate::agents::Registry;
use crate::model::{Agent, Item, Kind};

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
    Kinds,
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

/// Una fila visible de la lista: grupo, elemento o hijo de plugin.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Row {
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

#[derive(PartialEq)]
struct ViewerKey {
    file: PathBuf,
    width: usize,
    raw: bool,
    modified: Option<(SystemTime, u64)>,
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
    registry: Registry,
    project: Option<PathBuf>,
    items: Vec<Item>,
    groups: Vec<Group>,
    tab: usize,
    kind: Kind,
    expanded: HashSet<String>,
    selected: usize,
    detail_sel: usize,
    focus: Focus,
    mode: Mode,
    filter: String,
    detail_scroll: u16,
    detail_max: Cell<u16>,
    raw_markdown: bool,
    list_offset: Cell<usize>,
    list_area: Cell<Rect>,
    panels: Cell<[Rect; 3]>,
    tiles: Cell<[Rect; 4]>,
    clear_search: Cell<Option<Rect>>,
    split: [u16; 2],
    dragging: Option<usize>,
    pointer: &'static str,
    selection: Option<Selection>,
    selected_text: RefCell<String>,
    viewer_cache: RefCell<Option<(ViewerKey, Vec<Line<'static>>)>>,
    sort: Sort,
    status: String,
    tone: Tone,
    warning: String,
    /// Papelera del sistema donde van los elementos eliminados.
    trash: Option<PathBuf>,
    pub quit: bool,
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

fn tab_agents(registry: &Registry) -> impl Iterator<Item = Option<Agent>> + '_ {
    [None].into_iter().chain(registry.agents.iter().map(|d| Some(d.agent)))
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

#[cfg(test)]
mod tests;
