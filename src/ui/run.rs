use std::io::{self, stdout};
use std::path::{Path, PathBuf};
use std::process::Command;

use crossterm::event::{self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event};
use crossterm::execute;
use crossterm::style::Print;
use ratatui::DefaultTerminal;

use super::input::DEFAULT_POINTER;
use super::{App, TOAST_TICK, Tone, base64};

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

fn read_clipboard() -> Result<String, String> {
    const READERS: [(&str, &[&str]); 3] =
        [("wl-paste", &["--no-newline"]), ("xclip", &["-selection", "clipboard", "-o"]), ("xsel", &["--clipboard", "--output"])];
    READERS
        .iter()
        .find_map(|(program, args)| Command::new(program).args(*args).output().ok().filter(|out| out.status.success()))
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .ok_or_else(|| "nothing to paste: the clipboard is empty or wl-paste, xclip and xsel are missing".into())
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
