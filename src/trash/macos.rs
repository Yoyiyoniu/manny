use std::fs;
use std::path::{Path, PathBuf};

pub struct Trashed {
    pub original: PathBuf,
    pub file: PathBuf,
}

pub fn default_dir(home: &Path) -> Option<PathBuf> {
    Some(home.join(".Trash"))
}

pub fn trash(path: &Path, dir: Option<&Path>) -> Result<Trashed, String> {
    let dir = dir.ok_or_else(|| format!("{}: no trash directory", path.display()))?;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let name = path.file_name().ok_or_else(|| format!("{}: no file name", path.display()))?;
    for n in 1.. {
        let mut candidate = name.to_os_string();
        if n > 1 {
            candidate.push(format!(".{n}"));
        }
        let file = dir.join(&candidate);
        if fs::symlink_metadata(&file).is_ok() {
            continue;
        }
        fs::rename(path, &file).map_err(|e| format!("{}: {e}", path.display()))?;
        return Ok(Trashed { original: path.to_path_buf(), file });
    }
    unreachable!("1.. no termina")
}

pub fn untrash(t: &Trashed) -> Result<(), String> {
    fs::rename(&t.file, &t.original).map_err(|e| format!("{}: {e}", t.original.display()))
}
