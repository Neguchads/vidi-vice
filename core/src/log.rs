// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use std::path::PathBuf;
use std::sync::OnceLock;

static PATH: OnceLock<PathBuf> = OnceLock::new();
static DEV: OnceLock<bool> = OnceLock::new();

pub fn dev() -> bool {
    *DEV.get().unwrap_or(&false)
}

pub fn init(dir: PathBuf) {
    let dev = dir.join("worldsmith.dev").exists();
    let path = dir.join("vidi-vice.log");
    let _ = DEV.set(dev);
    let _ = PATH.set(path.clone());
    let _ = crate::bg_log::start(path, dev);
}

fn worth_keeping(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    [
        "error",
        "fail",
        "could not",
        "cannot",
        "refused",
        "panic",
        "timeout",
        "not found",
        "unsupported",
        "unknown build",
        "game build",
    ]
    .iter()
    .any(|w| t.contains(w))
}

fn is_error(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    [
        "error",
        "fail",
        "could not",
        "cannot",
        "refused",
        "panic",
        "timeout",
        "not found",
        "unsupported",
        "unknown build",
    ]
    .iter()
    .any(|needle| text.contains(needle))
}

pub fn beside(name: &str) -> Option<PathBuf> {
    Some(PATH.get()?.with_file_name(name))
}

pub fn line(text: String) {
    if dev() || worth_keeping(&text) {
        let level = if is_error(&text) {
            crate::bg_log::Level::Error
        } else {
            crate::bg_log::Level::Info
        };
        let _ = crate::bg_log::try_push(level, "core", text);
    }
}

pub fn note(text: String) {
    let _ = crate::bg_log::try_push(crate::bg_log::Level::SelfTest, "diagnostic", text);
}

/// A line worth keeping in the release log (autopilot recovery, arrived, ...).
pub fn warn(text: String) {
    let _ = crate::bg_log::try_push(crate::bg_log::Level::Warn, "core", text);
}

#[macro_export]
macro_rules! log {
    ($($t:tt)*) => { $crate::log::line(format!($($t)*)) };
}

#[macro_export]
macro_rules! warn {
    ($($t:tt)*) => { $crate::log::warn(format!($($t)*)) };
}

#[macro_export]
macro_rules! note {
    ($($t:tt)*) => { $crate::log::note(format!($($t)*)) };
}
