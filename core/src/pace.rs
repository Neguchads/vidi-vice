// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! The player's pace limit. The game keeps, per ped, the fastest move blend the ped may use (1 walk, 2 jog,
//! 3 sprint) and beside it a flag that says a script is holding that limit. Its own scripts always use the two as a
//! pair: set a limit, and when done end the hold. First person sets a limit here; until 2026-12-08 it was lifted by
//! setting sprint back, which left the hold flag set for good. With it set, the limit the game's focus puts on the
//! player (1.25, seen with the driving focus) stayed after the focus ended: third person was stuck at a walk until
//! first person was turned on and off again. Lifting now ends the hold the way the game's scripts do, and a focus
//! limit that still outlives its focus with no script holding it is lifted once.

use crate::scriptthread::native;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

const SET_MAX_MOVE_BLEND: u64 = 0xBD88_2D14_6BFE_0D2D;
/// (ped): ends a script's hold on the limit; it clears the hold flag and nothing else (build 1.0.2.1, RVA 0x4BEE6F0).
const END_MAX_MOVE_BLEND_HOLD: u64 = 0x213B_0A1D_34B2_79B2;
const IS_ABILITY_ACTIVE: u64 = 0x8256_9A0F_4E9D_DC34;
/// The game's move blends for walking and sprinting (jog is 2; read from the player's own movement 2026-12-08).
pub const WALK: f32 = 1.0;
pub const SPRINT: f32 = 3.0;

fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

pub fn hold(ped: [u64; 2], blend: f32) {
    native(SET_MAX_MOVE_BLEND, &[ped[0], ped[1], f(blend)]);
}

/// What lifting does, in order: sprint is allowed again, then the hold is ended.
fn lift_calls() -> [(u64, Option<f32>); 2] {
    [
        (SET_MAX_MOVE_BLEND, Some(SPRINT)),
        (END_MAX_MOVE_BLEND_HOLD, None),
    ]
}

pub fn lift(ped: [u64; 2]) {
    for (id, value) in lift_calls() {
        match value {
            Some(v) => native(id, &[ped[0], ped[1], f(v)]),
            None => native(id, &[ped[0], ped[1]]),
        };
    }
}

/// The game's lookup of a ped's movement component from the ped's entity id (build 1.0.2.1), read here with plain
/// memory reads instead of being called. Used only when the code there is byte for byte this.
const LOOKUP: u64 = 0x04D9_F7C0;
const LOOKUP_CODE: [u8; 0x48] = [
    0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x3A, 0x81, 0xE1,
    0xFF, 0xFF, 0x01, 0x00, 0x0F, 0xAF, 0x0D, 0xF1, 0xF6, 0xE1, 0x05, 0x48, 0x8B, 0x05, 0xF6, 0xF6,
    0xE1, 0x05, 0x83, 0xC1, 0x2C, 0x0F, 0xB7, 0x04, 0x48, 0x48, 0x3D, 0xFF, 0xFF, 0x00, 0x00, 0x74,
    0x17, 0x48, 0x8B, 0x0D, 0xF0, 0xF6, 0xE1, 0x05, 0x48, 0x0F, 0xAF, 0x81, 0xC8, 0x02, 0x00, 0x00,
    0x48, 0x03, 0x81, 0xC0, 0x02, 0x00, 0x00, 0xC3,
];
const STRIDE: u64 = 0x0ABB_EECC;
const INDEX: u64 = 0x0ABB_EED8;
const POOL: u64 = 0x0ABB_EEE8;
const POOL_STORAGE: u64 = 0x2C0;
const POOL_ELEMENT: u64 = 0x2C8;
const MAX_MOVE_BLEND: u64 = 0x14E0;
const SCRIPT_HOLDS_MAX: u64 = 0x14E8;

