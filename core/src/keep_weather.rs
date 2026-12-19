// Keep a Vidi-selected weather in place if a mission or another script changes it.
// The regular picker already freezes its selected weather, so disabling Keep must
// preserve that existing ownership until the picker returns control to the game.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

const GET_PREV_WEATHER_TYPE_HASH_NAME: u64 = 0x4358_CD16_B414_BD51;
const GET_NEXT_WEATHER_TYPE_HASH_NAME: u64 = 0x09D5_557C_AEFD_E2C9;
const SET_WEATHER_TYPE: u64 = 0x01F6_A4A5_A6E8_B0E5;
const SET_WEATHER_TYPE_FROZEN: u64 = 0x247E_EB50_28B5_3208;
const CLEAR_WEATHER_TYPE_PERSIST: u64 = 0xECE1_B516_27A2_01A3;
const CLEAR_OVERRIDE_WEATHER: u64 = 0x9001_C33C_7F5C_670E;
const CHECK_INTERVAL: Duration = Duration::from_millis(500);

static ENABLED: AtomicBool = AtomicBool::new(false);
static SEEN_HASH: AtomicU32 = AtomicU32::new(0);
static LAST_REQUESTED_HASH: AtomicU32 = AtomicU32::new(0);
static PINNED_HASH: AtomicU32 = AtomicU32::new(0);
static LAST_CHECK: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CheckAction {
    Skip,
    Remember(u32),
    Reapply,
}

fn check_action(
    enabled: bool,
    requested_hash: Option<u32>,
    seen_hash: u32,
    previous_hash: u32,
    next_hash: u32,
) -> CheckAction {
    let Some(requested_hash) = requested_hash.filter(|hash| *hash != 0) else {
        return CheckAction::Skip;
    };
    if !enabled {
        return CheckAction::Skip;
    }
    if seen_hash == 0 && previous_hash == next_hash && next_hash != 0 {
        return CheckAction::Remember(next_hash);
    }
    let wanted = if seen_hash != 0 {
        seen_hash
    } else {
        requested_hash
    };
    if previous_hash == wanted && next_hash == wanted {
        CheckAction::Skip
    } else {
        CheckAction::Reapply
    }
}

fn requested_hash() -> Option<u32> {
    let index = crate::toggles::WEATHER.load(Ordering::Acquire) as usize;
    let selected = index
        .checked_sub(1)
        .and_then(|i| crate::toggles::WEATHER_TYPES.get(i))
        .map(|weather| crate::garage::joaat(weather.id));
    choose_requested_hash(selected, PINNED_HASH.load(Ordering::Acquire))
}

fn choose_requested_hash(selected_hash: Option<u32>, pinned_hash: u32) -> Option<u32> {
    selected_hash
        .filter(|hash| *hash != 0)
        .or_else(|| (pinned_hash != 0).then_some(pinned_hash))
}

fn pin_candidate(previous_hash: u32, next_hash: u32) -> Option<u32> {
    if next_hash != 0 {
        Some(next_hash)
    } else if previous_hash != 0 {
        Some(previous_hash)
    } else {
        None
    }
}

pub(crate) fn enabled() -> bool {
    ENABLED.load(Ordering::Acquire)
}

pub(crate) fn weather_owned() -> bool {
    owns_weather(enabled(), crate::toggles::WEATHER.load(Ordering::Acquire))
}

fn owns_weather(keep_enabled: bool, selected_weather: u32) -> bool {
    keep_enabled || selected_weather != 0
}

fn should_freeze(keep_enabled: bool, selected_weather: u32) -> bool {
    keep_enabled || selected_weather != 0
}

pub(crate) fn set_enabled(on: bool) {
    let changed = ENABLED.swap(on, Ordering::AcqRel) != on;
    if !changed {
        return;
    }
    SEEN_HASH.store(0, Ordering::Release);
    LAST_REQUESTED_HASH.store(0, Ordering::Release);
    PINNED_HASH.store(0, Ordering::Release);
    *LAST_CHECK.lock().unwrap() = None;
    let selected_weather = crate::toggles::WEATHER.load(Ordering::Acquire);
    let freeze = should_freeze(on, selected_weather);
    let _ = crate::scriptthread::call(move || {
        if on && selected_weather == 0 {
            let previous = crate::scriptthread::native(GET_PREV_WEATHER_TYPE_HASH_NAME, &[])
                .map_or(0, |r| r[0] as u32);
            let next = crate::scriptthread::native(GET_NEXT_WEATHER_TYPE_HASH_NAME, &[])
                .map_or(0, |r| r[0] as u32);
            if let Some(hash) = pin_candidate(previous, next) {
                PINNED_HASH.store(hash, Ordering::Release);
                crate::scriptthread::native(SET_WEATHER_TYPE, &[u64::from(hash), 1, 1, 0, 0, 0, 0]);
            }
        }
        crate::scriptthread::native(SET_WEATHER_TYPE_FROZEN, &[u64::from(freeze)]);
        if !on && selected_weather == 0 {
            crate::scriptthread::native(CLEAR_WEATHER_TYPE_PERSIST, &[]);
            crate::scriptthread::native(CLEAR_OVERRIDE_WEATHER, &[]);
        }
    });
}

