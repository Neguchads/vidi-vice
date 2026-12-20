// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! A capture key for Larp's diagnostics builds. Such a build started with a capture folder (`LARP_CAPTURE`) saves a
//! whole frame (its picture, draws and render targets) when a file named `now` appears in that folder. F4 writes
//! that file. Without the folder in the environment (every normal install) the key does nothing.

#[cfg(any(feature = "experiments", test))]
use std::path::{Path, PathBuf};
#[cfg(any(feature = "experiments", test))]
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// F4: free in the trainer and in Larp (its own capture key, F7, is also its first-person switch; F2 is the free camera's).
#[cfg(any(feature = "experiments", test))]
pub(crate) const KEY: u16 = 0x73;

#[cfg(any(feature = "experiments", test))]
fn folder() -> Option<&'static PathBuf> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let folder = std::env::var_os("LARP_CAPTURE")
                .map(PathBuf::from)
                .filter(|p| p.is_dir());
            if let Some(f) = &folder {
                crate::note!(
                    "capture: F4 asks Larp for a frame capture into {}",
                    f.display()
                );
            }
            folder
        })
        .as_ref()
}

/// Whether a press starts now: the key is down and was not at the poll before.
pub(crate) fn starts(held: &AtomicBool, down: bool) -> bool {
    !held.swap(down, Ordering::Relaxed) && down
}

#[cfg(any(feature = "experiments", test))]
fn ask(folder: &Path) -> std::io::Result<()> {
    std::fs::write(folder.join("now"), b"")
}

/// Called from the worker loop (every 50 ms).
pub fn poll() {
    #[cfg(feature = "experiments")]
    {
        static HELD: AtomicBool = AtomicBool::new(false);
        let Some(folder) = folder() else { return };
        if starts(&HELD, crate::pressed(KEY)) {
            match ask(folder) {
                Ok(()) => crate::note!("capture: frame asked for"),
                Err(why) => crate::note!("capture: could not ask for a frame: {why}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_press_asks_once_and_leaves_the_file_larp_waits_for() {
        let held = AtomicBool::new(false);
        let asked: Vec<bool> = [false, true, true, false, true]
            .into_iter()
            .map(|down| starts(&held, down))
            .collect();
        assert_eq!(
            asked,
            [false, true, false, false, true],
            "a held key asks once; a second press asks again"
        );

        let folder = std::env::temp_dir().join(format!("ws-capturekey-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        ask(&folder).unwrap();
        assert!(folder.join("now").is_file());
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(
            ask(&folder).is_err(),
            "a folder that is gone is reported, not created"
        );
    }
}
