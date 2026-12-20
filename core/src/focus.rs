// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! The player's two focus meters. The game keeps exactly two special-ability slots per ped (its own code refuses a
//! slot above 1) and puts one ability kind in each. "Infinite focus" has always filled slot 0; this fills slot 1 and
//! writes to the log which kind sits in each slot and when each is in use, on foot and in a vehicle, so that what
//! each meter is for can be read from a play session instead of guessed.

use crate::scriptthread::native;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

pub const SLOTS: u64 = 2;
/// (ped, slot, 0..1): sets that slot's meter to a share of its maximum. Slot 0 is the one "Infinite focus" fills.
pub const SET_ABILITY_METER: u64 = 0x74C5_D2DA_F356_C98E;
const IS_ABILITY_ACTIVE: u64 = 0x8256_9A0F_4E9D_DC34;
const IS_ABILITY_ENABLED: u64 = 0xA062_B76B_2193_7A68;

/// The game's lookup of a ped's ability holder from the ped's entity id (build 1.0.2.1), read here with plain memory
/// reads instead of being called. Used only when the code there is byte for byte this.
const HOLDER_LOOKUP: u64 = 0x0504_FD60;
const HOLDER_LOOKUP_CODE: [u8; 0x48] = [
    0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x3A, 0x81, 0xE1,
    0xFF, 0xFF, 0x01, 0x00, 0x0F, 0xAF, 0x0D, 0x51, 0xF1, 0xB6, 0x05, 0x48, 0x8B, 0x05, 0x56, 0xF1,
    0xB6, 0x05, 0x83, 0xC1, 0x41, 0x0F, 0xB7, 0x04, 0x48, 0x48, 0x3D, 0xFF, 0xFF, 0x00, 0x00, 0x74,
    0x17, 0x48, 0x8B, 0x0D, 0x50, 0xF1, 0xB6, 0x05, 0x48, 0x0F, 0xAF, 0x81, 0x18, 0x04, 0x00, 0x00,
    0x48, 0x03, 0x81, 0x10, 0x04, 0x00, 0x00, 0xC3,
];
const HOLDER_STRIDE: u64 = 0x0ABB_EECC;
const HOLDER_INDEX: u64 = 0x0ABB_EED8;
const HOLDER_POOL: u64 = 0x0ABB_EEE8;
const POOL_STORAGE: u64 = 0x410;
const POOL_ELEMENT: u64 = 0x418;
const HOLDER_SLOTS: u64 = 0x70;
const ABILITY_KIND: u64 = 0x68;
const ABILITY_RECORD: u64 = 0x08;
const RECORD_VALUES: u64 = 0x38;
const NO_KIND: u8 = 0xff;

fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

pub fn fill(ped: [u64; 2], slot: u64) {
    if slot < SLOTS {
        native(SET_ABILITY_METER, &[ped[0], ped[1], slot, f(1.0)]);
    }
}

/// Whether writing "full" to a slot can do any good. The game's setter multiplies the share by the record's maximum,
/// so on an ability whose own record has no maximum, "full" would be written as zero: such a slot is left alone.
fn fillable(m: Mem) -> bool {
    m.shared || m.values.is_none_or(|v| v[0] > 0.0 || v[1] > 0.0)
}

/// Keeps the second meter (slot 1) going: filled when it has a capacity, otherwise (the driving focus seen in
/// 1.0.2.1, kind 9) its time left is held while it is in use, so it only ends when the player lets go.
pub fn fill_second(ped: [u64; 2]) {
    let m = MEM.lock().unwrap()[1];
    if fillable(m) {
        fill(ped, 1);
    } else {
        hold_time(ped, m);
    }
}

/// Seconds left of a timed ability's current use, counted down by the game while it is in use; it ends at zero.
const TIME_LEFT: u64 = 0xC4;
const HOLD_AT_LEAST: f32 = 10.0;
const TIME_SANE: f32 = 600.0;
static HELD: AtomicU32 = AtomicU32::new(0);

