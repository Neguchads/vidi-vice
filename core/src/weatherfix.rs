// Copyright (c) 2026 ACDevkit and the Kerosene contributors (MIT).
// This module validates the 1.0.2.1 weather-fix locations before any state read or patch write.
// Recovery remains opt-in, avoids game-owned weather states, and restores only Vidi-owned changes.
// Upstream reference: ACDevkit/Kerosene src/weatherfix.cpp.

use crate::mem::read_bytes;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

const FIXED_BUILD: &str = "1.0.2.1";
const PATCH_RVA: u32 = 0x03E9_5141;
const STAY_ARG_RVA: u32 = 0x03E9_50FF;
const TIMED_CALL_RVA: u32 = 0x03E9_5144;
const TIMED_CHANGE_RVA: u32 = 0x0237_0EB0;
const PATCH_OLD: [u8; 3] = [0x41, 0xB0, 0x01];
const PATCH_NEW: [u8; 3] = [0x41, 0x88, 0xD8];
static PATCH_OWNED: AtomicBool = AtomicBool::new(false);
static PATCH_BASE: AtomicU64 = AtomicU64::new(0);
static PATCH_CHECKED: AtomicBool = AtomicBool::new(false);
static DIRTY_PROTECTION: AtomicBool = AtomicBool::new(false);
static DIRTY_PROTECTION_ADDRESS: AtomicU64 = AtomicU64::new(0);
static DIRTY_PROTECTION_OLD: AtomicU32 = AtomicU32::new(0);
static ENABLED: AtomicBool = AtomicBool::new(false);
static LET_GO_ENABLED: AtomicBool = AtomicBool::new(true);
static TIMED_FIX_ENABLED: AtomicBool = AtomicBool::new(true);
static SEASON_PICK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static RUNTIME: OnceLock<Mutex<Runtime>> = OnceLock::new();
const FORCED_RVA: u32 = 0x0AB4_61CC;
const FROZEN_RVA: u32 = 0x0AB4_61D0;
const TIMED_RVA: u32 = 0x0AB4_61B0;
const STAY_AFTER_RVA: u32 = 0x0AB4_61C5;
const RELEASING_RVA: u32 = 0x0AB4_61C6;
const HOLD_RVA: u32 = 0x0AB4_61C8;
const SCRIPTED_RVA: u32 = 0x0AB4_61E8;
const OVERRIDE_RVA: u32 = 0x0AB4_6418;
const DAY_OFFSET_RVA: u32 = 0x0AB4_6140;
const TIME_OFFSET_RVA: u32 = 0x0AB4_6144;
const ACTIVE_SET_RVA: u32 = 0x0AB4_6548;
const ACTIVE_CYCLE_RVA: u32 = 0x0AB4_654C;
const ACTIVITY_RVA: u32 = 0x09E4_0E38;
const MISSION_RVA: u32 = 0x098F_84A8;
const ATMOSPHERE_MANAGER_RVA: u32 = 0x0856_E340;
const NATIVE_FREEZE: u64 = 0x247E_EB50_28B5_3208;
const NATIVE_CLEAR_OVERRIDE: u64 = 0x9001_C33C_7F5C_670E;
const NATIVE_CLEAR_PERSIST: u64 = 0xECE1_B516_27A2_01A3;
const NATIVE_NEXT_WEATHER: u64 = 0x09D5_557C_AEFD_E2C9;
const NATIVE_SET_WEATHER: u64 = 0x01F6_A4A5_A6E8_B0E5;
const NATIVE_SET_SEASON: u64 = 0xA1AF_F1EB_FAAD_1345;
const NATIVE_CLOCK_EPOCH: u64 = 0xED1B_C94D_8702_7417;
const NATIVE_SCREEN_FADED: u64 = 0x20D0_07B8_0AB8_D37F;
const NATIVE_PLAYER_SWITCH: u64 = 0xAD68_86E2_12DF_34E0;

struct Runtime {
    tracker: RecoveryTracker,
    last_tick: Instant,
    last_epoch: Option<i64>,
    epoch_changed: Instant,
    mission_was_active: bool,
    loading_was_active: bool,
    mission_ended: Option<Instant>,
    load_ended: Option<Instant>,
    ready_at: Instant,
    last_error: Option<LayoutError>,
    story_rank: Option<u8>,
    story_checked: Instant,
    next_season_attempt: Instant,
    season_attempts: VecDeque<Instant>,
    last_state: Option<WeatherState>,
    season_changes: u32,
    releases: u32,
    holds_cleared: u32,
    last_action: Option<&'static str>,
    last_action_at: Option<Instant>,
}

impl Default for Runtime {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            tracker: RecoveryTracker::default(),
            last_tick: now,
            last_epoch: None,
            epoch_changed: now,
            mission_was_active: false,
            loading_was_active: false,
            mission_ended: None,
            load_ended: None,
            ready_at: now + Duration::from_secs(5),
            last_error: None,
            story_rank: None,
            story_checked: now,
            next_season_attempt: now,
            season_attempts: VecDeque::new(),
            last_state: None,
            season_changes: 0,
            releases: 0,
            holds_cleared: 0,
            last_action: None,
            last_action_at: None,
        }
    }
}

pub(crate) fn enabled() -> bool {
    ENABLED.load(Ordering::Acquire)
}

pub(crate) fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Release);
    PATCH_CHECKED.store(false, Ordering::Release);
    let mut runtime = RUNTIME
        .get_or_init(|| Mutex::new(Runtime::default()))
        .lock()
        .unwrap();
    runtime.tracker.reset();
    runtime.ready_at = Instant::now() + Duration::from_secs(5);
    runtime.last_error = None;
}

pub(crate) fn let_go_enabled() -> bool {
    LET_GO_ENABLED.load(Ordering::Acquire)
}

pub(crate) fn toggle_let_go() -> bool {
    let next = !let_go_enabled();
    LET_GO_ENABLED.store(next, Ordering::Release);
    crate::settings::save();
    next
}

pub(crate) fn timed_fix_enabled() -> bool {
    TIMED_FIX_ENABLED.load(Ordering::Acquire)
}

pub(crate) fn toggle_timed_fix() -> bool {
    let next = !timed_fix_enabled();
    TIMED_FIX_ENABLED.store(next, Ordering::Release);
    PATCH_CHECKED.store(false, Ordering::Release);
    crate::settings::save();
    next
}

pub(crate) fn set_let_go_enabled(enabled: bool) {
    LET_GO_ENABLED.store(enabled, Ordering::Release);
}

pub(crate) fn set_timed_fix_enabled(enabled: bool) {
    TIMED_FIX_ENABLED.store(enabled, Ordering::Release);
    PATCH_CHECKED.store(false, Ordering::Release);
}

pub(crate) fn toggle() -> bool {
    set_enabled(!enabled());
    enabled()
}

const SEASON_NAMES: [&str; 9] = [
    "Follow the Story",
    "Early Winter",
    "Late Winter",
    "Early Spring",
    "Late Spring",
    "Early Summer",
    "Late Summer",
    "Early Autumn",
    "Late Autumn",
];

pub(crate) fn season_pick() -> usize {
    SEASON_PICK
        .load(Ordering::Acquire)
        .min(SEASON_NAMES.len() - 1)
}

pub(crate) fn set_season_pick(pick: usize) {
    SEASON_PICK.store(pick.min(SEASON_NAMES.len() - 1), Ordering::Release);
}

pub(crate) fn step_season_pick(forward: bool) -> String {
    let current = season_pick();
    let next = if forward {
        (current + 1) % SEASON_NAMES.len()
    } else {
        (current + SEASON_NAMES.len() - 1) % SEASON_NAMES.len()
    };
    set_season_pick(next);
    crate::settings::save();
    format!(
        "{}: {}",
        crate::lang::tr("Season"),
        crate::lang::tr(SEASON_NAMES[next])
    )
}

pub(crate) fn season_name() -> &'static str {
    SEASON_NAMES[season_pick()]
}

fn season_label(rank: Option<u8>) -> String {
    rank.filter(|rank| *rank < 8).map_or_else(
        || "-".to_string(),
        |rank| crate::lang::tr(SEASON_NAMES[rank as usize + 1]).to_string(),
    )
}

fn runtime_view() -> Option<std::sync::MutexGuard<'static, Runtime>> {
    RUNTIME
        .get_or_init(|| Mutex::new(Runtime::default()))
        .try_lock()
        .ok()
}

