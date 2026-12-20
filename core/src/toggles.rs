// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::lang::tr;
use crate::scriptthread::{PLAYER_PED_ID, native};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT;

pub const NAMES: [&str; 51] = [
    "No reload",
    "No ragdoll",
    "No fall damage",
    "Infinite focus",
    "Explosion-proof",
    "People",
    "Traffic",
    "Unlimited nitrous",
    "Retired: more power",
    "Police ignore me",
    "Explosive ammo",
    "Invincible vehicle",
    "Auto-repair vehicle",
    "Always clean vehicle",
    "Slow motion",
    "Freeze time of day",
    "Fast health regen",
    "Everyone ignores me",
    "Stagger-proof",
    "Bulletproof",
    "Fireproof",
    "Infinite fuel",
    "No rain",
    "Noclip",
    "Weapons anywhere",
    "Lock relationship (max)",
    "Lock suspect stars",
    "Skip cutscenes",
    "Auto-skip checkpoint on fail",
    "First person",
    "No wallet limit",
    "Speedometer",
    "Fast run",
    "See-through me",
    "Aggressive traffic",
    "Free camera",
    "Hide HUD",
    "Fire ammo",
    "Super strength",
    "Fly (jetpack)",
    "Riot",
    "Anyone can die",
    "No black bars",
    "Vignette",
    "Infinite reserve ammo",
    "Focus slow motion",
    "Retired: no focus tint",
    "Enemy map blips",
    "Infinite general focus",
    "Bulletproof tyres",
    "No vehicle ejection",
];
pub(crate) const AMMO: usize = 0;
const RAGDOLL: usize = 1;
const FALL: usize = 2;
const FOCUS: usize = 3;
const PROOFS: usize = 4;
const GHOST: usize = 5;
const TRAFFIC: usize = 6;
const NITROUS: usize = 7;
pub const POWER: usize = 8;
const WANTED: usize = 9;
const EXPLOSIVE: usize = 10;
const CAR_GOD: usize = 11;
const CAR_FIX: usize = 12;
const CAR_CLEAN: usize = 13;
const SLOWMO: usize = 14;
const FREEZE: usize = 15;
pub const REGEN: usize = 16;
const IGNORED: usize = 17;
const STAGGER: usize = 18;
const BULLET: usize = 19;
const FIRE: usize = 20;
const FUEL: usize = 21;
const NO_RAIN: usize = 22;
pub const NOCLIP: usize = 23;
const ARMED: usize = 24;
pub const BOND: usize = 25;
const CRIME: usize = 26;
const SKIP: usize = 27;
const FAIL_SKIP: usize = 28;
pub(crate) const FIRST_PERSON: usize = 29;
pub const WALLET: usize = 30;
const SPEEDO: usize = 31;
pub const FAST_RUN: usize = 32;
const SEE_THROUGH: usize = 33;
pub const AGGRO: usize = 34;
const FREECAM: usize = 35;
const HIDE_HUD: usize = 36;
const FIRE_AMMO: usize = 37;
const STRENGTH: usize = 38;
pub const JETPACK: usize = 39;
pub const RIOT: usize = 40;
pub const ANYONE_DIES: usize = 41;
const NO_BARS: usize = 42;
pub const VIGNETTE_BIT: usize = 43;
const RESERVE: usize = 44;
pub const FOCUS_SLOW_BIT: usize = 45;
const NO_TINT: usize = 46;
pub(crate) const ENEMY_BLIPS: usize = 47;
/// The game's second focus meter (slot 1); `FOCUS` fills the first (slot 0), the bullet-time one.
const FOCUS2: usize = 48;
pub const BULLETPROOF_TYRES: usize = 49;
pub const NO_VEHICLE_EJECTION: usize = 50;
pub static DEV_OFF: AtomicU32 = AtomicU32::new(0);
pub const DEV_SPEEDO: u32 = 1;
pub const DEV_ALPHA: u32 = 2;
pub const DEV_TRAFFIC: u32 = 4;
pub const DEV_CAM: u32 = 8;
pub const DEV_HUD: u32 = 16;
pub const DEV_LOOT: u32 = 32;
pub const DEV_STRENGTH: u32 = 128;
pub const DEV_JET: u32 = 256;
pub const DEV_JIGGLE: u32 = 512;
pub const DEV_RIOT: u32 = 1024;
pub const DEV_DIE: u32 = 2048;
pub const DEV_BARS: u32 = 8192;
pub const DEV_VIGNETTE: u32 = 16384;
pub fn dev_off(bit: u32) -> bool {
    DEV_OFF.load(Ordering::Relaxed) & bit != 0
}
const GET_ENTITY_SPEED: u64 = 0x5ACC_207E_0494_5AEF;
const SET_ENTITY_ALPHA: u64 = 0xE261_8458_F208_96D4;
const RESET_ENTITY_ALPHA: u64 = 0xB886_2654_8BB4_610B;
const SEE_THROUGH_ALPHA: u64 = 110;
pub static SPEED: AtomicU32 = AtomicU32::new(0x7fc0_0000);
static TOP_SPEED: AtomicU32 = AtomicU32::new(0);
static GAME_FIRST_PERSON: AtomicBool = AtomicBool::new(false);
const GET_VEHICLE_ESTIMATED_MAX_SPEED: u64 = 0x6EAD_60F4_01AD_0CBB;
const IS_FIRST_PERSON_CAMERA_ACTIVE: u64 = 0xE391_F2AC_5DB3_E2CB;
const CAM_SETTINGS: u64 = 0x0507_3C20;
const CAM_REQUEST_VIEW: u64 = 0x041F_8D60;
const IS_IN_GAMEPLAY_CAM_VIEW_MODE: u64 = 0xBCEC_0400_5EA6_1048;
const CLEAR_GAMEPLAY_CAM_SCRIPT_STATE: u64 = 0x94C7_B901_D0D1_98CD;
const SET_GAMEPLAY_CAM_BASE_VIEW_MODE: u64 = 0x9A7E_E6A1_D666_1AD0;
static VIEW_MODE: AtomicU32 = AtomicU32::new(1);
pub static FIRST_PERSON_ON: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
/// Starts true so that a load lifts once: a build before this one may have left the ped limited or held.
static WALK_CAPPED: AtomicBool = AtomicBool::new(true);
static LAST_CAP: AtomicU32 = AtomicU32::new(u32::MAX);

/// The game keeps a ped's max move blend, and a script's hold on it, until told otherwise: see `pace`.
fn walk_cap(ped: [u64; 2], cap: Option<f32>) {
    let key = cap.map_or(0, |b| b as u32);
    if LAST_CAP.swap(key, Ordering::Relaxed) != key {
        crate::note!(
            "toggles: first-person pace limit {}",
            cap.map_or("off (sprint allowed)".to_string(), |b| format!("{b}"))
        );
    }
    if let Some(b) = cap {
        crate::pace::hold(ped, b);
    } else if WALK_CAPPED.load(Ordering::Relaxed) {
        crate::pace::lift(ped);
    }
    WALK_CAPPED.store(cap.is_some(), Ordering::Relaxed);
}
const IS_CUTSCENE_PLAYING: u64 = 0x5729_0336_25ED_A6F2;
const SET_CONTROL_VALUE_NEXT_FRAME: u64 = 0x045C_4FA1_175D_A798;
const INPUT_SKIP_CUTSCENE: u64 = 0xCDC4_E4E9;
static SCENE_AT: AtomicU64 = AtomicU64::new(0);
const IS_WEAPON_SELECTION_DISABLED: u64 = 0x1DCC_2C16_FEAF_F6BF;
const ENABLE_WEAPON_SELECTION: u64 = 0xF3EC_1BE5_8156_9450;
const DISABLE_PLAYER_FIRING: u64 = 0x2A06_0376_D68F_6D60;