/// The time to hold this use at: the most it has had since it started, and never less than `HOLD_AT_LEAST`.
fn held_value(held_so_far: f32, left: f32) -> f32 {
    held_so_far.max(left).max(HOLD_AT_LEAST)
}

fn hold_time(ped: [u64; 2], m: Mem) {
    let active = native(IS_ABILITY_ACTIVE, &[ped[0], ped[1], 1]).is_some_and(|r| r[0] & 0xff != 0);
    if !active || !crate::mem::ptr_ok(m.at) {
        HELD.store(0, Ordering::Relaxed);
        return;
    }
    let at = m.at + TIME_LEFT;
    let Some(left) =
        crate::mem::read::<f32>(at).filter(|v| v.is_finite() && (0.0..=TIME_SANE).contains(v))
    else {
        return;
    };
    let first = HELD.load(Ordering::Relaxed) == 0;
    let hold = held_value(f32::from_bits(HELD.load(Ordering::Relaxed)), left);
    HELD.store(hold.to_bits(), Ordering::Relaxed);
    if first {
        crate::note!(
            "focus: meter 2 (kind {}) in use with {left:.1} s left; held at {hold:.1} s until it is let go",
            m.kind
        );
    }
    if left < hold {
        unsafe { (at as *mut f32).write_volatile(hold) };
    }
}

/// Where a ped's entry sits in the holder index, or None for an id that is not a ped's.
fn index_of(id: u32, stride: u32) -> Option<u64> {
    (id & 0x3E_0000 == 0x6_0000)
        .then(|| u64::from((id & 0x1_FFFF).wrapping_mul(stride).wrapping_add(0x41)))
}

/// What the game's memory says about one slot: the ability kind and three numbers of its meter record (+0x38 and
/// +0x3C are the two maxima the game's meter setter scales by, +0x40 is what its "amount" script function returns).
/// `shared` is the game's own flag for an ability that has no meter of its own: its meter functions then use the
/// record of the ped's slot 0 instead (so such an ability drains, and is refilled with, the first meter).
#[derive(Clone, Copy, PartialEq, Debug)]
struct Mem {
    kind: u8,
    shared: bool,
    values: Option<[f32; 3]>,
    at: u64,
}

const UNREAD: Mem = Mem {
    kind: NO_KIND,
    shared: false,
    values: None,
    at: 0,
};
const ABILITY_FLAGS: u64 = 0xAC;
const SHARES_FIRST_METER: u8 = 0x10;

/// Both slots read from the game's memory; None when this is not the build the offsets are for.
fn read_slots(g: &crate::locate::Game) -> Option<[Mem; 2]> {
    use crate::mem::{ptr_ok, read};
    if read::<[u8; 0x48]>(g.base + HOLDER_LOOKUP) != Some(HOLDER_LOOKUP_CODE) {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Ordering::Relaxed) {
            crate::log!(
                "focus: ability kinds not read, unexpected code at {:#x}",
                g.base + HOLDER_LOOKUP
            );
        }
        return None;
    }
    let ped = crate::game::player_ped(g).ok()?;
    let at = index_of(
        read::<u32>(ped + 0x9c)?,
        read::<u32>(g.base + HOLDER_STRIDE)?,
    )?;
    let table = read::<u64>(g.base + HOLDER_INDEX).filter(|&t| ptr_ok(t))?;
    let entry = read::<u16>(table + at * 2).filter(|&e| e != 0xffff)?;
    let pool = read::<u64>(g.base + HOLDER_POOL).filter(|&p| ptr_ok(p))?;
    let holder = u64::from(entry)
        .wrapping_mul(read::<u64>(pool + POOL_ELEMENT)?)
        .wrapping_add(read::<u64>(pool + POOL_STORAGE)?);
    if !ptr_ok(holder) {
        return None;
    }
    Some(std::array::from_fn(|slot| {
        let Some(a) = read::<u64>(holder + HOLDER_SLOTS + slot as u64 * 8).filter(|&a| ptr_ok(a))
        else {
            return UNREAD;
        };
        let kind = read::<i32>(a + ABILITY_KIND)
            .and_then(|k| u8::try_from(k).ok())
            .unwrap_or(NO_KIND);
        let shared = read::<u8>(a + ABILITY_FLAGS).is_some_and(|b| b & SHARES_FIRST_METER != 0);
        Mem {
            kind,
            shared,
            values: read::<[f32; 3]>(a + ABILITY_RECORD + RECORD_VALUES),
            at: a,
        }
    }))
}

