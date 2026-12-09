use std::path::{Path, PathBuf};

pub(super) fn global(home: &Path) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    let dir = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config"));
    #[cfg(target_os = "macos")]
    let dir = home.join("Library/Application Support");
    #[cfg(all(unix, not(target_os = "linux"), not(target_os = "macos")))]
    let dir = home.join(".config");
    #[cfg(windows)]
    let dir = std::env::var_os("APPDATA").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join("AppData/Roaming"));

    find_config(&dir.join("manny"))
}

pub(super) fn project(project: &Path) -> Option<PathBuf> {
    find_config(&project.join(".manny"))
}

pub(super) fn find_config(dir: &Path) -> Option<PathBuf> {
    ["agents.jsonc", "agents.json"].into_iter().map(|name| dir.join(name)).find(|p| p.is_file())
}
