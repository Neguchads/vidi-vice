// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! The player, police, vehicle, teleport and world rows brought over from the
//! other menus (Kerosene, chiev-vi). One module keeps the menu small: the
//! labels, sliders, help lines, actions and the per-tick work all live here.
//!
//! Hashes and parameters were read from the game's own native table for this
//! build (1.0.2.1). Anything that the game resets every frame (ghost, gravity,
//! move rate, the no-key bits, a locked wanted level) is re-applied from
//! `tick`, so the row and the game always agree.

use crate::lang::tr;
use crate::locate::Game;
use crate::scriptthread::{handle_of, native, PLAYER_PED_ID};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const TASK_HANDS_UP: u64 = 0x8658_06EF_0D15_4CE6;
const TASK_COWER: u64 = 0x716F_71EA_C14E_0161;
const CLEAR_PED_TASKS: u64 = 0xE950_0D32_1E10_C3ED;
const SET_ENTITY_HEALTH: u64 = 0x7420_54EA_53D8_9812;
const GET_ENTITY_MAX_HEALTH: u64 = 0x17CD_B10C_B8FF_5BE9;
const CLEAR_PED_BLOOD_DAMAGE: u64 = 0x5A5B_A7E8_701D_D98A;
const STOP_FIRE_IN_RANGE: u64 = 0x42BD_E8F7_24C7_0DB8;
const SET_ENTITY_VISIBLE: u64 = 0x37B2_7ED0_E86B_4B03;
const SET_ENTITY_ALPHA: u64 = 0xE261_8458_F208_96D4;
const SET_PED_GRAVITY: u64 = 0x4952_69F5_600B_B849;
const SET_PED_MOVE_RATE_OVERRIDE: u64 = 0x5AF5_C62E_F7A4_07F0;
const SET_PED_ACCURACY: u64 = 0xE2B6_2149_8510_47A3;
const SET_ARMOUR_PROFILE: u64 = 0x3A50_3835_85BB_93AA;
const ARMOUR_ZONE_MAX: u64 = 0x9B2B_5774_6024_69A3;
const SET_ARMOUR_ZONE_HEALTH: u64 = 0xC335_7AF4_A6E5_DEC9;
const GET_PLAYER_INDEX: u64 = 0x26A8_372B_B81C_7A4F;
const SET_MAX_WANTED_LEVEL: u64 = 0x11DC_91E6_D75B_42D3;
const DISABLE_WANTED: u64 = 0xC6E0_04E4_798B_2EC7;
const POLICE_IGNORE_PLAYER: u64 = 0x3CDC_5451_252F_7504;
const SET_VEHICLE_DOORS_LOCKED: u64 = 0xF8A2_AA26_6908_7595;
const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
const NO_KEY_A: u64 = 0xE0EF_4FFB_6A7C_23C7;
const NO_KEY_B: u64 = 0xEF71_85CF_3B34_C7C6;
const APPLY_FORCE_CENTRE: u64 = 0xACCB_24C8_CE25_8313;
const SET_TIME_SCALE: u64 = 0xAF7A_B7A9_697D_509F;
const SET_RAIN: u64 = 0xD97C_F029_E6C2_03FA;
const SET_WIND_SPEED: u64 = 0x23FB_5660_2FF3_D27D;
const SET_WIND_DIRECTION: u64 = 0xA0A8_2DD5_D52B_BF6E;
const FOW_REVEAL: u64 = 0xA991_3491_8CCB_7BFD;
const FOW_SHOULD_UPDATE: u64 = 0x0815_AC2C_9CD5_5EF4;
/// The one fog map the game keeps; a name it doesn't know does nothing.
const FOG_MAP: u64 = 0x3654_8962;

pub const MOVE_RATES: [f32; 7] = [0.2, 0.5, 1.0, 1.5, 2.0, 3.0, 5.0];
pub const SPEEDS: [f32; 7] = [1.0, 2.0, 1.5, 0.75, 0.5, 0.25, 0.1];
pub const RAINS: [f32; 5] = [0.0, 0.15, 0.35, 0.6, 1.0];
pub const WIND_SPEEDS: [f32; 5] = [0.0, 1.0, 2.5, 5.0, 10.0];
const WIND_STEP: u32 = 15;

/// The free menu rows this module paints and acts on: 241 to 270.
pub const FIRST: usize = 241;
pub const LAST: usize = 270;
/// Row 240 is the menu's own input device switch, in `input`.
pub const INPUT_ROW: usize = 240;
pub const STATUS_SECTION: usize = 38;
pub const COORDS_SECTION: usize = 39;

