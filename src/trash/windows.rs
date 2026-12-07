use std::path::{Path, PathBuf};

pub struct Trashed {
    pub original: PathBuf,
}

pub fn default_dir(_home: &Path) -> Option<PathBuf> {
    None
}

pub fn trash(path: &Path, _dir: Option<&Path>) -> Result<Trashed, String> {
    ::trash::delete(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Trashed { original: path.to_path_buf() })
}

pub fn untrash(t: &Trashed) -> Result<(), String> {
    Err(format!("{}: restore it from the Recycle Bin in Explorer", t.original.display()))
}
