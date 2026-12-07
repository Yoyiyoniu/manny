#[path = "tests/disable_entries.test.rs"]
mod disable_entries;
#[path = "tests/enabled_plugins.test.rs"]
mod enabled_plugins;
#[path = "tests/installed.test.rs"]
mod installed;

use std::fs;

use super::*;

const SETTINGS: &str = r#"{
  // mis hooks
  "hooks": { "Stop": [] },
  "permissions": {
    "deny": ["Agent(Explore)"]
  },
  "enabledPlugins": {
    "vercel@claude-plugins-official": true,
    "appwrite@appwrite": true
  },
  "theme": "dark"
}
"#;

const OC: &str = "{\n  // plugins de npm\n  \"plugins\": [\"opencode-foo\"],\n  \"theme\": \"x\",\n}\n";

fn changed_lines(a: &str, b: &str) -> Vec<(String, String)> {
    assert_eq!(a.lines().count(), b.lines().count(), "{b}");
    a.lines().zip(b.lines()).filter(|(x, y)| x != y).map(|(x, y)| (x.into(), y.into())).collect()
}