pub static GHOST: AtomicBool = AtomicBool::new(false);
pub static NO_GRAVITY: AtomicBool = AtomicBool::new(false);
pub static NO_KEY: AtomicBool = AtomicBool::new(false);
pub static SIX_STARS: AtomicBool = AtomicBool::new(false);
pub static WANTED_OFF: AtomicBool = AtomicBool::new(false);
static GHOST_ON: AtomicBool = AtomicBool::new(false);
static HEALTH: AtomicU32 = AtomicU32::new(100);
static ARMOUR: AtomicU32 = AtomicU32::new(0);
static MOVE: AtomicUsize = AtomicUsize::new(2);
static ACCURACY: AtomicU32 = AtomicU32::new(50);
static GAME_SPEED: AtomicUsize = AtomicUsize::new(0);
static RAIN: AtomicUsize = AtomicUsize::new(0);
static WIND: AtomicUsize = AtomicUsize::new(0);
static WIND_DIR: AtomicU32 = AtomicU32::new(0);
static REVEAL: AtomicUsize = AtomicUsize::new(usize::MAX);
static TICKS: AtomicUsize = AtomicUsize::new(0);
static UNDO: Mutex<Option<[f32; 3]>> = Mutex::new(None);
static COORD: Mutex<Option<[f32; 3]>> = Mutex::new(None);
static ARMED: Mutex<Option<(u8, Instant)>> = Mutex::new(None);

pub const TITLES: [&str; 30] = [
    "Hands up",
    "Cower",
    "Skydive",
    "Stop emote",
    "Suicide",
    "Ghost mode",
    "No gravity",
    "",
    "",
    "Clean blood",
    "Extinguish fire",
    "Health",
    "Armor",
    "Move rate",
    "Accuracy",
    "Six stars, locked",
    "Disable wanted level",
    "Hop",
    "Big jump",
    "No key needed",
    "Undo last teleport",
    "X",
    "Y",
    "Z",
    "Go to coordinates",
    "Reveal map",
    "Game speed",
    "Rain",
    "Wind speed",
    "Wind direction",
];

pub const HELP: [&str; 30] = [
    "Your character puts their hands up (holds until Stop emote)",
    "Your character cowers on the ground (holds until Stop emote)",
    "Your character goes into the skydiving fall",
    "Stops the emote or scenario your character is playing",
    "Press twice: your character dies (a god mode keeps them alive)",
    "Invisible to everything, with no shadow: stays on until turned off",
    "Your character floats instead of falling: stays on until turned off",
    "",
    "",
    "Washes the blood off your character",
    "Puts out every fire within 30 m of you",
    "Left / Right: how much health to set, 0 to 100 %",
    "Left / Right: how much armour to set, 0 to 100 %",
    "Left / Right: how fast your character moves, 0.2x to 5x",
    "Left / Right: your character's accuracy, 0 to 100",
    "Six wanted stars, kept there while this is on",
    "While on, the police cannot raise your wanted level",
    "Kicks your car (or you) a little way off the ground",
    "Kicks your car (or you) about four metres off the ground",
    "While on, the car you get into starts without the key cloner",
    "Goes back to where you were before the last teleport",
    "Left / Right: the X to go to, in 10 m steps",
    "Left / Right: the Y to go to, in 10 m steps",
    "Left / Right: the Z to go to, in 10 m steps",
    "Teleports you and your car to the X, Y and Z above",
    "Press twice: clears the fog from the whole map; the game can only put it back all at once",
    "Left / Right: the game's speed (slow motion overrides it while on)",
    "Left / Right: how hard it rains",
    "Left / Right: how strong the wind blows",
    "Left / Right: which way the wind blows, in degrees",
];

fn state(f: &AtomicBool) -> &'static str {
    if f.load(Ordering::Relaxed) { "on" } else { "off" }
}

fn f32bits(v: f32) -> u64 {
    u64::from(v.to_bits())
}

fn step_index(v: usize, n: usize, fwd: bool) -> usize {
    if fwd { (v + 1) % n } else { (v + n - 1) % n }
}

pub fn label(i: usize) -> String {
    if !(FIRST..=LAST).contains(&i) {
        return String::new();
    }
    let t = tr(TITLES[i - FIRST]);
    match i {
        246 => format!("{t}: {}", state(&GHOST)),
        247 => format!("{t}: {}", state(&NO_GRAVITY)),
        252 => format!("{t}: {}%", HEALTH.load(Ordering::Relaxed)),
        253 => format!("{t}: {}%", ARMOUR.load(Ordering::Relaxed)),
        254 => format!("{t}: {:.2}x", MOVE_RATES[MOVE.load(Ordering::Relaxed) % MOVE_RATES.len()]),
        255 => format!("{t}: {}", ACCURACY.load(Ordering::Relaxed)),
        256 => format!("{t}: {}", state(&SIX_STARS)),
        257 => format!("{t}: {}", state(&WANTED_OFF)),
        260 => format!("{t}: {}", state(&NO_KEY)),
        262..=264 => match *COORD.lock().unwrap() {
            Some(c) => format!("{t}: {:.0}", c[i - 262]),
            None => t.to_string(),
        },
        266 => {
            let at = REVEAL.load(Ordering::Relaxed);
            if at == usize::MAX {
                t.to_string()
            } else if at >= CELLS {
                format!("{t}: {}", tr("done"))
            } else {
                format!("{t}: {}%", at * 100 / CELLS)
            }
        }
        267 => format!("{t}: {:.2}x", SPEEDS[GAME_SPEED.load(Ordering::Relaxed) % SPEEDS.len()]),
        268 => format!("{t}: {:.2}", RAINS[RAIN.load(Ordering::Relaxed) % RAINS.len()]),
        269 => format!("{t}: {:.1}", WIND_SPEEDS[WIND.load(Ordering::Relaxed) % WIND_SPEEDS.len()]),
        270 => format!("{t}: {}°", WIND_DIR.load(Ordering::Relaxed)),
        _ => t.to_string(),
    }
}

