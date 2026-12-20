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
use crate::scriptthread::{PLAYER_PED_ID, handle_of, native};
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
const SET_PED_DRUNKNESS: u64 = 0xA4FB_052C_BF93_30AA;
const SET_PED_SWEAT: u64 = 0xA69C_82E0_D84F_BFA0;
const CLEAR_PED_WETNESS: u64 = 0x255B_C181_638D_F889;
const SET_ENTITY_COLLISION: u64 = 0xF6BA_C473_0990_7DF6;
const FORCE_LIGHTNING: u64 = 0xAEF0_5F7F_C962_4A4D;
const GET_CLOCK_HOURS: u64 = 0x3D4E_6E66_37D3_0DF7;
const SET_CLOCK_TIME: u64 = 0x04D2_1127_C5AD_3A60;
const SET_VEHICLE_LIGHT_MULTIPLIER: u64 = 0xD5CB_7CBD_9109_9B78;
const SET_VEHICLE_GRAVITY: u64 = 0x588A_DBCC_60B3_3179;
const REFILL_AMMO: u64 = 0x543F_AA0B_F5D5_4848;
const REMOVE_ALL_AMMO: u64 = 0x1434_4DEB_E47C_3F21;
const SET_RAIN: u64 = 0xD97C_F029_E6C2_03FA;
const SET_WIND_SPEED: u64 = 0x23FB_5660_2FF3_D27D;
const SET_WIND_DIRECTION: u64 = 0xA0A8_2DD5_D52B_BF6E;

pub const MOVE_RATES: [f32; 7] = [0.2, 0.5, 1.0, 1.5, 2.0, 3.0, 5.0];
pub const SPEEDS: [f32; 7] = [1.0, 2.0, 1.5, 0.75, 0.5, 0.25, 0.1];
pub const RAINS: [f32; 5] = [0.0, 0.15, 0.35, 0.6, 1.0];
pub const WIND_SPEEDS: [f32; 5] = [0.0, 1.0, 2.5, 5.0, 10.0];
const WIND_STEP: u32 = 15;
pub const LIGHTS: [f32; 6] = [0.5, 0.75, 1.0, 1.5, 2.0, 3.0];
const LT_DEFAULT: usize = 2;

/// The free menu rows this module paints and acts on: 241 to 285.
pub const FIRST: usize = 241;
pub const LAST: usize = 285;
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
static OPACITY: AtomicU32 = AtomicU32::new(100);
static DRUNK: AtomicBool = AtomicBool::new(false);
static SWEAT: AtomicU32 = AtomicU32::new(0);
static NO_COLLISION: AtomicBool = AtomicBool::new(false);
static FOLLOW_CLOCK: AtomicBool = AtomicBool::new(false);
static MINUTE: AtomicU32 = AtomicU32::new(0);
static LIGHT: AtomicUsize = AtomicUsize::new(LT_DEFAULT);
static VEH_GRAVITY: AtomicBool = AtomicBool::new(false);
static TICKS: AtomicUsize = AtomicUsize::new(0);
static UNDO: Mutex<Option<[f32; 3]>> = Mutex::new(None);
static COORD: Mutex<Option<[f32; 3]>> = Mutex::new(None);
static ARMED: Mutex<Option<(u8, Instant)>> = Mutex::new(None);

pub const TITLES: [&str; 45] = [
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
    "Launch up",
    "Opacity",
    "Drunk",
    "Sweat",
    "Clean water",
    "No collision",
    "Shockwave",
    "Minute",
    "Follow PC clock",
    "Lightning",
    "Headlights",
    "Vehicle gravity",
    "Refill ammo",
    "Empty ammo",
    "Squad order",
];

pub const HELP: [&str; 45] = [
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
    "Toggles the whole-map fog reveal on build 1.0.2.1 and restores the saved fog state when turned off",
    "Left / Right: the game's speed (slow motion overrides it while on)",
    "Left / Right: how hard it rains",
    "Left / Right: how strong the wind blows",
    "Left / Right: which way the wind blows, in degrees",
    "Throws your character (or car) straight up about ten metres",
    "Left / Right: how see-through your character is, 0 to 100 %",
    "Your character walks and stands as if drunk, held until turned off",
    "Left / Right: how much your character sweats, 0 to 100 %",
    "Dries the water off your character",
    "Your character falls through the ground and walls; noclip is safer on foot",
    "Throws every person within 12 m away from you",
    "Left / Right: the minute on the game clock, 0 to 59",
    "While on, the game clock follows your PC's clock",
    "A lightning flash and thunder, right now",
    "Left / Right: how bright the headlights of the car you drive are",
    "While on, the car you drive keeps its own gravity off",
    "Fills the ammo of the weapon in your hands",
    "Takes the ammo out of every weapon you carry",
    "Left / Right: Follow me or Hold position, for the bodyguards you spawned",
];