const GET_PLAYER_INDEX: u64 = 0x26A8_372B_B81C_7A4F;
const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
const SET_PED_INFINITE_AMMO_CLIP: u64 = 0x4943_58BE_0455_E1F9;
const SET_PED_CAN_RAGDOLL: u64 = 0xA95A_B1D5_4ED7_C88F;
const SET_PLAYER_DEFENSE_TYPE_MODIFIER: u64 = 0x1AC0_32FA_6C0B_6635;
const SET_PED_FALL_DAMAGE_SCALE: u64 = 0x904A_2993_EA9F_3327;
const SET_SPECIAL_ABILITY_METER: u64 = 0x74C5_D2DA_F356_C98E;
const SET_ENTITY_PROOFS: u64 = 0x9076_F447_0511_F663;
const EXPLOSION_PROOF: u64 = 4;
const BULLET_PROOF: u64 = 1;
const FIRE_PROOF: u64 = 2;
const PED_DENSITY: [u64; 3] = [
    0x20E1_0293_D13A_DD21,
    0x1DF5_91DA_54F2_AAC0,
    0x5E3F_C767_85AA_9EBC,
];
const TRAFFIC_DENSITY: [u64; 3] = [
    0x03D8_4ECC_9F9C_8B14,
    0x6F1E_15F3_E06E_2BBB,
    0x48E2_4B32_73B0_167D,
];
const SET_RANDOM_TRAINS: u64 = 0x817D_5675_EEA9_3911;
const HAS_NITROUS: u64 = 0xCAC4_3A3D_F623_52DD;
const FIT_NITROUS: u64 = 0xF8D9_720A_B963_3C40;
const SET_NITROUS_LEVEL: u64 = 0xF860_8BD9_6BB7_A1E7;
const SET_FIRE_AMMO: u64 = 0x080F_FE81_EDA3_499E;
const ABSOLVE_PED_BY_FACTION: u64 = 0xF617_1953_0675_1EC8;
const SET_WANTED_ACTION_INHIBITED: u64 = 0xC6E0_04E4_798B_2EC7;
const SET_ENTITY_INVINCIBLE: u64 = 0x3BD9_0347_5A3C_78C9;
const SET_VEHICLE_FIXED: u64 = 0x562E_51A9_867E_ED7D;
const GET_VEHICLE_ENGINE_HEALTH: u64 = 0xBC4D_DF7E_6F24_0053;
const GET_VEHICLE_BODY_HEALTH: u64 = 0x81CC_3E91_BDEE_C47A;
const GET_VEHICLE_PETROL_TANK_HEALTH: u64 = 0x92AF_6741_E1A5_64CA;
const SET_VEHICLE_ENGINE_HEALTH: u64 = 0x74B9_AB10_7423_A466;
const SET_VEHICLE_BODY_HEALTH: u64 = 0x0D73_985F_AA33_551B;
const SET_VEHICLE_PETROL_TANK_HEALTH: u64 = 0x1C41_36B3_954D_6E71;
const SET_VEHICLE_DIRT_LEVEL: u64 = 0x116E_A2F5_8A73_CB9F;
const SET_VEHICLE_MUD_LEVEL: u64 = 0x9B34_CD75_B2EA_1B68;
const SET_INTERIOR_DIRT_LEVEL: u64 = 0x5575_CDEB_38C8_B5A0;
const SET_VEHICLE_WET_LEVEL: u64 = 0x9042_E078_A554_4F60;
const TRIGGER_LOCALIZED_DIRT_AT_COORD: u64 = 0xB9B3_74CC_2F03_0170;
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const RESET_ALL_VEHICLE_DIRT: u64 = 0x64F3_F111_0638_A77E;
const REMOVE_DECALS_FROM_VEHICLE: u64 = 0x28D1_EA2E_EAD3_4512;
const SET_VEHICLE_STRONG: u64 = 0x3607_7FC2_54CE_AAEA;
const SET_VEHICLE_TYRES_CAN_BURST: u64 = 0xCAEF_901A_142F_5B16;
const SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE: u64 = 0xE4B8_83B7_859A_CA96;
const IS_PED_ON_ANY_BIKE: u64 = 0x94C7_4948_338D_2A83;
const GET_VEHICLE_CLASS: u64 = 0xB9A1_D69F_41F0_839E;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
static PROTECTED_RIDER: std::sync::Mutex<Option<[u64; 2]>> = std::sync::Mutex::new(None);
const IS_VEHICLE_TYRE_BURST: u64 = 0x0522_993D_5719_2214;
const SET_TIME_SCALE: u64 = 0xAF7A_B7A9_697D_509F;
const PAUSE_CLOCK: u64 = 0x6D40_C881_B2E5_A6F3;
const SET_EVERYONE_IGNORE_PLAYER: u64 = 0x76DA_47AD_CB9C_F589;
const GET_ENTITY_ROTATION: u64 = 0x3CD3_4B70_1F63_5079;
const SET_ENTITY_ROTATION: u64 = 0x0121_BBE1_6337_CEB2;
const SET_VEHICLE_ON_GROUND_PROPERLY: u64 = 0xFE1F_80AD_8D9C_CCDA;
const SET_VEHICLE_FORWARD_SPEED: u64 = 0x60ED_0918_0606_D50B;
const SET_PETROL_LEVEL_FRACTION: u64 = 0x27AF_2B2C_B362_AC7B;
const GET_PETROL_CAPACITY_AND_LEVEL: u64 = 0x9D38_25FF_88C2_ACF0;
const SET_WEATHER_TYPE: u64 = 0x01F6_A4A5_A6E8_B0E5;
const SET_WEATHER_TYPE_FROZEN: u64 = 0x247E_EB50_28B5_3208;
const CLEAR_WEATHER_TYPE_PERSIST: u64 = 0xECE1_B516_27A2_01A3;
const CLEAR_OVERRIDE_WEATHER: u64 = 0x9001_C33C_7F5C_670E;
const GET_RAIN_LEVEL: u64 = 0x3ECF_DDB4_6CE4_A0B3;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WeatherType {
    pub id: &'static str,
    pub label: &'static str,
    pub group: u8,
}

include!("weather_catalog.rs");

pub const WEATHER_COUNT: usize = WEATHER_TYPES.len() + 1; // index 0 hands control back to the game

pub fn weather_label(index: usize) -> &'static str {
    if index == 0 {
        "Game"
    } else {
        WEATHER_TYPES
            .get(index - 1)
            .map_or("Game", |weather| weather.label)
    }
}

pub(crate) fn weather_rows_for_group(group: u8) -> Vec<usize> {
    WEATHER_TYPES
        .iter()
        .enumerate()
        .filter_map(|(index, weather)| (weather.group == group).then_some(index))
        .collect()
}
pub static WEATHER: AtomicU32 = AtomicU32::new(0);
pub const LEVELS: [f32; 4] = [1.0, 0.5, 0.25, 0.0];
pub static LEVEL: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
const SET_RAGDOLL_BLOCKING_FLAGS: u64 = 0x988D_727B_D996_A138;
const CLEAR_RAGDOLL_BLOCKING_FLAGS: u64 = 0x302F_F5B4_2792_EFE0;
const SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT: u64 = 0x16F5_45DA_2066_C11A;
const ALL_RAGDOLL_BLOCKS: u64 = 0x2_F7F7;
const SET_EXPLOSIVE_AMMO: u64 = 0xFC2F_B742_A0E6_A6F3;

const NITROUS_KIT: u64 = 0x587B_20F4;
const FALL_DAMAGE_TYPE: u64 = 10;
const FALL_SCALE_DEFAULT: f32 = 15.0;
const SLOWMO_SCALE: f32 = 0.4;
const IS_SPECIAL_ABILITY_ACTIVE: u64 = 0x8256_9A0F_4E9D_DC34;
const SET_PED_AMMO_BY_TYPE: u64 = 0xEE18_9281_A02E_1E0F;
const AMMO_TYPES: [u32; 17] = [
    0x743D_4F54,
    0x0D05_319F,
    0x6C7D_23B8,
    0x9008_3D3B,
    0x4C98_087B,
    0xF84B_15C2,
    0x6435_6159,
    0x8328_416B,
    0x57BD_498F,
    0x6AA1_343F,
    0x6D31_94F3,
    0x2144_350E,
    0x5633_F9D5,
    0x785B_097B,
    0x7BCB_8955,
    0x7EE6_CAA1,
    0x9AAA_64AC,
];
const RESERVE_FILL: u64 = 9999;
/// The game takes the slowest time scale any script asks for, so these only deepen its own focus slow motion.
pub const FOCUS_SLOWS: [(&str, f32); 5] = [
    ("Game's own", 1.0),
    ("Stronger", 0.3),
    ("Much stronger", 0.2),
    ("Very strong", 0.12),
    ("Near frozen", 0.05),
];
pub static FOCUS_SLOW: AtomicU32 = AtomicU32::new(0);
static FOCUS_SLOWED: AtomicBool = AtomicBool::new(false);

pub const FLIP: u32 = 1;
pub const BOOST: u32 = 2;
pub const REFUEL: u32 = 4;
pub const FILTHY: u32 = 8;
static ONCE: AtomicU32 = AtomicU32::new(0);

pub fn in_vehicle() -> bool {
    crate::scriptthread::call(|| {
        let p = native(PLAYER_PED_ID, &[])?;
        native(GET_VEHICLE_PED_IS_USING, &[p[0], p[1], 0]).map(|r| r[0] != 0)
    })
    .flatten()
    .unwrap_or(false)
}

pub fn once(what: u32) {
    ONCE.fetch_or(what, Ordering::Relaxed);
}

static ON: AtomicU64 = AtomicU64::new(0);
static DONE: AtomicU64 = AtomicU64::new(1 << EXPLOSIVE | 1 << FIRE_AMMO);
static NEXT_SLOW: AtomicU64 = AtomicU64::new(0);

pub fn is_on(i: usize) -> bool {
    i < NAMES.len() && ON.load(Ordering::Relaxed) >> i & 1 == 1
}

pub fn toggle(i: usize) -> bool {
    if i >= NAMES.len() {
        return false;
    }
    ON.fetch_xor(1 << i, Ordering::Relaxed) >> i & 1 == 0
}

fn f(x: f32) -> u64 {
    u64::from(x.to_bits())
}

fn ent(id: u64, h: [u64; 2], rest: &[u64]) {
    native(id, &[&h[..], rest].concat());
}

fn vehicle_needs_repair(vehicle: [u64; 2]) -> bool {
    [
        GET_VEHICLE_ENGINE_HEALTH,
        GET_VEHICLE_BODY_HEALTH,
        GET_VEHICLE_PETROL_TANK_HEALTH,
    ]
    .iter()
    .any(|&id| {
        native(id, &vehicle)
            .is_some_and(|r| crate::player::vehicle_health_is_damaged(f32::from_bits(r[0] as u32)))
    }) || (0..8u64).any(|tyre| {
        native(IS_VEHICLE_TYRE_BURST, &[vehicle[0], vehicle[1], tyre, 0])
            .is_some_and(|r| r[0] & 0xff != 0)
    })
}

fn repair_vehicle(vehicle: [u64; 2]) {
    ent(SET_VEHICLE_FIXED, vehicle, &[]);
    for id in [
        SET_VEHICLE_ENGINE_HEALTH,
        SET_VEHICLE_BODY_HEALTH,
        SET_VEHICLE_PETROL_TANK_HEALTH,
    ] {
        ent(id, vehicle, &[f(1000.0)]);
    }
    ent(SET_VEHICLE_DIRT_LEVEL, vehicle, &[f(0.0)]);
}

fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

fn slow_due() -> bool {
    let now = now_ms();
    if now < NEXT_SLOW.load(Ordering::Relaxed) {
        return false;
    }
    NEXT_SLOW.store(
        now + Duration::from_secs(1).as_millis() as u64,
        Ordering::Relaxed,
    );
    true
}

struct Ctx {
    ped: [u64; 2],
    player: u64,
    veh: Option<[u64; 2]>,
    proofs: u64,
}

fn level(k: usize) -> f32 {
    LEVELS[LEVEL[k].load(Ordering::Relaxed) as usize % LEVELS.len()]
}

pub fn cycle_level(k: usize) -> String {
    let n = (LEVEL[k].load(Ordering::Relaxed) + 1) % LEVELS.len() as u32;
    set_level(k, n);
    level_label(k)
}

pub fn prev_level(k: usize) -> String {
    let n = LEVELS.len() as u32;
    set_level(k, (LEVEL[k].load(Ordering::Relaxed) + n - 1) % n);
    level_label(k)
}

pub fn set_level(k: usize, n: u32) {
    LEVEL[k].store(n % LEVELS.len() as u32, Ordering::Relaxed);
    let bit = 1 << [GHOST, TRAFFIC][k];
    if n % LEVELS.len() as u32 == 0 {
        ON.fetch_and(!bit, Ordering::Relaxed)
    } else {
        ON.fetch_or(bit, Ordering::Relaxed)
    };
}

pub fn level_label(k: usize) -> String {
    format!(
        "{}: {:.0}%",
        tr(NAMES[[GHOST, TRAFFIC][k]]),
        level(k) * 100.0
    )
}

fn clear_sky() {
    native(
        SET_WEATHER_TYPE,
        &[
            u64::from(crate::garage::joaat("am_clear")),
            1,
            1,
            0,
            f(0.0),
            0,
            1,
        ],
    );
    native(SET_WEATHER_TYPE_FROZEN, &[1]);
}

pub fn next_weather() -> String {
    let i = (WEATHER.load(Ordering::Relaxed) as usize + 1) % WEATHER_COUNT;
    WEATHER.store(i as u32, Ordering::Relaxed);
    set_weather(i)
}

