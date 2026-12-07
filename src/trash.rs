#[cfg(all(unix, not(target_os = "macos")))]
mod freedesktop;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(all(unix, not(target_os = "macos")))]
pub use freedesktop::{Trashed, default_dir, trash, untrash};
#[cfg(target_os = "macos")]
pub use macos::{Trashed, default_dir, trash, untrash};
#[cfg(windows)]
pub use windows::{Trashed, default_dir, trash, untrash};

#[cfg(test)]
mod tests;