pub fn help(i: usize) -> &'static str {
    match i {
        INPUT_ROW => "Left / Right: which device moves the menu; the open key and the controller open / close always work",
        FIRST..=LAST => HELP[i - FIRST],
        _ => "",
    }
}

const COORD_STEP: f32 = 10.0;
const COORD_MIN: f32 = -10_000.0;
const COORD_MAX: f32 = 10_000.0;
const COORD_N: usize = 2001;

fn coord_index(v: f32) -> usize {
    (((v - COORD_MIN) / COORD_STEP).round() as i64).clamp(0, COORD_N as i64 - 1) as usize
}

fn coord_value(k: usize) -> f32 {
    COORD_MIN + k.min(COORD_N - 1) as f32 * COORD_STEP
}

pub fn slider(i: usize) -> Option<(Option<usize>, usize)> {
    let at = |v: usize, n: usize| Some((Some(v % n), n));
    match i {
        252 => at(HEALTH.load(Ordering::Relaxed) as usize / 5, 21),
        253 => at(ARMOUR.load(Ordering::Relaxed) as usize / 5, 21),
        254 => at(MOVE.load(Ordering::Relaxed), MOVE_RATES.len()),
        255 => at(ACCURACY.load(Ordering::Relaxed) as usize / 10, 11),
        262..=264 => {
            let c = (*COORD.lock().unwrap())?[i - 262];
            at(coord_index(c), COORD_N)
        }
        267 => at(GAME_SPEED.load(Ordering::Relaxed), SPEEDS.len()),
        268 => at(RAIN.load(Ordering::Relaxed), RAINS.len()),
        269 => at(WIND.load(Ordering::Relaxed), WIND_SPEEDS.len()),
        270 => at(WIND_DIR.load(Ordering::Relaxed) as usize / WIND_STEP as usize, (360 / WIND_STEP) as usize),
        _ => None,
    }
}

fn ped_handles(g: &Game) -> Option<(u64, [u64; 2])> {
    let ped = crate::game::player_ped(g).ok()?;
    Some((ped, handle_of(g.base, ped)))
}

fn armour_zone_max(h: [u64; 2], z: u64) -> f32 {
    native(ARMOUR_ZONE_MAX, &[h[0], h[1], z]).map_or(-1.0, |r| f32::from_bits(r[0] as u32))
}

fn set_health(g: &Game, pct: u32) -> String {
    let Some((_, h)) = ped_handles(g) else { return "no player".into() };
    let now = crate::scriptthread::call(move || {
        let max = native(GET_ENTITY_MAX_HEALTH, &[h[0], h[1]]).map_or(200, |r| r[0] as i32).max(1);
        let hp = (max as f32 * pct as f32 / 100.0).round() as i32;
        native(SET_ENTITY_HEALTH, &[h[0], h[1], hp as u64, 0, 0, 0]);
        hp
    });
    match now {
        Some(hp) => format!("{}: {}% ({hp})", tr(TITLES[252 - FIRST]), pct),
        None => "script thread not ready".into(),
    }
}

fn set_armour(g: &Game, pct: u32) -> String {
    let Some((_, h)) = ped_handles(g) else { return "no player".into() };
    let k = pct as f32 / 100.0;
    let ok = crate::scriptthread::call(move || {
        native(SET_ARMOUR_PROFILE, &[h[0], h[1], u64::from(crate::garage::joaat("standard_player_armour"))]);
        for z in [1, 0, 2, 3, 4, 5] {
            let m = armour_zone_max(h, z).max(0.0) * k;
            native(SET_ARMOUR_ZONE_HEALTH, &[h[0], h[1], f32bits(m), z]);
        }
        true
    });
    if ok.is_some() { format!("{}: {}%", tr(TITLES[253 - FIRST]), pct) } else { "script thread not ready".into() }
}

