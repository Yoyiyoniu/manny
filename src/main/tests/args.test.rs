use super::*;

#[test]
fn parses_help_version_and_project() {
    assert_eq!(parse_args(&args(&[])), Ok(Cmd::Run { project: None }));
    assert_eq!(parse_args(&args(&["-h"])), Ok(Cmd::Help));
    assert_eq!(parse_args(&args(&["--help"])), Ok(Cmd::Help));
    assert_eq!(parse_args(&args(&["-V"])), Ok(Cmd::Version));
    assert_eq!(parse_args(&args(&["--version"])), Ok(Cmd::Version));
    assert_eq!(parse_args(&args(&["--project", "/x"])), Ok(Cmd::Run { project: Some("/x".into()) }));
}

#[test]
fn rejects_unknown_argument_and_missing_project_value() {
    assert_eq!(parse_args(&args(&["list"])), Err("unknown argument: list".into()));
    assert_eq!(parse_args(&args(&["--project"])), Err("--project requires a value".into()));
}
