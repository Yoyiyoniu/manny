use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ratatui::layout::Rect;

use super::input::DEFAULT_POINTER;
use super::{App, Focus, Mode, Row, Sort, TOAST_TIME, Tone, group_items};
use crate::agents::Registry;
use crate::model::{Agent, Item, Kind, Toggle, tilde};
use crate::scan::scan;

impl App {
    pub fn new(home: PathBuf, project: Option<PathBuf>, registry: Registry) -> App {
        let trash = crate::trash::default_dir(&home);
        let mut app = App {
            trash,
            home,
            registry,
            project,
            items: vec![],
            groups: vec![],
            tab: 0,
            kind: Kind::Skill,
            expanded: HashSet::new(),
            selected: 0,
            detail_sel: 0,
            focus: Focus::List,
            mode: Mode::Normal,
            filter: String::new(),
            detail_scroll: 0,
            detail_max: Cell::new(0),
            raw_markdown: false,
            list_offset: Cell::new(0),
            list_area: Cell::new(Rect::ZERO),
            panels: Cell::new([Rect::ZERO; 3]),
            tiles: Cell::new([Rect::ZERO; 4]),
            clear_search: Cell::new(None),
            split: [20, 55],
            dragging: None,
            pointer: DEFAULT_POINTER,
            selection: None,
            selected_text: RefCell::default(),
            viewer_cache: RefCell::default(),
            clipboard: None,
            paste_requested: false,
            toast: None,
            sort: Sort::Name,
            status: String::new(),
            tone: Tone::Ok,
            warning: String::new(),
            quit: false,
        };
        app.reload();
        app
    }

    /// Reescanea y conserva la selección por identidad; si el elemento ya no está, la misma posición.
    pub(super) fn reload(&mut self) {
        let keep = self.selected_id();
        let s = scan(&self.home, self.project.as_deref(), &self.registry);
        self.items = s.items;
        self.groups = group_items(&self.items);
        self.warning = match s.warnings.as_slice() {
            [] => String::new(),
            [w] => w.clone(),
            [w, rest @ ..] => format!("{w} (+{} more)", rest.len()),
        };
        self.reselect(keep);
    }

    pub(super) fn reselect(&mut self, keep: Option<String>) {
        let rows = self.rows();
        let found = keep.and_then(|id| rows.iter().position(|r| self.row_id(*r) == id));
        self.selected = found.unwrap_or(self.selected.min(rows.len().saturating_sub(1)));
    }

    pub(super) fn agent(&self) -> Option<Agent> {
        self.tab.checked_sub(1).and_then(|i| self.registry.agents.get(i).map(|d| d.agent))
    }

    pub(super) fn in_tab(&self, item: &Item) -> bool {
        self.agent().is_none_or(|a| item.agent == a)
    }

    pub(super) fn matches(&self, item: &Item) -> bool {
        if self.filter.is_empty() {
            return true;
        }
        contains_fold(&item.name, &self.filter) || item.description.as_ref().is_some_and(|d| contains_fold(d, &self.filter))
    }

    pub(super) fn affected(&self, item: &Item) -> Vec<&Item> {
        match &item.toggle {
            Toggle::Files(moved) => {
                self.items.iter().filter(|i| matches!(&i.toggle, Toggle::Files(p) if p.iter().any(|x| moved.contains(x)))).collect()
            }
            Toggle::ClaudePlugin { .. } | Toggle::ConfigPlugin { .. } | Toggle::None(_) => {
                self.items.iter().filter(|i| i.id == item.id).collect()
            }
        }
    }

    pub(super) fn toast_left(&self) -> Option<Duration> {
        let (_, shown) = self.toast.as_ref()?;
        Some(TOAST_TIME.saturating_sub(shown.elapsed())).filter(|left| !left.is_zero())
    }

    fn row_id(&self, r: Row) -> String {
        match r {
            Row::Group(g) => self.groups[g].id.clone(),
            Row::Item(i) => self.items[i].id.clone(),
            Row::Child(i, c) => self.items[i].children[c].id.clone(),
        }
    }

    pub(super) fn selected_id(&self) -> Option<String> {
        self.rows().get(self.selected).map(|r| self.row_id(*r))
    }

    pub(super) fn item_at(&self, r: Option<Row>) -> Option<&Item> {
        match r? {
            Row::Group(_) => None,
            Row::Item(i) => Some(&self.items[i]),
            Row::Child(i, c) => Some(&self.items[i].children[c]),
        }
    }

    pub(super) fn path_text(&self, p: &Path) -> String {
        tilde(p, &self.home)
    }

    /// Muestra un mensaje en el pie con su tono; reemplaza al anterior.
    pub(super) fn say(&mut self, tone: Tone, msg: String) {
        self.tone = tone;
        self.status = msg;
    }
}

fn contains_fold(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle.is_ascii() {
        return haystack.as_bytes().windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle.as_bytes()));
    }
    haystack.to_lowercase().contains(&needle.to_lowercase())
}