pub(crate) fn status_text() -> String {
    if !enabled() {
        return crate::lang::tr("Off").to_string();
    }
    let Some(runtime) = runtime_view() else {
        return crate::lang::tr("Working").to_string();
    };
    if runtime.last_error.is_some() {
        return crate::lang::tr("Not available").to_string();
    }
    let Some(state) = runtime.last_state else {
        return crate::lang::tr("Checking").to_string();
    };
    if state.busy() {
        return crate::lang::tr("Waiting: a mission or activity has the weather").to_string();
    }
    if state.scripted != -1 {
        return crate::lang::tr("Waiting: a scripted weather change").to_string();
    }
    if state.timed != -1 || state.releasing {
        return crate::lang::tr("Waiting: a timed weather change").to_string();
    }
    if crate::keep_weather::weather_owned() {
        return crate::lang::tr("Waiting: your Time & Weather settings are in force").to_string();
    }
    crate::lang::tr("Working").to_string()
}

pub(crate) fn season_now_text() -> String {
    runtime_view()
        .and_then(|runtime| {
            runtime
                .last_state
                .and_then(|state| current_season_rank(&state))
        })
        .map_or_else(|| "-".to_string(), |rank| season_label(Some(rank)))
}

pub(crate) fn story_season_text() -> String {
    runtime_view().map_or_else(
        || "-".to_string(),
        |runtime| season_label(runtime.story_rank),
    )
}

pub(crate) fn weather_lock_text() -> String {
    let Some(runtime) = runtime_view() else {
        return "-".to_string();
    };
    let Some(state) = runtime.last_state else {
        return "-".to_string();
    };
    if crate::keep_weather::weather_owned()
        && (state.forced >= 0 || state.override_type >= 0 || state.frozen)
    {
        return crate::lang::tr("Vidi weather").to_string();
    }
    if state.lock_key() == 0 {
        return if state.timed != -1 || state.releasing {
            crate::lang::tr("Changing").to_string()
        } else {
            crate::lang::tr("None: following the season").to_string()
        };
    }
    let held = runtime.tracker.held_seconds() as u32;
    if !enabled() || !let_go_enabled() || held == 0 {
        crate::lang::tr("Held by a script").to_string()
    } else {
        format!("{}: {held} s", crate::lang::tr("Held by a script for"))
    }
}

pub(crate) fn session_summary() -> String {
    runtime_view().map_or_else(
        || {
            format!(
                "{} {} | {} {} | {} {}",
                0,
                crate::lang::tr("season changes"),
                0,
                crate::lang::tr("weather releases"),
                0,
                crate::lang::tr("holds cleared")
            )
        },
        |runtime| {
            format!(
                "{} {} | {} {} | {} {}",
                runtime.season_changes,
                crate::lang::tr("season changes"),
                runtime.releases,
                crate::lang::tr("weather releases"),
                runtime.holds_cleared,
                crate::lang::tr("holds cleared")
            )
        },
    )
}

const STORY_STAGES: [(u32, u8); 5] = [
    (0x9817_5B29, 6),
    (0x47B0_3A5C, 4),
    (0x35C1_167E, 3),
    (0x63F7_F2EB, 2),
    (0x0161_2DBB, 1),
];

fn wanted_season(current: Option<u8>, story: Option<u8>, pick: usize, blocked: bool) -> Option<u8> {
    if blocked {
        return None;
    }
    let current = current?;
    let wanted = if pick > 0 {
        u8::try_from(pick - 1).ok()?
    } else {
        let story = story?;
        if story <= current {
            return None;
        }
        story
    };
    (wanted < 8 && wanted != current).then_some(wanted)
}

fn current_season_rank(state: &WeatherState) -> Option<u8> {
    (state.active_season < 4 && state.active_cycle < 2)
        .then_some((state.active_season * 2 + state.active_cycle) as u8)
}

fn condition_contains(
    base: u64,
    hash: u32,
    read: &mut impl FnMut(u64, usize) -> Option<Vec<u8>>,
) -> Result<bool, LayoutError> {
    let slots = read_u32(base, 0x09DF_7A28, read)?;
    if slots == 0 {
        return Ok(false);
    }
    if !slots.is_power_of_two() || slots > (1 << 22) {
        return Err(LayoutError::ReferenceMismatch(0x000F_CE84));
    }
    let table = read_u64(base, 0x09DF_7A30, read)?;
    if table < 0x1_0000 || table & 3 != 0 {
        return Err(LayoutError::Unreadable(0x000F_CE93));
    }
    for offset in 0..slots {
        let index = hash.wrapping_add(offset) & (slots - 1);
        let entry = read_u32_abs(table + u64::from(index) * 12, 0x000F_CE93, read)?;
        if entry == hash {
            return Ok(true);
        }
        if entry == 0 {
            return Ok(false);
        }
    }
    Ok(false)
}

fn story_season_rank(
    base: u64,
    mut read: impl FnMut(u64, usize) -> Option<Vec<u8>>,
) -> Result<u8, LayoutError> {
    for (condition, rank) in STORY_STAGES {
        if condition_contains(base, condition, &mut read)? {
            return Ok(rank);
        }
    }
    Ok(0)
}

fn season_hashes(
    base: u64,
    rank: u8,
    mut read: impl FnMut(u64, usize) -> Option<Vec<u8>>,
) -> Result<(u32, u32), LayoutError> {
    if rank >= 8 {
        return Err(LayoutError::PatchContextMismatch);
    }
    let count = read_u16_abs(base + 0x0AB4_6540, 0x0AB4_6540, &mut read)?;
    let sets = read_u64(base, 0x0AB4_6538, &mut read)?;
    if !(4..=16).contains(&count) || sets < 0x1_0000 || sets & 7 != 0 {
        return Err(LayoutError::Unreadable(0x0AB4_6538));
    }
    let season = u64::from(rank / 2);
    let record = read(sets + season * 0x18, 0x18).ok_or(LayoutError::Unreadable(0x0AB4_6538))?;
    let set_hash = u32::from_le_bytes(record[0..4].try_into().unwrap());
    let parts = u64::from_le_bytes(record[8..16].try_into().unwrap());
    let part_count = u16::from_le_bytes(record[16..18].try_into().unwrap());
    if parts < 0x1_0000 || parts & 7 != 0 || !(2..=16).contains(&part_count) {
        return Err(LayoutError::Unreadable(0x0AB4_6538));
    }
    let cycle_hash = read_u32_abs(parts + u64::from(rank % 2) * 0x28, 0x0AB4_6538, &mut read)?;
    if set_hash == 0 || cycle_hash == 0 {
        return Err(LayoutError::PatchContextMismatch);
    }
    Ok((set_hash, cycle_hash))
}

fn set_season(game: crate::locate::Game, rank: u8) -> bool {
    if !enabled()
        || [NATIVE_SET_SEASON, NATIVE_SCREEN_FADED, NATIVE_PLAYER_SWITCH]
            .iter()
            .any(|native| crate::scriptthread::handler(*native).is_none())
    {
        return false;
    }
    let Ok((set_hash, cycle_hash)) =
        season_hashes(game.base, rank, |address, len| read_bytes(address, len))
    else {
        return false;
    };
    let result = crate::scriptthread::call_cancelable(move |cancelled| {
        let Ok(state) = snapshot(&game) else {
            return false;
        };
        if cancelled.load(Ordering::Acquire)
            || !enabled()
            || state.busy()
            || state.scripted != -1
            || state.timed != -1
            || state.releasing
            || state.lock_key() != 0
            || crate::keep_weather::weather_owned()
        {
            return false;
        }
        let faded = crate::scriptthread::native(NATIVE_SCREEN_FADED, &[]).map(|r| r[0] != 0);
        let switching = crate::scriptthread::native(NATIVE_PLAYER_SWITCH, &[]).map(|r| r[0] != 0);
        if cancelled.load(Ordering::Acquire) || faded != Some(false) || switching != Some(false) {
            return false;
        }
        if cancelled.load(Ordering::Acquire) || !enabled() {
            return false;
        }
        if crate::scriptthread::native(
            NATIVE_SET_SEASON,
            &[u64::from(set_hash), u64::from(cycle_hash)],
        )
        .is_none()
        {
            return false;
        }
        !cancelled.load(Ordering::Acquire)
            && snapshot(&game).is_ok_and(|after| current_season_rank(&after) == Some(rank))
    });
    result == Some(true)
}