pub fn prev_weather() -> String {
    let n = WEATHER_COUNT;
    let i = (WEATHER.load(Ordering::Relaxed) as usize + n - 1) % n;
    WEATHER.store(i as u32, Ordering::Relaxed);
    set_weather(i)
}

pub fn set_weather(i: usize) -> String {
    let index = i % WEATHER_COUNT;
    WEATHER.store(index as u32, Ordering::Relaxed);
    if index == 0 {
        crate::keep_weather::release_for_game_selection();
    }
    let name = weather_label(index);
    let ty = index.checked_sub(1).and_then(|i| WEATHER_TYPES.get(i));
    crate::scriptthread::call(move || {
        if let Some(ty) = ty {
            native(
                SET_WEATHER_TYPE,
                &[
                    u64::from(crate::garage::joaat(ty.id)),
                    1,
                    1,
                    0,
                    f(0.0),
                    0,
                    1,
                ],
            );
            native(SET_WEATHER_TYPE_FROZEN, &[1]);
        } else {
            native(SET_WEATHER_TYPE_FROZEN, &[0]);
            native(CLEAR_WEATHER_TYPE_PERSIST, &[]);
            native(CLEAR_OVERRIDE_WEATHER, &[]);
        }
        let now = native(0x09D5_557C_AEFD_E2C9, &[]).map_or(0, |r| r[0] as u32);
        if ty.is_none()
            || ty.is_some_and(|weather| now == crate::garage::joaat(weather.id))
            || ty.is_some_and(|weather| weather.id == "thunderstorm" && now == 0xfa4d_667f)
        {
            format!("weather: {name}")
        } else {
            format!("weather: {name} did not take ({now:#x})")
        }
    })
    .unwrap_or_else(|| "script thread not ready".into())
}

pub fn gauge() -> Option<(f32, f32)> {
    let s = f32::from_bits(SPEED.load(Ordering::Relaxed));
    let top = f32::from_bits(TOP_SPEED.load(Ordering::Relaxed)) * 3.6;
    let fp = FIRST_PERSON_ON.load(Ordering::Relaxed) || GAME_FIRST_PERSON.load(Ordering::Relaxed);
    (is_on(SPEEDO) && s.is_finite() && !fp).then(|| (s * 3.6, dial_top(top.max(s * 3.6))))
}

fn dial_top(kmh: f32) -> f32 {
    [160.0, 200.0, 260.0, 320.0, 400.0]
        .into_iter()
        .find(|&m| m >= kmh * 1.05)
        .unwrap_or(400.0)
}

fn tank(v: [u64; 2]) -> Option<(f32, f32)> {
    let (mut cap, mut lvl) = (0f32, 0f32);
    native(
        GET_PETROL_CAPACITY_AND_LEVEL,
        &[
            v[0],
            v[1],
            &mut cap as *mut f32 as u64,
            &mut lvl as *mut f32 as u64,
        ],
    )?;
    Some((lvl, cap))
}

pub fn fuel() -> Option<String> {
    crate::scriptthread::call(|| {
        let p = native(PLAYER_PED_ID, &[])?;
        let v = native(GET_VEHICLE_PED_IS_USING, &[p[0], p[1], 0]).filter(|r| r[0] != 0)?;
        tank([v[0], v[1]]).map(|(l, c)| format!("{l:.1} / {c:.1}"))
    })
    .flatten()
}

pub fn bits() -> u64 {
    ON.load(Ordering::Relaxed)
}

pub fn set_bits(b: u64) {
    ON.store(
        b & ((1 << NAMES.len()) - 1)
            & !(1 << FREECAM)
            & !(1 << POWER)
            & !(1 << NO_TINT)
            & !(1 << JETPACK)
            & !(1 << RIOT)
            & !(1 << ANYONE_DIES),
        Ordering::Relaxed,
    );
}

fn tyres_can_burst(bulletproof: bool, vehicle_god: bool) -> bool {
    !bulletproof && !vehicle_god
}

fn bike_vehicle_class(class: u32) -> bool {
    matches!(class, 8 | 13)
}

fn should_prevent_vehicle_ejection(
    enabled: bool,
    on_bike: bool,
    vehicle_class: Option<u32>,
) -> bool {
    enabled && (on_bike || vehicle_class.is_some_and(bike_vehicle_class))
}

fn update_vehicle_ejection(c: &Ctx, enabled: bool) {
    let on_bike = native(IS_PED_ON_ANY_BIKE, &c.ped).is_some_and(|r| r[0] & 0xff != 0);
    let vehicle_class = c
        .veh
        .and_then(|vehicle| native(GET_VEHICLE_CLASS, &vehicle).map(|r| r[0] as u32));
    let protect = should_prevent_vehicle_ejection(enabled, on_bike, vehicle_class);
    let previous = *PROTECTED_RIDER.lock().unwrap();

    if let Some(old) = previous
        && old != c.ped
        && old[0] != 0
        && native(DOES_ENTITY_EXIST, &old).is_some_and(|r| r[0] & 0xff != 0)
    {
        native(SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE, &[old[0], old[1], 0]);
    }

    if protect {
        native(SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE, &[c.ped[0], c.ped[1], 1]);
        *PROTECTED_RIDER.lock().unwrap() = Some(c.ped);
    } else {
        if previous == Some(c.ped) {
            native(SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE, &[c.ped[0], c.ped[1], 0]);
        }
        *PROTECTED_RIDER.lock().unwrap() = None;
    }
}

fn law() -> u64 {
    u64::from(crate::garage::joaat("law"))
}

fn apply(i: usize, c: &Ctx, first: bool, slow: bool) {
    let sticky = first || slow;
    match i {
        AMMO if sticky => ent(SET_PED_INFINITE_AMMO_CLIP, c.ped, &[1]),
        RAGDOLL if sticky => ent(SET_PED_CAN_RAGDOLL, c.ped, &[0]),
        FALL if sticky => {
            native(
                SET_PLAYER_DEFENSE_TYPE_MODIFIER,
                &[c.player, FALL_DAMAGE_TYPE, f(0.0)],
            );
            ent(SET_PED_FALL_DAMAGE_SCALE, c.ped, &[f(-1.0)]);
        }
        ARMED => {
            if native(IS_WEAPON_SELECTION_DISABLED, &[c.ped[0], c.ped[1], 0])
                .is_some_and(|r| r[0] & 0xff != 0)
            {
                ent(ENABLE_WEAPON_SELECTION, c.ped, &[0]);
            }
            native(DISABLE_PLAYER_FIRING, &[c.player, 0]);
        }
        CRIME if first => {
            crate::wanted::CRIME_LOCK.store(crate::wanted::crime_tier(c.ped), Ordering::Relaxed)
        }
        CRIME if sticky => {
            let want = crate::wanted::CRIME_LOCK.load(Ordering::Relaxed);
            if crate::wanted::crime_tier(c.ped) != want {
                crate::wanted::set_crime_tier(c.ped, want);
            }
        }
        SKIP => skip_cutscene(),
        FAIL_SKIP => crate::mission::fail_tick(c.ped),
        FIRST_PERSON => {
            if first {
                let m = (0..3).find(|&m| {
                    native(IS_IN_GAMEPLAY_CAM_VIEW_MODE, &[m]).is_some_and(|r| r[0] & 0xff != 0)
                });
                let m = m.filter(|&m| m != 2).unwrap_or(1) as u32;
                VIEW_MODE.store(m, Ordering::Relaxed);
                FIRST_PERSON_ON.store(true, Ordering::Relaxed);
                crate::note!("toggles: first person on");
            }
        }
        FOCUS => ent(SET_SPECIAL_ABILITY_METER, c.ped, &[0, f(1.0)]),
        FOCUS2 => crate::focus::fill_second(c.ped),
        PROOFS | BULLET | FIRE if sticky => ent(SET_ENTITY_PROOFS, c.ped, &[c.proofs, 0]),
        FUEL if slow => c
            .veh
            .into_iter()
            .for_each(|v| ent(SET_PETROL_LEVEL_FRACTION, v, &[f(1.0)])),
        NO_RAIN if first => clear_sky(),
        NO_RAIN
            if slow
                && native(GET_RAIN_LEVEL, &[])
                    .is_some_and(|r| f32::from_bits(r[0] as u32) > 0.01) =>
        {
            clear_sky()
        }
        GHOST => PED_DENSITY.iter().for_each(|&id| {
            native(id, &[f(level(0))]);
        }),
        TRAFFIC => {
            TRAFFIC_DENSITY.iter().for_each(|&id| {
                native(id, &[f(level(1))]);
            });
            if sticky {
                native(SET_RANDOM_TRAINS, &[u64::from(level(1) > 0.0)]);
            }
        }
        NITROUS => {
            if let Some(v) = c.veh {
                if native(HAS_NITROUS, &v).is_none_or(|r| r[0] & 0xff == 0) {
                    ent(FIT_NITROUS, v, &[NITROUS_KIT]);
                }
                ent(SET_NITROUS_LEVEL, v, &[f(1.0)]);
            }
        }
        FIRE_AMMO if sticky => {
            native(SET_FIRE_AMMO, &[c.player, 1]);
        }
        WANTED if sticky => {
            ent(ABSOLVE_PED_BY_FACTION, c.ped, &[law(), 1]);
            ent(SET_WANTED_ACTION_INHIBITED, c.ped, &[1]);
        }
        EXPLOSIVE if sticky => {
            native(SET_EXPLOSIVE_AMMO, &[c.player, 1]);
        }
        CAR_GOD if sticky => c.veh.into_iter().for_each(|v| {
            ent(SET_ENTITY_INVINCIBLE, v, &[1]);
            ent(SET_VEHICLE_STRONG, v, &[1]);
            ent(
                SET_VEHICLE_TYRES_CAN_BURST,
                v,
                &[u64::from(tyres_can_burst(is_on(BULLETPROOF_TYRES), true))],
            );
        }),
        BULLETPROOF_TYRES if sticky => c.veh.into_iter().for_each(|v| {
            ent(
                SET_VEHICLE_TYRES_CAN_BURST,
                v,
                &[u64::from(tyres_can_burst(true, is_on(CAR_GOD)))],
            );
        }),
        NO_VEHICLE_EJECTION => update_vehicle_ejection(c, true),
        SLOWMO => {
            native(SET_TIME_SCALE, &[f(SLOWMO_SCALE)]);
        }
        FREEZE if first => {
            native(PAUSE_CLOCK, &[1, 0]);
        }
        REGEN => {}
        IGNORED if sticky => ent(SET_EVERYONE_IGNORE_PLAYER, c.ped, &[1]),
        STAGGER if sticky => {
            ent(SET_RAGDOLL_BLOCKING_FLAGS, c.ped, &[ALL_RAGDOLL_BLOCKS]);
            ent(SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT, c.ped, &[0]);
        }
        SPEEDO => {
            let car = c.veh.filter(|_| !dev_off(DEV_SPEEDO));
            let v = car.and_then(|v| native(GET_ENTITY_SPEED, &v));
            SPEED.store(
                v.map_or(f32::NAN, |r| f32::from_bits(r[0] as u32))
                    .to_bits(),
                Ordering::Relaxed,
            );
            if let Some(car) = car {
                if sticky {
                    TOP_SPEED.store(
                        native(GET_VEHICLE_ESTIMATED_MAX_SPEED, &car).map_or(0, |r| r[0] as u32),
                        Ordering::Relaxed,
                    );
                }
                GAME_FIRST_PERSON.store(
                    native(IS_FIRST_PERSON_CAMERA_ACTIVE, &[1, 0, 0])
                        .is_some_and(|r| r[0] & 0xff != 0),
                    Ordering::Relaxed,
                );
            }
        }
        SEE_THROUGH if sticky && !dev_off(DEV_ALPHA) => {
            ent(SET_ENTITY_ALPHA, c.ped, &[SEE_THROUGH_ALPHA, 0])
        }
        FREECAM => free_cam(c, first),
        STRENGTH if !dev_off(DEV_STRENGTH) => strength(c),
        JETPACK if !dev_off(DEV_JET) => jetpack(c, sticky),
        HIDE_HUD if !dev_off(DEV_HUD) => {
            native(PHOTO_MODE_THIS_FRAME, &[]);
        }
        NO_BARS if !dev_off(DEV_BARS) => no_bars(),
        VIGNETTE_BIT => vignette(!dev_off(DEV_VIGNETTE)),
        RESERVE if first || slow => AMMO_TYPES.iter().for_each(|&h| {
            ent(
                SET_PED_AMMO_BY_TYPE,
                c.ped,
                &[u64::from(h), RESERVE_FILL, 0],
            )
        }),
        FOCUS_SLOW_BIT => focus_slow(c),
        CAR_FIX if slow => c
            .veh
            .into_iter()
            .filter(|&v| vehicle_needs_repair(v))
            .for_each(repair_vehicle),
        CAR_CLEAN if sticky => c.veh.into_iter().for_each(|v| {
            ent(RESET_ALL_VEHICLE_DIRT, v, &[]);
            ent(REMOVE_DECALS_FROM_VEHICLE, v, &[]);
            for id in [
                SET_VEHICLE_DIRT_LEVEL,
                SET_VEHICLE_MUD_LEVEL,
                SET_INTERIOR_DIRT_LEVEL,
                SET_VEHICLE_WET_LEVEL,
            ] {
                ent(id, v, &[f(0.0)]);
            }
        }),
        _ => {}
    }
}