fn set_move(g: &Game, k: usize) -> String {
    let rate = MOVE_RATES[k % MOVE_RATES.len()];
    let Some((_, h)) = ped_handles(g) else { return "no player".into() };
    crate::scriptthread::call(move || {
        native(SET_PED_MOVE_RATE_OVERRIDE, &[h[0], h[1], f32bits(rate)]);
    });
    format!("{}: {rate:.2}x", tr(TITLES[254 - FIRST]))
}

fn set_accuracy(g: &Game, pct: u32) -> String {
    let Some((_, h)) = ped_handles(g) else { return "no player".into() };
    crate::scriptthread::call(move || {
        native(SET_PED_ACCURACY, &[h[0], h[1], u64::from(pct)]);
    });
    format!("{}: {pct}", tr(TITLES[255 - FIRST]))
}

fn task(g: &Game, what: u64, rest: &[u64], msg: &'static str) -> String {
    let Some((ped, _)) = ped_handles(g) else { return "no player".into() };
    if crate::scriptthread::entity_cmd(g.base, ped, what, rest).is_some() { msg.into() } else { "script thread not ready".into() }
}

fn suicide(g: &Game) -> String {
    static ONCE: Mutex<Option<Instant>> = Mutex::new(None);
    let armed = ONCE.lock().unwrap().take().is_some_and(|t| t.elapsed() < Duration::from_secs(4));
    if !armed {
        *ONCE.lock().unwrap() = Some(Instant::now());
        return "Press again to end it".into();
    }
    let Some((_, h)) = ped_handles(g) else { return "no player".into() };
    crate::scriptthread::call(move || native(SET_ENTITY_HEALTH, &[h[0], h[1], 0, 0, 0, 0]));
    tr("Suicide").to_string()
}

fn clean_blood(g: &Game) -> String {
    let Some((ped, _)) = ped_handles(g) else { return "no player".into() };
    if crate::scriptthread::entity_cmd(g.base, ped, CLEAR_PED_BLOOD_DAMAGE, &[]).is_some() { "blood cleaned".into() } else { "script thread not ready".into() }
}

fn put_out_fire(g: &Game) -> String {
    let Some((ped, _)) = ped_handles(g) else { return "no player".into() };
    let Some(p) = crate::game::world_position(ped) else { return "no position".into() };
    let at = crate::scriptthread::v3(p);
    let done = crate::scriptthread::call(move || native(STOP_FIRE_IN_RANGE, &[at[0], at[1], f32bits(30.0)]));
    if done.is_some() { "fires out within 30 m".into() } else { "script thread not ready".into() }
}

fn ghost(g: &Game, on: bool) -> String {
    GHOST.store(on, Ordering::Relaxed);
    let Some((_, h)) = ped_handles(g) else { return "no player".into() };
    crate::scriptthread::call(move || {
        native(SET_ENTITY_VISIBLE, &[h[0], h[1], u64::from(!on)]);
        native(SET_ENTITY_ALPHA, &[h[0], h[1], if on { 0 } else { 255 }, 1]);
    });
    GHOST_ON.store(on, Ordering::Relaxed);
    format!("{}: {}", tr("Ghost mode"), state(&GHOST))
}

fn gravity(g: &Game, on: bool) -> String {
    NO_GRAVITY.store(on, Ordering::Relaxed);
    let Some((_, h)) = ped_handles(g) else { return "no player".into() };
    crate::scriptthread::call(move || native(SET_PED_GRAVITY, &[h[0], h[1], u64::from(!on)]));
    format!("{}: {}", tr("No gravity"), state(&NO_GRAVITY))
}

fn six_stars(g: &Game, on: bool) -> String {
    SIX_STARS.store(on, Ordering::Relaxed);
    let Some((ped, _)) = ped_handles(g) else { return "no player".into() };
    if on {
        crate::scriptthread::call(|| native(SET_MAX_WANTED_LEVEL, &[6]));
        crate::wanted::set_level(g, ped, 6);
    }
    format!("{}: {}", tr(TITLES[256 - FIRST]), state(&SIX_STARS))
}

fn wanted_off(_g: &Game, on: bool) -> String {
    WANTED_OFF.store(on, Ordering::Relaxed);
    crate::scriptthread::call(move || {
        let Some(p) = native(GET_PLAYER_INDEX, &[]) else { return };
        let p = p[0];
        native(DISABLE_WANTED, &[p, u64::from(on)]);
        native(POLICE_IGNORE_PLAYER, &[p, u64::from(on)]);
    });
    format!("{}: {}", tr(TITLES[257 - FIRST]), state(&WANTED_OFF))
}

