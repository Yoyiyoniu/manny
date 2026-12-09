mod clipboard;

use std::io::{self, stdout};
use std::path::{Path, PathBuf};
use std::process::Command;

use crossterm::event::{self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event};
use crossterm::execute;
use crossterm::style::Print;
use ratatui::DefaultTerminal;

use super::input::DEFAULT_POINTER;
use super::{App, TOAST_TICK, Tone};
use crate::agents::Registry;

pub fn run(home: PathBuf, project: Option<PathBuf>, registry: Registry) -> io::Result<()> {
    let mut app = App::new(home, project, registry);
    // Solo aquí se lee el entorno: los tests nunca deben tocar la papelera real.
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(data) = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()) {
        app.trash = Some(data.join("Trash"));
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
            match clipboard::read() {
                Ok(text) => app.on_paste(&text),
                Err(e) => app.say(Tone::Err, e),
            }
        }
        if let Some(text) = app.clipboard.take()
            && let Err(e) = clipboard::write(&text)
        {
            app.say(Tone::Err, format!("could not copy: {e}"));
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
    let editor = editor_command();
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

fn editor_command() -> String {
    std::env::var("EDITOR").unwrap_or_else(|_| if cfg!(windows) { "notepad".into() } else { String::new() })
}

fn set_pointer(shape: &str) -> io::Result<()> {
    execute!(stdout(), Print(format!("\x1b]22;{shape}\x1b\\")))
}

fn restore() {
    let _ = set_pointer(DEFAULT_POINTER);
    let _ = execute!(stdout(), DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
}