/// Where a ped's entry sits in the component index, or None for an id that is not a ped's.
fn index_of(id: u32, stride: u32) -> Option<u64> {
    (id & 0x3E_0000 == 0x6_0000)
        .then(|| u64::from((id & 0x1_FFFF).wrapping_mul(stride).wrapping_add(0x2C)))
}

/// The player's limit as the game has it now, and whether a script is holding it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Limit {
    max: f32,
    script: bool,
}

fn read(g: &crate::locate::Game) -> Option<Limit> {
    use crate::mem::{ptr_ok, read};
    if read::<[u8; 0x48]>(g.base + LOOKUP) != Some(LOOKUP_CODE) {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Ordering::Relaxed) {
            crate::log!(
                "pace: limit not read, unexpected code at {:#x}",
                g.base + LOOKUP
            );
        }
        return None;
    }
    let ped = crate::game::player_ped(g).ok()?;
    let at = index_of(read::<u32>(ped + 0x9c)?, read::<u32>(g.base + STRIDE)?)?;
    let table = read::<u64>(g.base + INDEX).filter(|&t| ptr_ok(t))?;
    let entry = read::<u16>(table + at * 2).filter(|&e| e != 0xffff)?;
    let pool = read::<u64>(g.base + POOL).filter(|&p| ptr_ok(p))?;
    let comp = u64::from(entry)
        .wrapping_mul(read::<u64>(pool + POOL_ELEMENT)?)
        .wrapping_add(read::<u64>(pool + POOL_STORAGE)?);
    if !ptr_ok(comp) {
        return None;
    }
    let max =
        read::<f32>(comp + MAX_MOVE_BLEND).filter(|m| m.is_finite() && (0.0..=10.0).contains(m))?;
    Some(Limit {
        max,
        script: read::<u8>(comp + SCRIPT_HOLDS_MAX)? != 0,
    })
}

/// What is known of a limit the game's focus put on the player.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Seen {
    Nothing,
    WithFocus,
    AfterFocus,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Nothing,
    /// The focus limit is still there a look after the focus ended, with no script holding it: lift it.
    Lift,
    /// The focus limit went away by itself.
    Gone,
}

/// One look, once a second. Only a limit that was seen while a focus was in use, that no script holds and that
/// first person is not holding either, is ever lifted; `focus` is only asked when there is such a limit.
fn step(
    seen: Seen,
    limit: Option<Limit>,
    capping: bool,
    focus: impl FnOnce() -> bool,
) -> (Seen, Act) {
    let Some(l) = limit.filter(|_| !capping) else {
        return (Seen::Nothing, Act::Nothing);
    };
    if l.script || l.max >= SPRINT {
        return (
            Seen::Nothing,
            if seen != Seen::Nothing && !l.script {
                Act::Gone
            } else {
                Act::Nothing
            },
        );
    }
    if focus() {
        return (Seen::WithFocus, Act::Nothing);
    }
    match seen {
        Seen::Nothing => (Seen::Nothing, Act::Nothing),
        Seen::WithFocus => (Seen::AfterFocus, Act::Nothing),
        Seen::AfterFocus => (Seen::Nothing, Act::Lift),
    }
}

static SEEN: AtomicU8 = AtomicU8::new(0);
const STATES: [Seen; 3] = [Seen::Nothing, Seen::WithFocus, Seen::AfterFocus];