fn focus_active(ped: [u64; 2]) -> bool {
    native(IS_SPECIAL_ABILITY_ACTIVE, &[ped[0], ped[1], 0]).is_some_and(|r| r[0] & 0xff != 0)
}

fn focus_slow(c: &Ctx) {
    let scale = FOCUS_SLOWS[FOCUS_SLOW.load(Ordering::Relaxed) as usize % FOCUS_SLOWS.len()].1;
    if scale < 1.0 && focus_active(c.ped) {
        native(SET_TIME_SCALE, &[f(scale)]);
        FOCUS_SLOWED.store(true, Ordering::Relaxed);
    } else {
        focus_slow_off();
    }
}

fn focus_slow_off() {
    if FOCUS_SLOWED.swap(false, Ordering::Relaxed) {
        native(
            SET_TIME_SCALE,
            &[f(if is_on(SLOWMO) { SLOWMO_SCALE } else { 1.0 })],
        );
    }
}

pub fn set_reserve(on: bool) {
    if on {
        ON.fetch_or(1 << RESERVE, Ordering::Relaxed)
    } else {
        ON.fetch_and(!(1 << RESERVE), Ordering::Relaxed)
    };
}

pub fn set_focus_slow(k: usize) {
    let k = k % FOCUS_SLOWS.len();
    FOCUS_SLOW.store(k as u32, Ordering::Relaxed);
    if k == 0 {
        ON.fetch_and(!(1 << FOCUS_SLOW_BIT), Ordering::Relaxed)
    } else {
        ON.fetch_or(1 << FOCUS_SLOW_BIT, Ordering::Relaxed)
    };
}

pub fn step_focus_slow(fwd: bool) -> String {
    let n = FOCUS_SLOWS.len();
    set_focus_slow((FOCUS_SLOW.load(Ordering::Relaxed) as usize + if fwd { 1 } else { n - 1 }) % n);
    focus_slow_label()
}

pub fn focus_slow_label() -> String {
    let (name, v) = FOCUS_SLOWS[FOCUS_SLOW.load(Ordering::Relaxed) as usize % FOCUS_SLOWS.len()];
    if v < 1.0 {
        format!(
            "{}: {} ({:.0}% speed)",
            tr("Focus slow motion"),
            tr(name),
            v * 100.0
        )
    } else {
        format!("{}: {}", tr("Focus slow motion"), tr(name))
    }
}

fn skip_cutscene() {
    if !native(IS_CUTSCENE_PLAYING, &[]).is_some_and(|r| r[0] & 0xff != 0) {
        SCENE_AT.store(0, Ordering::Relaxed);
        return;
    }
    let now = now_ms();
    let at = match SCENE_AT.load(Ordering::Relaxed) {
        0 => {
            SCENE_AT.store(now, Ordering::Relaxed);
            crate::log!("toggles: cutscene playing, holding skip");
            now
        }
        t => t,
    };
    if (now - at) % 2500 < 2000 {
        native(
            SET_CONTROL_VALUE_NEXT_FRAME,
            &[0, INPUT_SKIP_CUTSCENE, f(1.0)],
        );
    }
}

pub fn request_view(state: u32) {
    let b = crate::scriptthread::game_base();
    unsafe {
        let get: unsafe extern "system" fn() -> u64 = std::mem::transmute(b + CAM_SETTINGS);
        let c = get();
        if c != 0 {
            let req: unsafe extern "system" fn(u64, u32) =
                std::mem::transmute(b + CAM_REQUEST_VIEW);
            req(c, state);
        }
    }
}

const LETTERBOX_OFF: u64 = 0x0323_8F10;
const LETTERBOX_KILL: u64 = 0x0801_2A29;

fn no_bars() {
    static OK: OnceLock<bool> = OnceLock::new();
    let b = crate::scriptthread::game_base();
    let ok = *OK.get_or_init(|| {
        let code = crate::mem::read::<[u8; 8]>(b + LETTERBOX_OFF);
        let ok = code.is_some_and(|c| {
            c[..2] == [0xc6, 0x05]
                && c[6..] == [1, 0xc3]
                && LETTERBOX_OFF + 7 + i32::from_le_bytes([c[2], c[3], c[4], c[5]]) as i64 as u64
                    == LETTERBOX_KILL
        });
        if !ok {
            crate::log!(
                "toggles: no black bars off, unexpected code at {:#x}",
                b + LETTERBOX_OFF
            );
        }
        ok
    });
    if ok {
        unsafe { ((b + LETTERBOX_KILL) as *mut u8).write_volatile(1) };
    }
}

const TC_TASK: u64 = 0x0049_4C90;
const TC_UPDATE: u64 = 0x052A_9590;
const TC_VIGNETTE: u64 = 0x0AB4_8D40 + 0x2E2 * 4;
const TC_TASK_CODE: [u8; 16] = [
    0x48, 0x83, 0xec, 0x28, 0xe8, 0xf7, 0x48, 0xe1, 0x04, 0xb0, 0x01, 0x48, 0x83, 0xc4, 0x28, 0xc3,
];
pub const VIGNETTES: [(&str, [f32; 4]); 8] = [
    ("Game", [0.0; 4]),
    ("Off", [0.0, 0.0, 0.0, 0.0]),
    ("Black", [0.0, 0.0, 0.0, 0.6]),
    ("Strong black", [0.0, 0.0, 0.0, 1.0]),
    ("Red", [1.0, 0.0, 0.0, 0.6]),
    ("Pink", [1.0, 0.173, 0.463, 0.6]),
    ("Cyan", [0.251, 0.933, 1.0, 0.6]),
    ("Orange", [1.0, 0.455, 0.024, 0.6]),
];
pub static VIGNETTE: AtomicU32 = AtomicU32::new(0);
const SLOT: usize = 0x80;
const PRESETS: usize = 0x90;
static VIGNETTE_AT: AtomicU64 = AtomicU64::new(0);
static VIGNETTE_SLOT: AtomicU64 = AtomicU64::new(0);
static VIGNETTE_FAILED: AtomicBool = AtomicBool::new(false);

pub fn set_vignette(k: usize) {
    let k = k % VIGNETTES.len();
    VIGNETTE.store(k as u32, Ordering::Relaxed);
    if k == 0 {
        ON.fetch_and(!(1 << VIGNETTE_BIT), Ordering::Relaxed)
    } else {
        ON.fetch_or(1 << VIGNETTE_BIT, Ordering::Relaxed)
    };
}

pub fn step_vignette(fwd: bool) -> String {
    let n = VIGNETTES.len();
    set_vignette((VIGNETTE.load(Ordering::Relaxed) as usize + if fwd { 1 } else { n - 1 }) % n);
    vignette_label()
}

pub fn vignette_label() -> String {
    format!(
        "{}: {}",
        tr("Vignette"),
        tr(VIGNETTES[VIGNETTE.load(Ordering::Relaxed) as usize % VIGNETTES.len()].0)
    )
}

fn vignette(on: bool) {
    if !on {
        return vignette_off();
    }
    let k = (VIGNETTE.load(Ordering::Relaxed) as usize % VIGNETTES.len()).max(1);
    if VIGNETTE_AT.load(Ordering::SeqCst) == 0 && !VIGNETTE_FAILED.load(Ordering::Relaxed) {
        let b = crate::scriptthread::game_base();
        let site = b + TC_TASK;
        let ok = crate::mem::read::<[u8; 16]>(site) == Some(TC_TASK_CODE)
            && crate::vmhook::patch_with(
                site,
                u64::from_le_bytes(TC_TASK_CODE[..8].try_into().unwrap()),
                |t, _| {
                    VIGNETTE_SLOT.store(t + SLOT as u64, Ordering::SeqCst);
                    vignette_stub(b, t, k)
                },
                3,
            );
        if ok {
            VIGNETTE_AT.store(site, Ordering::SeqCst);
            crate::log!(
                "toggles: vignette {} (timecycle task hooked)",
                VIGNETTES[k].0
            );
        } else {
            VIGNETTE_SLOT.store(0, Ordering::SeqCst);
            VIGNETTE_FAILED.store(true, Ordering::Relaxed);
            crate::log!("toggles: vignette stays the game's, unexpected code at {site:#x}");
        }
    }
    let slot = VIGNETTE_SLOT.load(Ordering::SeqCst);
    if slot != 0 {
        let t = slot - SLOT as u64;
        unsafe {
            (*(slot as *const AtomicU64)).store(t + (PRESETS + 16 * k) as u64, Ordering::SeqCst)
        };
    }
}

