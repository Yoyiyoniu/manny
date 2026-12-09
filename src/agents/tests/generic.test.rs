use super::*;
use crate::agents::generic;
use crate::agents::{AgentDef, FolderLayout, PluginSpec};
use crate::toggle;

fn def() -> AgentDef {
    AgentDef {
        agent: Agent(0),
        id: "mine".into(),
        label: "Mine".into(),
        color: Some("#123456".into()),
        icon: None,
        global_base: ".mine".into(),
        project_base: ".mine".into(),
        locations: vec![],
        plugins: None,
        detect: vec![],
        disabled: false,
    }
}

#[test]
fn folder_plugins_are_scanned_as_movable_files() {
    let f = fx();
    write(&f.home.join(".mine/plugins/review/plugin.json"), r#"{"name":"review"}"#);
    let spec = PluginSpec::Folder { sub: "plugins".into(), layout: FolderLayout::Flat };
    let items = generic::scan(&def(), &spec, &f.home, None, &mut vec![]);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "review");
    assert_eq!(items[0].agent, Agent(0));
    assert!(matches!(items[0].toggle, Toggle::Files(_)));
}

#[test]
fn array_plugins_can_be_disabled_deleted_and_restored() {
    let f = fx();
    let config = f.home.join(".mine/config.json");
    write(&config, r#"{"extensions": ["foo", "-bar"]}"#);
    let spec = PluginSpec::Array { file: "config.json".into(), key: "extensions".into() };
    let items = generic::scan(&def(), &spec, &f.home, None, &mut vec![]);
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!((item.name.as_str(), item.state), ("foo", State::Enabled));
    assert!(matches!(item.toggle, Toggle::ConfigPlugin { .. }));

    let msg = toggle::apply(item, &f.home, None, &builtin()).unwrap();
    assert_eq!(msg, None);
    assert!(fs::read_to_string(&config).unwrap().contains("-foo"));
    let items = generic::scan(&def(), &spec, &f.home, None, &mut vec![]);
    toggle::apply(&items[0], &f.home, None, &builtin()).unwrap();
    assert!(!fs::read_to_string(&config).unwrap().contains("-foo"));
    toggle::delete(&items[0], &f.home, None, None, &builtin()).unwrap();
    assert!(!fs::read_to_string(&config).unwrap().contains("foo"));
}