/// Investigation aid, off unless a file named `worldsmith.focus` sits beside the log: writes which 4-byte words of
/// each ability object changed since the last look, to find what limits an ability that has no meter of its own.
#[cfg(any(feature = "experiments", test))]
fn probing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| crate::log::beside("worldsmith.focus").is_some_and(|p| p.exists()))
}

#[cfg(any(feature = "experiments", test))]
const PROBE_BYTES: usize = 0x140;
#[cfg(any(feature = "experiments", test))]
const PROBE_LINES: usize = 24;

/// The words that differ between two reads of an object, as (offset, before, after).
#[cfg(any(feature = "experiments", test))]
fn changed_words(before: &[u8], after: &[u8]) -> Vec<(usize, u32, u32)> {
    let word = |b: &[u8], i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    (0..before.len().min(after.len()) / 4)
        .map(|w| (w * 4, word(before, w * 4), word(after, w * 4)))
        .filter(|&(_, a, b)| a != b)
        .collect()
}

#[cfg(any(feature = "experiments", test))]
fn show_word(v: u32) -> String {
    let x = f32::from_bits(v);
    if x.is_finite() && x != 0.0 && (1e-4..1e6).contains(&x.abs()) {
        format!("{v:#010x} ({x:.3})")
    } else {
        format!("{v:#010x}")
    }
}

#[cfg(any(feature = "experiments", test))]
fn probe(m: [Mem; 2]) {
    static LAST: std::sync::Mutex<[(u64, Vec<u8>); 2]> =
        std::sync::Mutex::new([(0, Vec::new()), (0, Vec::new())]);
    let mut last = LAST.lock().unwrap();
    for (i, slot) in m.iter().enumerate() {
        let Some(now) = (slot.at != 0)
            .then(|| crate::mem::read_bytes(slot.at, PROBE_BYTES))
            .flatten()
        else {
            continue;
        };
        let first = last[i].0 != slot.at;
        let before = if first {
            vec![0u8; PROBE_BYTES]
        } else {
            std::mem::take(&mut last[i].1)
        };
        let diff = changed_words(&before, &now);
        if !diff.is_empty() {
            crate::note!(
                "focus probe: meter {} object {}: {} word(s){}",
                i + 1,
                if first {
                    "first read, non-zero"
                } else {
                    "changed"
                },
                diff.len(),
                if diff.len() > PROBE_LINES {
                    ", first ones shown"
                } else {
                    ""
                }
            );
            for (off, a, b) in
                diff.into_iter()
                    .take(if first { PROBE_BYTES / 4 } else { PROBE_LINES })
            {
                if first {
                    crate::note!("    +{off:#05x}: {}", show_word(b))
                } else {
                    crate::note!("    +{off:#05x}: {} -> {}", show_word(a), show_word(b))
                }
            }
        }
        last[i] = (slot.at, now);
    }
}

/// One slot as the log shows it. `kind` is the game's own number for the ability in the slot.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Slot {
    kind: u8,
    enabled: bool,
    active: bool,
}

fn pack(s: [Slot; 2], in_vehicle: bool) -> u64 {
    let one = |s: Slot| u64::from(s.kind) | u64::from(s.enabled) << 8 | u64::from(s.active) << 9;
    1 << 63 | u64::from(in_vehicle) << 32 | one(s[1]) << 16 | one(s[0])
}

