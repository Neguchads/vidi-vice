// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! Which device steers the mod menu itself. Outside the menu the game already
//! switches between keyboard / mouse and controller on its own; inside the
//! menu both were accepted at once, so a controller left on the table could
//! move the selection while typing. This setting picks one device (or both).
//!
//! The open/close key keeps working on both devices in every mode, so the
//! menu can never trap the player: F8 (or the rebound key) always closes it.

use crate::lang::tr;
use std::sync::atomic::{AtomicU32, Ordering};

/// 0 = both devices (auto), 1 = keyboard / mouse only, 2 = controller only.
pub static MODE: AtomicU32 = AtomicU32::new(0);

pub const CHOICES: [&str; 3] = ["Auto (both)", "Keyboard / mouse", "Controller"];

pub fn choice() -> usize {
    (MODE.load(Ordering::Relaxed) as usize) % CHOICES.len()
}

pub fn label() -> String {
    tr(CHOICES[choice()]).to_string()
}

pub fn step(fwd: bool) -> String {
    let n = CHOICES.len();
    let k = (choice() + if fwd { 1 } else { n - 1 }) % n;
    MODE.store(k as u32, Ordering::Relaxed);
    format!("{}: {}", tr("Menu input"), label())
}

/// The keyboard hook only queues keys for the menu while this is true.
pub fn keyboard_nav() -> bool {
    MODE.load(Ordering::Relaxed) != 2
}

/// The controller only steers the menu while this is true.
pub fn pad_nav() -> bool {
    MODE.load(Ordering::Relaxed) != 1
}

pub fn reset() {
    MODE.store(0, Ordering::Relaxed);
}

pub fn to_settings() -> String {
    format!("menu_input={}\n", MODE.load(Ordering::Relaxed))
}

pub fn from_settings(v: Option<u32>) {
    if let Some(k) = v.filter(|&k| (k as usize) < CHOICES.len()) {
        MODE.store(k, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_wrap_both_ways_and_gate_the_right_device() {
        MODE.store(0, Ordering::Relaxed);
        assert_eq!(choice(), 0);
        assert!(keyboard_nav() && pad_nav());
        step(true);
        assert_eq!(choice(), 1);
        assert!(keyboard_nav() && !pad_nav());
        step(true);
        assert_eq!(choice(), 2);
        assert!(!keyboard_nav() && pad_nav());
        step(true);
        assert_eq!(choice(), 0);
        step(false);
        assert_eq!(choice(), 2);
        from_settings(Some(9));
        assert_eq!(choice(), 2, "out-of-range saved values are ignored");
        from_settings(Some(1));
        assert_eq!(choice(), 1);
        reset();
        assert_eq!(choice(), 0);
    }
}
