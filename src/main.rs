mod agents;
mod config;
#[cfg(test)]
mod fixtures;
mod model;
mod scan;
mod toggle;
mod trash;
mod ui;

use std::io::IsTerminal;
use std::path::{Path, PathBuf};

const USAGE: &str = "Usage: manny [--project <path>]

Options:
  --project <path>  Use <path> as the project root (default: git root of the cwd)
  -h, --help        Print help
  -V, --version     Print version";

#[derive(Debug, PartialEq)]
enum Cmd {
    Help,
    Version,
    Run { project: Option<PathBuf> },
}

fn parse_args(args: &[String]) -> Result<Cmd, String> {
    let mut project = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" => return Ok(Cmd::Help),
            "-V" | "--version" => return Ok(Cmd::Version),
            "--project" => {
                let v = it.next().ok_or("--project requires a value")?;
                project = Some(PathBuf::from(v));
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(Cmd::Run { project })
}

/// `None` = sin alcance de proyecto.
fn project_root(cwd: &Path, flag: Option<&Path>, home: &Path) -> Result<Option<PathBuf>, String> {
    let root = match flag {
        Some(p) if p.is_dir() => p.to_path_buf(),
        Some(p) => return Err(format!("--project: {} is not a directory", p.display())),
        None => cwd.ancestors().find(|d| d.join(".git").exists()).unwrap_or(cwd).to_path_buf(),
    };
    Ok((root != home).then_some(root))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let project_flag = match parse_args(&args) {
        Ok(Cmd::Help) => return println!("{USAGE}"),
        Ok(Cmd::Version) => return println!("manny {}", env!("CARGO_PKG_VERSION")),
        Ok(Cmd::Run { project }) => project,
        Err(e) => {
            eprintln!("{e}\n\n{USAGE}");
            std::process::exit(2);
        }
    };
    if let Err(e) = run(project_flag) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run(project_flag: Option<PathBuf>) -> Result<(), String> {
    let home = std::env::home_dir().ok_or("cannot determine the home directory")?;
    // Rutas canónicas: la fusión y los grupos comparan rutas reales.
    let home = home.canonicalize().map_err(|e| format!("{}: {e}", home.display()))?;
    let cwd = std::env::current_dir().and_then(|d| d.canonicalize()).map_err(|e| e.to_string())?;
    let flag = project_flag.map(|p| p.canonicalize().unwrap_or(p));
    let project = project_root(&cwd, flag.as_deref(), &home)?;
    let registry = agents::load(&home, project.as_deref());
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return Err("manny requires an interactive terminal".into());
    }
    ui::run(home, project, registry).map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "main/tests.rs"]
mod tests;