fn describe(s: [Slot; 2], m: [Mem; 2], in_vehicle: bool) -> String {
    let one = |i: usize| {
        let kind = if s[i].kind == NO_KIND {
            "kind not read".to_string()
        } else {
            format!("kind {}", s[i].kind)
        };
        let v = match m[i].values {
            _ if m[i].shared => "none of its own (uses meter 1)".to_string(),
            Some(v) => format!("{:.2} / {:.2} / {:.2}", v[0], v[1], v[2]),
            None => "not read".to_string(),
        };
        format!(
            "meter {} ({kind}{}): {}, values {v}",
            i + 1,
            if s[i].enabled { "" } else { ", not enabled" },
            if s[i].active { "IN USE" } else { "idle" }
        )
    };
    format!(
        "focus: {} | {} | {}",
        one(0),
        one(1),
        if in_vehicle {
            "in a vehicle"
        } else {
            "on foot"
        }
    )
}

static MEM: std::sync::Mutex<[Mem; 2]> = std::sync::Mutex::new([UNREAD; 2]);
static SEEN: AtomicU64 = AtomicU64::new(0);

/// Called every script tick while a focus toggle is on: four cheap natives a frame, the memory reads once a second
/// (`slow`). It writes a log line when a meter starts or stops being used, changes kind, or the player gets in or
/// out of a vehicle, and once a second while a meter is in use so that its drain (or its staying full) shows.
pub fn watch(ped: [u64; 2], in_vehicle: bool, slow: bool, game: Option<crate::locate::Game>) {
    let refresh = || {
        if let Some(m) = game.and_then(|g| read_slots(&g)) {
            *MEM.lock().unwrap() = m;
        }
        *MEM.lock().unwrap()
    };
    let flag =
        |id: u64, slot: u64| native(id, &[ped[0], ped[1], slot]).is_some_and(|r| r[0] & 0xff != 0);
    let live: [(bool, bool); 2] = std::array::from_fn(|i| {
        (
            flag(IS_ABILITY_ENABLED, i as u64),
            flag(IS_ABILITY_ACTIVE, i as u64),
        )
    });
    let slots = |m: [Mem; 2]| -> [Slot; 2] {
        std::array::from_fn(|i| Slot {
            kind: m[i].kind,
            enabled: live[i].0,
            active: live[i].1,
        })
    };
    let mut m = if slow {
        refresh()
    } else {
        *MEM.lock().unwrap()
    };
    let changed = SEEN.load(Ordering::Relaxed) != pack(slots(m), in_vehicle);
    if changed && !slow {
        m = refresh();
    }
    SEEN.store(pack(slots(m), in_vehicle), Ordering::Relaxed);
    if changed || (slow && live.iter().any(|l| l.1)) {
        crate::note!("{}", describe(slots(m), m, in_vehicle));
        #[cfg(feature = "experiments")]
        if probing() {
            probe(m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_ped_ids_have_a_holder_entry() {
        assert_eq!(index_of(0x0006_0005, 1), Some(0x46));
        assert_eq!(
            index_of(0x4206_0005, 3),
            Some(0x50),
            "the generation bits above the type are ignored"
        );
        assert_eq!(index_of(0x0006_0000, 7), Some(0x41));
        assert_eq!(index_of(0x0004_0005, 1), None, "another entity type");
        assert_eq!(index_of(0x000e_0005, 1), None);
    }

    #[test]
    fn a_log_line_is_due_exactly_when_something_shown_changes() {
        let idle = Slot {
            kind: 2,
            enabled: true,
            active: false,
        };
        let used = Slot {
            active: true,
            ..idle
        };
        let none = Slot {
            kind: NO_KIND,
            enabled: false,
            active: false,
        };
        let all = [
            pack([idle, none], false),
            pack([used, none], false),
            pack([idle, used], false),
            pack([idle, none], true),
            pack([Slot { kind: 3, ..idle }, none], false),
            pack(
                [
                    Slot {
                        enabled: false,
                        ..idle
                    },
                    none,
                ],
                false,
            ),
            pack([none, idle], false),
        ];
        assert!(
            all.iter().enumerate().all(|(i, a)| !all[..i].contains(a)),
            "{all:x?}"
        );
        assert!(
            all.iter().all(|&a| a != 0),
            "never equal to the nothing-seen-yet state"
        );
        assert_eq!(pack([idle, none], false), pack([idle, none], false));
    }

    #[test]
    fn the_log_line_names_both_meters_and_where_the_player_is() {
        let s = [
            Slot {
                kind: 2,
                enabled: true,
                active: true,
            },
            Slot {
                kind: NO_KIND,
                enabled: false,
                active: false,
            },
        ];
        let own = Mem {
            kind: 2,
            shared: false,
            values: Some([20.0, 0.0, 12.5]),
            at: 0,
        };
        assert_eq!(
            describe(s, [own, UNREAD], true),
            "focus: meter 1 (kind 2): IN USE, values 20.00 / 0.00 / 12.50 | meter 2 (kind not read, not enabled): idle, values not read | in a vehicle"
        );
        let shared = Mem {
            kind: 9,
            shared: true,
            values: Some([0.0; 3]),
            at: 0,
        };
        let s = [
            Slot {
                active: false,
                ..s[0]
            },
            Slot {
                kind: 9,
                enabled: true,
                active: true,
            },
        ];
        assert_eq!(
            describe(s, [own, shared], false),
            "focus: meter 1 (kind 2): idle, values 20.00 / 0.00 / 12.50 | meter 2 (kind 9): IN USE, values none of its own (uses meter 1) | on foot"
        );
    }

    #[test]
    fn a_meter_without_capacity_is_never_written_as_full() {
        let m = |shared, values| Mem {
            kind: 9,
            shared,
            values,
            at: 0,
        };
        assert!(
            !fillable(m(false, Some([0.0, 0.0, 0.0]))),
            "full times a zero maximum would empty it"
        );
        assert!(fillable(m(false, Some([20.0, 0.0, 3.0]))));
        assert!(
            fillable(m(false, Some([0.0, 30.0, 0.0]))),
            "the second maximum counts when it is set"
        );
        assert!(
            fillable(m(true, Some([0.0, 0.0, 0.0]))),
            "a shared ability is filled through meter 1's record"
        );
        assert!(
            fillable(UNREAD),
            "another build: nothing read, the game's own setter decides"
        );
    }

    #[test]
    fn a_timed_use_is_held_at_the_most_it_has_had() {
        assert_eq!(
            held_value(0.0, 27.7),
            27.7,
            "a fresh use keeps what the game gave it"
        );
        assert_eq!(
            held_value(0.0, 4.0),
            HOLD_AT_LEAST,
            "a short use is topped up"
        );
        assert_eq!(held_value(27.7, 26.9), 27.7, "the countdown is put back");
        assert_eq!(held_value(27.7, 30.0), 30.0, "more from the game is kept");
    }

    #[test]
    fn the_probe_reports_only_the_words_that_changed() {
        let before = [1u8, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0];
        let after = [1u8, 0, 0, 0, 0, 0, 0x80, 0x3f, 3, 0, 0, 0, 9];
        assert_eq!(changed_words(&before, &after), vec![(4, 2, 0x3f80_0000)]);
        assert!(changed_words(&before, &before).is_empty());
        assert_eq!(show_word(0x3f80_0000), "0x3f800000 (1.000)");
        assert_eq!(show_word(2), "0x00000002");
    }

    #[test]
    fn only_the_two_slots_the_game_has_are_ever_filled() {
        assert_eq!(SLOTS, 2);
        fill([0, 0], 2);
        fill([0, 0], u64::MAX);
    }
}
