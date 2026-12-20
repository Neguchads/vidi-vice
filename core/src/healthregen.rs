// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::scriptthread::native;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

const PLAYER_PED_ID: u64 = 0x6F4C_85AC_DBF1_4561;
const GET_GAME_TIMER: u64 = 0x582C_0998_B098_1713;
const GET_ENTITY_HEALTH: u64 = 0x158C_3F08_7DC9_7878;
const GET_ENTITY_MAX_HEALTH: u64 = 0x17CD_B10C_B8FF_5BE9;
const SET_ENTITY_HEALTH: u64 = 0x7420_54EA_53D8_9812;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const IS_PED_DEAD_OR_DYING: u64 = 0x7736_AFC7_CCE8_2124;
const POLL_MS: u32 = 500;
const REGEN_DELAY_MS: u32 = 1_500;
const HEAL_PARTS: i32 = 25;

#[derive(Clone, Copy, Debug)]
struct Tracker {
    ped: [u64; 2],
    health: i32,
    next_poll: u32,
    heal_after: u32,
}

static TRACKER: Mutex<Option<Tracker>> = Mutex::new(None);
static NATIVE_WARNING: AtomicBool = AtomicBool::new(false);

fn elapsed(now: u32, then: u32) -> u32 {
    now.wrapping_sub(then)
}

fn deadline_reached(now: u32, deadline: u32) -> bool {
    elapsed(now, deadline) < 0x8000_0000
}

fn heal_step(health: i32, maximum: i32) -> Option<i32> {
    if health <= 0 || maximum <= 0 || health >= maximum {
        return None;
    }
    Some((health + (maximum / HEAL_PARTS).max(1)).min(maximum))
}

fn bool_native(id: u64, args: &[u64]) -> Option<bool> {
    native(id, args).map(|result| result[0] & 0xff != 0)
}

pub fn frame() {
    if !crate::toggles::is_on(crate::toggles::REGEN) {
        *TRACKER.lock().unwrap() = None;
        return;
    }

    let Some(ped_result) = native(PLAYER_PED_ID, &[]) else {
        return;
    };
    let ped = [ped_result[0], ped_result[1]];
    if ped[0] == 0
        || bool_native(DOES_ENTITY_EXIST, &ped) != Some(true)
        || bool_native(IS_PED_DEAD_OR_DYING, &[ped[0], ped[1], 1]) == Some(true)
    {
        *TRACKER.lock().unwrap() = None;
        return;
    }

    let Some(now) = native(GET_GAME_TIMER, &[]).map(|result| result[0] as u32) else {
        return;
    };
    let mut tracker = TRACKER.lock().unwrap();
    if tracker.as_ref().is_none_or(|state| state.ped != ped) {
        let Some(health) = native(GET_ENTITY_HEALTH, &ped).map(|result| result[0] as i32) else {
            *tracker = None;
            return;
        };
        *tracker = Some(Tracker {
            ped,
            health,
            next_poll: now,
            heal_after: now,
        });
    }
    let Some(state) = tracker.as_mut() else {
        return;
    };
    if elapsed(now, state.next_poll) < POLL_MS {
        return;
    }
    state.next_poll = now;

    let Some(health) = native(GET_ENTITY_HEALTH, &ped).map(|result| result[0] as i32) else {
        return;
    };
    let Some(maximum) = native(GET_ENTITY_MAX_HEALTH, &ped).map(|result| result[0] as i32) else {
        return;
    };
    if health < state.health {
        state.heal_after = now.wrapping_add(REGEN_DELAY_MS);
    }
    state.health = health;

    if health <= 0
        || maximum <= 0
        || health >= maximum
        || !deadline_reached(now, state.heal_after)
        || bool_native(IS_PED_DEAD_OR_DYING, &[ped[0], ped[1], 1]) != Some(false)
    {
        return;
    }
    let Some(next) = heal_step(health, maximum) else {
        return;
    };
    if native(
        SET_ENTITY_HEALTH,
        &[ped[0], ped[1], next as u64, 0, 0, 1, 1],
    )
    .is_none()
    {
        if !NATIVE_WARNING.swap(true, Ordering::Relaxed) {
            crate::warn!("health regen: health setter native is unavailable");
        }
        return;
    }
    state.health = next;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heals_four_percent_in_bounded_half_second_steps() {
        assert_eq!(heal_step(1, 100), Some(5));
        assert_eq!(heal_step(50, 200), Some(58));
        assert_eq!(heal_step(196, 200), Some(200));
        assert_eq!(heal_step(200, 200), None);
        assert_eq!(heal_step(0, 200), None);
        assert_eq!(heal_step(10, 0), None);
    }

    #[test]
    fn game_timer_wrap_is_handled_for_delays() {
        assert_eq!(elapsed(250, u32::MAX - 249), POLL_MS);
        assert_eq!(elapsed(100, 100), 0);
        assert!(!deadline_reached(1_499, 1_500));
        assert!(deadline_reached(1_500, 1_500));
        assert!(deadline_reached(250, 100));
        assert!(!deadline_reached(u32::MAX - 10, 5));
    }
}