fn no_key(_g: &Game, on: bool) -> String {
    NO_KEY.store(on, Ordering::Relaxed);
    let Some(ped) = crate::scriptthread::call(|| native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]])).flatten() else {
        return "script thread not ready".into();
    };
    let keyed = crate::scriptthread::call(move || {
        let Some(v) = native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0]).map(|r| [r[0], r[1]]).filter(|v| v[0] != 0) else {
            return false;
        };
        native(SET_VEHICLE_DOORS_LOCKED, &[v[0], v[1], 1]);
        native(NO_KEY_A, &[v[0], v[1], 0]);
        native(NO_KEY_B, &[v[0], v[1], 0]);
        true
    });
    match (on, keyed) {
        (true, Some(true)) => format!("{}: {}", tr(TITLES[260 - FIRST]), state(&NO_KEY)),
        (true, _) => "get in a car first".into(),
        _ => format!("{}: {}", tr(TITLES[260 - FIRST]), state(&NO_KEY)),
    }
}

fn push(g: &Game, height: f32) -> String {
    let Some((ped, _)) = ped_handles(g) else { return "no player".into() };
    let (e, car) = crate::menu::carried(g, ped);
    let speed = (2.0 * 9.81 * height).sqrt();
    let ok = crate::scriptthread::entity_cmd(g.base, e, APPLY_FORCE_CENTRE, &[1, 0, 0, f32bits(speed), 0, 0, 1, 0]).is_some();
    if !ok {
        return "script thread not ready".into();
    }
    if car { format!("{height:.1} m up, with your car") } else { format!("{height:.1} m up") }
}

pub fn remember(g: &Game) {
    let Ok(ped) = crate::game::player_ped(g) else { return };
    if let Some(p) = crate::game::world_position(ped) {
        *UNDO.lock().unwrap() = Some(p);
    }
}

fn undo(g: &Game) -> String {
    let Some(p) = UNDO.lock().unwrap().take() else { return "nothing to undo".into() };
    let Ok(ped) = crate::game::player_ped(g) else { return "no player".into() };
    let (e, car) = crate::menu::carried(g, ped);
    if !crate::spawn::teleport(g, e, [p[0], p[1], p[2] + 0.5]) {
        return "teleport failed".into();
    }
    if car {
        crate::scriptthread::entity_cmd(g.base, e, crate::scriptthread::SET_VEHICLE_ON_GROUND_PROPERLY, &[0, 0, 0]);
    }
    format!("back at {:.0}, {:.0}{}", p[0], p[1], if car { ", with your car" } else { "" })
}

pub fn section_entered(g: &Game, k: usize) {
    if k != COORDS_SECTION {
        return;
    }
    if let Ok(ped) = crate::game::player_ped(g)
        && let Some(p) = crate::game::world_position(ped)
    {
        *COORD.lock().unwrap() = Some(p);
    }
}

fn go_to_coords(g: &Game) -> String {
    let Some(c) = *COORD.lock().unwrap() else { return "no coordinates yet".into() };
    let Ok(ped) = crate::game::player_ped(g) else { return "no player".into() };
    remember(g);
    let (e, car) = crate::menu::carried(g, ped);
    if !crate::spawn::teleport(g, e, c) {
        return "teleport failed".into();
    }
    if car {
        crate::scriptthread::entity_cmd(g.base, e, crate::scriptthread::SET_VEHICLE_ON_GROUND_PROPERLY, &[0, 0, 0]);
    }
    format!("at {:.0}, {:.0}, {:.0}", c[0], c[1], c[2])
}

const MAP_X0: f32 = -10_500.0;
const MAP_Y0: f32 = -8_700.0;
const MAP_STEP: f32 = 25.0;
const MAP_COLS: usize = 573;
const MAP_ROWS: usize = 733;
pub const CELLS: usize = MAP_COLS * MAP_ROWS;
const REVEAL_PER_TICK: usize = 2500;

fn reveal(g: &Game) -> String {
    let mut armed = ARMED.lock().unwrap();
    let ok = armed.take().is_some_and(|(what, t)| what == 1 && t.elapsed() < Duration::from_secs(4));
    if !ok {
        *armed = Some((1, Instant::now()));
        return "Press again to clear the fog from the whole map (it cannot be undone)".into();
    }
    drop(armed);
    if REVEAL.load(Ordering::Relaxed) >= CELLS {
        return format!("{}: {}", tr(TITLES[266 - FIRST]), tr("done"));
    }
    REVEAL.store(0, Ordering::Relaxed);
    let _ = g;
    "revealing the map...".into()
}