fn vignette_stub(b: u64, t: u64, k: usize) -> Vec<u8> {
    let mut c = vec![0x48, 0x83, 0xec, 0x28, 0x48, 0xb8];
    c.extend((b + TC_UPDATE).to_le_bytes());
    c.extend([0xff, 0xd0, 0x48, 0xb8]);
    c.extend((t + SLOT as u64).to_le_bytes());
    c.extend([0x48, 0x8b, 0x00, 0x0f, 0x10, 0x00, 0x48, 0xb8]);
    c.extend((b + TC_VIGNETTE).to_le_bytes());
    c.extend([0x0f, 0x11, 0x00, 0xb0, 0x01, 0x48, 0x83, 0xc4, 0x28, 0xc3]);
    c.resize(SLOT, 0xcc);
    c.extend((t + (PRESETS + 16 * k) as u64).to_le_bytes());
    c.resize(PRESETS, 0);
    c.extend(
        VIGNETTES
            .iter()
            .flat_map(|p| p.1)
            .flat_map(f32::to_le_bytes),
    );
    c
}

pub fn vignette_off() {
    let site = VIGNETTE_AT.swap(0, Ordering::SeqCst);
    if site != 0 {
        VIGNETTE_SLOT.store(0, Ordering::SeqCst);
        unsafe {
            crate::vmhook::store_code(
                site,
                u64::from_le_bytes(TC_TASK_CODE[..8].try_into().unwrap()),
            )
        };
        crate::log!("toggles: vignette back to the game's (timecycle task restored)");
    }
}

fn restore(i: usize, c: &Ctx) {
    match i {
        VIGNETTE_BIT => vignette_off(),
        FOCUS_SLOW_BIT => focus_slow_off(),
        AMMO => ent(SET_PED_INFINITE_AMMO_CLIP, c.ped, &[0]),
        RAGDOLL => ent(SET_PED_CAN_RAGDOLL, c.ped, &[1]),
        FALL => {
            ent(SET_PED_FALL_DAMAGE_SCALE, c.ped, &[f(FALL_SCALE_DEFAULT)]);
            native(
                SET_PLAYER_DEFENSE_TYPE_MODIFIER,
                &[c.player, FALL_DAMAGE_TYPE, f(1.0)],
            );
        }
        PROOFS | BULLET | FIRE => ent(SET_ENTITY_PROOFS, c.ped, &[c.proofs, 0]),
        NO_RAIN => {
            native(SET_WEATHER_TYPE_FROZEN, &[0]);
        }
        TRAFFIC => {
            native(SET_RANDOM_TRAINS, &[1]);
        }
        FIRE_AMMO => {
            native(SET_FIRE_AMMO, &[c.player, 0]);
        }
        WANTED => {
            ent(ABSOLVE_PED_BY_FACTION, c.ped, &[law(), 0]);
            ent(SET_WANTED_ACTION_INHIBITED, c.ped, &[0]);
        }
        EXPLOSIVE => {
            native(SET_EXPLOSIVE_AMMO, &[c.player, 0]);
        }
        CAR_GOD => c.veh.into_iter().for_each(|v| {
            ent(SET_ENTITY_INVINCIBLE, v, &[0]);
            ent(SET_VEHICLE_STRONG, v, &[0]);
            ent(
                SET_VEHICLE_TYRES_CAN_BURST,
                v,
                &[u64::from(tyres_can_burst(is_on(BULLETPROOF_TYRES), false))],
            );
        }),
        BULLETPROOF_TYRES => c.veh.into_iter().for_each(|v| {
            ent(
                SET_VEHICLE_TYRES_CAN_BURST,
                v,
                &[u64::from(tyres_can_burst(false, is_on(CAR_GOD)))],
            );
        }),
        NO_VEHICLE_EJECTION => update_vehicle_ejection(c, false),
        SLOWMO => {
            native(SET_TIME_SCALE, &[f(1.0)]);
        }
        FREEZE => {
            native(PAUSE_CLOCK, &[0, 0]);
        }
        REGEN => {}
        IGNORED => ent(SET_EVERYONE_IGNORE_PLAYER, c.ped, &[0]),
        FIRST_PERSON => {
            FIRST_PERSON_ON.store(false, Ordering::Relaxed);
            crate::note!("toggles: first person off");
            walk_cap(c.ped, None);
            native(CLEAR_GAMEPLAY_CAM_SCRIPT_STATE, &[]);
            // Mode 2 is first person (Larp's first_person may have held it when the mode was read): never put it back.
            let m = VIEW_MODE.load(Ordering::Relaxed);
            native(
                SET_GAMEPLAY_CAM_BASE_VIEW_MODE,
                &[u64::from(if m == 2 { 1 } else { m })],
            );
        }
        SPEEDO => SPEED.store(f32::NAN.to_bits(), Ordering::Relaxed),
        SEE_THROUGH => ent(RESET_ENTITY_ALPHA, c.ped, &[]),
        FREECAM => cam_off(),
        JETPACK => jet_off(c.ped),
        STAGGER => {
            ent(CLEAR_RAGDOLL_BLOCKING_FLAGS, c.ped, &[ALL_RAGDOLL_BLOCKS]);
            ent(SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT, c.ped, &[1]);
        }
        _ => {}
    }
}

/// First person moves at a jog with the stick fully pushed; this holds it to the third-person walk, and sprint
/// (held) still runs.
fn pace(c: &Ctx) {
    let sprint = crate::pad::buttons() & crate::hotkey::PAD_A != 0 || crate::pressed(VK_SHIFT);
    let fp = FIRST_PERSON_ON.load(Ordering::Relaxed);
    walk_cap(
        c.ped,
        (fp && c.veh.is_none() && !sprint).then_some(crate::pace::WALK),
    );
}

pub fn tick() {
    let (on, done) = (ON.load(Ordering::Relaxed), DONE.load(Ordering::Relaxed));
    if on == 0 && done == 0 && ONCE.load(Ordering::Relaxed) == 0 {
        return;
    }
    let Some(p) = native(PLAYER_PED_ID, &[]) else {
        return;
    };
    let ped = [p[0], p[1]];
    let player = native(GET_PLAYER_INDEX, &[]).map_or(0, |r| r[0]);
    let veh = native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0])
        .map(|r| [r[0], r[1]])
        .filter(|v| v[0] != 0);
    let proofs = [
        (PROOFS, EXPLOSION_PROOF),
        (BULLET, BULLET_PROOF),
        (FIRE, FIRE_PROOF),
    ]
    .iter()
    .filter(|(i, _)| on >> i & 1 == 1)
    .fold(0, |a, (_, b)| a | b);
    let c = Ctx {
        ped,
        player,
        veh,
        proofs,
    };
    pace(&c);
    let once = ONCE.swap(0, Ordering::Relaxed);
    if let Some(v) = c.veh {
        if once & FLIP != 0 {
            if let Some(r) = native(GET_ENTITY_ROTATION, &[v[0], v[1], 2]) {
                ent(SET_ENTITY_ROTATION, v, &[0, r[1] & 0xffff_ffff, 2, 1]);
            }
            ent(SET_VEHICLE_ON_GROUND_PROPERLY, v, &[0, 0, 0]);
        }
        if once & BOOST != 0 {
            ent(SET_VEHICLE_FORWARD_SPEED, v, &[f(45.0), 0]);
        }
        if once & FILTHY != 0 {
            for id in [
                SET_VEHICLE_DIRT_LEVEL,
                SET_VEHICLE_MUD_LEVEL,
                SET_INTERIOR_DIRT_LEVEL,
                SET_VEHICLE_WET_LEVEL,
            ] {
                ent(id, v, &[f(1.0)]);
            }
            if let Some(p) = native(GET_ENTITY_COORDS, &[v[0], v[1], 0]) {
                ent(
                    TRIGGER_LOCALIZED_DIRT_AT_COORD,
                    v,
                    &[p[0], p[1], f(10.0), 0],
                );
            }
            splatter(v);
        }
        if once & REFUEL != 0 {
            ent(SET_PETROL_LEVEL_FRACTION, v, &[f(1.0)]);
        }
    }
    if on >> NOCLIP & 1 == 1 {
        fly(&c);
    } else if done >> NOCLIP & 1 == 1 {
        land(c.ped);
    }
    let slow = slow_due();
    if slow {
        crate::pace::mend(
            c.ped,
            WALK_CAPPED.load(Ordering::Relaxed),
            *RUN_GAME.lock().unwrap(),
        );
    }
    if on & (1 << FOCUS | 1 << FOCUS2) != 0 {
        crate::focus::watch(c.ped, c.veh.is_some(), slow, *RUN_GAME.lock().unwrap());
    }
    for i in 0..NAMES.len() {
        let (want, have) = (on >> i & 1 == 1, done >> i & 1 == 1);
        if want {
            apply(i, &c, !have, slow);
        } else if have {
            restore(i, &c);
        }
    }
    DONE.store(on, Ordering::Relaxed);
}

const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
const GET_MODEL_DIMENSIONS: u64 = 0x2FAB_5818_2347_222A;
const GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS: u64 = 0x4F1E_D7B7_E766_0CD7;
const REQUEST_SCRIPTED_DECAL_TEXTURES: u64 = 0xC402_7749_4565_3AA1;
const ADD_DECAL_WITH_PARAMS: u64 = 0xD5FD_8059_A5AD_D7F7;
const DECALS: [u32; 14] = [
    0x1E52_3A91,
    0xDA59_3ADF,
    0xE460_02F3,
    0xA5FB_168A,
    0x6369_4EE5,
    0xD7D2_0E11,
    0x3F48_EE5B,
    0x49BB_48AC,
    0xFB7C_BAE9,
    0x94AD_7EE9,
    0xBF73_69A1,
    0x7549_1AE1,
    0x15C3_FB77,
    0x1E52_3A91,
];
const TINTS: [[f32; 3]; 4] = [
    [0.69, 0.518, 0.192],
    [0.35, 0.25, 0.15],
    [0.45, 0.38, 0.28],
    [0.25, 0.2, 0.14],
];

fn rnd() -> f32 {
    (crate::spawn::random() >> 40) as f32 / (1u64 << 24) as f32
}

