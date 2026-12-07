#[cfg(all(unix, not(target_os = "macos")))]
#[path = "tests/format.test.rs"]
mod format;
#[cfg(all(unix, not(target_os = "macos")))]
#[path = "tests/freedesktop.test.rs"]
mod freedesktop;
#[cfg(target_os = "macos")]
#[path = "tests/macos.test.rs"]
mod macos;
#[cfg(windows)]
#[path = "tests/windows.test.rs"]
mod windows;

use super::*;
