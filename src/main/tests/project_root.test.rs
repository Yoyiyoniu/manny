use super::*;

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
