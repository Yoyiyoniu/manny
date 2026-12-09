use std::fs;
use std::path::{Path, PathBuf};

pub(crate) use crate::agents::builtin;
use crate::model::{Agent, Item};

pub struct Fx {
    pub _t: tempfile::TempDir,
    pub home: PathBuf,
    pub proj: PathBuf,
}

pub fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

pub fn skill(dir: &Path, name: &str) -> PathBuf {
    let d = dir.join(name);
    write(&d.join("SKILL.md"), &format!("---\nname: {name}\ndescription: d {name}\n---\n# {name}\n"));
    d
}

pub fn symlink(target: &str, link: &Path) {
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    {
        let target = target.replace('/', r"\");
        let resolved = link.parent().unwrap().join(&target);
        let r = if resolved.is_file() {
            std::os::windows::fs::symlink_file(&target, link)
        } else {
            std::os::windows::fs::symlink_dir(&target, link)
        };
        r.unwrap();
    }
}

pub fn json_path(path: &Path) -> String {
    path.display().to_string().replace('\\', r"\\")
}

pub fn fx() -> Fx {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().canonicalize().unwrap();
    let (home, proj) = (root.join("home"), root.join("proj"));
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&proj).unwrap();
    Fx { _t: t, home, proj }
}

pub fn agent(id: &str) -> Agent {
    builtin().agents.iter().find(|d| d.id == id).map(|d| d.agent).unwrap_or_else(|| panic!("unknown agent {id}"))
}

pub fn find<'a>(items: &'a [Item], agent: Agent, name: &str) -> &'a Item {
    items.iter().find(|i| i.agent == agent && i.name == name).unwrap_or_else(|| panic!("{name} not found in {agent:?}"))
}