/// Called once a second on the script thread. `capping` is whether first person is holding the walk limit now.
pub fn mend(ped: [u64; 2], capping: bool, game: Option<crate::locate::Game>) {
    let limit = game.and_then(|g| read(&g));
    let focus = || {
        (0..2).any(|slot| {
            native(IS_ABILITY_ACTIVE, &[ped[0], ped[1], slot]).is_some_and(|r| r[0] & 0xff != 0)
        })
    };
    let (seen, act) = step(
        STATES[usize::from(SEEN.load(Ordering::Relaxed)) % STATES.len()],
        limit,
        capping,
        focus,
    );
    SEEN.store(
        STATES.iter().position(|&s| s == seen).unwrap_or(0) as u8,
        Ordering::Relaxed,
    );
    match act {
        Act::Lift => {
            lift(ped);
            crate::note!(
                "pace: the game's focus left the player limited to {:.2} after it ended, with no script holding it; lifted",
                limit.map_or(0.0, |l| l.max)
            );
        }
        Act::Gone => {
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Ordering::Relaxed) {
                crate::note!(
                    "pace: the limit the game's focus set went away with the focus (said once)"
                );
            }
        }
        Act::Nothing => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOCUS_LIMIT: Limit = Limit {
        max: 1.25,
        script: false,
    };
    const FREE: Limit = Limit {
        max: SPRINT,
        script: false,
    };

    #[test]
    fn lifting_allows_sprint_and_then_ends_the_script_hold() {
        // The regression: the hold was left set, and the game's focus limit then never went away in third person.
        assert_eq!(
            lift_calls(),
            [
                (SET_MAX_MOVE_BLEND, Some(SPRINT)),
                (END_MAX_MOVE_BLEND_HOLD, None)
            ]
        );
    }

    #[test]
    fn only_ped_ids_have_a_movement_component_entry() {
        assert_eq!(index_of(0x0006_0005, 1), Some(0x31));
        assert_eq!(
            index_of(0x4206_0005, 3),
            Some(0x3b),
            "the generation bits above the type are ignored"
        );
        assert_eq!(index_of(0x0004_0005, 1), None, "another entity type");
    }

    #[test]
    fn a_focus_limit_that_outlives_its_focus_is_lifted_once() {
        let (s, a) = step(Seen::Nothing, Some(FOCUS_LIMIT), false, || true);
        assert_eq!(
            (s, a),
            (Seen::WithFocus, Act::Nothing),
            "in use: the game's limit is left alone"
        );
        let (s, a) = step(s, Some(FOCUS_LIMIT), false, || false);
        assert_eq!(
            (s, a),
            (Seen::AfterFocus, Act::Nothing),
            "the game gets a look to take it away itself"
        );
        let (s, a) = step(s, Some(FOCUS_LIMIT), false, || false);
        assert_eq!((s, a), (Seen::Nothing, Act::Lift));
        assert_eq!(
            step(s, Some(FREE), false, || false),
            (Seen::Nothing, Act::Nothing),
            "lifted: nothing more to do"
        );
    }

    #[test]
    fn a_focus_limit_the_game_takes_away_itself_is_only_reported() {
        assert_eq!(
            step(Seen::WithFocus, Some(FREE), false, || false),
            (Seen::Nothing, Act::Gone)
        );
        assert_eq!(
            step(Seen::AfterFocus, Some(FREE), false, || panic!("not asked")),
            (Seen::Nothing, Act::Gone)
        );
    }

    #[test]
    fn limits_that_are_not_a_leftover_of_focus_are_never_lifted() {
        let scripted = Limit {
            max: WALK,
            script: true,
        };
        for seen in STATES {
            assert_eq!(
                step(seen, Some(scripted), false, || panic!("not asked")),
                (Seen::Nothing, Act::Nothing),
                "a script's own limit"
            );
            assert_eq!(
                step(seen, Some(FOCUS_LIMIT), true, || panic!("not asked")),
                (Seen::Nothing, Act::Nothing),
                "first person is holding its walk"
            );
            assert_eq!(
                step(seen, None, false, || panic!("not asked")),
                (Seen::Nothing, Act::Nothing),
                "another build: nothing read"
            );
        }
        assert_eq!(
            step(Seen::Nothing, Some(FOCUS_LIMIT), false, || false),
            (Seen::Nothing, Act::Nothing),
            "never seen with a focus in use"
        );
        assert_eq!(
            step(Seen::Nothing, Some(FREE), false, || panic!("not asked")),
            (Seen::Nothing, Act::Nothing)
        );
    }
}