fn vec_of(r: &[u64]) -> [f32; 3] {
    crate::scriptthread::to_v3(r)
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dims(e: [u64; 2]) -> Option<([f32; 3], [f32; 3])> {
    let m = native(GET_ENTITY_MODEL, &e)?[0];
    let (mut lo, mut hi) = ([0u64; 2], [0u64; 2]);
    native(
        GET_MODEL_DIMENSIONS,
        &[m, lo.as_mut_ptr() as u64, hi.as_mut_ptr() as u64],
    )?;
    Some((vec_of(&lo), vec_of(&hi)))
}

fn world(e: [u64; 2], local: [f32; 3]) -> [f32; 3] {
    let l = crate::scriptthread::v3(local);
    native(
        GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS,
        &[e[0], e[1], l[0], l[1]],
    )
    .map_or([0.0; 3], |r| vec_of(&r))
}

fn splatter(v: [u64; 2]) {
    let Some((lo, hi)) = dims(v) else { return };
    #[repr(C, align(16))]
    struct P([u8; 0x80]);
    for _ in 0..8 + crate::spawn::random() % 7 {
        let ty = DECALS[crate::spawn::random() as usize % DECALS.len()];
        let lerp = |a: f32, b: f32, k: f32| a + (b - a) * k;
        let (x, y, z) = (
            lerp(lo[0] * 0.9, hi[0] * 0.9, rnd()),
            lerp(lo[1] * 0.85, hi[1] * 0.85, rnd()),
            lerp(lo[2] + 0.2, hi[2] * 0.8, rnd()),
        );
        let (at, dir, side) = match crate::spawn::random() % 6 {
            0 => ([lo[0] - 0.2, y, z], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            1 => ([hi[0] + 0.2, y, z], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            2 => ([x, hi[1] + 0.2, z], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]),
            3 => ([x, lo[1] - 0.2, z], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
            4 => (
                [lo[0] - 0.2, y * 0.7, lo[2] + 0.3],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
            ),
            _ => (
                [x * 0.7, y * 0.7, hi[2] + 0.2],
                [0.0, 0.0, -1.0],
                [0.0, 1.0, 0.0],
            ),
        };
        let add = |a: [f32; 3], b: [f32; 3]| [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
        let p0 = world(v, at);
        let d = sub(world(v, add(at, dir)), p0);
        let s = sub(world(v, add(at, side)), p0);
        let size = lerp(0.5, 1.2, rnd());
        let tint = TINTS[crate::spawn::random() as usize % TINTS.len()];
        let mut p = P([0; 0x80]);
        let put = |p: &mut P, off: usize, x: &[f32]| {
            x.iter().enumerate().for_each(|(i, x)| {
                p.0[off + 4 * i..off + 4 * i + 4].copy_from_slice(&x.to_le_bytes())
            })
        };
        p.0[0..4].copy_from_slice(&ty.to_le_bytes());
        p.0[4..12].copy_from_slice(&v[0].to_le_bytes());
        p.0[12..20].copy_from_slice(&v[1].to_le_bytes());
        put(&mut p, 0x20, &p0);
        put(&mut p, 0x30, &d);
        put(&mut p, 0x40, &s);
        put(&mut p, 0x50, &[size, size * lerp(0.6, 1.0, rnd()), 2.5]);
        put(&mut p, 0x5C, &tint);
        put(&mut p, 0x68, &[1.0, -1.0, 1.0]);
        p.0[0x74] = 1;
        p.0[0x76] = 1;
        native(REQUEST_SCRIPTED_DECAL_TEXTURES, &[u64::from(ty)]);
        native(ADD_DECAL_WITH_PARAMS, &[p.0.as_ptr() as u64]);
    }
}

const GET_GAMEPLAY_CAM_ROT: u64 = 0xA7D6_A859_FDAD_2D4A;
const FREEZE_ENTITY_POSITION: u64 = 0x294E_68AB_8261_0485;
const SET_ENTITY_COLLISION: u64 = 0xF6BA_C473_0990_7DF6;
const SET_ENTITY_COORDS_NO_OFFSET: u64 = 0x53E2_5C7A_DC65_CCAE;
const SET_ENTITY_HEADING: u64 = 0xBA3B_9AE4_30D4_63F9;
const GET_GROUND_Z_AND_NORMAL: u64 = 0x9CE6_1954_D5D6_3565;
pub const FLY: [(&str, f32); 8] = [
    ("Crawl", 2.0),
    ("Slow", 4.0),
    ("Normal", 12.0),
    ("Quick", 20.0),
    ("Fast", 35.0),
    ("Faster", 60.0),
    ("Very fast", 90.0),
    ("Extreme", 150.0),
];
pub static FLY_SPEED: AtomicU32 = AtomicU32::new(2);
static FLYING: std::sync::Mutex<Option<[u64; 2]>> = std::sync::Mutex::new(None);

fn fly_speed() -> f32 {
    FLY[FLY_SPEED.load(Ordering::Relaxed) as usize % FLY.len()].1
}

pub fn fly_label() -> String {
    let (name, v) = FLY[FLY_SPEED.load(Ordering::Relaxed) as usize % FLY.len()];
    format!("{}: {} ({v} m/s)", tr("Noclip / fly speed"), tr(name))
}

pub fn prev_fly() -> String {
    let n = FLY.len() as u32;
    FLY_SPEED.store(
        (FLY_SPEED.load(Ordering::Relaxed) + n - 1) % n,
        Ordering::Relaxed,
    );
    fly_label()
}

pub fn cycle_fly() -> String {
    FLY_SPEED.store(
        (FLY_SPEED.load(Ordering::Relaxed) + 1) % FLY.len() as u32,
        Ordering::Relaxed,
    );
    fly_label()
}

fn hold(e: [u64; 2], on: bool) {
    ent(FREEZE_ENTITY_POSITION, e, &[u64::from(on)]);
    ent(SET_ENTITY_COLLISION, e, &[u64::from(!on), 0, 0]);
}

fn fly(c: &Ctx) {
    static LAST: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    let now = Instant::now();
    let dt = LAST
        .lock()
        .unwrap()
        .replace(now)
        .map_or(0.0, |t| (now - t).as_secs_f32())
        .min(0.1);
    let e = c.veh.unwrap_or(c.ped);
    let mut last = FLYING.lock().unwrap();
    if *last != Some(e) {
        if let Some(old) = *last {
            hold(old, false);
        }
        *last = Some(e);
    }
    hold(e, true);
    let Some(r) = native(GET_GAMEPLAY_CAM_ROT, &[2]) else {
        return;
    };
    let [pitch, _, yaw] = vec_of(&r).map(f32::to_radians);
    ent(SET_ENTITY_HEADING, e, &[f(yaw.to_degrees())]);
    let (fwd, right, up, boost) = crate::pad::movement();
    if fwd == 0.0 && right == 0.0 && up == 0.0 {
        return;
    }
    let step = fly_speed() * dt * if boost { 3.0 } else { 1.0 };
    let (f3, r3) = (
        [
            yaw.sin() * pitch.cos(),
            yaw.cos() * pitch.cos(),
            pitch.sin(),
        ],
        [yaw.cos(), -yaw.sin(), 0.0],
    );
    let Some(p) = native(GET_ENTITY_COORDS, &[e[0], e[1], 0]) else {
        return;
    };
    let p = vec_of(&p);
    let to: [f32; 3] = std::array::from_fn(|i| {
        p[i] + step * (f3[i] * fwd + r3[i] * right + if i == 2 { up } else { 0.0 })
    });
    let at = crate::scriptthread::v3(to);
    ent(
        SET_ENTITY_COORDS_NO_OFFSET,
        e,
        &[at[0], at[1], 0, 1, 1, f(-1.0)],
    );
}

fn land(ped: [u64; 2]) {
    let Some(e) = FLYING.lock().unwrap().take() else {
        return;
    };
    hold(e, false);
    let Some(p) = native(GET_ENTITY_COORDS, &[e[0], e[1], 0]) else {
        return;
    };
    let p = vec_of(&p);
    let ground = |from: f32| {
        let (mut z, mut n) = (0f32, [0u64; 2]);
        let at = crate::scriptthread::v3([p[0], p[1], from]);
        native(
            GET_GROUND_Z_AND_NORMAL,
            &[
                at[0],
                at[1],
                &mut z as *mut f32 as u64,
                n.as_mut_ptr() as u64,
            ],
        )
        .filter(|r| r[0] & 0xff != 0)
        .map(|_| z)
    };
    let Some(z) = ground(p[2] + 1.0).or_else(|| ground(1000.0)) else {
        return;
    };
    let lift = dims(e).map_or(1.0, |(lo, _)| -lo[2]) + 0.1;
    let at = crate::scriptthread::v3([p[0], p[1], z + lift]);
    ent(
        SET_ENTITY_COORDS_NO_OFFSET,
        e,
        &[at[0], at[1], 0, 1, 1, f(-1.0)],
    );
    if e != ped {
        ent(SET_VEHICLE_ON_GROUND_PROPERLY, e, &[0, 0, 0]);
    }
}

const PED_COMPONENT_51: u64 = 0x04DA_6540;
const PED_COMPONENT_51_CODE: [u8; 8] = [0x89, 0xc8, 0x25, 0x00, 0x00, 0x3e, 0x00, 0x3d];
const RUN_MULTIPLIER: u64 = 0x1C0;
const FAST_RUN_MULT: f32 = 1.5;
static RUN_HELD: std::sync::Mutex<Option<(u64, f32)>> = std::sync::Mutex::new(None);
static RUN_NEXT: AtomicU64 = AtomicU64::new(0);
static RUN_GAME: std::sync::Mutex<Option<crate::locate::Game>> = std::sync::Mutex::new(None);

fn run_slot(g: &crate::locate::Game) -> Option<u64> {
    let ped = crate::game::player_ped(g).ok()?;
    let id = crate::mem::read::<u32>(ped + 0x9c)?;
    let f = g.base + PED_COMPONENT_51;
    if crate::mem::read::<[u8; 8]>(f) != Some(PED_COMPONENT_51_CODE) {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Ordering::Relaxed) {
            crate::log!("toggles: fast run off, unexpected code at {f:#x}");
        }
        return None;
    }
    let comp = crate::gamethread::call(move || unsafe {
        std::mem::transmute::<u64, unsafe extern "system" fn(u32) -> u64>(f)(id)
    })?;
    crate::mem::ptr_ok(comp).then_some(comp + RUN_MULTIPLIER)
}

fn put_run(at: u64, v: f32) {
    crate::gamethread::call(move || unsafe { (at as *mut f32).write_unaligned(v) });
}

pub fn run_tick(g: &crate::locate::Game) {
    let now = now_ms();
    if now < RUN_NEXT.load(Ordering::Relaxed) {
        return;
    }
    RUN_NEXT.store(now + 1000, Ordering::Relaxed);
    *RUN_GAME.lock().unwrap() = Some(*g);
    if !is_on(FAST_RUN) {
        restore_run(g);
        return;
    }
    let Some(at) = run_slot(g) else { return };
    let Some(cur) = crate::mem::read::<f32>(at) else {
        return;
    };
    let mut held = RUN_HELD.lock().unwrap();
    if held.is_none_or(|(a, _)| a != at) {
        *held = Some((at, cur));
    }
    if cur != FAST_RUN_MULT {
        put_run(at, FAST_RUN_MULT);
    }
}

pub fn restore_run(g: &crate::locate::Game) {
    let Some((at, old)) = *RUN_HELD.lock().unwrap() else {
        return;
    };
    if run_slot(g) == Some(at) {
        put_run(at, old.clamp(0.0, 2.0));
    }
    *RUN_HELD.lock().unwrap() = None;
}

pub fn shutdown() {
    let g = *RUN_GAME.lock().unwrap();
    if let Some(g) = g {
        restore_run(&g);
    }
    if CAM.load(Ordering::Relaxed) != 0 {
        crate::scriptthread::call(cam_off);
    }
    if is_on(SEE_THROUGH) {
        crate::scriptthread::call(|| {
            native(PLAYER_PED_ID, &[]).map(|p| native(RESET_ENTITY_ALPHA, &[p[0], p[1]]))
        });
    }
    if DONE.load(Ordering::Relaxed) >> JETPACK & 1 == 1 {
        crate::scriptthread::call(|| native(PLAYER_PED_ID, &[]).map(|p| jet_off([p[0], p[1]])));
    }
}

const GET_MELEE_TARGET_FOR_PED: u64 = 0xED68_02C6_E75C_1611;
const HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY: u64 = 0xEEBC_5379_8491_8413;
const GET_ENTITY_HEALTH: u64 = 0x158C_3F08_7DC9_7878;
const SET_ENTITY_VELOCITY: u64 = 0x9169_2E90_E366_4484;
const APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS: u64 = 0xACCB_24C8_CE25_8313;
const SET_PED_GRAVITY: u64 = 0x4952_69F5_600B_B849;
const PUSH: f32 = 18.0;
const LIFT: f32 = 7.0;
static STRUCK: std::sync::Mutex<([u64; 2], u32)> = std::sync::Mutex::new(([0; 2], 0));

fn strength(c: &Ctx) {
    let Some(t) = native(GET_MELEE_TARGET_FOR_PED, &c.ped)
        .map(|r| [r[0], r[1]])
        .filter(|t| t[0] != 0)
    else {
        return;
    };
    let hp = native(GET_ENTITY_HEALTH, &t).map_or(0, |r| r[0] as u32);
    let mut s = STRUCK.lock().unwrap();
    let hit = s.0 == t && hp < s.1;
    *s = (t, hp);
    drop(s);
    if !hit
        || !native(
            HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY,
            &[t[0], t[1], c.ped[0], c.ped[1], 1, 1],
        )
        .is_some_and(|r| r[0] & 0xff != 0)
    {
        return;
    }
    let (Some(a), Some(b)) = (
        native(GET_ENTITY_COORDS, &[c.ped[0], c.ped[1], 0]),
        native(GET_ENTITY_COORDS, &[t[0], t[1], 0]),
    ) else {
        return;
    };
    let (a, b) = (vec_of(&a), vec_of(&b));
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let n = dx.hypot(dy).max(0.01);
    let v = crate::scriptthread::v3([dx / n * PUSH, dy / n * PUSH, LIFT]);
    ent(SET_PED_CAN_RAGDOLL, t, &[1]);
    ent(SET_ENTITY_VELOCITY, t, &v);
    ent(
        APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS,
        t,
        &[1, v[0], v[1], 0, 0, 1, 0],
    );
}

fn jetpack(c: &Ctx, sticky: bool) {
    if c.veh.is_some() || is_on(NOCLIP) {
        return;
    }
    if sticky {
        ent(SET_PED_GRAVITY, c.ped, &[0]);
        ent(SET_PED_CAN_RAGDOLL, c.ped, &[0]);
    }
    let Some(r) = native(GET_GAMEPLAY_CAM_ROT, &[2]) else {
        return;
    };
    let [pitch, _, yaw] = vec_of(&r).map(f32::to_radians);
    let (fwd, right, up, boost) = crate::pad::movement();
    let speed = fly_speed() * if boost { 3.0 } else { 1.0 };
    let (f3, r3) = (
        [
            yaw.sin() * pitch.cos(),
            yaw.cos() * pitch.cos(),
            pitch.sin(),
        ],
        [yaw.cos(), -yaw.sin(), 0.0],
    );
    let v: [f32; 3] = std::array::from_fn(|i| {
        speed * (f3[i] * fwd + r3[i] * right + if i == 2 { up } else { 0.0 })
    });
    if fwd != 0.0 {
        ent(SET_ENTITY_HEADING, c.ped, &[f(yaw.to_degrees())]);
    }
    ent(SET_ENTITY_VELOCITY, c.ped, &crate::scriptthread::v3(v));
}

fn jet_off(ped: [u64; 2]) {
    ent(SET_PED_GRAVITY, ped, &[1]);
    ent(SET_PED_CAN_RAGDOLL, ped, &[u64::from(!is_on(RAGDOLL))]);
}

const PHOTO_MODE_THIS_FRAME: u64 = 0x21A3_A404_2A77_F3DC;
const CREATE_CAMERA: u64 = 0x15B9_93B9_A832_0786;
const DEFAULT_SCRIPTED_CAMERA: u64 = 0x0192_86A9;
const SET_CAM_ACTIVE: u64 = 0x9EC7_FF37_78D6_A435;
const RENDER_SCRIPT_CAMS: u64 = 0x1B6B_D1B0_CCD7_EE98;
const SET_CAM_COORD: u64 = 0x611B_6219_0611_82BE;
const SET_CAM_ROT: u64 = 0xF528_78E6_9C20_597E;
const SET_CAM_FOV: u64 = 0x7726_2BD6_D899_91A6;
const DESTROY_CAM: u64 = 0x2802_AEBA_B198_1F49;
const SET_FOCUS_POS_AND_VEL: u64 = 0x99BA_BF1D_DA09_1077;
const CLEAR_FOCUS: u64 = 0x1B6C_1041_7933_5083;
const GET_GAMEPLAY_CAM_COORD: u64 = 0xF467_A691_A6AC_DFDF;
static CAM: AtomicU64 = AtomicU64::new(0);
static CAM_FOV: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(60);
static CAM_AT: std::sync::Mutex<([f32; 3], Option<[u64; 2]>)> =
    std::sync::Mutex::new(([0.0; 3], None));

fn free_cam(c: &Ctx, first: bool) {
    if dev_off(DEV_CAM) {
        return;
    }
    let mut cam = CAM.load(Ordering::Relaxed);
    if first || cam == 0 {
        let Some(at) = native(GET_GAMEPLAY_CAM_COORD, &[]).map(|r| vec_of(&r)) else {
            return;
        };
        cam =
            native(CREATE_CAMERA, &[DEFAULT_SCRIPTED_CAMERA, 0]).map_or(0, |r| r[0] & 0xffff_ffff);
        if cam == 0 || cam == 0xffff_ffff {
            ON.fetch_and(!(1 << FREECAM), Ordering::Relaxed);
            return crate::log!("toggles: free camera not created, turned off");
        }
        CAM.store(cam, Ordering::Relaxed);
        let e = c.veh.unwrap_or(c.ped);
        ent(FREEZE_ENTITY_POSITION, e, &[1]);
        *CAM_AT.lock().unwrap() = (at, Some(e));
        let v = crate::scriptthread::v3(at);
        native(SET_CAM_COORD, &[cam, v[0], v[1], 0]);
        native(SET_CAM_ACTIVE, &[cam, 1]);
        native(SET_CAM_FOV, &[cam, (cam_fov() as f32).to_bits() as u64]);
        native(RENDER_SCRIPT_CAMS, &[1, 0, 3000, 1, 0, 0]);
        crate::log!("toggles: free camera {cam:#x} at {at:?}");
    }
    static LAST: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    let now = Instant::now();
    let dt = LAST
        .lock()
        .unwrap()
        .replace(now)
        .map_or(0.0, |t| (now - t).as_secs_f32())
        .min(0.1);
    let Some(r) = native(GET_GAMEPLAY_CAM_ROT, &[2]) else {
        return;
    };
    let rot = vec_of(&r);
    let rv = crate::scriptthread::v3(rot);
    native(SET_CAM_ROT, &[cam, rv[0], rv[1], 2, 0]);
    native(SET_CAM_FOV, &[cam, (cam_fov() as f32).to_bits() as u64]);
    // Parked (F2 a second time): the camera stays where it was flown to and the character is let go, so the
    // controller moves the character again and only the keyboard still moves the camera.
    let parked = CAM_PARKED.load(Ordering::Relaxed);
    let mut at = CAM_AT.lock().unwrap();
    if parked && let Some(e) = at.1.take() {
        ent(FREEZE_ENTITY_POSITION, e, &[0]);
        crate::log!("toggles: free camera parked, the character is let go");
    }
    let (fwd, right, up, boost) = if parked {
        crate::pad::keys_movement()
    } else {
        crate::pad::movement()
    };
    if fwd != 0.0 || right != 0.0 || up != 0.0 {
        let [pitch, _, yaw] = rot.map(f32::to_radians);
        let step = fly_speed() * CAM_SPEED * dt * if boost { 3.0 } else { 1.0 };
        let (f3, r3) = (
            [
                yaw.sin() * pitch.cos(),
                yaw.cos() * pitch.cos(),
                pitch.sin(),
            ],
            [yaw.cos(), -yaw.sin(), 0.0],
        );
        for i in 0..3 {
            at.0[i] += step * (f3[i] * fwd + r3[i] * right + if i == 2 { up } else { 0.0 });
        }
    }
    let v = crate::scriptthread::v3(at.0);
    native(SET_CAM_COORD, &[cam, v[0], v[1], 0]);
    native(SET_FOCUS_POS_AND_VEL, &[v[0], v[1], 0, 0]);
}

const CAM_SPEED: f32 = 0.33;

/// Script-camera field of view, in degrees. Kerosene's freecam range is 10–120.
pub(crate) fn cam_fov() -> usize {
    CAM_FOV.load(Ordering::Relaxed).clamp(10, 120)
}

pub(crate) fn freecam_on() -> bool {
    is_on(FREECAM)
}

pub(crate) fn step_cam_fov(forward: bool) -> String {
    let next = adjust_cam_fov(forward);
    crate::settings::save();
    format!("{}: {next}°", tr("Free camera FOV"))
}

/// Adjust from the low-level keyboard hook without doing file I/O there.
pub(crate) fn adjust_cam_fov(forward: bool) -> usize {
    let mut old = CAM_FOV.load(Ordering::Relaxed).clamp(10, 120);
    loop {
        let next = if forward {
            old.saturating_add(1).min(120)
        } else {
            old.saturating_sub(1).max(10)
        };
        match CAM_FOV.compare_exchange_weak(old, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return next,
            Err(current) => old = current.clamp(10, 120),
        }
    }
}

pub(crate) fn set_cam_fov(value: usize) {
    CAM_FOV.store(value.clamp(10, 120), Ordering::Relaxed);
}

#[cfg(test)]
mod cam_fov_tests {
    use super::{adjust_cam_fov, cam_fov, set_cam_fov};

    #[test]
    fn freecam_fov_stays_in_the_upstream_range_and_defaults_to_60() {
        set_cam_fov(60);
        assert_eq!(cam_fov(), 60);
        set_cam_fov(0);
        assert_eq!(cam_fov(), 10);
        set_cam_fov(255);
        assert_eq!(cam_fov(), 120);
        assert_eq!(adjust_cam_fov(true), 120);
        assert_eq!(adjust_cam_fov(false), 119);
        set_cam_fov(10);
        assert_eq!(adjust_cam_fov(false), 10);
        set_cam_fov(60);
    }
}

/// Keys for two of the menu's rows: F1 noclip, F2 the free camera. Both are free in the game, in Larp (its menu
/// is F10) and in this menu (the capture key of Larp's diagnostics builds went to F4 for it).
pub(crate) const KEYS: [(u16, usize); 2] = [(0x70, NOCLIP), (0x71, FREECAM)];

/// Those keys, from the worker thread (every 50 ms): one press turns the row on, the next one off, as Enter on the
/// row does. Not while the menu is open, like the other keys.
pub fn keys() {
    static HELD: [AtomicBool; KEYS.len()] = [AtomicBool::new(false), AtomicBool::new(false)];
    let closed = !crate::menu::is_open();
    for ((key, row), held) in KEYS.iter().zip(&HELD) {
        if !crate::capturekey::starts(held, closed && crate::pressed(*key)) {
            continue;
        }
        if *row != FREECAM {
            crate::menu::toast(format!(
                "{} {}",
                tr(NAMES[*row]),
                if toggle(*row) { tr("on") } else { tr("off") }
            ));
            continue;
        }
        // The camera's key goes round three steps: flown (the character held), parked (the character free), off.
        let (on, parked) = cam_step(is_on(FREECAM), CAM_PARKED.load(Ordering::Relaxed));
        CAM_PARKED.store(parked, Ordering::Relaxed);
        if on != is_on(FREECAM) {
            toggle(FREECAM);
        }
        let name = tr(NAMES[FREECAM]);
        crate::menu::toast(match (on, parked) {
            (true, false) => format!("{name} {} (F2 again: you can move)", tr("on")),
            (true, true) => format!("{name}: stays, you can move (F2: off)"),
            _ => format!("{name} {}", tr("off")),
        });
    }
}

/// Whether the free camera is parked: left where it was flown to, with the character let go.
static CAM_PARKED: AtomicBool = AtomicBool::new(false);

/// The free camera's next step at its key, from whether it is on and parked: off, flown, parked, off again.
fn cam_step(on: bool, parked: bool) -> (bool, bool) {
    match (on, parked) {
        (false, _) => (true, false),
        (true, false) => (true, true),
        (true, true) => (false, false),
    }
}

fn cam_off() {
    CAM_PARKED.store(false, Ordering::Relaxed);
    let cam = CAM.swap(0, Ordering::Relaxed);
    if cam != 0 {
        native(RENDER_SCRIPT_CAMS, &[0, 0, 3000, 1, 0, 0]);
        native(SET_CAM_ACTIVE, &[cam, 0]);
        native(DESTROY_CAM, &[cam, 0]);
        native(CLEAR_FOCUS, &[]);
    }
    if let Some(e) = CAM_AT.lock().unwrap().1.take() {
        ent(FREEZE_ENTITY_POSITION, e, &[0]);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn weather_catalog_is_unique_and_covers_all_seven_groups() {
        use super::*;
        assert_eq!(WEATHER_TYPES.len(), 165);
        assert_eq!(
            WEATHER_COUNT, 166,
            "Game cycle plus every unique settable hash"
        );
        let mut ids = std::collections::HashSet::new();
        for weather in WEATHER_TYPES {
            assert!(
                ids.insert(weather.id),
                "duplicate weather hash name: {}",
                weather.id
            );
            assert!((0..=6).contains(&weather.group));
            assert_ne!(crate::garage::joaat(weather.id), 0);
        }
        for group in 0..=6 {
            assert!(
                !weather_rows_for_group(group).is_empty(),
                "empty weather group {group}"
            );
        }
        assert_eq!(
            WEATHER_TYPES
                .iter()
                .filter(|weather| weather.id == "sandstorm")
                .count(),
            1
        );
    }

    #[test]
    fn weather_index_labels_keep_game_cycle_at_zero_and_catalog_indices_after_it() {
        use super::*;
        assert_eq!(weather_label(0), "Game");
        assert_eq!(weather_label(1), WEATHER_TYPES[0].label);
        assert_eq!(
            weather_label(WEATHER_COUNT - 1),
            WEATHER_TYPES[WEATHER_TYPES.len() - 1].label
        );
        assert_eq!(weather_label(WEATHER_COUNT), "Game");
    }

    /// The free camera's key is nobody else's: not a default key of this menu, not the capture key, and none of
    /// the keys Larp itself reads (F7 capture and first person, F9 its performance panel, F10 the mouse).
    #[test]
    fn the_free_camera_key_is_free_and_a_held_key_flips_once() {
        use super::*;
        const LARP: [u16; 3] = [0x76, 0x78, 0x79];
        let menu = [
            crate::menu::KEY_OPEN.load(Ordering::Relaxed),
            crate::menu::KEY_ACT.load(Ordering::Relaxed),
            crate::hotkey::KEY_FP.load(Ordering::Relaxed),
            crate::prone::KEY.load(Ordering::Relaxed),
            0x7a,
            0x7b,
        ];
        let capture = crate::capturekey::KEY;
        assert_eq!(KEYS, [(0x70, NOCLIP), (0x71, FREECAM)], "F1 and F2");
        for (key, _) in KEYS {
            assert!(
                !menu.contains(&key) && !LARP.contains(&key) && key != capture,
                "{key:x} is taken: {menu:x?}, {capture:x}"
            );
        }
        assert!(
            !menu.contains(&capture) && !LARP.contains(&capture),
            "the capture key is taken: {capture:x}"
        );
        assert!(
            NAMES[FREECAM].to_lowercase().contains("camera")
                && NAMES[NOCLIP].to_lowercase().contains("noclip")
        );

        // The camera's key: on with the character held, then parked with the character free, then off; a camera
        // turned on from the menu (never parked) takes the same next step.
        let mut state = (false, false);
        let steps: Vec<(bool, bool)> = (0..4)
            .map(|_| {
                state = cam_step(state.0, state.1);
                state
            })
            .collect();
        assert_eq!(
            steps,
            [(true, false), (true, true), (false, false), (true, false)]
        );
        assert_eq!(
            cam_step(false, true),
            (true, false),
            "off is off, whatever was left of parked"
        );

        let held = AtomicBool::new(false);
        let flips: Vec<bool> = [true, true, false, true]
            .into_iter()
            .map(|down| crate::capturekey::starts(&held, down))
            .collect();
        assert_eq!(
            flips,
            [true, false, false, true],
            "a held key flips once; the next press flips again"
        );
    }

    #[test]
    fn bulletproof_tyres_respect_vehicle_invincibility() {
        use super::tyres_can_burst;
        assert!(tyres_can_burst(false, false));
        assert!(!tyres_can_burst(true, false));
        assert!(!tyres_can_burst(false, true));
        assert!(!tyres_can_burst(true, true));
    }

    #[test]
    fn vehicle_ejection_protection_is_limited_to_bikes() {
        use super::{bike_vehicle_class, should_prevent_vehicle_ejection};
        assert!(bike_vehicle_class(8), "motorcycles");
        assert!(bike_vehicle_class(13), "bicycles");
        assert!(!bike_vehicle_class(0));
        assert!(!bike_vehicle_class(14));
        assert!(!bike_vehicle_class(21));
        assert!(
            should_prevent_vehicle_ejection(true, true, Some(0)),
            "native bike result is sufficient"
        );
        assert!(should_prevent_vehicle_ejection(true, false, Some(8)));
        assert!(should_prevent_vehicle_ejection(true, false, Some(13)));
        assert!(!should_prevent_vehicle_ejection(false, true, Some(8)));
        assert!(!should_prevent_vehicle_ejection(true, false, Some(14)));
        assert!(!should_prevent_vehicle_ejection(true, false, None));
    }

    #[test]
    fn vignette_stub_layout() {
        use super::{PRESETS, SLOT, VIGNETTES};
        let (b, t) = (0x7ff0_0000_0000, 0x7fef_0000_0000);
        let c = super::vignette_stub(b, t, 5);
        let q = |at: usize| u64::from_le_bytes(c[at..at + 8].try_into().unwrap());
        assert_eq!(c[..6], [0x48, 0x83, 0xec, 0x28, 0x48, 0xb8]);
        assert_eq!(q(6), b + 0x052a_9590);
        assert_eq!(c[14..18], [0xff, 0xd0, 0x48, 0xb8]);
        assert_eq!(q(18), t + SLOT as u64);
        assert_eq!(c[26..34], [0x48, 0x8b, 0x00, 0x0f, 0x10, 0x00, 0x48, 0xb8]);
        assert_eq!(q(34), b + 0x0ab4_98c8);
        assert_eq!(
            c[42..52],
            [0x0f, 0x11, 0x00, 0xb0, 0x01, 0x48, 0x83, 0xc4, 0x28, 0xc3]
        );
        assert!(c[52..SLOT].iter().all(|&x| x == 0xcc));
        assert_eq!(q(SLOT), t + PRESETS as u64 + 16 * 5);
        assert_eq!(c.len(), PRESETS + 16 * VIGNETTES.len());
        let f = |at: usize| f32::from_le_bytes(c[at..at + 4].try_into().unwrap());
        let pink = PRESETS + 16 * 5;
        assert_eq!((VIGNETTES[5].0, f(pink), f(pink + 12)), ("Pink", 1.0, 0.6));
        assert_eq!((VIGNETTES[1].0, f(PRESETS + 16 + 12)), ("Off", 0.0));
        assert!(c.len() <= 0x1000);
    }
}
