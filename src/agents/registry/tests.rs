#[path = "tests/config_paths.test.rs"]
mod config_paths;
#[path = "tests/installed.test.rs"]
mod installed;
#[path = "tests/merge.test.rs"]
mod merge;
#[path = "tests/parse.test.rs"]
mod parse;
#[path = "tests/seed.test.rs"]
mod seed;

use super::*;
use std::path::Path;

fn config(text: &str) -> String {
    format!(r#"{{"agents":[{text}]}}"#)
}

fn one(id: &str) -> crate::agents::AgentDef {
    super::parse::agents(&config(&format!(
        r##"{{"id":"{id}","label":"{id}","color":"#123456","globalBase":".{id}","projectBase":".{id}","locations":[{{"kind":"skill","sub":"skills"}}]}}"##
    )), Path::new("test.json"), &mut vec![])
    .remove(0)
}