fn state(f: &AtomicBool) -> &'static str {
    if f.load(Ordering::Relaxed) {
        "on"
    } else {
        "off"
    }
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
        254 => format!(
            "{t}: {:.2}x",
            MOVE_RATES[MOVE.load(Ordering::Relaxed) % MOVE_RATES.len()]
        ),
        255 => format!("{t}: {}", ACCURACY.load(Ordering::Relaxed)),
        256 => format!("{t}: {}", state(&SIX_STARS)),
        257 => format!("{t}: {}", state(&WANTED_OFF)),
        260 => format!("{t}: {}", state(&NO_KEY)),
        262..=264 => match *COORD.lock().unwrap() {
            Some(c) => format!("{t}: {:.0}", c[i - 262]),
            None => t.to_string(),
        },
        266 => format!(
            "{t}: {}",
            tr(if crate::mapfog::enabled() {
                "on"
            } else {
                "off"
            })
        ),
        267 => format!(
            "{t}: {:.2}x",
            SPEEDS[GAME_SPEED.load(Ordering::Relaxed) % SPEEDS.len()]
        ),
        268 => format!(
            "{t}: {:.2}",
            RAINS[RAIN.load(Ordering::Relaxed) % RAINS.len()]
        ),
        269 => format!(
            "{t}: {:.1}",
            WIND_SPEEDS[WIND.load(Ordering::Relaxed) % WIND_SPEEDS.len()]
        ),
        270 => format!("{t}: {}°", WIND_DIR.load(Ordering::Relaxed)),
        272 => format!("{t}: {}%", OPACITY.load(Ordering::Relaxed)),
        273 => format!("{t}: {}", state(&DRUNK)),
        274 => format!("{t}: {}%", SWEAT.load(Ordering::Relaxed)),
        276 => format!("{t}: {}", state(&NO_COLLISION)),
        278 => format!("{t}: {}", MINUTE.load(Ordering::Relaxed)),
        279 => format!("{t}: {}", state(&FOLLOW_CLOCK)),
        281 => format!(
            "{t}: {:.2}x",
            LIGHTS[LIGHT.load(Ordering::Relaxed) % LIGHTS.len()]
        ),
        282 => format!("{t}: {}", state(&VEH_GRAVITY)),
        285 => crate::people::squad_order_label(),
        _ => t.to_string(),
    }
}

pub fn switch_state(i: usize) -> Option<bool> {
    match i {
        246 => Some(GHOST.load(Ordering::Relaxed)),
        247 => Some(NO_GRAVITY.load(Ordering::Relaxed)),
        256 => Some(SIX_STARS.load(Ordering::Relaxed)),
        257 => Some(WANTED_OFF.load(Ordering::Relaxed)),
        260 => Some(NO_KEY.load(Ordering::Relaxed)),
        273 => Some(DRUNK.load(Ordering::Relaxed)),
        276 => Some(NO_COLLISION.load(Ordering::Relaxed)),
        279 => Some(FOLLOW_CLOCK.load(Ordering::Relaxed)),
        282 => Some(VEH_GRAVITY.load(Ordering::Relaxed)),
        _ => None,
    }
}