pub(crate) fn tick(game: &crate::locate::Game) {
    if !enabled() {
        if PATCH_OWNED.load(Ordering::Acquire) {
            let game = *game;
            let _ = crate::scriptthread::call_cancelable(move |cancelled| {
                set_timed_fix(&game, false, &cancelled)
            });
        }
        return;
    }
    let shared = RUNTIME.get_or_init(|| Mutex::new(Runtime::default()));
    let Ok(mut runtime) = shared.try_lock() else {
        return;
    };
    let now = Instant::now();
    if now.duration_since(runtime.last_tick) < Duration::from_millis(500) {
        return;
    }
    let dt = now.duration_since(runtime.last_tick).as_secs_f64();
    runtime.last_tick = now;

    let snapshot = match snapshot(game) {
        Ok(state) => {
            runtime.last_error = None;
            runtime.last_state = Some(state);
            state
        }
        Err(error) => {
            if runtime.last_error != Some(error) {
                crate::log!("weather fix: unavailable: {error:?}");
                runtime.last_error = Some(error);
            }
            runtime.tracker.reset();
            return;
        }
    };
    if [
        NATIVE_CLOCK_EPOCH,
        NATIVE_SCREEN_FADED,
        NATIVE_PLAYER_SWITCH,
    ]
    .iter()
    .any(|native| crate::scriptthread::handler(*native).is_none())
    {
        runtime.tracker.reset();
        runtime.last_error = Some(LayoutError::RuntimeUnavailable);
        return;
    }
    let native_state = crate::scriptthread::call_cancelable(|cancelled| {
        if cancelled.load(Ordering::Acquire) {
            return None;
        }
        let epoch = crate::scriptthread::native(NATIVE_CLOCK_EPOCH, &[])?
            .first()
            .copied()? as u32;
        let faded = crate::scriptthread::native(NATIVE_SCREEN_FADED, &[])?
            .first()
            .copied()?
            != 0;
        let switching = crate::scriptthread::native(NATIVE_PLAYER_SWITCH, &[])?
            .first()
            .copied()?
            != 0;
        (!cancelled.load(Ordering::Acquire)).then_some((i64::from(epoch), faded || switching))
    })
    .flatten();
    let Some((epoch, loading)) = native_state else {
        runtime.tracker.reset();
        runtime.last_error = Some(LayoutError::RuntimeUnavailable);
        return;
    };

    if runtime.last_epoch != Some(epoch) {
        runtime.last_epoch = Some(epoch);
        runtime.epoch_changed = now;
    }
    let mission = snapshot.mission || snapshot.activity || snapshot.atmosphere_presets != 0;
    if runtime.mission_was_active && !mission {
        runtime.mission_ended = Some(now);
    }
    if runtime.loading_was_active && !loading {
        runtime.load_ended = Some(now);
    }
    runtime.mission_was_active = mission;
    runtime.loading_was_active = loading;

    let busy_or_loading = snapshot.busy() || loading || now < runtime.ready_at;
    let mod_owns_weather = crate::keep_weather::weather_owned();
    let lock_key = snapshot.lock_key();
    let clock_running = now.duration_since(runtime.epoch_changed) <= Duration::from_secs(5);
    let seconds_since_mission = runtime
        .mission_ended
        .map_or(f64::INFINITY, |t| now.duration_since(t).as_secs_f64());
    let seconds_since_load = runtime
        .load_ended
        .map_or(f64::INFINITY, |t| now.duration_since(t).as_secs_f64());
    let decision = runtime.tracker.tick(RecoveryInput {
        enabled: true,
        let_go_enabled: let_go_enabled(),
        busy_or_loading,
        weather_owned_by_mod: mod_owns_weather,
        lock_key,
        scripted: snapshot.scripted != -1,
        timed_change_in_progress: snapshot.timed != -1,
        releasing: snapshot.releasing,
        clock_running,
        dt_seconds: dt,
        seconds_since_mission,
        seconds_since_load,
    });

    if now.duration_since(runtime.story_checked) >= Duration::from_secs(5) {
        runtime.story_rank =
            story_season_rank(game.base, |address, len| read_bytes(address, len)).ok();
        runtime.story_checked = now;
    }
    while runtime
        .season_attempts
        .front()
        .is_some_and(|at| now.duration_since(*at) >= Duration::from_secs(600))
    {
        runtime.season_attempts.pop_front();
    }
    let season_blocked = busy_or_loading
        || lock_key != 0
        || snapshot.scripted != -1
        || snapshot.releasing
        || mod_owns_weather;
    let season_target = if now >= runtime.next_season_attempt && runtime.season_attempts.len() < 8 {
        wanted_season(
            current_season_rank(&snapshot),
            runtime.story_rank,
            season_pick(),
            season_blocked,
        )
    } else {
        None
    };
    if season_target.is_some() {
        runtime.next_season_attempt = now + Duration::from_secs(10);
        runtime.season_attempts.push_back(now);
    } else if runtime.season_attempts.len() >= 8 {
        runtime.next_season_attempt = now + Duration::from_secs(600);
    }

    drop(runtime);
    if !enabled() {
        return;
    }
    if !PATCH_CHECKED.load(Ordering::Acquire) {
        let game_for_patch = *game;
        let should_patch = timed_fix_enabled();
        if let Some(Ok(_)) = crate::scriptthread::call_cancelable(move |cancelled| {
            set_timed_fix(&game_for_patch, should_patch, &cancelled)
        }) {
            PATCH_CHECKED.store(true, Ordering::Release);
        }
    }
    if let Some(rank) = season_target {
        if set_season(*game, rank) {
            if let Some(mut runtime) = runtime_view() {
                runtime.season_changes = runtime.season_changes.saturating_add(1);
                runtime.last_action = Some("season change");
                runtime.last_action_at = Some(Instant::now());
            }
            crate::log!(
                "weather fix: season set to {}",
                SEASON_NAMES[rank as usize + 1]
            );
        }
    }
    if !busy_or_loading && !mod_owns_weather && snapshot.should_clear_hold(epoch) {
        let game_for_hold = *game;
        let expected_hold = snapshot.hold;
        if crate::scriptthread::call_cancelable(move |cancelled| {
            if cancelled.load(Ordering::Acquire)
                || !enabled()
                || crate::keep_weather::weather_owned()
            {
                return false;
            }
            let Ok(current) = crate::weatherfix::snapshot(&game_for_hold) else {
                return false;
            };
            if current.hold != expected_hold
                || current.busy()
                || current.scripted != -1
                || current.releasing
                || !current.should_clear_hold(epoch)
            {
                return false;
            }
            let faded = crate::scriptthread::native(NATIVE_SCREEN_FADED, &[]).map(|r| r[0] != 0);
            let switching =
                crate::scriptthread::native(NATIVE_PLAYER_SWITCH, &[]).map(|r| r[0] != 0);
            if cancelled.load(Ordering::Acquire) || faded != Some(false) || switching != Some(false)
            {
                return false;
            }
            let expected = current.hold.to_le_bytes();
            let clear = 0i32.to_le_bytes();
            let address = game_for_hold.base + u64::from(HOLD_RVA);
            !cancelled.load(Ordering::Acquire)
                && enabled()
                && validate_game(&game_for_hold).is_ok()
                && write_data(address, &expected, &clear)
        }) == Some(true)
        {
            if let Some(mut runtime) = runtime_view() {
                runtime.holds_cleared = runtime.holds_cleared.saturating_add(1);
                runtime.last_action = Some("stale hold cleared");
                runtime.last_action_at = Some(Instant::now());
            }
            crate::log!("weather fix: cleared a stale schedule hold");
        }
    }
    if decision != RecoveryDecision::Wait && !mod_owns_weather {
        if release_stuck_weather(game, Some(lock_key), decision, false) {
            if let Some(mut runtime) = runtime_view() {
                runtime.releases = runtime.releases.saturating_add(1);
                runtime.last_action = Some("stuck weather released");
                runtime.last_action_at = Some(Instant::now());
            }
        }
    }
}

