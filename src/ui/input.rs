mod actions;
mod keys;
mod mouse;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::{Action, App, Focus, Mode};
use crate::model::Kind;

pub(super) const DEFAULT_POINTER: &str = "default";

impl App {
    pub fn on_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }
        self.selection = None;
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        if ctrl && key.code == KeyCode::Char('v') {
            self.paste_requested = !matches!(self.mode, Mode::Confirm(..));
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
                    KeyCode::Esc => self.clear_filter(),
                    _ => return,
                }
                self.jump_to_results();
                self.selected = 0;
                self.detail_scroll = 0;
            }
            Mode::Normal => self.on_normal_key(key.code),
        }
    }

    pub fn on_paste(&mut self, text: &str) {
        if matches!(self.mode, Mode::Confirm(..)) {
            return;
        }
        self.mode = Mode::Search;
        self.focus = Focus::List;
        let printable = text.replace(char::is_control, " ");
        let words: Vec<&str> = printable.split_whitespace().collect();
        self.filter.push_str(&words.join(" "));
        self.jump_to_results();
        self.move_to(0);
    }

    fn jump_to_results(&mut self) {
        if self.kind_count(self.kind) == 0
            && let Some(kind) = Kind::ALL.into_iter().find(|&k| self.kind_count(k) > 0)
        {
            self.kind = kind;
        }
    }

    pub(super) fn clear_filter(&mut self) {
        self.filter.clear();
        self.mode = Mode::Normal;
        self.move_to(0);
    }
}