pub fn dispatch(g: &Game, i: usize) -> String {
    match i {
        241 => task(g, TASK_HANDS_UP, &[u64::from(u32::MAX), 0, 0, 0], tr("Hands up")),
        242 => task(g, TASK_COWER, &[u64::from(u32::MAX), 0, 0], tr("Cower")),
        243 => task(g, 0x1AC9_4F5F_9FE8_C930, &[0], tr("Skydive")),
        244 => task(g, CLEAR_PED_TASKS, &[0, 0], tr("Stop emote")),
        245 => suicide(g),
        246 => ghost(g, !GHOST.load(Ordering::Relaxed)),
        247 => gravity(g, !NO_GRAVITY.load(Ordering::Relaxed)),
        250 => clean_blood(g),
        251 => put_out_fire(g),
        252 => {
            let v = (HEALTH.load(Ordering::Relaxed) + 5).min(100);
            HEALTH.store(v, Ordering::Relaxed);
            set_health(g, v)
        }
        253 => {
            let v = (ARMOUR.load(Ordering::Relaxed) + 5).min(100);
            ARMOUR.store(v, Ordering::Relaxed);
            set_armour(g, v)
        }
        254 => {
            let k = step_index(MOVE.load(Ordering::Relaxed), MOVE_RATES.len(), true);
            MOVE.store(k, Ordering::Relaxed);
            set_move(g, k)
        }
        255 => {
            let v = (ACCURACY.load(Ordering::Relaxed) + 10).min(100);
            ACCURACY.store(v, Ordering::Relaxed);
            set_accuracy(g, v)
        }
        256 => six_stars(g, !SIX_STARS.load(Ordering::Relaxed)),
        257 => wanted_off(g, !WANTED_OFF.load(Ordering::Relaxed)),
        258 => push(g, 1.2),
        259 => push(g, 4.0),
        260 => no_key(g, !NO_KEY.load(Ordering::Relaxed)),
        261 => undo(g),
        262..=264 => {
            if COORD.lock().unwrap().is_none() {
                section_entered(g, COORDS_SECTION);
            }
            label(i)
        }
        265 => go_to_coords(g),
        266 => reveal(g),
        267 => {
            let k = step_index(GAME_SPEED.load(Ordering::Relaxed), SPEEDS.len(), true);
            GAME_SPEED.store(k, Ordering::Relaxed);
            set_speed(g, k)
        }
        268 => {
            let k = step_index(RAIN.load(Ordering::Relaxed), RAINS.len(), true);
            RAIN.store(k, Ordering::Relaxed);
            set_rain(g, k)
        }
        269 => {
            let k = step_index(WIND.load(Ordering::Relaxed), WIND_SPEEDS.len(), true);
            WIND.store(k, Ordering::Relaxed);
            set_wind(g, k)
        }
        270 => {
            let d = (WIND_DIR.load(Ordering::Relaxed) + WIND_STEP) % 360;
            WIND_DIR.store(d, Ordering::Relaxed);
            set_wind_dir(g, d)
        }
        _ => String::new(),
    }
}

pub fn slide(g: &Game, i: usize, fwd: bool) -> String {
    match i {
        252 => {
            let v = if fwd { (HEALTH.load(Ordering::Relaxed) + 5).min(100) } else { HEALTH.load(Ordering::Relaxed).saturating_sub(5) };
            HEALTH.store(v, Ordering::Relaxed);
            set_health(g, v)
        }
        253 => {
            let v = if fwd { (ARMOUR.load(Ordering::Relaxed) + 5).min(100) } else { ARMOUR.load(Ordering::Relaxed).saturating_sub(5) };
            ARMOUR.store(v, Ordering::Relaxed);
            set_armour(g, v)
        }
        254 => {
            let k = step_index(MOVE.load(Ordering::Relaxed), MOVE_RATES.len(), fwd);
            MOVE.store(k, Ordering::Relaxed);
            set_move(g, k)
        }
        255 => {
            let v = if fwd { (ACCURACY.load(Ordering::Relaxed) + 10).min(100) } else { ACCURACY.load(Ordering::Relaxed).saturating_sub(10) };
            ACCURACY.store(v, Ordering::Relaxed);
            set_accuracy(g, v)
        }
        262..=264 => {
            let axis = i - 262;
            let mut lock = COORD.lock().unwrap();
            let Some(c) = lock.as_mut() else { return "no coordinates yet".into() };
            let k = step_index(coord_index(c[axis]), COORD_N, fwd);
            c[axis] = coord_value(k);
            format!("{}: {:.0}", tr(TITLES[i - FIRST]), c[axis])
        }
        267 => {
            let k = step_index(GAME_SPEED.load(Ordering::Relaxed), SPEEDS.len(), fwd);
            GAME_SPEED.store(k, Ordering::Relaxed);
            set_speed(g, k)
        }
        268 => {
            let k = step_index(RAIN.load(Ordering::Relaxed), RAINS.len(), fwd);
            RAIN.store(k, Ordering::Relaxed);
            set_rain(g, k)
        }
        269 => {
            let k = step_index(WIND.load(Ordering::Relaxed), WIND_SPEEDS.len(), fwd);
            WIND.store(k, Ordering::Relaxed);
            set_wind(g, k)
        }
        270 => {
            let n = 360 / WIND_STEP;
            let k = step_index((WIND_DIR.load(Ordering::Relaxed) / WIND_STEP) as usize, n as usize, fwd);
            let d = k as u32 * WIND_STEP;
            WIND_DIR.store(d, Ordering::Relaxed);
            set_wind_dir(g, d)
        }
        _ => String::new(),
    }
}

