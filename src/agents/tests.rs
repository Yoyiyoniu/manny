#[path = "tests/claude.test.rs"]
mod claude;
#[path = "tests/cursor.test.rs"]
mod cursor;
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
    let a = f.home.join("cache/a").display().to_string();
    let b = f.home.join("cache/b").display().to_string();
    let c = f.home.join("cache/c").display().to_string();
    format!(
        r#"{{"version": 2, "plugins": {{
              "vercel@claude-plugins-official": [{{"scope": "user", "installPath": "{a}", "version": "1.0.0"}}],
              "peek@better": [{{"scope": "local", "projectPath": "/otro/proyecto", "installPath": "{b}"}}],
              "mine@team": [{{"scope": "project", "projectPath": "{}", "installPath": "{c}"}}]
            }}}}"#,
        f.proj.display()
    )
}
