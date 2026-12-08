use std::path::{Path, PathBuf};

pub(super) fn global(home: &Path) -> PathBuf {
    #[cfg(target_os = "linux")]
    let dir = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config"));
    #[cfg(target_os = "macos")]
    let dir = home.join("Library/Application Support");
    #[cfg(all(unix, not(target_os = "linux"), not(target_os = "macos")))]
    let dir = home.join(".config");
    #[cfg(windows)]
    let dir = std::env::var_os("APPDATA").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join("AppData/Roaming"));

    dir.join("manny/agents.json")
}

pub(super) fn project(project: &Path) -> PathBuf {
    project.join(".manny/agents.json")
}