pub fn help(i: usize) -> &'static str {
    match i {
        INPUT_ROW => {
            "Left / Right: which device moves the menu; the open key and the controller open / close always work"
        }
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
        270 => at(
            WIND_DIR.load(Ordering::Relaxed) as usize / WIND_STEP as usize,
            (360 / WIND_STEP) as usize,
        ),
        272 => at(OPACITY.load(Ordering::Relaxed) as usize / 5, 21),
        274 => at(SWEAT.load(Ordering::Relaxed) as usize / 10, 11),
        278 => at(MINUTE.load(Ordering::Relaxed) as usize, 60),
        281 => at(LIGHT.load(Ordering::Relaxed), LIGHTS.len()),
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
    let Some((_, h)) = ped_handles(g) else {
        return "no player".into();
    };
    let now = crate::scriptthread::call(move || {
        let max = native(GET_ENTITY_MAX_HEALTH, &[h[0], h[1]])
            .map_or(200, |r| r[0] as i32)
            .max(1);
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
    let Some((_, h)) = ped_handles(g) else {
        return "no player".into();
    };
    let k = pct as f32 / 100.0;
    let ok = crate::scriptthread::call(move || {
        native(
            SET_ARMOUR_PROFILE,
            &[
                h[0],
                h[1],
                u64::from(crate::garage::joaat("standard_player_armour")),
            ],
        );
        for z in [1, 0, 2, 3, 4, 5] {
            let m = armour_zone_max(h, z).max(0.0) * k;
            native(SET_ARMOUR_ZONE_HEALTH, &[h[0], h[1], f32bits(m), z]);
        }
        true
    });
    if ok.is_some() {
        format!("{}: {}%", tr(TITLES[253 - FIRST]), pct)
    } else {
        "script thread not ready".into()
    }
}

fn set_move(g: &Game, k: usize) -> String {
    let rate = MOVE_RATES[k % MOVE_RATES.len()];
    let Some((_, h)) = ped_handles(g) else {
        return "no player".into();
    };
    crate::scriptthread::call(move || {
        native(SET_PED_MOVE_RATE_OVERRIDE, &[h[0], h[1], f32bits(rate)]);
    });
    format!("{}: {rate:.2}x", tr(TITLES[254 - FIRST]))
}

fn set_accuracy(g: &Game, pct: u32) -> String {
    let Some((_, h)) = ped_handles(g) else {
        return "no player".into();
    };
    crate::scriptthread::call(move || {
        native(SET_PED_ACCURACY, &[h[0], h[1], u64::from(pct)]);
    });
    format!("{}: {pct}", tr(TITLES[255 - FIRST]))
}

fn task(g: &Game, what: u64, rest: &[u64], msg: &'static str) -> String {
    let Some((ped, _)) = ped_handles(g) else {
        return "no player".into();
    };
    if crate::scriptthread::entity_cmd(g.base, ped, what, rest).is_some() {
        msg.into()
    } else {
        "script thread not ready".into()
    }
}

fn suicide(g: &Game) -> String {
    static ONCE: Mutex<Option<Instant>> = Mutex::new(None);
    let armed = ONCE
        .lock()
        .unwrap()
        .take()
        .is_some_and(|t| t.elapsed() < Duration::from_secs(4));
    if !armed {
        *ONCE.lock().unwrap() = Some(Instant::now());
        return "Press again to end it".into();
    }
    let Some((_, h)) = ped_handles(g) else {
        return "no player".into();
    };
    crate::scriptthread::call(move || native(SET_ENTITY_HEALTH, &[h[0], h[1], 0, 0, 0, 0]));
    tr("Suicide").to_string()
}

fn clean_blood(g: &Game) -> String {
    let Some((ped, _)) = ped_handles(g) else {
        return "no player".into();
    };
    if crate::scriptthread::entity_cmd(g.base, ped, CLEAR_PED_BLOOD_DAMAGE, &[]).is_some() {
        "blood cleaned".into()
    } else {
        "script thread not ready".into()
    }
}

fn put_out_fire(g: &Game) -> String {
    let Some((ped, _)) = ped_handles(g) else {
        return "no player".into();
    };
    let Some(p) = crate::game::world_position(ped) else {
        return "no position".into();
    };
    let at = crate::scriptthread::v3(p);
    let done = crate::scriptthread::call(move || {
        native(STOP_FIRE_IN_RANGE, &[at[0], at[1], f32bits(30.0)])
    });
    if done.is_some() {
        "fires out within 30 m".into()
    } else {
        "script thread not ready".into()
    }
}

fn ghost(g: &Game, on: bool) -> String {
    GHOST.store(on, Ordering::Relaxed);
    let Some((_, h)) = ped_handles(g) else {
        return "no player".into();
    };
    crate::scriptthread::call(move || {
        native(SET_ENTITY_VISIBLE, &[h[0], h[1], u64::from(!on)]);
        native(SET_ENTITY_ALPHA, &[h[0], h[1], if on { 0 } else { 255 }, 1]);
    });
    GHOST_ON.store(on, Ordering::Relaxed);
    format!("{}: {}", tr("Ghost mode"), state(&GHOST))
}

fn gravity(g: &Game, on: bool) -> String {
    NO_GRAVITY.store(on, Ordering::Relaxed);
    let Some((_, h)) = ped_handles(g) else {
        return "no player".into();
    };
    crate::scriptthread::call(move || native(SET_PED_GRAVITY, &[h[0], h[1], u64::from(!on)]));
    format!("{}: {}", tr("No gravity"), state(&NO_GRAVITY))
}

fn six_stars(g: &Game, on: bool) -> String {
    SIX_STARS.store(on, Ordering::Relaxed);
    let Some((ped, _)) = ped_handles(g) else {
        return "no player".into();
    };
    if on {
        crate::scriptthread::call(|| native(SET_MAX_WANTED_LEVEL, &[6]));
        crate::wanted::set_level(g, ped, 6);
    }
    format!("{}: {}", tr(TITLES[256 - FIRST]), state(&SIX_STARS))
}

fn wanted_off(_g: &Game, on: bool) -> String {
    WANTED_OFF.store(on, Ordering::Relaxed);
    crate::scriptthread::call(move || {
        let Some(p) = native(GET_PLAYER_INDEX, &[]) else {
            return;
        };
        let p = p[0];
        native(DISABLE_WANTED, &[p, u64::from(on)]);
        native(POLICE_IGNORE_PLAYER, &[p, u64::from(on)]);
    });
    format!("{}: {}", tr(TITLES[257 - FIRST]), state(&WANTED_OFF))
}

fn no_key(_g: &Game, on: bool) -> String {
    NO_KEY.store(on, Ordering::Relaxed);
    let Some(ped) =
        crate::scriptthread::call(|| native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]])).flatten()
    else {
        return "script thread not ready".into();
    };
    let keyed = crate::scriptthread::call(move || {
        let Some(v) = native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0])
            .map(|r| [r[0], r[1]])
            .filter(|v| v[0] != 0)
        else {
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
    let Some((ped, _)) = ped_handles(g) else {
        return "no player".into();
    };
    let (e, car) = crate::menu::carried(g, ped);
    let speed = (2.0 * 9.81 * height).sqrt();
    let ok = crate::scriptthread::entity_cmd(
        g.base,
        e,
        APPLY_FORCE_CENTRE,
        &[1, 0, 0, f32bits(speed), 0, 0, 1, 0],
    )
    .is_some();
    if !ok {
        return "script thread not ready".into();
    }
    if car {
        format!("{height:.1} m up, with your car")
    } else {
        format!("{height:.1} m up")
    }
}

