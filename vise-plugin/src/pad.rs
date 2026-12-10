// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! The controller as Larp sees it. With LARP_TRAINER=1 Larp maps a page at a fixed address. This only reads it.

use crate::hotkey::{PAD_A, PAD_B, PAD_BACK, PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP, PAD_L3, PAD_LB, PAD_R3, PAD_RB, PAD_START, PAD_X, PAD_Y};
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
    hold: AtomicU32,
}

static FOUND: AtomicU64 = AtomicU64::new(0);
static NEXT_LOOK: AtomicU64 = AtomicU64::new(0);
static SAID: AtomicU32 = AtomicU32::new(0);

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn mapped() -> bool {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_READWRITE, VirtualQuery};
    let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    let n = unsafe { VirtualQuery(ADDRESS as *const _, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) };
    n != 0 && m.State == MEM_COMMIT && m.Protect == PAGE_READWRITE && m.BaseAddress as u64 == ADDRESS
}

fn page() -> Option<&'static Page> {
    if FOUND.load(Ordering::Relaxed) == 0 {
        let now = now_ms();
        if now < NEXT_LOOK.load(Ordering::Relaxed) {
            return None;
        }
        NEXT_LOOK.store(now + 1000, Ordering::Relaxed);
        if !mapped() || unsafe { &*(ADDRESS as *const Page) }.magic.load(Ordering::Acquire) != MAGIC {
            return None;
        }
        FOUND.store(ADDRESS, Ordering::Relaxed);
        if SAID.swap(1, Ordering::Relaxed) == 0 {
            crate::log!("pad: the runner's controller page was found");
        }
    }
    Some(unsafe { &*(ADDRESS as *const Page) })
}

pub(crate) fn from_larp(bits: u32) -> u32 {
    LARP_BITS.iter().filter(|(l, _)| bits & l != 0).fold(0, |a, (_, x)| a | x)
}

/// Buttons held on the host pads, in XInput bits; 0 without the page.
pub fn buttons() -> u32 {
    page().map_or(0, |p| from_larp(p.buttons.load(Ordering::Acquire)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn larp_bits_map_to_xinput_bits() {
        use crate::hotkey::*;
        assert_eq!(super::from_larp(0x4 | 0x800 | 0x100), PAD_A | PAD_RB | PAD_DPAD_LEFT);
        assert_eq!(super::from_larp(0x1 | 0x2 | 0x1000 | 0x2000), PAD_START | PAD_BACK | PAD_L3 | PAD_R3);
        assert_eq!(super::from_larp(0), 0);
        let all = super::LARP_BITS.iter().fold(0, |a, b| a | b.1);
        assert_eq!(all.count_ones(), 14, "every Larp button maps to its own XInput bit");
    }
}
