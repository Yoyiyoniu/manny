#[path = "tests/all.test.rs"]
mod all;
#[path = "tests/delete.test.rs"]
mod delete;
#[path = "tests/detail.test.rs"]
mod detail;
#[path = "tests/group.test.rs"]
mod group;
#[path = "tests/kinds.test.rs"]
mod kinds;
#[path = "tests/layout.test.rs"]
mod layout;
#[path = "tests/list.test.rs"]
mod list;
#[path = "tests/mouse.test.rs"]
mod mouse;
#[path = "tests/search.test.rs"]
mod search;
#[path = "tests/select.test.rs"]
mod select;
#[path = "tests/sort.test.rs"]
mod sort;
#[path = "tests/text.test.rs"]
mod text;
#[path = "tests/toggle.test.rs"]
mod toggle;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use ratatui::style::Modifier;

use super::text::{wrap, wrap_code, wrap_line};
use super::theme::{CANVAS, RAISED};
use super::*;
use crate::fixtures::*;
use crate::model::State;

fn press(app: &mut App, code: KeyCode) {
    app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn ctrl_f(app: &mut App) {
    app.on_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
}

fn typed(app: &mut App, s: &str) {
    s.chars().for_each(|c| press(app, KeyCode::Char(c)));
}

fn mouse(app: &mut App, kind: MouseEventKind, column: u16, row: u16) {
    app.on_mouse(MouseEvent { kind, column, row, modifiers: KeyModifiers::NONE });
}

fn draw(app: &App) -> ratatui::buffer::Buffer {
    draw_sized(app, 120, 30)
}

fn draw_sized(app: &App, w: u16, h: u16) -> ratatui::buffer::Buffer {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| app.render(f)).unwrap();
    t.backend().buffer().clone()
}

fn screen(app: &App) -> String {
    let b = draw(app);
    (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>()).collect::<Vec<_>>().join("\n")
}

fn screen_sized(app: &App, w: u16, h: u16) -> String {
    let b = draw_sized(app, w, h);
    (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>()).collect::<Vec<_>>().join("\n")
}

fn app(f: &Fx) -> App {
    App::new(f.home.clone(), Some(f.proj.clone()), builtin())
}

/// Cambia al tipo que contiene `name` y selecciona su primera fila.
fn select(app: &mut App, name: &str) {
    for kind in Kind::ALL {
        app.kind = kind;
        let found = app.rows().iter().position(|r| match *r {
            Row::Group(g) => app.groups[g].name == name,
            Row::Item(i) => app.items[i].name == name,
            Row::Child(..) => false,
        });
        if let Some(i) = found {
            app.selected = i;
            return;
        }
    }
    panic!("{name} not visible");
}

fn selected_group(app: &App) -> usize {
    match app.rows()[app.selected] {
        Row::Group(g) => g,
        row => panic!("{row:?} is not a group"),
    }
}

/// Selecciona el grupo `name` y deja `detail_sel` en su miembro de `agent`.
fn select_member(app: &mut App, name: &str, agent: Agent) {
    select(app, name);
    let members = app.members(&app.groups[selected_group(app)]);
    app.detail_sel = members.iter().position(|&m| app.items[m].agent == agent).unwrap_or_else(|| panic!("{agent:?} not in {name}"));
}