pub fn remember(g: &Game) {
    let Ok(ped) = crate::game::player_ped(g) else {
        return;
    };
    if let Some(p) = crate::game::world_position(ped) {
        *UNDO.lock().unwrap() = Some(p);
    }
}

fn undo(g: &Game) -> String {
    let Some(p) = UNDO.lock().unwrap().take() else {
        return "nothing to undo".into();
    };
    let Ok(ped) = crate::game::player_ped(g) else {
        return "no player".into();
    };
    let (e, car) = crate::menu::carried(g, ped);
    if !crate::spawn::teleport(g, e, [p[0], p[1], p[2] + 0.5]) {
        return "teleport failed".into();
    }
    if car {
        crate::scriptthread::entity_cmd(
            g.base,
            e,
            crate::scriptthread::SET_VEHICLE_ON_GROUND_PROPERLY,
            &[0, 0, 0],
        );
    }
    format!(
        "back at {:.0}, {:.0}{}",
        p[0],
        p[1],
        if car { ", with your car" } else { "" }
    )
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
    let Some(c) = *COORD.lock().unwrap() else {
        return "no coordinates yet".into();
    };
    let Ok(ped) = crate::game::player_ped(g) else {
        return "no player".into();
    };
    remember(g);
    let (e, car) = crate::menu::carried(g, ped);
    if !crate::spawn::teleport(g, e, c) {
        return "teleport failed".into();
    }
    if car {
        crate::scriptthread::entity_cmd(
            g.base,
            e,
            crate::scriptthread::SET_VEHICLE_ON_GROUND_PROPERLY,
            &[0, 0, 0],
        );
    }
    format!("at {:.0}, {:.0}, {:.0}", c[0], c[1], c[2])
}

fn reveal(g: &Game) -> String {
    let turn_on = !crate::mapfog::enabled();
    match crate::mapfog::set(g, turn_on) {
        Ok(()) => tr(if turn_on {
            "Map revealed"
        } else {
            "Map fog restored"
        })
        .to_string(),
        Err(error) => {
            crate::log!("map fog toggle failed: {error:?}");
            tr("Map reveal unavailable or failed safety checks").to_string()
        }
    }
}

pub fn dispatch(g: &Game, i: usize) -> String {
    match i {
        241 => task(
            g,
            TASK_HANDS_UP,
            &[u64::from(u32::MAX), 0, 0, 0],
            tr("Hands up"),
        ),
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
        271 => launch_up(g),
        272 => {
            let v = (OPACITY.load(Ordering::Relaxed) + 5).min(100);
            OPACITY.store(v, Ordering::Relaxed);
            set_opacity(g, v)
        }
        273 => drunk(g, !DRUNK.load(Ordering::Relaxed)),
        274 => {
            let v = (SWEAT.load(Ordering::Relaxed) + 10).min(100);
            SWEAT.store(v, Ordering::Relaxed);
            set_sweat(g, v)
        }
        275 => clean_water(g),
        276 => no_collision(g, !NO_COLLISION.load(Ordering::Relaxed)),
        277 => shockwave(g),
        278 => set_minute((MINUTE.load(Ordering::Relaxed) + 1) % 60),
        279 => follow_clock(!FOLLOW_CLOCK.load(Ordering::Relaxed)),
        280 => lightning(),
        281 => {
            let k = step_index(LIGHT.load(Ordering::Relaxed), LIGHTS.len(), true);
            set_light(g, k)
        }
        282 => vehicle_gravity(g, !VEH_GRAVITY.load(Ordering::Relaxed)),
        283 => refill_ammo(g),
        284 => empty_ammo(g),
        285 => crate::people::cycle_squad_order(g),
        _ => String::new(),
    }
}

