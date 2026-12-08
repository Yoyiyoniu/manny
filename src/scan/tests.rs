#[path = "tests/custom.test.rs"]
mod custom;
#[path = "tests/files.test.rs"]
mod files;
#[path = "tests/locations.test.rs"]
mod locations;
#[path = "tests/merge.test.rs"]
mod merge;
#[path = "tests/skill_lock.test.rs"]
mod skill_lock;

use std::fs;

use super::*;
use crate::fixtures::*;
use crate::model::{Agent, Kind, Scope, State};

type Row = (Agent, Kind, Scope, Option<String>, String);

fn rows(items: &[Item]) -> Vec<Row> {
    let mut v: Vec<Row> = items.iter().map(|i| (i.agent, i.kind, i.scope, i.via.clone(), i.name.clone())).collect();
    v.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    v
}
