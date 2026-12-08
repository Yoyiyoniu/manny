use super::*;
use crate::fixtures::fx;

#[test]
fn only_agents_present_on_disk_are_kept() {
    let f = fx();
    std::fs::create_dir_all(f.home.join(".claude")).unwrap();
    std::fs::create_dir_all(f.proj.join(".opencode")).unwrap();
    let registry = builtin().installed(&f.home, Some(&f.proj));
    let ids: Vec<&str> = registry.agents.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids, ["claude", "opencode"]);
}

#[test]
fn without_a_project_only_home_bases_count() {
    let f = fx();
    std::fs::create_dir_all(f.home.join(".cursor")).unwrap();
    std::fs::create_dir_all(f.proj.join(".kiro")).unwrap();
    let ids: Vec<String> = builtin().installed(&f.home, None).agents.into_iter().map(|d| d.id).collect();
    assert_eq!(ids, ["cursor"]);
}

#[test]
fn nothing_installed_leaves_an_empty_registry() {
    let f = fx();
    assert!(builtin().installed(&f.home, Some(&f.proj)).agents.is_empty());
}

#[test]
fn detect_paths_replace_the_default_bases() {
    let f = fx();
    std::fs::create_dir_all(f.home.join("custom-place")).unwrap();
    let mut def = one("mine");
    def.detect = vec!["custom-place".into()];
    let registry = crate::agents::from_defs(vec![def]).installed(&f.home, None);
    assert_eq!(registry.len(), 1);

    let f = fx();
    let mut def = one("mine");
    def.detect = vec!["custom-place".into()];
    assert!(crate::agents::from_defs(vec![def]).installed(&f.home, None).agents.is_empty());
}