fn release_stuck_weather(
    game: &crate::locate::Game,
    expected_key: Option<u64>,
    decision: RecoveryDecision,
    allow_timed_change: bool,
) -> bool {
    let game = *game;
    let Ok(state) = snapshot(&game) else {
        return false;
    };
    let expected_key = expected_key.unwrap_or_else(|| state.lock_key());
    if state.busy()
        || state.scripted != -1
        || !timed_release_allowed(state.timed, allow_timed_change)
        || state.releasing
        || state.lock_key() != expected_key
        || expected_key == 0
        || crate::keep_weather::weather_owned()
    {
        return false;
    }
    if !release_natives_available(&state) {
        return false;
    }
    let result = crate::scriptthread::call_cancelable(move |cancelled| {
        let Ok(state) = snapshot(&game) else {
            return false;
        };
        if cancelled.load(Ordering::Acquire)
            || !enabled()
            || state.busy()
            || state.scripted != -1
            || !timed_release_allowed(state.timed, allow_timed_change)
            || state.releasing
            || state.lock_key() != expected_key
            || crate::keep_weather::weather_owned()
        {
            return false;
        }
        if !release_natives_available(&state) {
            return false;
        }
        let faded = crate::scriptthread::native(NATIVE_SCREEN_FADED, &[]).map(|r| r[0] != 0);
        let switching = crate::scriptthread::native(NATIVE_PLAYER_SWITCH, &[]).map(|r| r[0] != 0);
        if cancelled.load(Ordering::Acquire) || faded != Some(false) || switching != Some(false) {
            return false;
        }
        if cancelled.load(Ordering::Acquire) || !enabled() {
            return false;
        }
        if state.frozen && crate::scriptthread::native(NATIVE_FREEZE, &[0]).is_none() {
            return false;
        }
        if cancelled.load(Ordering::Acquire) || !enabled() {
            return false;
        }
        if state.override_type >= 0
            && crate::scriptthread::native(NATIVE_CLEAR_OVERRIDE, &[]).is_none()
        {
            return false;
        }
        if cancelled.load(Ordering::Acquire) || !enabled() {
            return false;
        }
        if needs_clear_stay_after(state.timed, state.stay_after) {
            let Ok(current) = snapshot(&game) else {
                return false;
            };
            if cancelled.load(Ordering::Acquire)
                || !enabled()
                || crate::keep_weather::weather_owned()
                || current.busy()
                || current.scripted != -1
                || current.releasing
                || current.lock_key() != expected_key
                || current.timed != state.timed
                || !current.stay_after
                || validate_game(&game).is_err()
            {
                return false;
            }
            if cancelled.load(Ordering::Acquire)
                || !enabled()
                || crate::keep_weather::weather_owned()
                || !write_data(game.base + u64::from(STAY_AFTER_RVA), &[1], &[0])
            {
                return false;
            }
        }
        if state.forced >= 0 && crate::scriptthread::native(NATIVE_CLEAR_PERSIST, &[]).is_none() {
            return false;
        }
        if cancelled.load(Ordering::Acquire) || !enabled() {
            return false;
        }
        if state.forced >= 0 && state.timed == -1 {
            let Some(hash) =
                crate::scriptthread::native(NATIVE_NEXT_WEATHER, &[]).map(|r| r[0] as u32)
            else {
                return false;
            };
            if cancelled.load(Ordering::Acquire) || !enabled() {
                return false;
            }
            if hash != 0
                && crate::scriptthread::native(
                    NATIVE_SET_WEATHER,
                    &[u64::from(hash), 1, 0, 0, 0f32.to_bits() as u64, 0, 0],
                )
                .is_none()
            {
                return false;
            }
        }
        !cancelled.load(Ordering::Acquire) && enabled()
    });
    let released = result == Some(true)
        && snapshot(&game)
            .is_ok_and(|after| after.forced < 0 && after.override_type < 0 && !after.frozen);
    if released {
        crate::log!("weather fix: released held weather ({decision:?})");
    }
    released
}

pub(crate) fn let_go_now(game: &crate::locate::Game) -> String {
    if !enabled() || !let_go_enabled() {
        return crate::lang::tr("Turn on Fix Game Weather and Let Go of Stuck Weather first")
            .into();
    }
    let Ok(state) = snapshot(game) else {
        return crate::lang::tr("Weather state is unavailable").into();
    };
    if state.lock_key() == 0 {
        return crate::lang::tr("No stuck weather lock to release").into();
    }
    if release_stuck_weather(game, None, RecoveryDecision::ReleaseLeftBehind, true) {
        if let Some(mut runtime) = runtime_view() {
            runtime.releases = runtime.releases.saturating_add(1);
            runtime.last_action = Some("stuck weather released manually");
            runtime.last_action_at = Some(Instant::now());
        }
        crate::lang::tr("Released stuck weather").into()
    } else {
        crate::lang::tr("Weather was not released; the game still owns it").into()
    }
}

fn release_natives_available(state: &WeatherState) -> bool {
    [
        (state.frozen, NATIVE_FREEZE),
        (state.override_type >= 0, NATIVE_CLEAR_OVERRIDE),
        (state.forced >= 0, NATIVE_CLEAR_PERSIST),
        (state.forced >= 0 && state.timed == -1, NATIVE_NEXT_WEATHER),
        (state.forced >= 0 && state.timed == -1, NATIVE_SET_WEATHER),
    ]
    .iter()
    .all(|(needed, native)| !needed || crate::scriptthread::handler(*native).is_some())
}

fn write_data(address: u64, expected: &[u8], replacement: &[u8]) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if expected.len() != replacement.len()
        || read_bytes(address, expected.len()).as_deref() != Some(expected)
    {
        return false;
    }
    let mut written = 0usize;
    let ok = unsafe {
        WriteProcessMemory(
            GetCurrentProcess(),
            address as *mut _,
            replacement.as_ptr().cast(),
            replacement.len(),
            &mut written,
        )
    };
    ok != 0
        && written == replacement.len()
        && read_bytes(address, replacement.len()).as_deref() == Some(replacement)
}

fn needs_clear_stay_after(timed: i32, stay_after: bool) -> bool {
    timed != -1 && stay_after
}

fn timed_release_allowed(timed: i32, allow_manual: bool) -> bool {
    timed == -1 || allow_manual
}

#[derive(Clone, Copy)]
struct Ref {
    instruction: u32,
    displacement_at: usize,
    instruction_len: usize,
    target: u32,
}

