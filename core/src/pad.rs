// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! The controller as Larp sees it. Larp reads a DualSense itself (HID, for its haptics and adaptive triggers), so
//! XInput often sees no pad at all. With LARP_TRAINER=1 Larp maps a page at a fixed address with the host pads'
//! buttons, and while a menu says it is open (with a live heartbeat) it holds D-pad, A, B, LB and RB back from the
//! game. Sticks are not on that page: they are read from the game's own controls.

use crate::hotkey::{
    PAD_A, PAD_B, PAD_BACK, PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP, PAD_L3,
    PAD_LB, PAD_R3, PAD_RB, PAD_START, PAD_X, PAD_Y,
};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

const ADDRESS: u64 = 0x5A52_4F58_0000;
const MAGIC: u32 = 0x5A52_4F58;
const LARP_BITS: [(u32, u32); 14] = [
    (0x1, PAD_START),
    (0x2, PAD_BACK),
    (0x4, PAD_A),
    (0x8, PAD_B),
    (0x10, PAD_X),
    (0x20, PAD_Y),
    (0x40, PAD_DPAD_UP),
    (0x80, PAD_DPAD_DOWN),
    (0x100, PAD_DPAD_LEFT),
    (0x200, PAD_DPAD_RIGHT),
    (0x400, PAD_LB),
    (0x800, PAD_RB),
    (0x1000, PAD_L3),
    (0x2000, PAD_R3),
];

#[repr(C)]
struct Page {
    magic: AtomicU32,
    version: AtomicU32,
    buttons: AtomicU32,
    menu_open: AtomicU32,
    heartbeat: AtomicU32,
    /// Larp's version 2: Larp bits held back from the game while the heartbeat lives, menu open or not.
    hold: AtomicU32,
}
static FOUND: AtomicU64 = AtomicU64::new(0);
static NEXT_LOOK: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn mapped() -> bool {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_READWRITE, VirtualQuery,
    };
    let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    let n = unsafe {
        VirtualQuery(
            ADDRESS as *const _,
            &mut m,
            size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    n != 0
        && m.State == MEM_COMMIT
        && m.Protect == PAGE_READWRITE
        && m.BaseAddress as u64 == ADDRESS
}

fn page() -> Option<&'static Page> {
    if FOUND.load(Ordering::Relaxed) == 0 {
        let now = now_ms();
        if now < NEXT_LOOK.load(Ordering::Relaxed) {
            return None;
        }
        NEXT_LOOK.store(now + 1000, Ordering::Relaxed);
        if !mapped()
            || unsafe { &*(ADDRESS as *const Page) }
                .magic
                .load(Ordering::Acquire)
                != MAGIC
        {
            return None;
        }
        FOUND.store(ADDRESS, Ordering::Relaxed);
        crate::log!(
            "pad: Larp's controller page found (DualSense buttons drive the menu, menu buttons held from the game while it is open)"
        );
    }
    Some(unsafe { &*(ADDRESS as *const Page) })
}

pub(crate) fn from_larp(bits: u32) -> u32 {
    LARP_BITS
        .iter()
        .filter(|(l, _)| bits & l != 0)
        .fold(0, |a, (_, x)| a | x)
}

/// Buttons held on the host pads, in XInput bits; 0 without the page.
pub fn buttons() -> u32 {
    page().map_or(0, |p| from_larp(p.buttons.load(Ordering::Acquire)))
}

/// Tells Larp whether the menu owns the controller; called about every 15 ms by the pad menu loop.
pub fn hold(open: bool) {
    let Some(p) = page() else { return };
    p.hold.store(0, Ordering::Release);
    if open {
        p.heartbeat.fetch_add(1, Ordering::AcqRel);
    }
    p.menu_open.store(u32::from(open), Ordering::Release);
}

/// Gives every button back to the game (the trainer unloading).
pub fn release() {
    let Some(p) = page() else { return };
    p.hold.store(0, Ordering::Release);
    p.menu_open.store(0, Ordering::Release);
}

const GET_CONTROL_NORMAL: u64 = 0xACD8_4A9C_13C3_6472;
const DEAD: f32 = 0.15;

fn control(name: &str) -> f32 {
    let v = crate::scriptthread::native(
        GET_CONTROL_NORMAL,
        &[0, u64::from(crate::garage::joaat(name))],
    )
    .map_or(0.0, |r| f32::from_bits(r[0] as u32));
    if v.is_finite() && v.abs() >= DEAD {
        v.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// Movement for noclip, fly and the free camera: forward, right, up, boost. Keyboard (WASD, Space, Ctrl, Shift)
/// and controller (left stick; A up, X down; L3 faster) add up. Script thread only.
pub fn movement() -> (f32, f32, f32, bool) {
    moved(true)
}

/// The same from the keyboard alone: for the free camera while the controller moves the character.
pub fn keys_movement() -> (f32, f32, f32, bool) {
    moved(false)
}

fn moved(with_pad: bool) -> (f32, f32, f32, bool) {
    if crate::menu::is_open() {
        return (0.0, 0.0, 0.0, false);
    }
    let k = |vk: u16| if crate::pressed(vk) { 1.0 } else { 0.0 };
    let pad = if with_pad {
        buttons() | crate::hotkey::xinput_buttons()
    } else {
        0
    };
    let b = |bit: u32| if pad & bit != 0 { 1.0 } else { 0.0 };
    let (lr, ud) = if with_pad {
        (control("INPUT_MOVE_LR"), control("INPUT_MOVE_UD"))
    } else {
        (0.0, 0.0)
    };
    let fwd = (k(0x57) - k(0x53) - ud).clamp(-1.0, 1.0);
    let right = (k(0x44) - k(0x41) + lr).clamp(-1.0, 1.0);
    let up = (k(0x20) - k(0x11) + b(PAD_A) - b(PAD_X)).clamp(-1.0, 1.0);
    (fwd, right, up, crate::pressed(0x10) || pad & PAD_L3 != 0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn larp_bits_map_to_xinput_bits() {
        use crate::hotkey::*;
        assert_eq!(
            super::from_larp(0x4 | 0x800 | 0x100),
            PAD_A | PAD_RB | PAD_DPAD_LEFT
        );
        assert_eq!(
            super::from_larp(0x1 | 0x2 | 0x1000 | 0x2000),
            PAD_START | PAD_BACK | PAD_L3 | PAD_R3
        );
        assert_eq!(super::from_larp(0), 0);
        let all = super::LARP_BITS.iter().fold(0, |a, b| a | b.1);
        assert_eq!(
            all.count_ones(),
            14,
            "every Larp button maps to its own XInput bit"
        );
    }
}
