use std::io::{Write, stdout};
use std::process::{Command, Stdio};

use crossterm::execute;
use crossterm::style::Print;

use super::super::base64;

#[cfg(all(unix, not(target_os = "macos")))]
const READERS: [(&str, &[&str]); 3] =
    [("wl-paste", &["--no-newline"]), ("xclip", &["-selection", "clipboard", "-o"]), ("xsel", &["--clipboard", "--output"])];
#[cfg(target_os = "macos")]
const READERS: [(&str, &[&str]); 1] = [("pbpaste", &[])];
#[cfg(windows)]
const READERS: [(&str, &[&str]); 1] = [("powershell", &["-NoProfile", "-Command", "Get-Clipboard -Raw"])];

#[cfg(all(unix, not(target_os = "macos")))]
const WRITER: Option<(&str, &[&str])> = None;
#[cfg(target_os = "macos")]
const WRITER: Option<(&str, &[&str])> = Some(("pbcopy", &[]));
#[cfg(windows)]
const WRITER: Option<(&str, &[&str])> = Some(("clip", &[]));

pub(super) fn read() -> Result<String, String> {
    READERS
        .iter()
        .find_map(|(program, args)| Command::new(program).args(*args).output().ok().filter(|out| out.status.success()))
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .ok_or_else(|| "nothing to paste: the clipboard is empty or no clipboard tool is available".into())
}

pub(super) fn write(text: &str) -> std::io::Result<()> {
    match WRITER {
        Some((program, args)) => pipe(text, program, args),
        None => osc52(text),
    }
}

fn pipe(text: &str, program: &str, args: &[&str]) -> std::io::Result<()> {
    let mut child = Command::new(program).args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(text.as_bytes())?;
    }
    let status = child.wait()?;
    if status.success() { Ok(()) } else { Err(std::io::Error::other(format!("{program} exited with {status}"))) }
}

fn osc52(text: &str) -> std::io::Result<()> {
    execute!(stdout(), Print(format!("\x1b]52;c;{}\x1b\\", base64(text.as_bytes()))))
}