pub(crate) fn toggle() -> bool {
    set_enabled(!enabled());
    enabled()
}

/// Called when the picker selects Game. It releases Keep before the picker clears
/// persistent weather and returns control to the game's own cycle.
pub(crate) fn release_for_game_selection() {
    if enabled() {
        set_enabled(false);
    }
}

pub(crate) fn tick() {
    if !enabled() {
        return;
    }
    {
        let mut last = LAST_CHECK.lock().unwrap();
        if last.is_some_and(|at| at.elapsed() < CHECK_INTERVAL) {
            return;
        }
        *last = Some(Instant::now());
    }
    let Some(requested_hash) = requested_hash() else {
        if crate::toggles::WEATHER.load(Ordering::Acquire) != 0 {
            return;
        }
        let _ = crate::scriptthread::call(|| {
            let previous = crate::scriptthread::native(GET_PREV_WEATHER_TYPE_HASH_NAME, &[])
                .map_or(0, |r| r[0] as u32);
            let next = crate::scriptthread::native(GET_NEXT_WEATHER_TYPE_HASH_NAME, &[])
                .map_or(0, |r| r[0] as u32);
            if let Some(hash) = pin_candidate(previous, next) {
                PINNED_HASH.store(hash, Ordering::Release);
                crate::scriptthread::native(SET_WEATHER_TYPE, &[u64::from(hash), 1, 1, 0, 0, 0, 0]);
                crate::scriptthread::native(SET_WEATHER_TYPE_FROZEN, &[1]);
            }
        });
        return;
    };
    let previous_request = LAST_REQUESTED_HASH.swap(requested_hash, Ordering::AcqRel);
    if previous_request != requested_hash {
        SEEN_HASH.store(0, Ordering::Release);
    }
    let Some((previous_hash, next_hash)) = crate::scriptthread::call(|| {
        let previous = crate::scriptthread::native(GET_PREV_WEATHER_TYPE_HASH_NAME, &[])?[0] as u32;
        let next = crate::scriptthread::native(GET_NEXT_WEATHER_TYPE_HASH_NAME, &[])?[0] as u32;
        Some((previous, next))
    })
    .flatten() else {
        return;
    };
    match check_action(
        enabled(),
        Some(requested_hash),
        SEEN_HASH.load(Ordering::Acquire),
        previous_hash,
        next_hash,
    ) {
        CheckAction::Skip => {}
        CheckAction::Remember(hash) => SEEN_HASH.store(hash, Ordering::Release),
        CheckAction::Reapply => {
            let _ = crate::scriptthread::call(move || {
                crate::scriptthread::native(
                    SET_WEATHER_TYPE,
                    &[u64::from(requested_hash), 1, 1, 0, 0, 0, 0],
                );
                crate::scriptthread::native(SET_WEATHER_TYPE_FROZEN, &[1]);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CheckAction, check_action, choose_requested_hash, owns_weather, pin_candidate,
        should_freeze,
    };

    #[test]
    fn keep_off_game_and_matching_weather_do_not_reapply() {
        assert_eq!(check_action(false, Some(7), 0, 8, 9), CheckAction::Skip);
        assert_eq!(check_action(true, None, 0, 8, 9), CheckAction::Skip);
        assert_eq!(
            check_action(true, Some(7), 0, 7, 7),
            CheckAction::Remember(7)
        );
        assert_eq!(check_action(true, Some(7), 7, 7, 7), CheckAction::Skip);
    }

    #[test]
    fn stable_observed_weather_becomes_the_effective_hash() {
        assert_eq!(
            check_action(true, Some(7), 0, 9, 9),
            CheckAction::Remember(9)
        );
        assert_eq!(check_action(true, Some(7), 9, 9, 9), CheckAction::Skip);
        assert_eq!(check_action(true, Some(7), 9, 8, 8), CheckAction::Reapply);
    }

    #[test]
    fn transitions_reapply_requested_weather_until_stable() {
        assert_eq!(check_action(true, Some(7), 0, 4, 7), CheckAction::Reapply);
        assert_eq!(check_action(true, Some(7), 0, 7, 4), CheckAction::Reapply);
    }

    #[test]
    fn game_mode_pins_next_then_previous_current_weather() {
        assert_eq!(pin_candidate(4, 8), Some(8));
        assert_eq!(pin_candidate(4, 0), Some(4));
        assert_eq!(pin_candidate(0, 0), None);
        assert_eq!(choose_requested_hash(None, 8), Some(8));
        assert_eq!(choose_requested_hash(None, 0), None);
        assert_eq!(choose_requested_hash(Some(7), 8), Some(7));
    }

    #[test]
    fn game_selection_releases_keep_ownership() {
        assert!(!owns_weather(false, 0));
        assert!(owns_weather(true, 0));
        assert!(owns_weather(false, 1));
    }

    #[test]
    fn disabling_keep_preserves_the_picker_freeze_until_game_is_selected() {
        assert!(should_freeze(false, 1));
        assert!(should_freeze(true, 0));
        assert!(!should_freeze(false, 0));
    }
}
