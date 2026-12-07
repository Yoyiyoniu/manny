mod config;
mod model;
mod scan;
mod toggle;
mod trash;
mod ui;

use std::io::IsTerminal;
use std::path::{Path, PathBuf};

const USAGE: &str = "Usage: skills-manager [--project <path>]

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
        None => cwd
            .ancestors()
            .find(|d| d.join(".git").exists())
            .unwrap_or(cwd)
            .to_path_buf(),
    };
    Ok((root != home).then_some(root))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let project_flag = match parse_args(&args) {
        Ok(Cmd::Help) => return println!("{USAGE}"),
        Ok(Cmd::Version) => return println!("skills-manager {}", env!("CARGO_PKG_VERSION")),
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
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return Err("skills-manager requires an interactive terminal".into());
    }
    ui::run(home, project).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_help_version_and_project() {
        assert_eq!(parse_args(&args(&[])), Ok(Cmd::Run { project: None }));
        assert_eq!(parse_args(&args(&["-h"])), Ok(Cmd::Help));
        assert_eq!(parse_args(&args(&["--help"])), Ok(Cmd::Help));
        assert_eq!(parse_args(&args(&["-V"])), Ok(Cmd::Version));
        assert_eq!(parse_args(&args(&["--version"])), Ok(Cmd::Version));
        assert_eq!(
            parse_args(&args(&["--project", "/x"])),
            Ok(Cmd::Run { project: Some("/x".into()) })
        );
    }

    #[test]
    fn rejects_unknown_argument_and_missing_project_value() {
        assert_eq!(parse_args(&args(&["list"])), Err("unknown argument: list".into()));
        assert_eq!(parse_args(&args(&["--project"])), Err("--project requires a value".into()));
    }

    #[test]
    fn project_root_walks_up_to_git() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        std::fs::create_dir_all(t.path().join("repo/.git")).unwrap();
        std::fs::create_dir_all(t.path().join("repo/src/lib")).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        let got = project_root(&t.path().join("repo/src/lib"), None, &home).unwrap();
        assert_eq!(got, Some(t.path().join("repo")));
    }

    #[test]
    fn project_root_falls_back_to_cwd_without_git() {
        let t = tempfile::tempdir().unwrap();
        let cwd = t.path().join("x");
        std::fs::create_dir_all(&cwd).unwrap();
        assert_eq!(project_root(&cwd, None, &t.path().join("home")).unwrap(), Some(cwd));
    }

    #[test]
    fn project_flag_wins_over_git() {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("repo/.git")).unwrap();
        std::fs::create_dir_all(t.path().join("otro")).unwrap();
        let got = project_root(&t.path().join("repo"), Some(&t.path().join("otro")), Path::new("/nohome"));
        assert_eq!(got.unwrap(), Some(t.path().join("otro")));
    }

    #[test]
    fn project_root_equal_to_home_means_no_project() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(project_root(t.path(), None, t.path()).unwrap(), None);
    }

    #[test]
    fn project_flag_must_be_existing_dir() {
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("f");
        std::fs::write(&file, "").unwrap();
        assert!(project_root(t.path(), Some(&t.path().join("nope")), Path::new("/h")).is_err());
        assert!(project_root(t.path(), Some(&file), Path::new("/h")).is_err());
    }
}
