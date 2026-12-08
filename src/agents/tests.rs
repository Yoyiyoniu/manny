#[path = "tests/claude.test.rs"]
mod claude;
#[path = "tests/cursor.test.rs"]
mod cursor;
#[path = "tests/generic.test.rs"]
mod generic;
#[path = "tests/opencode.test.rs"]
mod opencode;

use std::fs;

use crate::fixtures::*;
use crate::model::{Agent, Kind, Scope, State, Toggle};
use crate::scan::scan;

fn installed(f: &Fx, json: &str) {
    write(&f.home.join(".claude/plugins/installed_plugins.json"), json);
}

fn claude_plugins(f: &Fx) -> String {
    let a = json_path(&f.home.join("cache/a"));
    let b = json_path(&f.home.join("cache/b"));
    let c = json_path(&f.home.join("cache/c"));
    format!(
        r#"{{"version": 2, "plugins": {{
              "vercel@claude-plugins-official": [{{"scope": "user", "installPath": "{a}", "version": "1.0.0"}}],
              "peek@better": [{{"scope": "local", "projectPath": "/otro/proyecto", "installPath": "{b}"}}],
              "mine@team": [{{"scope": "project", "projectPath": "{}", "installPath": "{c}"}}]
            }}}}"#,
        json_path(&f.proj)
    )
}