pub fn slide(g: &Game, i: usize, fwd: bool) -> String {
    match i {
        252 => {
            let v = if fwd {
                (HEALTH.load(Ordering::Relaxed) + 5).min(100)
            } else {
                HEALTH.load(Ordering::Relaxed).saturating_sub(5)
            };
            HEALTH.store(v, Ordering::Relaxed);
            set_health(g, v)
        }
        253 => {
            let v = if fwd {
                (ARMOUR.load(Ordering::Relaxed) + 5).min(100)
            } else {
                ARMOUR.load(Ordering::Relaxed).saturating_sub(5)
            };
            ARMOUR.store(v, Ordering::Relaxed);
            set_armour(g, v)
        }
        254 => {
            let k = step_index(MOVE.load(Ordering::Relaxed), MOVE_RATES.len(), fwd);
            MOVE.store(k, Ordering::Relaxed);
            set_move(g, k)
        }
        255 => {
            let v = if fwd {
                (ACCURACY.load(Ordering::Relaxed) + 10).min(100)
            } else {
                ACCURACY.load(Ordering::Relaxed).saturating_sub(10)
            };
            ACCURACY.store(v, Ordering::Relaxed);
            set_accuracy(g, v)
        }
        262..=264 => {
            let axis = i - 262;
            let mut lock = COORD.lock().unwrap();
            let Some(c) = lock.as_mut() else {
                return "no coordinates yet".into();
            };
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
            let k = step_index(
                (WIND_DIR.load(Ordering::Relaxed) / WIND_STEP) as usize,
                n as usize,
                fwd,
            );
            let d = k as u32 * WIND_STEP;
            WIND_DIR.store(d, Ordering::Relaxed);
            set_wind_dir(g, d)
        }
        272 => {
            let v = if fwd {
                (OPACITY.load(Ordering::Relaxed) + 5).min(100)
            } else {
                OPACITY.load(Ordering::Relaxed).saturating_sub(5)
            };
            OPACITY.store(v, Ordering::Relaxed);
            set_opacity(g, v)
        }
        274 => {
            let v = if fwd {
                (SWEAT.load(Ordering::Relaxed) + 10).min(100)
            } else {
                SWEAT.load(Ordering::Relaxed).saturating_sub(10)
            };
            SWEAT.store(v, Ordering::Relaxed);
            set_sweat(g, v)
        }
        278 => {
            let v = if fwd {
                (MINUTE.load(Ordering::Relaxed) + 1) % 60
            } else {
                (MINUTE.load(Ordering::Relaxed) + 59) % 60
            };
            set_minute(v)
        }
        281 => {
            let k = step_index(LIGHT.load(Ordering::Relaxed), LIGHTS.len(), fwd);
            set_light(g, k)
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

fn launch_up(g: &Game) -> String {
    push(g, 10.0)
}

fn set_opacity(g: &Game, pct: u32) -> String {
    let pct = pct.min(100);
    let Some((_, h)) = ped_handles(g) else {
        return "no player".into();
    };
    let alpha = pct * 255 / 100;
    crate::scriptthread::call(move || native(SET_ENTITY_ALPHA, &[h[0], h[1], u64::from(alpha), 1]));
    format!("{}: {pct}%", tr(TITLES[272 - FIRST]))
}

fn drunk(g: &Game, on: bool) -> String {
    DRUNK.store(on, Ordering::Relaxed);
    let Some((_, h)) = ped_handles(g) else {
        return "no player".into();
    };
    crate::scriptthread::call(move || {
        native(
            SET_PED_DRUNKNESS,
            &[h[0], h[1], u64::from(on), f32bits(0.8)],
        )
    });
    format!("{}: {}", tr(TITLES[273 - FIRST]), state(&DRUNK))
}

fn set_sweat(g: &Game, pct: u32) -> String {
    let pct = pct.min(100);
    let Some((_, h)) = ped_handles(g) else {
        return "no player".into();
    };
    let v = pct as f32 / 100.0;
    crate::scriptthread::call(move || native(SET_PED_SWEAT, &[h[0], h[1], f32bits(v)]));
    format!("{}: {pct}%", tr(TITLES[274 - FIRST]))
}

fn clean_water(g: &Game) -> String {
    let Some((_, h)) = ped_handles(g) else {
        return "no player".into();
    };
    if crate::scriptthread::call(move || native(CLEAR_PED_WETNESS, &[h[0], h[1]])).is_some() {
        "dried off".into()
    } else {
        "script thread not ready".into()
    }
}

fn no_collision(g: &Game, on: bool) -> String {
    NO_COLLISION.store(on, Ordering::Relaxed);
    let Some((_, h)) = ped_handles(g) else {
        return "no player".into();
    };
    crate::scriptthread::call(move || {
        native(SET_ENTITY_COLLISION, &[h[0], h[1], u64::from(!on), 1, 1])
    });
    format!("{}: {}", tr(TITLES[276 - FIRST]), state(&NO_COLLISION))
}

fn shockwave(g: &Game) -> String {
    let Ok(ped) = crate::game::player_ped(g) else {
        return "no player".into();
    };
    let Some(p) = crate::game::world_position(ped) else {
        return "no position".into();
    };
    let base = g.base;
    let mut push = Vec::new();
    for e in crate::people::peds_near(g, ped, p, 12.0) {
        if let Some(q) = crate::game::world_position(e) {
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let d = (dx * dx + dy * dy).sqrt().max(0.5);
            push.push((e, dx / d * 12.0, dy / d * 12.0));
        }
    }
    let n = push.len();
    crate::scriptthread::call(move || {
        for (e, fx, fy) in push {
            let h = handle_of(base, e);
            native(
                APPLY_FORCE_CENTRE,
                &[
                    h[0],
                    h[1],
                    1,
                    f32bits(fx),
                    f32bits(fy),
                    f32bits(6.0),
                    0,
                    1,
                    1,
                    0,
                ],
            );
        }
    });
    format!("{n} people pushed")
}

fn set_minute(v: u32) -> String {
    let v = v % 60;
    MINUTE.store(v, Ordering::Relaxed);
    let hour =
        crate::scriptthread::call(|| native(GET_CLOCK_HOURS, &[]).map_or(0, |r| r[0])).unwrap_or(0);
    crate::scriptthread::call(move || native(SET_CLOCK_TIME, &[hour, u64::from(v), 0, 0]));
    format!("{}: {v}", tr(TITLES[278 - FIRST]))
}

fn set_pc_clock() {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut local: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut local) };
    let (h, m) = (u64::from(local.wHour), u64::from(local.wMinute));
    crate::scriptthread::call(move || native(SET_CLOCK_TIME, &[h, m, 0, 0]));
}

fn follow_clock(on: bool) -> String {
    FOLLOW_CLOCK.store(on, Ordering::Relaxed);
    if on {
        set_pc_clock();
    }
    format!("{}: {}", tr(TITLES[279 - FIRST]), state(&FOLLOW_CLOCK))
}

fn lightning() -> String {
    if crate::scriptthread::call(|| native(FORCE_LIGHTNING, &[])).is_some() {
        format!("{}: {}", tr(TITLES[280 - FIRST]), tr("done"))
    } else {
        "script thread not ready".into()
    }
}

fn current_vehicle() -> Option<[u64; 2]> {
    let ped =
        crate::scriptthread::call(|| native(PLAYER_PED_ID, &[]).map(|r| [r[0], r[1]])).flatten()?;
    crate::scriptthread::call(move || {
        native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0])
            .map(|r| [r[0], r[1]])
            .filter(|v| v[0] != 0)
    })
    .flatten()
}

