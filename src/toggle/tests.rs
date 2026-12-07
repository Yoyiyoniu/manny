#[path = "tests/delete.test.rs"]
mod delete;
#[path = "tests/parking.test.rs"]
mod parking;
#[path = "tests/plugins.test.rs"]
mod plugins;
#[path = "tests/shared.test.rs"]
mod shared;

use std::fs;

use super::*;
use crate::fixtures::*;
use crate::model::{Agent, State};
use crate::scan::scan;

/// ~/.agents/skills/find-skills + symlinks desde Claude y Cursor.
fn shared(f: &Fx) {
    skill(&f.home.join(".agents/skills"), "find-skills");
    symlink("../../.agents/skills/find-skills", &f.home.join(".claude/skills/find-skills"));
    symlink("../../.agents/skills/find-skills", &f.home.join(".cursor/skills/find-skills"));
}

fn claude_user_plugin(f: &Fx) {
    let a = f.home.join("cache/a");
    fs::create_dir_all(&a).unwrap();
    write(
        &f.home.join(".claude/plugins/installed_plugins.json"),
        &format!(r#"{{"plugins": {{"vercel@o": [{{"scope": "user", "installPath": "{}"}}]}}}}"#, a.display()),
    );
    write(&f.home.join(".claude/settings.json"), "{\n  \"enabledPlugins\": {\n    \"vercel@o\": true\n  }\n}\n");
}

fn trashed(f: &Fx) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(f.home.join(".local/share/Trash/files"))
        .map(|rd| rd.map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn del(f: &Fx, agent: Agent, name: &str) -> Result<(), String> {
    let items = scan(&f.home, Some(&f.proj)).items;
    delete(find(&items, agent, name), &f.home, Some(&f.proj), &f.home.join(".local/share/Trash"))
}