fn set_speed(g: &Game, k: usize) -> String {
    let s = SPEEDS[k % SPEEDS.len()];
    let _ = g;
    crate::scriptthread::call(move || native(SET_TIME_SCALE, &[f32bits(s)]));
    format!("{}: {s:.2}x", tr(TITLES[267 - FIRST]))
}

fn set_rain(g: &Game, k: usize) -> String {
    let v = RAINS[k % RAINS.len()];
    let _ = g;
    crate::scriptthread::call(move || native(SET_RAIN, &[f32bits(v)]));
    format!("{}: {v:.2}", tr(TITLES[268 - FIRST]))
}

fn set_wind(g: &Game, k: usize) -> String {
    let v = WIND_SPEEDS[k % WIND_SPEEDS.len()];
    let _ = g;
    crate::scriptthread::call(move || native(SET_WIND_SPEED, &[f32bits(v)]));
    format!("{}: {v:.1}", tr(TITLES[269 - FIRST]))
}

fn set_wind_dir(g: &Game, deg: u32) -> String {
    let _ = g;
    let v = deg as f32;
    crate::scriptthread::call(move || native(SET_WIND_DIRECTION, &[f32bits(v)]));
    format!("{}: {}°", tr(TITLES[270 - FIRST]), deg)
}

/// Everything the game forgets between frames is put back here. Runs from the
/// worker thread, once per menu tick (50 ms), one script-thread call a tick.
pub fn tick(g: &Game) {
    let Ok(ped) = crate::game::player_ped(g) else { return };
    let tick = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
    let slow = tick % 20 == 0;
    let (ghost, nograv, move_rate) = (GHOST.load(Ordering::Relaxed), NO_GRAVITY.load(Ordering::Relaxed), MOVE_RATES[MOVE.load(Ordering::Relaxed) % MOVE_RATES.len()]);
    let restore_ghost = !ghost && GHOST_ON.swap(false, Ordering::Relaxed);
    let base = g.base;
    let reveal_at = REVEAL.load(Ordering::Relaxed);
    let no_key = NO_KEY.load(Ordering::Relaxed) && slow;
    let six = SIX_STARS.load(Ordering::Relaxed) && slow;
    let wanted_off = WANTED_OFF.load(Ordering::Relaxed) && slow;
    if !ghost && !nograv && (move_rate - 1.0).abs() < f32::EPSILON && !restore_ghost && reveal_at >= CELLS && !no_key && !six && !wanted_off {
        return;
    }
    let _ = crate::scriptthread::call(move || {
        let h = handle_of(base, ped);
        if ghost || restore_ghost {
            native(SET_ENTITY_VISIBLE, &[h[0], h[1], u64::from(restore_ghost)]);
            native(SET_ENTITY_ALPHA, &[h[0], h[1], if restore_ghost { 255 } else { 0 }, 1]);
            if ghost {
                GHOST_ON.store(true, Ordering::Relaxed);
            }
        }
        if nograv {
            native(SET_PED_GRAVITY, &[h[0], h[1], 0]);
        }
        if (move_rate - 1.0).abs() > f32::EPSILON {
            native(SET_PED_MOVE_RATE_OVERRIDE, &[h[0], h[1], f32bits(move_rate)]);
        }
        if no_key {
            if let Some(v) = native(GET_VEHICLE_PED_IS_USING, &[h[0], h[1], 0]).map(|r| [r[0], r[1]]).filter(|v| v[0] != 0) {
                native(SET_VEHICLE_DOORS_LOCKED, &[v[0], v[1], 1]);
                native(NO_KEY_A, &[v[0], v[1], 0]);
                native(NO_KEY_B, &[v[0], v[1], 0]);
            }
        }
        if six {
            native(SET_MAX_WANTED_LEVEL, &[6]);
        }
        if wanted_off
            && let Some(p) = native(GET_PLAYER_INDEX, &[])
        {
            native(DISABLE_WANTED, &[p[0], 1]);
            native(POLICE_IGNORE_PLAYER, &[p[0], 1]);
        }
        if reveal_at < CELLS {
            native(FOW_SHOULD_UPDATE, &[1, FOG_MAP]);
            let end = (reveal_at + REVEAL_PER_TICK).min(CELLS);
            for k in reveal_at..end {
                let (ix, iy) = (k % MAP_COLS, k / MAP_COLS);
                let at = crate::scriptthread::v3([MAP_X0 + ix as f32 * MAP_STEP, MAP_Y0 + iy as f32 * MAP_STEP, 0.0]);
                native(FOW_REVEAL, &[at[0], at[1], FOG_MAP]);
            }
            REVEAL.store(end, Ordering::Relaxed);
        }
    });
    if six {
        crate::wanted::set_level(g, ped, 6);
    }
}

