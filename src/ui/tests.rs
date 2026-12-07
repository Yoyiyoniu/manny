#[path = "tests/all.test.rs"]
mod all;
#[path = "tests/delete.test.rs"]
mod delete;
#[path = "tests/detail.test.rs"]
mod detail;
#[path = "tests/layout.test.rs"]
mod layout;
#[path = "tests/list.test.rs"]
mod list;
#[path = "tests/mouse.test.rs"]
mod mouse;
#[path = "tests/search.test.rs"]
mod search;
#[path = "tests/text.test.rs"]
mod text;
#[path = "tests/toggle.test.rs"]
mod toggle;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::Modifier;

use super::text::wrap;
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
    (0..b.area.height).map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol()).collect::<String>()).collect::<Vec<_>>().join("\n")
}

fn app(f: &Fx) -> App {
    App::new(f.home.clone(), Some(f.proj.clone()))
}

/// Selecciona la primera fila cuyo elemento se llama `name`.
fn select(app: &mut App, name: &str) {
    let rows = app.rows();
    app.selected =
        rows.iter().position(|r| matches!(r, Row::Item(i) if app.items[*i].name == name)).unwrap_or_else(|| panic!("{name} not visible"));
}