const REFERENCES: [Ref; 19] = [
    Ref {
        instruction: 0x0237_0F62,
        displacement_at: 2,
        instruction_len: 7,
        target: 0x0AB4_61D0,
    },
    Ref {
        instruction: 0x0237_0F9B,
        displacement_at: 2,
        instruction_len: 7,
        target: 0x0AB4_61CC,
    },
    Ref {
        instruction: 0x0237_0FA8,
        displacement_at: 2,
        instruction_len: 6,
        target: 0x0AB4_6548,
    },
    Ref {
        instruction: 0x0237_0FAE,
        displacement_at: 3,
        instruction_len: 7,
        target: 0x0AB4_6538,
    },
    Ref {
        instruction: 0x0237_0FB5,
        displacement_at: 2,
        instruction_len: 6,
        target: 0x0AB4_654C,
    },
    Ref {
        instruction: 0x0237_1055,
        displacement_at: 2,
        instruction_len: 10,
        target: 0x0AB4_61C8,
    },
    Ref {
        instruction: 0x0237_1079,
        displacement_at: 2,
        instruction_len: 6,
        target: 0x0AB4_6418,
    },
    Ref {
        instruction: 0x0237_0976,
        displacement_at: 2,
        instruction_len: 6,
        target: 0x0AB4_61E8,
    },
    Ref {
        instruction: 0x0237_0ECF,
        displacement_at: 2,
        instruction_len: 6,
        target: 0x0AB4_61B0,
    },
    Ref {
        instruction: 0x0237_0EEC,
        displacement_at: 3,
        instruction_len: 7,
        target: 0x0AB4_61C5,
    },
    Ref {
        instruction: 0x0237_0E28,
        displacement_at: 2,
        instruction_len: 7,
        target: 0x0AB4_61C6,
    },
    Ref {
        instruction: 0x0237_10A9,
        displacement_at: 2,
        instruction_len: 6,
        target: 0x0AB4_6140,
    },
    Ref {
        instruction: 0x0237_10C3,
        displacement_at: 4,
        instruction_len: 8,
        target: 0x0AB4_6144,
    },
    Ref {
        instruction: 0x0237_0891,
        displacement_at: 4,
        instruction_len: 8,
        target: 0x0AB4_6540,
    },
    Ref {
        instruction: 0x000F_CE84,
        displacement_at: 3,
        instruction_len: 7,
        target: 0x09DF_7A28,
    },
    Ref {
        instruction: 0x000F_CE93,
        displacement_at: 3,
        instruction_len: 7,
        target: 0x09DF_7A30,
    },
    Ref {
        instruction: 0x03E9_5DE0,
        displacement_at: 2,
        instruction_len: 6,
        target: 0x09E4_0E38,
    },
    Ref {
        instruction: 0x03EB_0740,
        displacement_at: 2,
        instruction_len: 6,
        target: 0x098F_84A8,
    },
    Ref {
        instruction: 0x017F_9695,
        displacement_at: 3,
        instruction_len: 7,
        target: 0x0856_E340,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayoutError {
    UnsupportedBuild,
    RuntimeUnavailable,
    Unreadable(u32),
    ReferenceMismatch(u32),
    PatchContextMismatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PatchState {
    Original,
    AlreadyPatched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PatchAction {
    Enabled,
    AlreadyEnabled,
    Disabled,
    AlreadyDisabled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WeatherState {
    pub forced: i32,
    pub frozen: bool,
    pub timed: i32,
    pub stay_after: bool,
    pub releasing: bool,
    pub hold: i32,
    pub scripted: i32,
    pub override_type: i32,
    pub day_offset: i32,
    pub time_offset: f32,
    pub active_season: u32,
    pub active_cycle: u32,
    pub activity: bool,
    pub mission: bool,
    pub atmosphere_presets: u32,
    pub patch: PatchState,
}

impl WeatherState {
    pub(crate) fn lock_key(&self) -> u64 {
        if self.forced < 0 && self.override_type < 0 && !self.frozen {
            return 0;
        }
        (u64::from(self.forced as u32) << 32)
            ^ (u64::from(self.override_type as u32) << 1)
            ^ u64::from(self.frozen)
            ^ 0x8000_0000_0000_0000
    }

    pub(crate) fn busy(&self) -> bool {
        self.mission || self.activity || self.atmosphere_presets != 0
    }

    pub(crate) fn should_clear_hold(&self, epoch: i64) -> bool {
        hold_is_stale(
            self.hold,
            epoch,
            self.day_offset,
            self.time_offset,
            self.scripted != -1,
            self.timed != -1 || self.releasing,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RecoveryInput {
    pub enabled: bool,
    pub let_go_enabled: bool,
    pub busy_or_loading: bool,
    pub weather_owned_by_mod: bool,
    pub lock_key: u64,
    pub scripted: bool,
    pub timed_change_in_progress: bool,
    pub releasing: bool,
    pub clock_running: bool,
    pub dt_seconds: f64,
    pub seconds_since_mission: f64,
    pub seconds_since_load: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RecoveryDecision {
    Wait,
    ReleaseAfterMission,
    ReleaseAfterLoad,
    ReleaseLeftBehind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct RecoveryTracker {
    held_key: Option<u64>,
    held_seconds: f64,
}

impl RecoveryTracker {
    pub(crate) fn tick(&mut self, input: RecoveryInput) -> RecoveryDecision {
        if !input.enabled
            || !input.let_go_enabled
            || input.busy_or_loading
            || input.weather_owned_by_mod
            || input.lock_key == 0
            || input.scripted
            || input.timed_change_in_progress
            || input.releasing
        {
            self.reset();
            return RecoveryDecision::Wait;
        }
        if self.held_key != Some(input.lock_key) {
            self.held_key = Some(input.lock_key);
            self.held_seconds = 0.0;
        }
        if input.clock_running {
            self.held_seconds += input.dt_seconds.clamp(0.0, 2.0);
        }

        let recent_mission = (0.0..600.0).contains(&input.seconds_since_mission);
        let recent_load = (0.0..600.0).contains(&input.seconds_since_load);
        let (threshold, decision) = if recent_mission {
            (20.0, RecoveryDecision::ReleaseAfterMission)
        } else if recent_load {
            (30.0, RecoveryDecision::ReleaseAfterLoad)
        } else {
            (180.0, RecoveryDecision::ReleaseLeftBehind)
        };
        if self.held_seconds >= threshold {
            self.reset();
            decision
        } else {
            RecoveryDecision::Wait
        }
    }

    pub(crate) fn held_seconds(&self) -> f64 {
        self.held_seconds
    }

    pub(crate) fn reset(&mut self) {
        self.held_key = None;
        self.held_seconds = 0.0;
    }
}

/// Mirrors Kerosene's 8af hold repair: only stale/far-future holds are cleared,
/// and scripted or timed weather changes retain ownership until they finish.
fn hold_is_stale(
    hold: i32,
    epoch: i64,
    day_offset: i32,
    time_offset: f32,
    scripted: bool,
    timed_or_releasing: bool,
) -> bool {
    if hold <= 0 || epoch <= 0 || scripted || timed_or_releasing || !time_offset.is_finite() {
        return false;
    }
    let shifted_now = epoch
        .saturating_add(i64::from(day_offset).saturating_mul(86_400))
        .saturating_add((time_offset * 86_400.0_f32) as i64);
    i64::from(hold) < shifted_now || i64::from(hold) > shifted_now.saturating_add(86_400)
}

/// Check the active game image without changing it. Only the exact launch build is supported.
pub(crate) fn validate(base: u64, build: &str) -> Result<PatchState, LayoutError> {
    validate_with(base, build, |address, len| read_bytes(address, len))
}

pub(crate) fn validate_game(game: &crate::locate::Game) -> Result<PatchState, LayoutError> {
    validate(game.base, game.build.name)
}

/// Read the weather state only after every code reference and patch byte has passed validation.
/// This snapshot is observational; it never changes game memory.
pub(crate) fn snapshot(game: &crate::locate::Game) -> Result<WeatherState, LayoutError> {
    let patch = validate_game(game)?;
    read_state_with(game.base, patch, |address, len| read_bytes(address, len))
}

/// Toggle only the three-byte timed-weather behavior after validating the exact image.
/// A patch observed on entry is treated as owned by another mod and is never reverted here.
pub(crate) fn set_timed_fix(
    game: &crate::locate::Game,
    enabled: bool,
    cancelled: &AtomicBool,
) -> Result<PatchAction, LayoutError> {
    if cancelled.load(Ordering::Acquire) || (enabled && !ENABLED.load(Ordering::Acquire)) {
        return Err(LayoutError::PatchContextMismatch);
    }
    let state = validate_game(game)?;
    let address = game.base + u64::from(PATCH_RVA);
    let current: [u8; 3] = read_bytes(address, PATCH_OLD.len())
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(LayoutError::Unreadable(PATCH_RVA))?;
    let owned = PATCH_OWNED.load(Ordering::Acquire);
    let (write, next_owned, action) = patch_plan(enabled, state, owned, current)?;
    if let Some((expected, replacement)) = write {
        if cancelled.load(Ordering::Acquire) || (enabled && !ENABLED.load(Ordering::Acquire)) {
            return Err(LayoutError::PatchContextMismatch);
        }
        if !write_code(address, &expected, &replacement) {
            let after: Option<[u8; 3]> =
                read_bytes(address, 3).and_then(|bytes| bytes.try_into().ok());
            if after == Some(PATCH_NEW) {
                PATCH_BASE.store(game.base, Ordering::Release);
            }
            PATCH_OWNED.store(after == Some(PATCH_NEW), Ordering::Release);
            return Err(LayoutError::PatchContextMismatch);
        }
    }
    if next_owned {
        PATCH_BASE.store(game.base, Ordering::Release);
    }
    PATCH_OWNED.store(next_owned, Ordering::Release);
    if !next_owned {
        PATCH_BASE.store(0, Ordering::Release);
    }
    Ok(action)
}

/// Restore only a patch this module applied and only while every build/layout guard still matches.
pub(crate) fn shutdown() {
    ENABLED.store(false, Ordering::Release);
    if !restore_dirty_protection() {
        return;
    }
    if !PATCH_OWNED.load(Ordering::Acquire) {
        return;
    }
    let base = PATCH_BASE.load(Ordering::Acquire);
    if base == 0
        || validate_with(base, FIXED_BUILD, |address, len| read_bytes(address, len)).is_err()
    {
        return;
    }
    let address = base + u64::from(PATCH_RVA);
    if write_code(address, &PATCH_NEW, &PATCH_OLD) {
        PATCH_OWNED.store(false, Ordering::Release);
        PATCH_BASE.store(0, Ordering::Release);
    }
}

fn patch_plan(
    enabled: bool,
    state: PatchState,
    owned: bool,
    current: [u8; 3],
) -> Result<(Option<([u8; 3], [u8; 3])>, bool, PatchAction), LayoutError> {
    if enabled {
        return match state {
            PatchState::AlreadyPatched => Ok((None, owned, PatchAction::AlreadyEnabled)),
            PatchState::Original if current == PATCH_OLD => {
                Ok((Some((PATCH_OLD, PATCH_NEW)), true, PatchAction::Enabled))
            }
            PatchState::Original => Err(LayoutError::PatchContextMismatch),
        };
    }
    if !owned {
        return Ok((None, false, PatchAction::AlreadyDisabled));
    }
    if current != PATCH_NEW {
        return Err(LayoutError::PatchContextMismatch);
    }
    Ok((Some((PATCH_NEW, PATCH_OLD)), false, PatchAction::Disabled))
}

fn write_code(address: u64, expected: &[u8; 3], replacement: &[u8; 3]) -> bool {
    if !restore_dirty_protection() {
        return false;
    }
    if read_bytes(address, expected.len()).as_deref() != Some(expected) {
        return false;
    }
    let mut old_protection = 0;
    let protected = unsafe {
        VirtualProtect(
            address as *const _,
            replacement.len(),
            PAGE_EXECUTE_READWRITE,
            &mut old_protection,
        )
    } != 0;
    if !protected {
        return false;
    }

    unsafe { std::ptr::copy_nonoverlapping(replacement.as_ptr(), address as *mut u8, 3) };
    let mut restored = restore_page_protection(address, replacement.len(), old_protection);
    if !restored {
        restored = restore_page_protection(address, replacement.len(), old_protection);
    }
    if !restored {
        DIRTY_PROTECTION_ADDRESS.store(address, Ordering::Release);
        DIRTY_PROTECTION_OLD.store(old_protection, Ordering::Release);
        DIRTY_PROTECTION.store(true, Ordering::Release);
        crate::log!("weather fix: failed to restore timed-weather page protection");
    }
    unsafe { FlushInstructionCache(GetCurrentProcess(), address as *const _, 3) };
    restored && read_bytes(address, 3).as_deref() == Some(replacement)
}

fn restore_page_protection(address: u64, len: usize, protection: u32) -> bool {
    let mut ignored = 0;
    unsafe { VirtualProtect(address as *const _, len, protection, &mut ignored) != 0 }
}

fn restore_dirty_protection() -> bool {
    if !DIRTY_PROTECTION.load(Ordering::Acquire) {
        return true;
    }
    let address = DIRTY_PROTECTION_ADDRESS.load(Ordering::Acquire);
    let protection = DIRTY_PROTECTION_OLD.load(Ordering::Acquire);
    if address != 0 && restore_page_protection(address, 3, protection) {
        DIRTY_PROTECTION.store(false, Ordering::Release);
        DIRTY_PROTECTION_ADDRESS.store(0, Ordering::Release);
        DIRTY_PROTECTION_OLD.store(0, Ordering::Release);
        return true;
    }
    false
}

fn read_state_with(
    base: u64,
    patch: PatchState,
    mut read: impl FnMut(u64, usize) -> Option<Vec<u8>>,
) -> Result<WeatherState, LayoutError> {
    Ok(WeatherState {
        forced: read_u32(base, FORCED_RVA, &mut read)? as i32,
        frozen: read_u8(base, FROZEN_RVA, &mut read)? != 0,
        timed: read_u32(base, TIMED_RVA, &mut read)? as i32,
        stay_after: read_u8(base, STAY_AFTER_RVA, &mut read)? != 0,
        releasing: read_u8(base, RELEASING_RVA, &mut read)? != 0,
        hold: read_u32(base, HOLD_RVA, &mut read)? as i32,
        scripted: read_u32(base, SCRIPTED_RVA, &mut read)? as i32,
        override_type: read_u32(base, OVERRIDE_RVA, &mut read)? as i32,
        day_offset: read_u32(base, DAY_OFFSET_RVA, &mut read)? as i32,
        time_offset: read_f32(base, TIME_OFFSET_RVA, &mut read)?,
        active_season: read_u32(base, ACTIVE_SET_RVA, &mut read)?,
        active_cycle: read_u32(base, ACTIVE_CYCLE_RVA, &mut read)?,
        activity: read_u8(base, ACTIVITY_RVA, &mut read)? != 0,
        mission: read_u8(base, MISSION_RVA, &mut read)? != 0,
        atmosphere_presets: {
            let manager = read_u64(base, ATMOSPHERE_MANAGER_RVA, &mut read)?;
            if manager == 0 {
                return Err(LayoutError::Unreadable(ATMOSPHERE_MANAGER_RVA));
            }
            read_u32_abs(manager + 4, ATMOSPHERE_MANAGER_RVA, &mut read)?
        },
        patch,
    })
}

fn read_u8(
    base: u64,
    rva: u32,
    read: &mut impl FnMut(u64, usize) -> Option<Vec<u8>>,
) -> Result<u8, LayoutError> {
    read(base + u64::from(rva), 1)
        .and_then(|bytes| bytes.first().copied())
        .ok_or(LayoutError::Unreadable(rva))
}

fn read_u16_abs(
    address: u64,
    rva: u32,
    read: &mut impl FnMut(u64, usize) -> Option<Vec<u8>>,
) -> Result<u16, LayoutError> {
    read(address, 2)
        .and_then(|bytes| bytes.get(..2)?.try_into().ok().map(u16::from_le_bytes))
        .ok_or(LayoutError::Unreadable(rva))
}

fn read_u32(
    base: u64,
    rva: u32,
    read: &mut impl FnMut(u64, usize) -> Option<Vec<u8>>,
) -> Result<u32, LayoutError> {
    read(base + u64::from(rva), 4)
        .and_then(|bytes| bytes.get(..4)?.try_into().ok().map(u32::from_le_bytes))
        .ok_or(LayoutError::Unreadable(rva))
}

fn read_u64_abs(
    address: u64,
    rva: u32,
    read: &mut impl FnMut(u64, usize) -> Option<Vec<u8>>,
) -> Result<u64, LayoutError> {
    read(address, 8)
        .and_then(|bytes| bytes.get(..8)?.try_into().ok().map(u64::from_le_bytes))
        .ok_or(LayoutError::Unreadable(rva))
}

fn read_u64(
    base: u64,
    rva: u32,
    read: &mut impl FnMut(u64, usize) -> Option<Vec<u8>>,
) -> Result<u64, LayoutError> {
    read_u64_abs(base + u64::from(rva), rva, read)
}

fn read_u32_abs(
    address: u64,
    rva: u32,
    read: &mut impl FnMut(u64, usize) -> Option<Vec<u8>>,
) -> Result<u32, LayoutError> {
    read(address, 4)
        .and_then(|bytes| bytes.get(..4)?.try_into().ok().map(u32::from_le_bytes))
        .ok_or(LayoutError::Unreadable(rva))
}

fn read_f32(
    base: u64,
    rva: u32,
    read: &mut impl FnMut(u64, usize) -> Option<Vec<u8>>,
) -> Result<f32, LayoutError> {
    read_u32(base, rva, read).map(f32::from_bits)
}

fn validate_with(
    base: u64,
    build: &str,
    mut read: impl FnMut(u64, usize) -> Option<Vec<u8>>,
) -> Result<PatchState, LayoutError> {
    if build != FIXED_BUILD {
        return Err(LayoutError::UnsupportedBuild);
    }
    for reference in REFERENCES {
        let instruction = read(
            base + u64::from(reference.instruction),
            reference.instruction_len,
        )
        .ok_or(LayoutError::Unreadable(reference.instruction))?;
        let Some(displacement) = instruction
            .get(reference.displacement_at..reference.displacement_at + 4)
            .and_then(|bytes| bytes.try_into().ok())
            .map(i32::from_le_bytes)
        else {
            return Err(LayoutError::ReferenceMismatch(reference.instruction));
        };
        let target = i64::from(reference.instruction)
            + reference.instruction_len as i64
            + i64::from(displacement);
        if target != i64::from(reference.target) {
            return Err(LayoutError::ReferenceMismatch(reference.instruction));
        }
        read(base + u64::from(reference.target), 8)
            .ok_or(LayoutError::Unreadable(reference.target))?;
    }

    let before_patch =
        read(base + u64::from(PATCH_RVA - 2), 2).ok_or(LayoutError::Unreadable(PATCH_RVA - 2))?;
    let stay_argument =
        read(base + u64::from(STAY_ARG_RVA), 3).ok_or(LayoutError::Unreadable(STAY_ARG_RVA))?;
    let patch = read(base + u64::from(PATCH_RVA), 3).ok_or(LayoutError::Unreadable(PATCH_RVA))?;
    let call =
        read(base + u64::from(TIMED_CALL_RVA), 5).ok_or(LayoutError::Unreadable(TIMED_CALL_RVA))?;
    let displacement = i32::from_le_bytes(
        call.get(1..5)
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or(LayoutError::PatchContextMismatch)?,
    );
    let call_target = i64::from(TIMED_CALL_RVA) + 5 + i64::from(displacement);
    if before_patch != [0x89, 0xC1]
        || stay_argument != [0x44, 0x89, 0xC3]
        || call.first() != Some(&0xE8)
        || call_target != i64::from(TIMED_CHANGE_RVA)
    {
        return Err(LayoutError::PatchContextMismatch);
    }
    if patch == PATCH_OLD {
        Ok(PatchState::Original)
    } else if patch == PATCH_NEW {
        Ok(PatchState::AlreadyPatched)
    } else {
        Err(LayoutError::PatchContextMismatch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const BASE: u64 = 0x1_4000_0000;

    fn layout() -> HashMap<u64, u8> {
        let mut image = HashMap::new();
        let mut put = |rva: u32, bytes: &[u8]| {
            for (offset, byte) in bytes.iter().copied().enumerate() {
                image.insert(BASE + u64::from(rva) + offset as u64, byte);
            }
        };
        for reference in REFERENCES {
            let mut instruction = vec![0x90; reference.instruction_len];
            let displacement = i32::try_from(
                i64::from(reference.target)
                    - i64::from(reference.instruction)
                    - reference.instruction_len as i64,
            )
            .unwrap()
            .to_le_bytes();
            instruction[reference.displacement_at..reference.displacement_at + 4]
                .copy_from_slice(&displacement);
            put(reference.instruction, &instruction);
            put(reference.target, &[0; 8]);
        }
        put(PATCH_RVA - 2, &[0x89, 0xC1, 0x41, 0xB0, 0x01]);
        put(STAY_ARG_RVA, &[0x44, 0x89, 0xC3]);
        let call_displacement =
            i32::try_from(i64::from(TIMED_CHANGE_RVA) - i64::from(TIMED_CALL_RVA) - 5)
                .unwrap()
                .to_le_bytes();
        put(TIMED_CALL_RVA, &[&[0xE8][..], &call_displacement].concat());
        put(FORCED_RVA, &(-1i32).to_le_bytes());
        put(FROZEN_RVA, &[0]);
        put(TIMED_RVA, &(-1i32).to_le_bytes());
        put(STAY_AFTER_RVA, &[0]);
        put(RELEASING_RVA, &[0]);
        put(HOLD_RVA, &0i32.to_le_bytes());
        put(SCRIPTED_RVA, &(-1i32).to_le_bytes());
        put(OVERRIDE_RVA, &(-1i32).to_le_bytes());
        put(DAY_OFFSET_RVA, &2i32.to_le_bytes());
        put(TIME_OFFSET_RVA, &0.25f32.to_bits().to_le_bytes());
        put(ACTIVE_SET_RVA, &2u32.to_le_bytes());
        put(ACTIVE_CYCLE_RVA, &1u32.to_le_bytes());
        put(ACTIVITY_RVA, &[0]);
        put(MISSION_RVA, &[0]);
        put(ATMOSPHERE_MANAGER_RVA, &(BASE + 0x2000).to_le_bytes());
        put(0x2004, &0u32.to_le_bytes());
        image
    }

    fn validate_fixture(image: &HashMap<u64, u8>, build: &str) -> Result<PatchState, LayoutError> {
        validate_with(BASE, build, |address, len| {
            (0..len)
                .map(|offset| image.get(&(address + offset as u64)).copied())
                .collect::<Option<Vec<_>>>()
        })
    }

    #[test]
    fn exact_launch_layout_is_accepted_without_mutation() {
        let image = layout();
        assert_eq!(
            validate_fixture(&image, FIXED_BUILD),
            Ok(PatchState::Original)
        );
        assert_eq!(image.get(&(BASE + u64::from(PATCH_RVA))), Some(&0x41));
    }

    #[test]
    fn wrong_build_missing_reference_and_unknown_patch_are_rejected() {
        let image = layout();
        assert_eq!(
            validate_fixture(&image, "1.0.2.2"),
            Err(LayoutError::UnsupportedBuild)
        );

        let mut changed_reference = image.clone();
        changed_reference.insert(BASE + u64::from(REFERENCES[0].instruction + 2), 0);
        assert_eq!(
            validate_fixture(&changed_reference, FIXED_BUILD),
            Err(LayoutError::ReferenceMismatch(REFERENCES[0].instruction))
        );

        let mut unknown_patch = image;
        unknown_patch.insert(BASE + u64::from(PATCH_RVA), 0xCC);
        assert_eq!(
            validate_fixture(&unknown_patch, FIXED_BUILD),
            Err(LayoutError::PatchContextMismatch)
        );
    }

    #[test]
    fn an_existing_matching_patch_is_recognized() {
        let mut image = layout();
        for (offset, byte) in PATCH_NEW.iter().copied().enumerate() {
            image.insert(BASE + u64::from(PATCH_RVA) + offset as u64, byte);
        }
        assert_eq!(
            validate_fixture(&image, FIXED_BUILD),
            Ok(PatchState::AlreadyPatched)
        );
    }

    #[test]
    fn snapshot_decodes_validated_weather_state_without_writing_it() {
        let image = layout();
        let before = image.clone();
        let state = read_state_with(BASE, PatchState::Original, |address, len| {
            (0..len)
                .map(|offset| image.get(&(address + offset as u64)).copied())
                .collect::<Option<Vec<_>>>()
        })
        .unwrap();
        assert_eq!(state.forced, -1);
        assert!(!state.frozen);
        assert_eq!(state.timed, -1);
        assert_eq!(state.hold, 0);
        assert_eq!(state.scripted, -1);
        assert_eq!(state.override_type, -1);
        assert_eq!(state.active_season, 2);
        assert_eq!(state.active_cycle, 1);
        assert_eq!(state.day_offset, 2);
        assert!((state.time_offset - 0.25).abs() < f32::EPSILON);
        assert!(!state.activity && !state.mission);
        assert_eq!(state.atmosphere_presets, 0);
        assert_eq!(state.lock_key(), 0);
        assert!(!state.busy());
        assert!(!state.should_clear_hold(100_000));
        let stale = WeatherState {
            hold: 99_999,
            ..state
        };
        assert!(stale.should_clear_hold(100_000));
        let scripted = WeatherState {
            scripted: 0,
            ..stale
        };
        assert!(!scripted.should_clear_hold(100_000));
        assert_eq!(image, before, "snapshot reads must not change the fixture");
    }

    #[test]
    fn atmosphere_presets_block_recovery() {
        let mut image = layout();
        for (offset, byte) in 3u32.to_le_bytes().into_iter().enumerate() {
            image.insert(BASE + 0x2004 + offset as u64, byte);
        }
        let state = read_state_with(BASE, PatchState::Original, |address, len| {
            (0..len)
                .map(|offset| image.get(&(address + offset as u64)).copied())
                .collect::<Option<Vec<_>>>()
        })
        .unwrap();
        assert_eq!(state.atmosphere_presets, 3);
        assert!(state.busy());
    }

    #[test]
    fn season_planner_follows_story_only_forward_and_honors_explicit_picks() {
        assert_eq!(wanted_season(Some(0), Some(6), 0, false), Some(6));
        assert_eq!(wanted_season(Some(6), Some(3), 0, false), None);
        assert_eq!(wanted_season(Some(4), None, 0, false), None);
        assert_eq!(wanted_season(Some(4), None, 8, false), Some(7));
        assert_eq!(wanted_season(Some(0), Some(7), 1, false), None);
        assert_eq!(wanted_season(Some(0), Some(7), 9, false), None);
        assert_eq!(wanted_season(Some(0), Some(7), 0, true), None);
        assert_eq!(wanted_season(None, Some(7), 0, false), None);
    }

    #[test]
    fn condition_table_lookup_uses_bounded_open_addressing() {
        let mut image = HashMap::new();
        let mut put = |address: u64, bytes: &[u8]| {
            for (offset, byte) in bytes.iter().copied().enumerate() {
                image.insert(address + offset as u64, byte);
            }
        };
        put(BASE + 0x09DF_7A28, &8u32.to_le_bytes());
        put(BASE + 0x09DF_7A30, &(BASE + 0x6000).to_le_bytes());
        let hash = STORY_STAGES[0].0;
        let start = u64::from(hash & 7);
        put(BASE + 0x6000 + start * 12, &0xDEAD_BEEFu32.to_le_bytes());
        put(BASE + 0x6000 + (start + 1) * 12, &hash.to_le_bytes());
        put(BASE + 0x6000, &0u32.to_le_bytes());
        let found = condition_contains(BASE, hash, &mut |address, len| {
            (0..len)
                .map(|offset| image.get(&(address + offset as u64)).copied())
                .collect::<Option<Vec<_>>>()
        });
        assert_eq!(found, Ok(true));
        assert_eq!(
            condition_contains(BASE, 0x1234_5678, &mut |address, len| {
                (0..len)
                    .map(|offset| image.get(&(address + offset as u64)).copied())
                    .collect::<Option<Vec<_>>>()
            }),
            Ok(false)
        );
    }

    #[test]
    fn timed_patch_is_reversible_only_when_this_module_owns_it() {
        assert_eq!(
            patch_plan(true, PatchState::Original, false, PATCH_OLD),
            Ok((Some((PATCH_OLD, PATCH_NEW)), true, PatchAction::Enabled))
        );
        assert_eq!(
            patch_plan(false, PatchState::AlreadyPatched, true, PATCH_NEW),
            Ok((Some((PATCH_NEW, PATCH_OLD)), false, PatchAction::Disabled))
        );
        assert_eq!(
            patch_plan(true, PatchState::AlreadyPatched, false, PATCH_NEW),
            Ok((None, false, PatchAction::AlreadyEnabled))
        );
        assert_eq!(
            patch_plan(false, PatchState::AlreadyPatched, false, PATCH_NEW),
            Ok((None, false, PatchAction::AlreadyDisabled))
        );
        assert_eq!(
            patch_plan(false, PatchState::AlreadyPatched, true, [0xCC; 3]),
            Err(LayoutError::PatchContextMismatch)
        );
        assert_eq!(
            patch_plan(true, PatchState::Original, false, [0xCC; 3]),
            Err(LayoutError::PatchContextMismatch)
        );
    }

    fn recovery_input() -> RecoveryInput {
        RecoveryInput {
            enabled: true,
            let_go_enabled: true,
            busy_or_loading: false,
            weather_owned_by_mod: false,
            lock_key: 1,
            scripted: false,
            timed_change_in_progress: false,
            releasing: false,
            clock_running: true,
            dt_seconds: 1.0,
            seconds_since_mission: f64::INFINITY,
            seconds_since_load: f64::INFINITY,
        }
    }

    #[test]
    fn stuck_weather_recovery_uses_upstream_delays_and_resets_safely() {
        let mut tracker = RecoveryTracker::default();
        let mut input = recovery_input();
        input.seconds_since_mission = 19.0;
        for _ in 0..19 {
            assert_eq!(tracker.tick(input), RecoveryDecision::Wait);
        }
        assert_eq!(tracker.tick(input), RecoveryDecision::ReleaseAfterMission);

        tracker.reset();
        input.seconds_since_mission = f64::INFINITY;
        input.seconds_since_load = 29.0;
        for _ in 0..29 {
            assert_eq!(tracker.tick(input), RecoveryDecision::Wait);
        }
        assert_eq!(tracker.tick(input), RecoveryDecision::ReleaseAfterLoad);

        tracker.reset();
        input.seconds_since_load = f64::INFINITY;
        input.dt_seconds = 2.0;
        input.lock_key = 5;
        for _ in 0..89 {
            assert_eq!(tracker.tick(input), RecoveryDecision::Wait);
        }
        assert_eq!(tracker.tick(input), RecoveryDecision::ReleaseLeftBehind);

        tracker.reset();
        input.dt_seconds = 1.0;
        input.lock_key = 5;
        assert_eq!(tracker.tick(input), RecoveryDecision::Wait);
        input.lock_key = 6;
        assert_eq!(tracker.held_seconds(), 1.0);
        assert_eq!(tracker.tick(input), RecoveryDecision::Wait);
        assert_eq!(tracker.held_seconds(), 1.0);
        input.scripted = true;
        assert_eq!(tracker.tick(input), RecoveryDecision::Wait);
        assert_eq!(tracker.held_seconds(), 0.0);

        input.scripted = false;
        input.busy_or_loading = true;
        assert_eq!(tracker.tick(input), RecoveryDecision::Wait);
        assert_eq!(tracker.held_seconds(), 0.0);
        input.busy_or_loading = false;
        input.weather_owned_by_mod = true;
        assert_eq!(tracker.tick(input), RecoveryDecision::Wait);
        assert_eq!(tracker.held_seconds(), 0.0);
    }

    #[test]
    fn paused_clock_does_not_advance_weather_recovery() {
        let mut tracker = RecoveryTracker::default();
        let mut input = recovery_input();
        input.clock_running = false;
        for _ in 0..180 {
            assert_eq!(tracker.tick(input), RecoveryDecision::Wait);
        }
        assert_eq!(tracker.held_seconds(), 0.0);
        input.clock_running = true;
        for _ in 0..179 {
            assert_eq!(tracker.tick(input), RecoveryDecision::Wait);
        }
        assert_eq!(tracker.tick(input), RecoveryDecision::ReleaseLeftBehind);
    }

    #[test]
    fn timed_weather_auto_recovery_waits_but_manual_release_can_clear_stay_after() {
        assert!(!timed_release_allowed(3, false));
        assert!(timed_release_allowed(3, true));
        assert!(timed_release_allowed(-1, false));
        assert!(needs_clear_stay_after(2, true));
        assert!(!needs_clear_stay_after(-1, true));
        assert!(!needs_clear_stay_after(2, false));

        let mut tracker = RecoveryTracker::default();
        let mut input = recovery_input();
        input.timed_change_in_progress = true;
        for _ in 0..180 {
            assert_eq!(tracker.tick(input), RecoveryDecision::Wait);
        }
        input.timed_change_in_progress = false;
        for _ in 0..179 {
            assert_eq!(tracker.tick(input), RecoveryDecision::Wait);
        }
        assert_eq!(tracker.tick(input), RecoveryDecision::ReleaseLeftBehind);
        input.releasing = true;
        assert_eq!(tracker.tick(input), RecoveryDecision::Wait);
    }

    #[test]
    fn weather_hold_repair_respects_offsets_and_script_ownership() {
        assert!(hold_is_stale(99_999, 100_000, 0, 0.0, false, false));
        assert!(hold_is_stale(186_401, 100_000, 0, 0.0, false, false));
        assert!(!hold_is_stale(100_001, 100_000, 0, 0.0, false, false));
        assert!(hold_is_stale(100_001, 100_000, 1, 0.0, false, false));
        assert!(!hold_is_stale(99_999, 100_000, 0, 0.0, true, false));
        assert!(!hold_is_stale(99_999, 100_000, 0, 0.0, false, true));
        assert!(!hold_is_stale(99_999, 0, 0, 0.0, false, false));
        assert!(!hold_is_stale(99_999, 100_000, 0, f32::NAN, false, false));
    }

    #[test]
    fn weather_state_ownership_key_changes_and_busy_flags_are_explicit() {
        let state = WeatherState {
            forced: 17,
            override_type: -1,
            frozen: false,
            mission: false,
            activity: true,
            ..WeatherState {
                forced: -1,
                frozen: false,
                timed: -1,
                stay_after: false,
                releasing: false,
                hold: 0,
                scripted: -1,
                override_type: -1,
                day_offset: 0,
                time_offset: 0.0,
                active_season: 0,
                active_cycle: 0,
                activity: false,
                mission: false,
                atmosphere_presets: 0,
                patch: PatchState::Original,
            }
        };
        assert_ne!(state.lock_key(), 0);
        assert!(state.busy());
        let changed = WeatherState {
            override_type: 22,
            ..state
        };
        assert_ne!(state.lock_key(), changed.lock_key());
        assert!(
            WeatherState {
                mission: true,
                activity: false,
                ..state
            }
            .busy()
        );
        assert!(
            !WeatherState {
                mission: false,
                activity: false,
                ..state
            }
            .busy()
        );
    }
}
