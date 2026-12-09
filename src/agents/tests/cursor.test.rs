use super::*;

#[test]
fn cursor_plugins_from_cache_and_local() {
    let f = fx();
    let old = f.home.join(".cursor/plugins/cache/cursor-public/figma/aaa");
    let new = f.home.join(".cursor/plugins/cache/cursor-public/figma/bbb");
    write(&old.join("agents/old.md"), "");
    std::thread::sleep(std::time::Duration::from_millis(20));
    write(&new.join(".cursor-plugin/plugin.json"), r#"{"name": "figma", "description": "Figma tools"}"#);
    skill(&new.join("skills"), "figma-use");
    write(&f.home.join(".cursor/plugins/local/123-abc/plugin.json"), r#"{"name": "my-local"}"#);
    fs::create_dir_all(f.home.join(".cursor/plugins/local/no-manifest")).unwrap();
    let items = scan(&f.home, None, &builtin()).items;
    let fig = find(&items, agent("cursor"), "figma");
    assert!(fig.source.contains(&("origin", "cache".into())));
    assert_eq!(fig.description.as_deref(), Some("Figma tools"));
    assert_eq!(fig.toggle, Toggle::Files(vec![f.home.join(".cursor/plugins/cache/cursor-public/figma")]));
    let kids: Vec<_> = fig.children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(kids, ["figma-use"], "hijos de la versión más reciente");
    assert!(find(&items, agent("cursor"), "my-local").source.contains(&("origin", "local".into())));
    find(&items, agent("cursor"), "no-manifest");
}