fn set_light(g: &Game, k: usize) -> String {
    let _ = g;
    let k = k % LIGHTS.len();
    LIGHT.store(k, Ordering::Relaxed);
    let v = LIGHTS[k];
    let Some(veh) = current_vehicle() else {
        return "get in a car first".into();
    };
    crate::scriptthread::call(move || {
        native(SET_VEHICLE_LIGHT_MULTIPLIER, &[veh[0], veh[1], f32bits(v)])
    });
    format!("{}: {v:.2}x", tr(TITLES[281 - FIRST]))
}

fn vehicle_gravity(g: &Game, on: bool) -> String {
    let _ = g;
    VEH_GRAVITY.store(on, Ordering::Relaxed);
    if let Some(veh) = current_vehicle() {
        crate::scriptthread::call(move || {
            native(SET_VEHICLE_GRAVITY, &[veh[0], veh[1], u64::from(!on)])
        });
        format!("{}: {}", tr(TITLES[282 - FIRST]), state(&VEH_GRAVITY))
    } else {
        "get in a car first".into()
    }
}

fn refill_ammo(g: &Game) -> String {
    let Some((_, h)) = ped_handles(g) else {
        return "no player".into();
    };
    let ok = crate::scriptthread::call(move || {
        native(REFILL_AMMO, &[h[0], h[1]]).is_some_and(|r| r[0] & 0xff != 0)
    });
    if ok == Some(true) {
        "ammo filled".into()
    } else {
        "nothing to fill".into()
    }
}

fn empty_ammo(g: &Game) -> String {
    let Some((_, h)) = ped_handles(g) else {
        return "no player".into();
    };
    if crate::scriptthread::call(move || native(REMOVE_ALL_AMMO, &[h[0], h[1]])).is_some() {
        "ammo emptied".into()
    } else {
        "script thread not ready".into()
    }
}

/// Everything the game forgets between frames is put back here. Runs from the
/// worker thread, once per menu tick (50 ms), one script-thread call a tick.
pub fn tick(g: &Game) {
    let tick = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
    if tick % 20 == 0 {
        crate::mapfog::reapply(g);
    }
    let Ok(ped) = crate::game::player_ped(g) else {
        return;
    };
    let slow = tick % 20 == 0;
    let (ghost, nograv, move_rate) = (
        GHOST.load(Ordering::Relaxed),
        NO_GRAVITY.load(Ordering::Relaxed),
        MOVE_RATES[MOVE.load(Ordering::Relaxed) % MOVE_RATES.len()],
    );
    let restore_ghost = !ghost && GHOST_ON.swap(false, Ordering::Relaxed);
    let base = g.base;
    let no_key = NO_KEY.load(Ordering::Relaxed) && slow;
    let six = SIX_STARS.load(Ordering::Relaxed) && slow;
    let wanted_off = WANTED_OFF.load(Ordering::Relaxed) && slow;
    let opacity = OPACITY.load(Ordering::Relaxed);
    let drunk = DRUNK.load(Ordering::Relaxed);
    let sweat = SWEAT.load(Ordering::Relaxed);
    let collision = NO_COLLISION.load(Ordering::Relaxed);
    let follow = FOLLOW_CLOCK.load(Ordering::Relaxed) && slow;
    let light = LIGHTS[LIGHT.load(Ordering::Relaxed) % LIGHTS.len()];
    let dim = (light - 1.0).abs() > f32::EPSILON;
    let veh_gravity = VEH_GRAVITY.load(Ordering::Relaxed) && slow;
    if !ghost
        && !nograv
        && (move_rate - 1.0).abs() < f32::EPSILON
        && !restore_ghost
        && !no_key
        && !six
        && !wanted_off
        && opacity >= 100
        && !drunk
        && sweat == 0
        && !collision
        && !follow
        && !dim
        && !veh_gravity
    {
        return;
    }
    if follow {
        set_pc_clock();
    }
    let _ = crate::scriptthread::call(move || {
        let h = handle_of(base, ped);
        if opacity < 100 && !ghost {
            native(
                SET_ENTITY_ALPHA,
                &[h[0], h[1], u64::from(opacity * 255 / 100), 1],
            );
        }
        if drunk {
            native(SET_PED_DRUNKNESS, &[h[0], h[1], 1, f32bits(0.8)]);
        }
        if sweat > 0 {
            native(SET_PED_SWEAT, &[h[0], h[1], f32bits(sweat as f32 / 100.0)]);
        }
        if collision {
            native(SET_ENTITY_COLLISION, &[h[0], h[1], 0, 1, 1]);
        }
        if ghost || restore_ghost {
            native(SET_ENTITY_VISIBLE, &[h[0], h[1], u64::from(restore_ghost)]);
            native(
                SET_ENTITY_ALPHA,
                &[h[0], h[1], if restore_ghost { 255 } else { 0 }, 1],
            );
            if ghost {
                GHOST_ON.store(true, Ordering::Relaxed);
            }
        }
        if nograv {
            native(SET_PED_GRAVITY, &[h[0], h[1], 0]);
        }
        if (move_rate - 1.0).abs() > f32::EPSILON {
            native(
                SET_PED_MOVE_RATE_OVERRIDE,
                &[h[0], h[1], f32bits(move_rate)],
            );
        }
        if no_key {
            if let Some(v) = native(GET_VEHICLE_PED_IS_USING, &[h[0], h[1], 0])
                .map(|r| [r[0], r[1]])
                .filter(|v| v[0] != 0)
            {
                native(SET_VEHICLE_DOORS_LOCKED, &[v[0], v[1], 1]);
                native(NO_KEY_A, &[v[0], v[1], 0]);
                native(NO_KEY_B, &[v[0], v[1], 0]);
            }
        }
        if six {
            native(SET_MAX_WANTED_LEVEL, &[6]);
        }
        if (dim || veh_gravity)
            && let Some(v) = native(GET_VEHICLE_PED_IS_USING, &[h[0], h[1], 0])
        {
            if dim {
                native(SET_VEHICLE_LIGHT_MULTIPLIER, &[v[0], v[1], f32bits(light)]);
            }
            if veh_gravity {
                native(SET_VEHICLE_GRAVITY, &[v[0], v[1], 0]);
            }
        }
        if wanted_off && let Some(p) = native(GET_PLAYER_INDEX, &[]) {
            native(DISABLE_WANTED, &[p[0], 1]);
            native(POLICE_IGNORE_PLAYER, &[p[0], 1]);
        }
    });
    if six {
        crate::wanted::set_level(g, ped, 6);
    }
}

