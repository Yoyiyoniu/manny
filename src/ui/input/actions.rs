use super::super::{Action, App, Mode, Row, Tone};
use crate::model::State;
use crate::toggle;

impl App {
    pub(super) fn apply(&mut self, id: &str) {
        let Some(item) = self.resolve_item(id, Action::Toggle) else { return };
        let (tone, msg) = match toggle::apply(&item, &self.home, self.project.as_deref(), &self.registry) {
            Ok(Some(msg)) => (Tone::Warn, msg),
            Ok(None) => (Tone::Ok, format!("{} {}", if item.state == State::Disabled { "enabled" } else { "disabled" }, item.name)),
            Err(e) => (Tone::Err, e),
        };
        self.say(tone, msg);
        self.reload();
    }

    /// Eliminar siempre pasa por el diálogo; los hijos de plugin solo salen con su plugin.
    pub(super) fn request_delete(&mut self, row: Option<Row>) {
        match row {
            Some(Row::Group(g)) => self.mode = Mode::Confirm(self.groups[g].id.clone(), Action::Delete),
            Some(Row::Item(i)) => self.mode = Mode::Confirm(self.items[i].id.clone(), Action::Delete),
            Some(Row::Child(i, _)) => {
                let msg = format!("part of plugin {}; delete the plugin", self.items[i].name);
                self.say(Tone::Warn, msg);
            }
            _ => {}
        }
    }

    pub(super) fn delete(&mut self, id: &str) {
        let Some(item) = self.resolve_item(id, Action::Delete) else { return };
        match toggle::delete(&item, &self.home, self.project.as_deref(), self.trash.as_deref(), &self.registry) {
            Ok(()) => self.say(Tone::Ok, format!("deleted {}", item.name)),
            Err(e) => self.say(Tone::Err, e),
        }
        self.reload();
    }
}