pub fn reset(g: &Game) {
    let Some((_, h)) = ped_handles(g) else {
        for f in [&GHOST, &NO_GRAVITY, &NO_KEY, &SIX_STARS, &WANTED_OFF] {
            f.store(false, Ordering::Relaxed);
        }
        return;
    };
    if GHOST.swap(false, Ordering::Relaxed) {
        crate::scriptthread::call(move || {
            native(SET_ENTITY_VISIBLE, &[h[0], h[1], 1]);
            native(SET_ENTITY_ALPHA, &[h[0], h[1], 255, 1]);
        });
    }
    if NO_GRAVITY.swap(false, Ordering::Relaxed) {
        crate::scriptthread::call(move || native(SET_PED_GRAVITY, &[h[0], h[1], 1]));
    }
    if MOVE.swap(2, Ordering::Relaxed) != 2 {
        crate::scriptthread::call(move || native(SET_PED_MOVE_RATE_OVERRIDE, &[h[0], h[1], f32bits(1.0)]));
    }
    if ACCURACY.swap(50, Ordering::Relaxed) != 50 {
        crate::scriptthread::call(move || native(SET_PED_ACCURACY, &[h[0], h[1], 50]));
    }
    if GAME_SPEED.swap(0, Ordering::Relaxed) != 0 {
        crate::scriptthread::call(|| native(SET_TIME_SCALE, &[f32bits(1.0)]));
    }
    for f in [&NO_KEY, &SIX_STARS, &WANTED_OFF] {
        f.store(false, Ordering::Relaxed);
    }
    REVEAL.store(usize::MAX, Ordering::Relaxed);
    *UNDO.lock().unwrap() = None;
    *COORD.lock().unwrap() = None;
}

pub fn to_settings() -> String {
    format!(
        "move_rate={}\naccuracy={}\nghost={}\nno_gravity={}\n",
        MOVE.load(Ordering::Relaxed),
        ACCURACY.load(Ordering::Relaxed),
        u8::from(GHOST.load(Ordering::Relaxed)),
        u8::from(NO_GRAVITY.load(Ordering::Relaxed))
    )
}

pub fn from_settings(get: &dyn Fn(&str) -> Option<String>) {
    if let Some(k) = get("move_rate").and_then(|v| v.parse::<usize>().ok()) {
        MOVE.store(k % MOVE_RATES.len(), Ordering::Relaxed);
    }
    if let Some(v) = get("accuracy").and_then(|v| v.parse::<u32>().ok()) {
        ACCURACY.store(v.min(100), Ordering::Relaxed);
    }
    GHOST.store(get("ghost").as_deref() == Some("1"), Ordering::Relaxed);
    NO_GRAVITY.store(get("no_gravity").as_deref() == Some("1"), Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_map_to_titles_and_help() {
        assert_eq!(FIRST, 241);
        assert_eq!(LAST - FIRST + 1, TITLES.len());
        assert_eq!(HELP.len(), TITLES.len());
        assert_eq!((INPUT_ROW, STATUS_SECTION, COORDS_SECTION), (240, 38, 39), "the menu appends the two nested sections at these indexes");
        assert!(TITLES.iter().all(|t| t.is_empty() || !t.starts_with("Retired")));
        assert!(HELP.iter().all(|h| !h.starts_with("Retired")));
        assert_eq!(crate::lang::english(|| label(246)), "Ghost mode: off");
        assert_eq!(crate::lang::english(|| label(252)), "Health: 100%");
        assert_eq!(crate::lang::english(|| label(254)), "Move rate: 1.00x");
        assert_eq!(crate::lang::english(|| label(267)), "Game speed: 1.00x");
        assert_eq!(help(INPUT_ROW), gaps_input_help());
    }

    fn gaps_input_help() -> &'static str {
        "Left / Right: which device moves the menu; the open key and the controller open / close always work"
    }

    #[test]
    fn coordinate_steps_stay_inside_the_map_grid() {
        assert_eq!(coord_index(0.0), 1000);
        assert_eq!(coord_value(1000), 0.0);
        assert_eq!(coord_index(-100_000.0), 0);
        assert_eq!(coord_index(100_000.0), COORD_N - 1);
        assert_eq!(coord_value(coord_index(-1250.0)), -1250.0);
    }

    #[test]
    fn reveal_grid_covers_the_known_map() {
        assert_eq!(CELLS, MAP_COLS * MAP_ROWS);
        let last_x = MAP_X0 + (MAP_COLS - 1) as f32 * MAP_STEP;
        let last_y = MAP_Y0 + (MAP_ROWS - 1) as f32 * MAP_STEP;
        assert_eq!((last_x, last_y), (3800.0, 9600.0), "the grid ends exactly on the map edge from the other menu's extents");
        assert!(CELLS > 400_000 && CELLS < 440_000, "about 420,000 points, as the other menu sends");
    }
}