pub fn reset(g: &Game) {
    // These operations do not depend on the local ped and must be cancelled even
    // when the player is between characters or otherwise has no ped handle.
    if crate::mapfog::enabled()
        && let Err(error) = crate::mapfog::set(g, false)
    {
        crate::log!("map fog restore on reset failed: {error:?}");
    }
    *UNDO.lock().unwrap() = None;
    *COORD.lock().unwrap() = None;
    *ARMED.lock().unwrap() = None;
    let (speed, rain, wind, wind_dir) = (
        GAME_SPEED.swap(0, Ordering::Relaxed),
        RAIN.swap(0, Ordering::Relaxed),
        WIND.swap(0, Ordering::Relaxed),
        WIND_DIR.swap(0, Ordering::Relaxed),
    );
    let wanted_off = WANTED_OFF.swap(false, Ordering::Relaxed);
    let six_stars = SIX_STARS.swap(false, Ordering::Relaxed);
    HEALTH.store(100, Ordering::Relaxed);
    ARMOUR.store(0, Ordering::Relaxed);
    MINUTE.store(0, Ordering::Relaxed);
    if speed != 0 || rain != 0 || wind != 0 || wind_dir != 0 || wanted_off || six_stars {
        crate::scriptthread::call(move || {
            if speed != 0 {
                native(SET_TIME_SCALE, &[f32bits(1.0)]);
            }
            if rain != 0 {
                native(SET_RAIN, &[f32bits(RAINS[0])]);
            }
            if wind != 0 {
                native(SET_WIND_SPEED, &[f32bits(WIND_SPEEDS[0])]);
            }
            if wind_dir != 0 {
                native(SET_WIND_DIRECTION, &[f32bits(0.0)]);
            }
            if wanted_off && let Some(p) = native(GET_PLAYER_INDEX, &[]) {
                native(DISABLE_WANTED, &[p[0], 0]);
                native(POLICE_IGNORE_PLAYER, &[p[0], 0]);
            }
            if six_stars {
                native(SET_MAX_WANTED_LEVEL, &[6]);
            }
        });
    }
    let Some((_, h)) = ped_handles(g) else {
        for f in [
            &GHOST,
            &NO_GRAVITY,
            &NO_KEY,
            &DRUNK,
            &NO_COLLISION,
            &FOLLOW_CLOCK,
            &VEH_GRAVITY,
        ] {
            f.store(false, Ordering::Relaxed);
        }
        MOVE.store(2, Ordering::Relaxed);
        ACCURACY.store(50, Ordering::Relaxed);
        OPACITY.store(100, Ordering::Relaxed);
        SWEAT.store(0, Ordering::Relaxed);
        LIGHT.store(LT_DEFAULT, Ordering::Relaxed);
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
        crate::scriptthread::call(move || {
            native(SET_PED_MOVE_RATE_OVERRIDE, &[h[0], h[1], f32bits(1.0)])
        });
    }
    if ACCURACY.swap(50, Ordering::Relaxed) != 50 {
        crate::scriptthread::call(move || native(SET_PED_ACCURACY, &[h[0], h[1], 50]));
    }
    NO_KEY.store(false, Ordering::Relaxed);
    if OPACITY.swap(100, Ordering::Relaxed) != 100 {
        crate::scriptthread::call(move || native(SET_ENTITY_ALPHA, &[h[0], h[1], 255, 1]));
    }
    if DRUNK.swap(false, Ordering::Relaxed) {
        crate::scriptthread::call(move || {
            native(SET_PED_DRUNKNESS, &[h[0], h[1], 0, f32bits(0.0)])
        });
    }
    if SWEAT.swap(0, Ordering::Relaxed) != 0 {
        crate::scriptthread::call(move || native(SET_PED_SWEAT, &[h[0], h[1], f32bits(0.0)]));
    }
    if NO_COLLISION.swap(false, Ordering::Relaxed) {
        crate::scriptthread::call(move || native(SET_ENTITY_COLLISION, &[h[0], h[1], 1, 1, 1]));
    }
    FOLLOW_CLOCK.store(false, Ordering::Relaxed);
    if LIGHT.swap(LT_DEFAULT, Ordering::Relaxed) != LT_DEFAULT
        && let Some(veh) = current_vehicle()
    {
        crate::scriptthread::call(move || {
            native(
                SET_VEHICLE_LIGHT_MULTIPLIER,
                &[veh[0], veh[1], f32bits(1.0)],
            )
        });
    }
    if VEH_GRAVITY.swap(false, Ordering::Relaxed)
        && let Some(veh) = current_vehicle()
    {
        crate::scriptthread::call(move || native(SET_VEHICLE_GRAVITY, &[veh[0], veh[1], 1]));
    }
}

