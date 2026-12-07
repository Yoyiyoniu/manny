#[path = "tests/args.test.rs"]
mod args;
#[path = "tests/project_root.test.rs"]
mod project_root;

use super::*;

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}