pub fn to_settings() -> String {
    format!(
        "move_rate={}\naccuracy={}\nghost={}\nno_gravity={}\nopacity={}\ndrunk={}\nsweat={}\nno_collision={}\nfollow_clock={}\nheadlight={}\nveh_gravity={}\n",
        MOVE.load(Ordering::Relaxed),
        ACCURACY.load(Ordering::Relaxed),
        u8::from(GHOST.load(Ordering::Relaxed)),
        u8::from(NO_GRAVITY.load(Ordering::Relaxed)),
        OPACITY.load(Ordering::Relaxed),
        u8::from(DRUNK.load(Ordering::Relaxed)),
        SWEAT.load(Ordering::Relaxed),
        u8::from(NO_COLLISION.load(Ordering::Relaxed)),
        u8::from(FOLLOW_CLOCK.load(Ordering::Relaxed)),
        LIGHT.load(Ordering::Relaxed),
        u8::from(VEH_GRAVITY.load(Ordering::Relaxed))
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
    if let Some(v) = get("opacity").and_then(|v| v.parse::<u32>().ok()) {
        OPACITY.store(v.min(100), Ordering::Relaxed);
    }
    DRUNK.store(get("drunk").as_deref() == Some("1"), Ordering::Relaxed);
    if let Some(v) = get("sweat").and_then(|v| v.parse::<u32>().ok()) {
        SWEAT.store(v.min(100), Ordering::Relaxed);
    }
    NO_COLLISION.store(
        get("no_collision").as_deref() == Some("1"),
        Ordering::Relaxed,
    );
    FOLLOW_CLOCK.store(
        get("follow_clock").as_deref() == Some("1"),
        Ordering::Relaxed,
    );
    if let Some(k) = get("headlight").and_then(|v| v.parse::<usize>().ok()) {
        LIGHT.store(k % LIGHTS.len(), Ordering::Relaxed);
    }
    VEH_GRAVITY.store(
        get("veh_gravity").as_deref() == Some("1"),
        Ordering::Relaxed,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_map_to_titles_and_help() {
        assert_eq!(FIRST, 241);
        assert_eq!(LAST - FIRST + 1, TITLES.len());
        assert_eq!(HELP.len(), TITLES.len());
        assert_eq!(
            (INPUT_ROW, STATUS_SECTION, COORDS_SECTION),
            (240, 38, 39),
            "the menu appends the two nested sections at these indexes"
        );
        assert!(
            TITLES
                .iter()
                .all(|t| t.is_empty() || !t.starts_with("Retired"))
        );
        assert!(HELP.iter().all(|h| !h.starts_with("Retired")));
        assert_eq!(crate::lang::english(|| label(246)), "Ghost mode: off");
        assert_eq!(crate::lang::english(|| label(252)), "Health: 100%");
        assert_eq!(crate::lang::english(|| label(254)), "Move rate: 1.00x");
        assert_eq!(crate::lang::english(|| label(267)), "Game speed: 1.00x");
        assert_eq!(crate::lang::english(|| label(271)), "Launch up");
        assert_eq!(crate::lang::english(|| label(272)), "Opacity: 100%");
        assert_eq!(crate::lang::english(|| label(274)), "Sweat: 0%");
        assert_eq!(slider(272), Some((Some(20), 21)));
        assert_eq!(slider(281), Some((Some(2), 6)));
        assert_eq!(
            crate::lang::english(|| label(285)),
            "Squad order: Follow me"
        );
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
}
