// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
use crate::lang::tr;

use crate::scriptthread::{GET_ENTITY_COORDS, PLAYER_PED_ID, native};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicUsize, Ordering};

const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
const GET_PED_IN_VEHICLE_SEAT: u64 = 0x8F49_AC99_44BF_22DD;
const SET_VEHICLE_CHEAT_POWER_INCREASE: u64 = 0xAD41_E5E7_3182_066B;
const MODIFY_VEHICLE_TOP_SPEED: u64 = 0x8B35_3295_CA52_6C73;
const SET_VEHICLE_ENGINE_ON: u64 = 0x3465_D187_49B3_05EB;
const IS_VEHICLE_ENGINE_ON: u64 = 0xD336_13CF_E552_CF8A;
const SET_VEHICLE_LIGHTS: u64 = 0x6AD3_5182_9D60_F5F1;
const SET_VEHICLE_INDICATOR_LIGHTS: u64 = 0x1561_A233_A564_614A;
const SET_VEHICLE_DOOR_OPEN: u64 = 0x5B98_DBED_AAF3_1C6D;
const SET_VEHICLE_DOORS_SHUT: u64 = 0xA4EE_0DA5_5B00_329B;
const GET_VEHICLE_DOOR_ANGLE_RATIO: u64 = 0x098A_5D55_219F_EBD4;
const GET_ENTITY_FORWARD_VECTOR: u64 = 0xA44F_6468_DBED_263F;
const SET_ENTITY_VELOCITY: u64 = 0x9169_2E90_E366_4484;
const GET_GAME_TIMER: u64 = 0x582C_0998_B098_1713;
const GET_ENTITY_SPEED_VECTOR: u64 = 0x95BE_623A_0D24_F67E;
const IS_ENTITY_IN_AIR: u64 = 0xB68D_FF49_7791_C813;
const IS_ENTITY_IN_WATER: u64 = 0x53BB_98DC_221A_3EDA;
const IS_CONTROL_PRESSED: u64 = 0x6A8D_A5B5_0C5D_E432;
const IS_THIS_MODEL_A_TRAIN: u64 = 0x3E12_0E8B_03F7_3707;
const GET_VEHICLE_CLASS: u64 = 0xB9A1_D69F_41F0_839E;

pub const LIGHTS: [(&str, u64); 3] = [("game", 0), ("on", 2), ("off", 1)];
pub static LIGHT: AtomicUsize = AtomicUsize::new(0);
pub static HAZARDS: AtomicBool = AtomicBool::new(false);
pub const ENGINE_POWER_LEVELS: [f32; 8] = [1.0, 1.5, 2.0, 3.0, 5.0, 10.0, 25.0, 50.0];
const ENGINE_POWER_LABELS: [&str; 8] = ["x1", "x1.5", "x2", "x3", "x5", "x10", "x25", "x50"];
static ENGINE_POWER_INDEX: AtomicUsize = AtomicUsize::new(0);
static ENGINE_POWER_ACTIVE: AtomicBool = AtomicBool::new(false);
static TOP_SPEED_PERCENT: AtomicUsize = AtomicUsize::new(0);
static TOP_SPEED_ACTIVE: AtomicBool = AtomicBool::new(false);
static TOP_SPEED_APPLIED: std::sync::Mutex<Option<(u64, usize)>> = std::sync::Mutex::new(None);
static POWER_NATIVE_WARNED: AtomicBool = AtomicBool::new(false);
static TOP_SPEED_NATIVE_WARNED: AtomicBool = AtomicBool::new(false);
pub const BRAKE_POWER_LABELS: [&str; 6] = ["Stock", "2x", "3x", "5x", "10x", "Instant"];
const BRAKE_POWER_MULTIPLIERS: [f32; 6] = [1.0, 2.0, 3.0, 5.0, 10.0, 0.0];
static BRAKE_POWER_INDEX: AtomicUsize = AtomicUsize::new(0);
static BRAKE_LAST_GAME_MS: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(-1);
static BRAKE_NATIVE_WARNED: AtomicBool = AtomicBool::new(false);
pub const GRIP_LEVELS: [f32; 9] = [1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0];
static GRIP_INDEX: AtomicUsize = AtomicUsize::new(0);
static GRIP_LAST_GAME_MS: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(-1);
static GRIP_NATIVE_WARNED: AtomicBool = AtomicBool::new(false);
pub const VEHICLE_JUMP_HEIGHTS: [f32; 19] = [
    1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0, 5.5, 6.0, 6.5, 7.0, 7.5, 8.0, 8.5, 9.0, 9.5, 10.0,
];
static VEHICLE_JUMP_HEIGHT_INDEX: AtomicUsize = AtomicUsize::new(4);
pub(crate) static VEHICLE_JUMP_KEY: AtomicU16 = AtomicU16::new(0);
static VEHICLE_JUMP_LAST_GAME_MS: std::sync::atomic::AtomicI64 =
    std::sync::atomic::AtomicI64::new(-1);
static VEHICLE_JUMP_NATIVE_WARNED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
struct VehicleJumpState {
    entity: u64,
    started_ms: u32,
    last_tick_ms: u32,
    initial_z: f32,
    kick: f32,
    height: f32,
    peak_rise: f32,
    rose: bool,
    added: f32,
}
static VEHICLE_JUMP_STATE: std::sync::Mutex<Option<VehicleJumpState>> = std::sync::Mutex::new(None);

const SIREN_PARTS: [u32; 4] = [0x4FD2_48B1, 0xE98F_6CA0, 0xECEA_BCD5, 0x8B99_F1D5];

fn siren_parts_needed(installed: &[u32]) -> Vec<u32> {
    SIREN_PARTS
        .iter()
        .copied()
        .filter(|part| !installed.contains(part))
        .collect()
}

fn with_car<R: Send + 'static>(f: impl FnOnce([u64; 2]) -> R + Send + 'static) -> Option<R> {
    crate::scriptthread::call(move || {
        let p = native(PLAYER_PED_ID, &[])?;
        let v = native(GET_VEHICLE_PED_IS_USING, &[p[0], p[1], 0]).filter(|r| r[0] != 0)?;
        Some(f([v[0], v[1]]))
    })
    .flatten()
}

const NO_CAR: &str = "get in a car first";

fn stunt_velocity(
    forward: [f32; 3],
    forward_speed: f32,
    side_speed: f32,
    vertical_speed: f32,
) -> [f32; 3] {
    let length = forward[0].hypot(forward[1]);
    let flat_forward = if length > 0.01 {
        [forward[0] / length, forward[1] / length]
    } else {
        [0.0, 1.0]
    };
    let right = [flat_forward[1], -flat_forward[0]];
    [
        flat_forward[0] * forward_speed + right[0] * side_speed,
        flat_forward[1] * forward_speed + right[1] * side_speed,
        vertical_speed,
    ]
}

fn vehicle_stunt(
    forward_speed: f32,
    side_speed: f32,
    vertical_speed: f32,
    label: &'static str,
) -> String {
    with_car(move |vehicle| {
        let Some(direction) = native(GET_ENTITY_FORWARD_VECTOR, &vehicle)
            .map(|result| crate::scriptthread::to_v3(&result))
        else {
            return tr("Could not read vehicle direction").to_string();
        };
        let velocity = crate::scriptthread::v3(stunt_velocity(
            direction,
            forward_speed,
            side_speed,
            vertical_speed,
        ));
        if native(
            SET_ENTITY_VELOCITY,
            &[vehicle[0], vehicle[1], velocity[0], velocity[1]],
        )
        .is_some()
        {
            tr(label).to_string()
        } else {
            tr("Could not move vehicle").to_string()
        }
    })
    .unwrap_or_else(|| tr("Get in a vehicle first").into())
}

pub fn dash() -> String {
    vehicle_stunt(36.0, 0.0, 1.5, "Dash forward")
}

pub fn side_jump() -> String {
    vehicle_stunt(10.0, 18.0, 12.0, "Side jump")
}

pub fn engine() -> String {
    with_car(|v| {
        let on = native(IS_VEHICLE_ENGINE_ON, &v).is_some_and(|r| r[0] & 0xff != 0);
        native(
            SET_VEHICLE_ENGINE_ON,
            &[v[0], v[1], u64::from(!on), 1, u64::from(on)],
        );
        if on { "engine off" } else { "engine on" }
    })
    .unwrap_or(NO_CAR)
    .into()
}

pub fn lights_label() -> String {
    format!(
        "{}: {}",
        tr("Lights"),
        match LIGHTS[LIGHT.load(Ordering::Relaxed) % LIGHTS.len()].0 {
            "game" => tr("game"),
            v => v,
        }
    )
}

pub fn lights() -> String {
    let k = (LIGHT.load(Ordering::Relaxed) + 1) % LIGHTS.len();
    match with_car(move |v| native(SET_VEHICLE_LIGHTS, &[v[0], v[1], LIGHTS[k].1])) {
        Some(_) => {
            LIGHT.store(k, Ordering::Relaxed);
            lights_label()
        }
        None => NO_CAR.into(),
    }
}

pub fn doors() -> String {
    with_car(|v| {
        let open = (0..6).any(|d| {
            native(GET_VEHICLE_DOOR_ANGLE_RATIO, &[v[0], v[1], d])
                .is_some_and(|r| f32::from_bits(r[0] as u32) > 0.1)
        });
        if open {
            native(SET_VEHICLE_DOORS_SHUT, &[v[0], v[1], 0]);
            "doors shut"
        } else {
            for d in 0..6 {
                native(SET_VEHICLE_DOOR_OPEN, &[v[0], v[1], d, 0, 0]);
            }
            "doors open"
        }
    })
    .unwrap_or(NO_CAR)
    .into()
}

pub fn hazards() -> String {
    let on = !HAZARDS.load(Ordering::Relaxed);
    match with_car(move |v| {
        for side in [0, 1] {
            native(
                SET_VEHICLE_INDICATOR_LIGHTS,
                &[v[0], v[1], side, u64::from(on)],
            );
        }
    }) {
        Some(()) => {
            HAZARDS.store(on, Ordering::Relaxed);
            format!("hazard lights {}", if on { "on" } else { "off" })
        }
        None => NO_CAR.into(),
    }
}

pub fn siren(g: &crate::locate::Game) -> String {
    let Some(vehicle) = with_car(|v| v[0]) else {
        return tr("Get in a vehicle first").into();
    };
    let installed: Vec<u32> = SIREN_PARTS
        .iter()
        .copied()
        .filter(|&part| crate::spawn::has_item(g, vehicle, part))
        .collect();
    let missing = siren_parts_needed(&installed);
    if missing.is_empty() {
        return tr("This vehicle already has a siren; use the horn").into();
    }
    for part in missing {
        if !crate::spawn::install_item(g, vehicle, part) {
            return tr("Could not add siren parts").into();
        }
    }
    tr("Siren added; press the horn to use it").into()
}

const SET_VEHICLE_ON_GROUND_PROPERLY: u64 = 0xFE1F_80AD_8D9C_CCDA;

pub fn bring_mine(g: &crate::locate::Game) -> String {
    let Ok(ped) = crate::game::player_ped(g) else {
        return "no player".into();
    };
    let (Some(p), Some(rot)) = (
        crate::game::world_position(ped),
        crate::mem::read::<[f32; 2]>(ped + 0x50),
    ) else {
        return "no player".into();
    };
    let v = match crate::garage::my_car(g, ped) {
        Ok(v) => v,
        Err(e) => return e,
    };
    if crate::game::world_position(v).is_some_and(|q| (q[0] - p[0]).hypot(q[1] - p[1]) < 8.0) {
        return "your car is right here".into();
    }
    if !crate::spawn::teleport(g, v, [p[0] + rot[0] * 5.0, p[1] + rot[1] * 5.0, p[2] + 0.5]) {
        return "could not move your car".into();
    }
    crate::scriptthread::entity_cmd(g.base, v, SET_VEHICLE_ON_GROUND_PROPERLY, &[0, 0, 0]);
    "your car is here".into()
}

const TASK_VEHICLE_DRIVE_TO_DESTINATION: u64 = 0xEBCA_BA7C_80DB_E5F2;
const TASK_VEHICLE_MISSION_COORS_TARGET: u64 = 0x88CE_073C_0F50_DF55;
const TASK_VEHICLE_MISSION_PED_TARGET: u64 = 0x0EA2_9A85_6BAB_AD72;
const TASK_VEHICLE_DRIVE_WANDER: u64 = 0x62CC_82FF_B7FE_BD6A;
const TASK_BOAT_MISSION: u64 = 0xED83_19C0_EA37_9FEC;
const TASK_HELI_MISSION: u64 = 0x785D_414B_252F_D61E;
const TASK_PLANE_MISSION: u64 = 0xAB17_C477_DC8F_C32E;
const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
const GET_VEHICLE_ESTIMATED_MAX_SPEED: u64 = 0x6EAD_60F4_01AD_0CBB;
const IS_THIS_MODEL_A_BOAT: u64 = 0xA48B_C4EA_8663_0383;
const IS_THIS_MODEL_A_HELI: u64 = 0x6241_EB3F_464A_92E9;
const IS_THIS_MODEL_A_PLANE: u64 = 0x5350_7852_9427_C5E3;
const GET_ENTITY_UPRIGHT_VALUE: u64 = 0xAE9F_3C41_A9C6_7419;
const APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS: u64 = 0xACCB_24C8_CE25_8313;
const TASK_VEHICLE_TEMP_ACTION: u64 = 0x4CC6_1ED6_3BD6_2311;
const SET_DRIVER_ABILITY: u64 = 0xFBD0_3A3C_4E6A_0057;
const SET_DRIVER_AGGRESSIVENESS: u64 = 0x35EF_B1C3_58CE_09F7;
const SET_DRIVER_RACING_MODIFIER: u64 = 0xF15B_4D68_212A_50A5;
const SET_DRIVE_TASK_CRUISE_SPEED: u64 = 0x82CE_26F7_A364_7B42;

const SET_DRIVE_TASK_DRIVING_STYLE: u64 = 0x8277_5098_2531_E41C;
const SET_PED_INTO_VEHICLE: u64 = 0x61E3_F9C2_08A4_F29D;
const GET_ENTITY_SPEED: u64 = 0x5ACC_207E_0494_5AEF;
const SET_ENTITY_ALPHA: u64 = 0xE261_8458_F208_96D4;
const SET_ENTITY_INVINCIBLE: u64 = 0x3BD9_0347_5A3C_78C9;
const IS_PED_A_COP: u64 = 0xCC53_2654_BF7A_E433;
const GET_PLAYER_WANTED_LEVEL: u64 = 0xF674_0262_543A_CD06;
const GET_PLAYER_INDEX: u64 = 0x26A8_372B_B81C_7A4F;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const IS_PED_DEAD_OR_DYING: u64 = 0x7736_AFC7_CCE8_2124;
const GET_PARTNER_CHARACTER_HASH: u64 = 0xD619_914E_19AA_62DD;
const QUERY_PERSCHAR_INDEX_FROM_HASH: u64 = 0xCFF4_391A_EED2_20A9;
const GET_PERSCHAR_PED_INDEX: u64 = 0x9351_E011_CE38_F58E;
const CLEAR_PED_TASKS: u64 = 0xE950_0D32_1E10_C3ED;
const GHOST_DRIVER_MODEL: u64 = 0x4c52_6f3b_ba2d_8444;

/// A vehicle counts as stopped below this speed (m/s).
const STUCK_SPEED: f32 = 1.0;
/// How long the car must stay stopped before the anti-stuck recovery fires.
/// Short stops (traffic lights, a jam, waiting for a passenger) must not
/// reverse the car into whatever is behind it.
const STUCK_MS: u64 = 6000;
/// After a recovery, ignore the tracker for this long.
const STUCK_COOLDOWN_MS: u64 = 6000;
/// How long the reverse nudge lasts.
const STUCK_REVERSE_MS: u64 = 1000;
/// Within this distance (m) of a road waypoint the car has arrived.
const ARRIVE_RADIUS: f32 = 25.0;
const AIR_ARRIVE_RADIUS: f32 = 60.0;

/// The normal driving style stops for traffic and lights; reversing there
/// would hit whatever is behind. Only the styles meant to keep moving use the
/// anti-stuck recovery.
fn recovery_allowed(style_idx: usize) -> bool {
    style_idx != 0
}

pub const AP_MODES: [&str; 4] = ["To waypoint", "Evade police", "Wander", "To saved position"];
const AP_TO_WAYPOINT: usize = 0;
const AP_EVADE_POLICE: usize = 1;
const AP_WANDER: usize = 2;
const AP_TO_SAVED_POSITION: usize = 3;
pub const AP_STYLES: [(&str, u32, bool, f32, f32, f32); 3] = [
    ("Normal", 0x000C_00AB, false, 0.7, 0.3, 0.2),
    ("Fast (skip lights)", 0x0010_4014, false, 1.0, 0.85, 0.8),
    (
        "Aggressive (fast, avoid traffic)",
        0x0010_4014,
        false,
        1.0,
        0.5,
        0.8,
    ),
];
pub const AP_SPEEDS: [Option<f32>; 7] = [
    Some(20.0),
    Some(30.0),
    Some(45.0),
    Some(60.0),
    Some(75.0),
    Some(90.0),
    None,
];
pub const AP_DRIVERS: [&str; 3] = [
    "Solo (you drive)",
    "Ghost driver (you shoot)",
    "Partner (you shoot)",
];

pub static AUTOPILOT: AtomicBool = AtomicBool::new(false);
pub static AP_MODE: AtomicUsize = AtomicUsize::new(0);
pub static AP_STYLE: AtomicUsize = AtomicUsize::new(0);
pub static AP_SPEED_IDX: AtomicUsize = AtomicUsize::new(1);
pub static AP_DRIVER: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum VehicleKind {
    Road,
    Boat,
    Helicopter,
    Plane,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct StuckTracker {
    stuck_ms: u64,
    cooldown_ms: u64,
}

impl StuckTracker {
    pub fn update(&mut self, speed_mps: f32, dt_ms: u64) -> bool {
        if self.cooldown_ms > 0 {
            self.cooldown_ms = self.cooldown_ms.saturating_sub(dt_ms);
            return false;
        }
        if speed_mps < STUCK_SPEED {
            self.stuck_ms = self.stuck_ms.saturating_add(dt_ms);
            if self.stuck_ms >= STUCK_MS {
                self.stuck_ms = 0;
                self.cooldown_ms = STUCK_COOLDOWN_MS;
                return true;
            }
        } else {
            self.stuck_ms = 0;
        }
        false
    }

    pub fn reset(&mut self) {
        self.stuck_ms = 0;
        self.cooldown_ms = 0;
    }
}

/// What the current autopilot session is driving towards. Used to avoid
/// re-issuing the same drive task every few seconds, which resets the AI
/// driver's steering and makes the car swerve and crash.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum DriveTarget {
    #[default]
    Wander,
    /// Flee from the cop whose handle is inside.
    Cop(u64),
    /// Drive to the session waypoint.
    Waypoint,
    /// Drive to the session's saved position.
    SavedPosition,
}

fn desired_target(
    mode: usize,
    waypoint: Option<[f32; 3]>,
    saved_position: Option<[f32; 3]>,
    cop: Option<[u64; 2]>,
) -> DriveTarget {
    match mode {
        AP_EVADE_POLICE => match (cop, waypoint) {
            (Some(c), _) => DriveTarget::Cop(c[0]),
            (None, Some(_)) => DriveTarget::Waypoint,
            (None, None) => DriveTarget::Wander,
        },
        AP_WANDER => DriveTarget::Wander,
        AP_TO_SAVED_POSITION if saved_position.is_some() => DriveTarget::SavedPosition,
        AP_TO_SAVED_POSITION => DriveTarget::Wander,
        AP_TO_WAYPOINT if waypoint.is_some() => DriveTarget::Waypoint,
        AP_TO_WAYPOINT => DriveTarget::Wander,
        _ => DriveTarget::Wander,
    }
}

fn destination_for_mode(
    mode: usize,
    waypoint: Option<[f32; 3]>,
    saved_position: Option<[f32; 3]>,
) -> Option<[f32; 3]> {
    match mode {
        AP_WANDER => None,
        AP_TO_SAVED_POSITION => saved_position,
        _ => waypoint,
    }
}

fn waypoint_distance(position: [f32; 3], waypoint: [f32; 3], vehicle_kind: VehicleKind) -> f32 {
    let dx = position[0] - waypoint[0];
    let dy = position[1] - waypoint[1];
    let flat = dx.hypot(dy);
    if vehicle_kind == VehicleKind::Plane {
        flat.hypot(position[2] - (waypoint[2] + 150.0))
    } else {
        flat
    }
}

fn arrived(dist_to_waypoint: Option<f32>, vehicle_kind: VehicleKind) -> bool {
    let radius = if matches!(vehicle_kind, VehicleKind::Helicopter | VehicleKind::Plane) {
        AIR_ARRIVE_RADIUS
    } else {
        ARRIVE_RADIUS
    };
    dist_to_waypoint.is_some_and(|distance| distance <= radius)
}

fn cruise_speed(speed_index: usize, model_max_speed: f32) -> Option<f32> {
    AP_SPEEDS.get(speed_index).copied().flatten().or_else(|| {
        (model_max_speed.is_finite() && model_max_speed > 0.0).then_some(model_max_speed)
    })
}

fn classify_vehicle(is_boat: bool, is_heli: bool, is_plane: bool) -> VehicleKind {
    if is_plane {
        VehicleKind::Plane
    } else if is_heli {
        VehicleKind::Helicopter
    } else if is_boat {
        VehicleKind::Boat
    } else {
        VehicleKind::Road
    }
}

fn road_vehicle_type(class: u32, boat: bool, heli: bool, plane: bool, train: bool) -> bool {
    !matches!(class, 14 | 15 | 16 | 21) && !(boat || heli || plane || train)
}

fn road_vehicle_vehicle(vehicle: &[u64; 2], model: u64) -> bool {
    let Some(class) = native(GET_VEHICLE_CLASS, vehicle).map(|r| r[0] as u32) else {
        return false;
    };
    let (Some(boat), Some(heli), Some(plane), Some(train)) = (
        native(IS_THIS_MODEL_A_BOAT, &[model]),
        native(IS_THIS_MODEL_A_HELI, &[model]),
        native(IS_THIS_MODEL_A_PLANE, &[model]),
        native(IS_THIS_MODEL_A_TRAIN, &[model]),
    ) else {
        return false;
    };
    road_vehicle_type(
        class,
        boat[0] & 0xff != 0,
        heli[0] & 0xff != 0,
        plane[0] & 0xff != 0,
        train[0] & 0xff != 0,
    )
}

struct ApSession {
    veh: [u64; 2],
    driver: [u64; 2],
    vehicle_kind: VehicleKind,
    model_max_speed: f32,
    ghost: bool,
    partner: bool,
    waypoint: Option<[f32; 3]>,
    saved_position: Option<[f32; 3]>,
    last_mode: usize,
    last_style: usize,
    last_speed: usize,
    last_target: DriveTarget,
    last_evade_check: std::time::Instant,
    last_tick: std::time::Instant,
    stuck: StuckTracker,
}

static AP_SESSION: std::sync::Mutex<Option<ApSession>> = std::sync::Mutex::new(None);

fn step_idx(atom: &AtomicUsize, len: usize, fwd: bool) -> usize {
    let next = step_index(atom.load(Ordering::Relaxed), len, fwd);
    atom.store(next, Ordering::Relaxed);
    next
}

fn step_index(current: usize, len: usize, fwd: bool) -> usize {
    let current = current % len;
    if fwd {
        (current + 1) % len
    } else {
        (current + len - 1) % len
    }
}

pub fn ap_mode_index() -> usize {
    AP_MODE.load(Ordering::Relaxed) % AP_MODES.len()
}
pub fn ap_style_index() -> usize {
    AP_STYLE.load(Ordering::Relaxed) % AP_STYLES.len()
}
pub fn ap_speed_index() -> usize {
    AP_SPEED_IDX.load(Ordering::Relaxed) % AP_SPEEDS.len()
}
pub fn ap_driver_index() -> usize {
    AP_DRIVER.load(Ordering::Relaxed) % AP_DRIVERS.len()
}

pub fn engine_power_index() -> usize {
    ENGINE_POWER_INDEX.load(Ordering::Relaxed) % ENGINE_POWER_LEVELS.len()
}

pub fn engine_power_label() -> &'static str {
    ENGINE_POWER_LABELS[engine_power_index()]
}

pub fn step_engine_power(forward: bool) -> String {
    let index = step_idx(&ENGINE_POWER_INDEX, ENGINE_POWER_LEVELS.len(), forward);
    ENGINE_POWER_ACTIVE.store(true, Ordering::Relaxed);
    format!("{}: {}", tr("Engine power"), ENGINE_POWER_LABELS[index])
}

pub fn top_speed_percent() -> usize {
    TOP_SPEED_PERCENT.load(Ordering::Relaxed).min(100)
}

pub fn step_top_speed(forward: bool) -> String {
    let percent = step_percent(top_speed_percent(), forward);
    TOP_SPEED_PERCENT.store(percent, Ordering::Relaxed);
    TOP_SPEED_ACTIVE.store(true, Ordering::Relaxed);
    format!("{}: +{percent}%", tr("Top speed boost"))
}

pub fn vehicle_jump_height_index() -> usize {
    VEHICLE_JUMP_HEIGHT_INDEX
        .load(Ordering::Relaxed)
        .min(VEHICLE_JUMP_HEIGHTS.len() - 1)
}
pub fn vehicle_jump_height_label() -> String {
    format!("{:.1} m", VEHICLE_JUMP_HEIGHTS[vehicle_jump_height_index()])
}
pub fn step_vehicle_jump_height(forward: bool) -> String {
    let index = step_idx(
        &VEHICLE_JUMP_HEIGHT_INDEX,
        VEHICLE_JUMP_HEIGHTS.len(),
        forward,
    );
    format!(
        "{}: {:.1} m",
        tr("Vehicle Jump Height"),
        VEHICLE_JUMP_HEIGHTS[index]
    )
}
pub fn vehicle_jump_key_value() -> u16 {
    VEHICLE_JUMP_KEY.load(Ordering::Relaxed)
}
pub fn vehicle_jump_settings() -> String {
    format!(
        "vehicle_jump_height={}\nvehicle_jump_key={:x}\n",
        vehicle_jump_height_index(),
        VEHICLE_JUMP_KEY.load(Ordering::Relaxed)
    )
}
pub fn load_vehicle_jump_settings(height: Option<&str>, key: Option<&str>) {
    if let Some(index) = height.and_then(|value| value.parse::<usize>().ok()) {
        VEHICLE_JUMP_HEIGHT_INDEX
            .store(index.min(VEHICLE_JUMP_HEIGHTS.len() - 1), Ordering::Relaxed);
    }
    if let Some(key) = key
        .and_then(|value| u16::from_str_radix(value, 16).ok())
        .filter(|key| {
            vehicle_jump_key_allowed(
                *key,
                crate::menu::KEY_OPEN.load(Ordering::Relaxed),
                crate::menu::KEY_ACT.load(Ordering::Relaxed),
                crate::hotkey::KEY_FP.load(Ordering::Relaxed),
            )
        })
    {
        VEHICLE_JUMP_KEY.store(key, Ordering::Relaxed);
    }
}

fn vehicle_jump_key_allowed(key: u16, menu_open: u16, menu_action: u16, first_person: u16) -> bool {
    key == 0
        || (crate::hotkey::capture_key_supported(key)
            && key != menu_open
            && key != menu_action
            && key != first_person)
}

pub fn reset_vehicle_jump_settings() {
    VEHICLE_JUMP_HEIGHT_INDEX.store(4, Ordering::Relaxed);
    VEHICLE_JUMP_KEY.store(0, Ordering::Relaxed);
    *VEHICLE_JUMP_STATE.lock().unwrap() = None;
    VEHICLE_JUMP_LAST_GAME_MS.store(-1, Ordering::Relaxed);
}
fn vehicle_jump_tick_elapsed(previous: u32, now: u32) -> Option<u32> {
    let elapsed = now.wrapping_sub(previous);
    (elapsed > 0).then_some(elapsed)
}
fn vehicle_jump_kick(index: usize) -> Option<f32> {
    let height = *VEHICLE_JUMP_HEIGHTS.get(index)?;
    Some((2.0 * 9.81 * height).sqrt())
}
fn vehicle_jump_top_up(
    kick: f32,
    elapsed: f32,
    vertical_speed: f32,
    already_added: f32,
) -> Option<f32> {
    if !kick.is_finite()
        || !elapsed.is_finite()
        || !vertical_speed.is_finite()
        || !already_added.is_finite()
        || !(0.0..=0.25).contains(&elapsed)
    {
        return None;
    }
    let missing = kick - 9.81 * elapsed - vertical_speed;
    let room = 0.5 * kick - already_added;
    (missing > 0.25 && room > 0.0).then_some(missing.min(room))
}
fn apply_vehicle_jump_force(vehicle: &[u64; 2], vertical_speed: f32) -> bool {
    if !vertical_speed.is_finite()
        || crate::scriptthread::handler(APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS).is_none()
    {
        return false;
    }
    native(
        APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS,
        &[
            vehicle[0],
            vehicle[1],
            1,
            0,
            0,
            vertical_speed.to_bits() as u64,
            0,
            0,
            1,
            0,
        ],
    )
    .is_some()
}
fn vehicle_jump_start_on_thread() -> String {
    let Some(now) = native(GET_GAME_TIMER, &[]).map(|result| result[0] as u32) else {
        return tr("Vehicle Jump could not read game time").into();
    };
    if VEHICLE_JUMP_STATE.lock().unwrap().is_some() {
        return tr("Vehicle Jump is already active").into();
    }
    let Some(ped) = native(PLAYER_PED_ID, &[]) else {
        return tr("Vehicle Jump could not find the player").into();
    };
    let Some(entity) = native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0])
        .map(|result| result[0])
        .filter(|entity| *entity != 0)
    else {
        return tr("Vehicle Jump requires a vehicle").into();
    };
    let base = crate::scriptthread::game_base();
    if base == 0 {
        return tr("Vehicle Jump game thread is unavailable").into();
    }
    let vehicle = crate::scriptthread::handle_of(base, entity);
    let Some(driver) = native(
        GET_PED_IN_VEHICLE_SEAT,
        &[vehicle[0], vehicle[1], u64::from(u32::MAX)],
    )
    .map(|result| result[0]) else {
        return tr("Vehicle Jump could not check the driver").into();
    };
    if driver != ped[0] {
        return tr("Vehicle Jump requires the driver seat").into();
    }
    if crate::toggles::is_on(crate::toggles::NOCLIP) {
        return tr("Vehicle Jump is unavailable during noclip").into();
    }
    let Some(model) = native(GET_ENTITY_MODEL, &vehicle).map(|result| result[0]) else {
        return tr("Vehicle Jump could not read the vehicle").into();
    };
    if !road_vehicle_vehicle(&vehicle, model) {
        return tr("Vehicle Jump supports road vehicles only").into();
    }
    if native(IS_ENTITY_IN_AIR, &vehicle).is_none_or(|result| result[0] & 0xff != 0) {
        return tr("Vehicle Jump requires the vehicle on the ground").into();
    }
    if native(IS_ENTITY_IN_WATER, &vehicle).is_none_or(|result| result[0] & 0xff != 0) {
        return tr("Vehicle Jump is unavailable in water").into();
    }
    let previous = VEHICLE_JUMP_LAST_GAME_MS.load(Ordering::Relaxed);
    if previous >= 0 && now.wrapping_sub(previous as u32) < 1000 {
        return tr("Vehicle Jump is recharging").into();
    }
    let Some(position) = native(GET_ENTITY_COORDS, &[vehicle[0], vehicle[1], 0])
        .map(|result| crate::scriptthread::to_v3(&result))
    else {
        return tr("Vehicle Jump could not read vehicle position").into();
    };
    let height = VEHICLE_JUMP_HEIGHTS[vehicle_jump_height_index()];
    let Some(kick) = vehicle_jump_kick(vehicle_jump_height_index()) else {
        return tr("Vehicle Jump height is invalid").into();
    };
    if !apply_vehicle_jump_force(&vehicle, kick) {
        if !VEHICLE_JUMP_NATIVE_WARNED.swap(true, Ordering::Relaxed) {
            crate::warn!("vehicle tuning: force native is unavailable for Vehicle Jump");
        }
        return tr("Vehicle Jump force native is unavailable").into();
    }
    VEHICLE_JUMP_LAST_GAME_MS.store(i64::from(now), Ordering::Relaxed);
    *VEHICLE_JUMP_STATE.lock().unwrap() = Some(VehicleJumpState {
        entity,
        started_ms: now,
        last_tick_ms: now,
        initial_z: position[2],
        kick,
        height,
        peak_rise: 0.0,
        rose: false,
        added: 0.0,
    });
    tr("Vehicle Jump started").into()
}
pub fn vehicle_jump() -> String {
    crate::scriptthread::call(vehicle_jump_start_on_thread)
        .unwrap_or_else(|| tr("Vehicle Jump game thread is unavailable").into())
}
pub fn vehicle_jump_frame() {
    let Some(now) = native(GET_GAME_TIMER, &[]).map(|result| result[0] as u32) else {
        return;
    };
    let mut guard = VEHICLE_JUMP_STATE.lock().unwrap();
    let Some(mut state) = *guard else { return };
    let Some(_frame_elapsed_ms) = vehicle_jump_tick_elapsed(state.last_tick_ms, now) else {
        return;
    };
    state.last_tick_ms = now;
    let elapsed_ms = now.wrapping_sub(state.started_ms);
    if elapsed_ms > 6000 || crate::toggles::is_on(crate::toggles::NOCLIP) {
        *guard = None;
        crate::menu::tell(tr("Vehicle Jump tracking ended").into());
        return;
    }
    let Some(ped) = native(PLAYER_PED_ID, &[]) else {
        *guard = None;
        return;
    };
    let Some(entity) =
        native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0]).map(|result| result[0])
    else {
        *guard = None;
        return;
    };
    if entity != state.entity {
        *guard = None;
        crate::menu::tell(tr("Vehicle Jump stopped because you left the vehicle").into());
        return;
    }
    let base = crate::scriptthread::game_base();
    if base == 0 {
        return;
    }
    let vehicle = crate::scriptthread::handle_of(base, entity);
    let Some(velocity) = native(GET_ENTITY_SPEED_VECTOR, &[vehicle[0], vehicle[1], 0])
        .map(|result| crate::scriptthread::to_v3(&result))
    else {
        *guard = None;
        return;
    };
    let Some(position) = native(GET_ENTITY_COORDS, &[vehicle[0], vehicle[1], 0])
        .map(|result| crate::scriptthread::to_v3(&result))
    else {
        *guard = None;
        return;
    };
    if velocity[2] > 0.2 * state.kick {
        state.rose = true;
    }
    if elapsed_ms <= 250
        && state.rose
        && let Some(add) = vehicle_jump_top_up(
            state.kick,
            elapsed_ms as f32 / 1000.0,
            velocity[2],
            state.added,
        )
        && apply_vehicle_jump_force(&vehicle, add)
    {
        state.added += add;
    }
    let at_top = elapsed_ms > 250 && (!state.rose || velocity[2] < 0.0);
    state.peak_rise = state
        .peak_rise
        .max((position[2] - state.initial_z).max(0.0));
    if at_top {
        *guard = None;
        crate::menu::tell(format!(
            "{}: {:.1} m / {:.1} m",
            tr("Vehicle Jump ended"),
            state.peak_rise,
            state.height
        ));
    } else {
        *guard = Some(state);
    }
}

pub fn grip_index() -> usize {
    GRIP_INDEX
        .load(Ordering::Relaxed)
        .min(GRIP_LEVELS.len() - 1)
}

pub fn grip_label() -> String {
    format!("{:.1}x", GRIP_LEVELS[grip_index()])
}

pub fn step_grip(forward: bool) -> String {
    step_idx(&GRIP_INDEX, GRIP_LEVELS.len(), forward);
    GRIP_LAST_GAME_MS.store(-1, Ordering::Relaxed);
    format!("{}: {}", tr("Grip"), grip_label())
}

fn grip_delta(index: usize, speed_mps: f32, dt: f32) -> Option<f32> {
    let grip = *GRIP_LEVELS.get(index)?;
    if index == 0 || !speed_mps.is_finite() || !dt.is_finite() || speed_mps < 1.0 || dt <= 0.0 {
        return None;
    }
    let speed_scale = (speed_mps / 20.0).min(1.0);
    Some((grip - 1.0) * 9.81 * speed_scale * speed_scale * dt.min(0.1))
}

/// Adds Kerosene-style downforce to the grounded road vehicle driven by the player.
pub fn grip_frame() {
    let index = grip_index();
    if index == 0 {
        GRIP_LAST_GAME_MS.store(-1, Ordering::Relaxed);
        return;
    }
    let Some(now) = native(GET_GAME_TIMER, &[]).map(|r| r[0] as u32) else {
        return;
    };
    let previous = GRIP_LAST_GAME_MS.swap(i64::from(now), Ordering::Relaxed);
    if previous < 0 {
        return;
    }
    let elapsed = now.wrapping_sub(previous as u32);
    if elapsed == 0
        || elapsed > 250
        || crate::menu::is_open()
        || crate::toggles::is_on(crate::toggles::NOCLIP)
    {
        return;
    }

    let Some(ped) = native(PLAYER_PED_ID, &[]) else {
        return;
    };
    let Some(entity) = native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0])
        .map(|r| r[0])
        .filter(|&v| v != 0)
    else {
        return;
    };
    let base = crate::scriptthread::game_base();
    if base == 0 {
        return;
    }
    let vehicle = crate::scriptthread::handle_of(base, entity);
    let Some(driver) = native(
        GET_PED_IN_VEHICLE_SEAT,
        &[vehicle[0], vehicle[1], u64::from(u32::MAX)],
    )
    .map(|r| r[0]) else {
        return;
    };
    if driver != ped[0] {
        return;
    }
    let Some(model) = native(GET_ENTITY_MODEL, &vehicle).map(|r| r[0]) else {
        return;
    };
    if !road_vehicle_vehicle(&vehicle, model) {
        return;
    }
    if native(IS_ENTITY_IN_AIR, &vehicle).is_none_or(|r| r[0] & 0xff != 0)
        || native(IS_ENTITY_IN_WATER, &vehicle).is_none_or(|r| r[0] & 0xff != 0)
    {
        return;
    }
    let Some(upright) =
        native(GET_ENTITY_UPRIGHT_VALUE, &vehicle).map(|r| f32::from_bits(r[0] as u32))
    else {
        return;
    };
    if !upright.is_finite() || upright < 0.35 {
        return;
    }
    let Some(speed) = native(GET_ENTITY_SPEED, &vehicle).map(|r| f32::from_bits(r[0] as u32))
    else {
        return;
    };
    let Some(delta) = grip_delta(index, speed, (elapsed.min(100) as f32) / 1000.0) else {
        return;
    };
    if crate::scriptthread::handler(APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS).is_some() {
        native(
            APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS,
            &[
                vehicle[0],
                vehicle[1],
                1,
                0,
                0,
                (-delta).to_bits() as u64,
                0,
                1,
                1,
                0,
            ],
        );
    } else if !GRIP_NATIVE_WARNED.swap(true, Ordering::Relaxed) {
        crate::warn!("vehicle tuning: force native is unavailable for Grip");
    }
}

pub fn brake_power_index() -> usize {
    BRAKE_POWER_INDEX
        .load(Ordering::Relaxed)
        .min(BRAKE_POWER_LABELS.len() - 1)
}

pub fn brake_power_label() -> String {
    match brake_power_index() {
        0 => tr("Stock").to_string(),
        5 => tr("Instant").to_string(),
        index => BRAKE_POWER_LABELS[index].to_string(),
    }
}

pub fn step_brake_power(forward: bool) -> String {
    step_idx(&BRAKE_POWER_INDEX, BRAKE_POWER_LABELS.len(), forward);
    BRAKE_LAST_GAME_MS.store(-1, Ordering::Relaxed);
    format!("{}: {}", tr("Brake Power"), brake_power_label())
}

fn brake_velocity(
    velocity: [f32; 3],
    forward: [f32; 3],
    power_index: usize,
    dt: f32,
) -> Option<[f32; 3]> {
    let multiplier = *BRAKE_POWER_MULTIPLIERS.get(power_index)?;
    if power_index == 0 || !dt.is_finite() || dt <= 0.0 || !velocity.iter().all(|v| v.is_finite()) {
        return None;
    }
    let horizontal_speed = velocity[0].hypot(velocity[1]);
    let ahead = velocity[0] * forward[0] + velocity[1] * forward[1];
    if !horizontal_speed.is_finite() || ahead < 1.0 || horizontal_speed < 1.0 {
        return None;
    }
    let keep = if multiplier == 0.0 {
        0.0
    } else {
        ((horizontal_speed - (multiplier - 1.0) * 8.0 * dt).max(0.0)) / horizontal_speed
    };
    Some([velocity[0] * keep, velocity[1] * keep, velocity[2]])
}

/// Adds braking force only to the road vehicle driven by the player. Runs on the game's script thread.
pub fn brake_power_frame() {
    let power_index = brake_power_index();
    if power_index == 0 {
        BRAKE_LAST_GAME_MS.store(-1, Ordering::Relaxed);
        return;
    }
    let Some(now) = native(GET_GAME_TIMER, &[]).map(|r| r[0] as u32) else {
        return;
    };
    let previous = BRAKE_LAST_GAME_MS.swap(i64::from(now), Ordering::Relaxed);
    if previous < 0 {
        return;
    }
    let elapsed = now.wrapping_sub(previous as u32);
    if elapsed == 0
        || elapsed > 250
        || crate::menu::is_open()
        || crate::toggles::is_on(crate::toggles::NOCLIP)
    {
        return;
    }

    let Some(ped) = native(PLAYER_PED_ID, &[]) else {
        return;
    };
    let Some(entity) = native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0])
        .map(|r| r[0])
        .filter(|&v| v != 0)
    else {
        return;
    };
    let base = crate::scriptthread::game_base();
    if base == 0 {
        return;
    }
    let vehicle = crate::scriptthread::handle_of(base, entity);
    let Some(driver) = native(
        GET_PED_IN_VEHICLE_SEAT,
        &[vehicle[0], vehicle[1], u64::from(u32::MAX)],
    )
    .map(|r| r[0]) else {
        return;
    };
    if driver != ped[0] {
        return;
    }
    let Some(model) = native(GET_ENTITY_MODEL, &vehicle).map(|r| r[0]) else {
        return;
    };
    if !road_vehicle_vehicle(&vehicle, model) {
        return;
    }
    if native(IS_ENTITY_IN_AIR, &vehicle).is_none_or(|r| r[0] & 0xff != 0)
        || native(IS_ENTITY_IN_WATER, &vehicle).is_none_or(|r| r[0] & 0xff != 0)
    {
        return;
    }
    // Match the keyboard and analog trigger checks; the native control also covers remapped brake inputs.
    let keyboard = crate::pressed(0x53); // S; the menu guard prevents search typing from applying brakes.
    let trigger = crate::hotkey::pad_buttons() & crate::hotkey::PAD_LT != 0;
    let mapped_control = native(IS_CONTROL_PRESSED, &[0, 72]).is_some_and(|r| r[0] & 0xff != 0);
    if !(keyboard || trigger || mapped_control) {
        return;
    }

    let Some(velocity) = native(GET_ENTITY_SPEED_VECTOR, &[vehicle[0], vehicle[1], 0])
        .map(|r| crate::scriptthread::to_v3(&r))
    else {
        return;
    };
    let Some(forward) =
        native(GET_ENTITY_FORWARD_VECTOR, &vehicle).map(|r| crate::scriptthread::to_v3(&r))
    else {
        return;
    };
    let Some(velocity) = brake_velocity(
        velocity,
        forward,
        power_index,
        (elapsed.min(100) as f32) / 1000.0,
    ) else {
        return;
    };
    if crate::scriptthread::handler(SET_ENTITY_VELOCITY).is_some() {
        let packed = crate::scriptthread::v3(velocity);
        native(
            SET_ENTITY_VELOCITY,
            &[vehicle[0], vehicle[1], packed[0], packed[1]],
        );
    } else if !BRAKE_NATIVE_WARNED.swap(true, Ordering::Relaxed) {
        crate::warn!("vehicle tuning: velocity native is unavailable for Brake Power");
    }
}

fn step_percent(current: usize, forward: bool) -> usize {
    if forward {
        current.saturating_add(1).min(100)
    } else {
        current.saturating_sub(1)
    }
}

/// Called on the game's script thread each frame; the multiplier is applied only to the player's driven vehicle.
pub fn engine_power_frame() {
    let engine_active = ENGINE_POWER_ACTIVE.load(Ordering::Relaxed);
    let top_speed_active = TOP_SPEED_ACTIVE.load(Ordering::Relaxed);
    if !engine_active && !top_speed_active {
        return;
    }
    let Some(ped) = native(PLAYER_PED_ID, &[]) else {
        return;
    };
    let Some(vehicle_entity) = native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0])
        .map(|r| r[0])
        .filter(|&v| v != 0)
    else {
        *TOP_SPEED_APPLIED.lock().unwrap() = None;
        return;
    };
    let base = crate::scriptthread::game_base();
    if base == 0 {
        return;
    }
    let vehicle = crate::scriptthread::handle_of(base, vehicle_entity);
    let Some(driver) = native(
        GET_PED_IN_VEHICLE_SEAT,
        &[vehicle[0], vehicle[1], u64::from(u32::MAX)],
    )
    .map(|r| r[0]) else {
        return;
    };
    if driver != ped[0] {
        *TOP_SPEED_APPLIED.lock().unwrap() = None;
        return;
    }
    if engine_active {
        if crate::scriptthread::handler(SET_VEHICLE_CHEAT_POWER_INCREASE).is_some() {
            let power = ENGINE_POWER_LEVELS[engine_power_index()];
            native(
                SET_VEHICLE_CHEAT_POWER_INCREASE,
                &[vehicle[0], vehicle[1], u64::from(power.to_bits())],
            );
        } else if !POWER_NATIVE_WARNED.swap(true, Ordering::Relaxed) {
            crate::warn!("vehicle tuning: engine power native is unavailable");
        }
    }
    if top_speed_active {
        let percent = top_speed_percent();
        let mut applied = TOP_SPEED_APPLIED.lock().unwrap();
        if !applied.is_some_and(|(last_vehicle, last_percent)| {
            last_vehicle == vehicle_entity && last_percent == percent
        }) {
            if crate::scriptthread::handler(MODIFY_VEHICLE_TOP_SPEED).is_some() {
                if native(
                    MODIFY_VEHICLE_TOP_SPEED,
                    &[
                        vehicle[0],
                        vehicle[1],
                        u64::from((percent as f32).to_bits()),
                    ],
                )
                .is_some()
                {
                    *applied = Some((vehicle_entity, percent));
                }
            } else if !TOP_SPEED_NATIVE_WARNED.swap(true, Ordering::Relaxed) {
                crate::warn!("vehicle tuning: top speed native is unavailable");
            }
        }
    } else {
        *TOP_SPEED_APPLIED.lock().unwrap() = None;
    }
}

pub fn ap_mode_label() -> String {
    format!(
        "{}: {}",
        tr("Autopilot mode"),
        tr(AP_MODES[ap_mode_index()])
    )
}
pub fn ap_style_label() -> String {
    format!(
        "{}: {}",
        tr("Autopilot style"),
        tr(AP_STYLES[ap_style_index()].0)
    )
}
pub fn ap_speed_label() -> String {
    let speed = match AP_SPEEDS[ap_speed_index()] {
        Some(speed) => format!("{} km/h", (speed * 3.6).round() as u32),
        None => tr("Vehicle maximum (no added limit)").to_string(),
    };
    format!("{}: {speed}", tr("Autopilot speed"))
}
pub fn ap_driver_label() -> String {
    format!(
        "{}: {}",
        tr("Autopilot driver"),
        tr(AP_DRIVERS[ap_driver_index()])
    )
}

pub fn step_ap_mode(fwd: bool) -> String {
    step_idx(&AP_MODE, AP_MODES.len(), fwd);
    ap_mode_label()
}
pub fn step_ap_style(fwd: bool) -> String {
    step_idx(&AP_STYLE, AP_STYLES.len(), fwd);
    ap_style_label()
}
pub fn step_ap_speed(fwd: bool) -> String {
    step_idx(&AP_SPEED_IDX, AP_SPEEDS.len(), fwd);
    ap_speed_label()
}
pub fn step_ap_driver(fwd: bool) -> String {
    step_idx(&AP_DRIVER, AP_DRIVERS.len(), fwd);
    ap_driver_label()
}

fn f32_bits(x: f32) -> u64 {
    u64::from(x.to_bits())
}

fn apply_driver_profile(driver: [u64; 2], speed: f32, style_idx: usize) {
    let (_, style, _, ability, aggr, racing) = AP_STYLES[style_idx % AP_STYLES.len()];
    native(
        SET_DRIVER_ABILITY,
        &[driver[0], driver[1], f32_bits(ability)],
    );
    native(
        SET_DRIVER_AGGRESSIVENESS,
        &[driver[0], driver[1], f32_bits(aggr)],
    );
    native(
        SET_DRIVER_RACING_MODIFIER,
        &[driver[0], driver[1], f32_bits(racing)],
    );

    native(
        SET_DRIVE_TASK_CRUISE_SPEED,
        &[driver[0], driver[1], f32_bits(speed)],
    );
    native(
        SET_DRIVE_TASK_DRIVING_STYLE,
        &[driver[0], driver[1], u64::from(style)],
    );
}

#[derive(Clone, Copy)]
struct DriveOrder {
    driver: [u64; 2],
    vehicle: [u64; 2],
    kind: VehicleKind,
    mode: usize,
    style: usize,
    speed: f32,
    waypoint: Option<[f32; 3]>,
    saved_position: Option<[f32; 3]>,
    cop_target: Option<[u64; 2]>,
}

fn issue_drive_task(order: DriveOrder) {
    let DriveOrder {
        driver,
        vehicle: veh,
        kind: vehicle_kind,
        mode,
        style: style_idx,
        speed,
        waypoint,
        saved_position,
        cop_target,
    } = order;
    let (_, style, against_traffic, _, _, _) = AP_STYLES[style_idx % AP_STYLES.len()];
    apply_driver_profile(driver, speed, style_idx);
    let ag = u64::from(against_traffic);
    if vehicle_kind != VehicleKind::Road {
        native(SET_VEHICLE_ENGINE_ON, &[veh[0], veh[1], 1, 1, 0]);
    }
    if mode == AP_EVADE_POLICE
        && let Some(cop) = cop_target
    {
        native(
            TASK_VEHICLE_MISSION_PED_TARGET,
            &[
                driver[0],
                driver[1],
                veh[0],
                veh[1],
                cop[0],
                cop[1],
                8,
                f32_bits(speed),
                u64::from(style),
                f32_bits(150.0),
                f32_bits(12.0),
                ag,
            ],
        );
        return;
    }
    let route_point = destination_for_mode(mode, waypoint, saved_position);
    let destination = route_point.or_else(|| {
        let p = crate::scriptthread::to_v3(&native(crate::scriptthread::GET_ENTITY_COORDS, &veh)?);
        let f = crate::scriptthread::to_v3(&native(GET_ENTITY_FORWARD_VECTOR, &veh)?);
        let distance = if vehicle_kind == VehicleKind::Plane {
            4000.0
        } else {
            1200.0
        };
        Some([
            p[0] + f[0] * distance,
            p[1] + f[1] * distance,
            p[2] + f[2] * distance,
        ])
    });
    match vehicle_kind {
        VehicleKind::Road => match (mode, destination) {
            (AP_WANDER, _) | (AP_EVADE_POLICE, None) => {
                native(
                    TASK_VEHICLE_DRIVE_WANDER,
                    &[
                        driver[0],
                        driver[1],
                        veh[0],
                        veh[1],
                        f32_bits(speed),
                        u64::from(style),
                        0,
                    ],
                );
            }
            (_, Some([x, y, z]))
                if matches!(mode, AP_TO_WAYPOINT | AP_TO_SAVED_POSITION) && !against_traffic =>
            {
                let at = crate::scriptthread::v3([x, y, z]);
                native(
                    TASK_VEHICLE_DRIVE_TO_DESTINATION,
                    &[
                        driver[0],
                        driver[1],
                        veh[0],
                        veh[1],
                        at[0],
                        at[1],
                        f32_bits(speed),
                        u64::from(style),
                        1,
                        f32_bits(4.0),
                        f32_bits(5.0),
                        0,
                        0,
                    ],
                );
            }
            (_, Some([x, y, z])) => {
                let at = crate::scriptthread::v3([x, y, z]);
                native(
                    TASK_VEHICLE_MISSION_COORS_TARGET,
                    &[
                        driver[0],
                        driver[1],
                        veh[0],
                        veh[1],
                        at[0],
                        at[1],
                        4,
                        f32_bits(speed),
                        u64::from(style),
                        f32_bits(6.0),
                        f32_bits(12.0),
                        ag,
                    ],
                );
            }
            (_, None) => {
                native(
                    TASK_VEHICLE_DRIVE_WANDER,
                    &[
                        driver[0],
                        driver[1],
                        veh[0],
                        veh[1],
                        f32_bits(speed),
                        u64::from(style),
                        0,
                    ],
                );
            }
        },
        VehicleKind::Boat => match (mode, destination) {
            (1, None) => {}
            (_, Some([x, y, z])) => {
                let at = crate::scriptthread::v3([x, y, z]);
                native(
                    TASK_BOAT_MISSION,
                    &[
                        driver[0],
                        driver[1],
                        veh[0],
                        veh[1],
                        0,
                        0,
                        0,
                        0,
                        at[0],
                        at[1],
                        4,
                        f32_bits(speed),
                        u64::from(style),
                        f32_bits(6.0),
                        0,
                    ],
                );
            }
            (_, None) => {}
        },
        VehicleKind::Helicopter => match (mode, destination) {
            (1, None) => {}
            (_, Some([x, y, z])) => {
                let at = crate::scriptthread::v3([x, y, z]);
                native(
                    TASK_HELI_MISSION,
                    &[
                        driver[0],
                        driver[1],
                        veh[0],
                        veh[1],
                        0,
                        0,
                        0,
                        0,
                        at[0],
                        at[1],
                        4,
                        f32_bits(speed),
                        f32_bits(20.0),
                        f32_bits(-1.0),
                        150,
                        f32_bits(40.0),
                        0,
                        0,
                        0,
                        0,
                        0,
                    ],
                );
            }
            (_, None) => {}
        },
        VehicleKind::Plane => match (mode, destination) {
            (1, None) => {}
            (_, Some([x, y, z])) => {
                let at = crate::scriptthread::v3([x, y, z + 150.0]);
                native(
                    TASK_PLANE_MISSION,
                    &[
                        driver[0],
                        driver[1],
                        veh[0],
                        veh[1],
                        0,
                        0,
                        0,
                        0,
                        at[0],
                        at[1],
                        4,
                        f32_bits(speed),
                        f32_bits(50.0),
                        f32_bits(-1.0),
                        300,
                        0,
                        0,
                        0,
                        0,
                    ],
                );
            }
            (_, None) => {}
        },
    }
}

fn nearest_cop(g: &crate::locate::Game) -> Option<[u64; 2]> {
    let Ok(me_e) = crate::game::player_ped(g) else {
        return None;
    };
    let at = crate::game::world_position(me_e)?;
    let mut near: Vec<(f32, u64)> = crate::people::peds_near(g, me_e, at, 180.0)
        .into_iter()
        .filter_map(|e| {
            crate::game::world_position(e).map(|q| ((q[0] - at[0]).hypot(q[1] - at[1]), e))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let base = g.base;
    crate::scriptthread::call(move || {
        let p = native(GET_PLAYER_INDEX, &[]).map_or(0, |r| r[0]);
        let wanted = native(GET_PLAYER_WANTED_LEVEL, &[p]).map_or(0, |r| r[0] as u32);
        if wanted == 0 {
            return None;
        }
        near.into_iter()
            .map(|(_, e)| crate::scriptthread::handle_of(base, e))
            .find(|&h| {
                h[0] != 0
                    && native(DOES_ENTITY_EXIST, &h).is_some_and(|r| r[0] & 0xff != 0)
                    && native(IS_PED_DEAD_OR_DYING, &[h[0], h[1], 1])
                        .is_some_and(|r| r[0] & 0xff == 0)
                    && native(IS_PED_A_COP, &h).is_some_and(|r| r[0] & 0xff != 0)
            })
    })
    .flatten()
}

fn stop_session(restore_driver_seat: bool) {
    AUTOPILOT.store(false, Ordering::Relaxed);
    let Some(sess) = AP_SESSION.lock().unwrap().take() else {
        return;
    };
    crate::warn!("autopilot: stopped");
    crate::scriptthread::call(move || {
        if let Some(me) = native(PLAYER_PED_ID, &[]) {
            native(CLEAR_PED_TASKS, &[me[0], me[1], 1, 0]);
            if (sess.ghost || sess.partner) && restore_driver_seat {
                let in_v = native(GET_VEHICLE_PED_IS_USING, &[me[0], me[1], 0])
                    .is_some_and(|r| r[0] == sess.veh[0]);
                if in_v {
                    native(
                        SET_PED_INTO_VEHICLE,
                        &[
                            me[0],
                            me[1],
                            sess.veh[0],
                            sess.veh[1],
                            u64::from((-1i32) as u32),
                        ],
                    );
                }
            }
        }
        if sess.partner {
            native(CLEAR_PED_TASKS, &[sess.driver[0], sess.driver[1], 1, 0]);
        }
    });
    if sess.ghost {
        crate::people::delete(sess.driver);
    }
}

pub fn autopilot(g: &crate::locate::Game) -> String {
    if AUTOPILOT.load(Ordering::Relaxed) {
        stop_session(true);
        return "autopilot off".into();
    }
    let mode = ap_mode_index();
    let style_idx = ap_style_index();
    let speed_idx = ap_speed_index();
    let driver_pref = ap_driver_index();
    let waypoint = crate::spawn::waypoint(g).map(|[x, y]| {
        let z = crate::spawn::ground_z(g, x, y, 1000.0).unwrap_or(0.0);
        [x, y, z]
    });
    let saved_position = crate::positions::last_saved_target();
    if mode == AP_TO_WAYPOINT && waypoint.is_none() {
        return "no waypoint set on the map".into();
    }
    if mode == AP_TO_SAVED_POSITION && saved_position.is_none() {
        return "no saved position".into();
    }

    let cop = if mode == AP_EVADE_POLICE {
        nearest_cop(g)
    } else {
        None
    };
    let partner_ped = if driver_pref == 2 {
        crate::scriptthread::call(|| {
            let partner = native(GET_PARTNER_CHARACTER_HASH, &[])?[0] as u32;
            let entry = native(QUERY_PERSCHAR_INDEX_FROM_HASH, &[u64::from(partner)])
                .filter(|r| r[0] != 0)?;
            native(GET_PERSCHAR_PED_INDEX, &[entry[0], entry[1]])
                .map(|r| [r[0], r[1]])
                .filter(|ped| {
                    ped[0] != 0 && native(DOES_ENTITY_EXIST, ped).is_some_and(|r| r[0] & 0xff != 0)
                })
        })
        .flatten()
    } else {
        None
    };
    if driver_pref == 2 && partner_ped.is_none() {
        return "partner driver is unavailable; choose Ghost driver or Solo".into();
    }

    let ghost_ped = if driver_pref == 1 {
        crate::people::spawn_story(g, GHOST_DRIVER_MODEL).ok()
    } else {
        None
    };
    let result = crate::scriptthread::call(move || {
        let me = native(PLAYER_PED_ID, &[])?;
        let me_h = [me[0], me[1]];
        let veh = native(GET_VEHICLE_PED_IS_USING, &[me[0], me[1], 0]).filter(|r| r[0] != 0)?;
        let veh_h = [veh[0], veh[1]];
        let model = native(GET_ENTITY_MODEL, &veh_h)?[0];
        let vehicle_kind = classify_vehicle(
            native(IS_THIS_MODEL_A_BOAT, &[model]).is_some_and(|r| r[0] & 0xff != 0),
            native(IS_THIS_MODEL_A_HELI, &[model]).is_some_and(|r| r[0] & 0xff != 0),
            native(IS_THIS_MODEL_A_PLANE, &[model]).is_some_and(|r| r[0] & 0xff != 0),
        );
        let model_max_speed = native(GET_VEHICLE_ESTIMATED_MAX_SPEED, &veh_h)
            .map_or(0.0, |r| f32::from_bits(r[0] as u32));
        let Some(speed) = cruise_speed(speed_idx, model_max_speed) else {
            return Some(Err(
                "could not read this vehicle's estimated maximum speed".to_string()
            ));
        };
        let partner = partner_ped.is_some();
        let driver_h = if let Some(pp) = partner_ped {
            native(
                SET_PED_INTO_VEHICLE,
                &[me_h[0], me_h[1], veh_h[0], veh_h[1], 0],
            );
            native(
                SET_PED_INTO_VEHICLE,
                &[pp[0], pp[1], veh_h[0], veh_h[1], u64::from((-1i32) as u32)],
            );
            pp
        } else if let Some(gp) = ghost_ped {
            native(SET_ENTITY_ALPHA, &[gp[0], gp[1], 0, 0]);
            native(SET_ENTITY_INVINCIBLE, &[gp[0], gp[1], 1]);
            native(
                SET_PED_INTO_VEHICLE,
                &[me_h[0], me_h[1], veh_h[0], veh_h[1], 0],
            );
            native(
                SET_PED_INTO_VEHICLE,
                &[gp[0], gp[1], veh_h[0], veh_h[1], u64::from((-1i32) as u32)],
            );
            gp
        } else {
            me_h
        };
        issue_drive_task(DriveOrder {
            driver: driver_h,
            vehicle: veh_h,
            kind: vehicle_kind,
            mode,
            style: style_idx,
            speed,
            waypoint,
            saved_position,
            cop_target: cop,
        });
        Some(Ok((
            veh_h,
            driver_h,
            partner,
            vehicle_kind,
            model_max_speed,
        )))
    })
    .flatten();

    match result {
        Some(Ok((veh_h, driver_h, partner, vehicle_kind, model_max_speed))) => {
            let ghost = ghost_ped.is_some() && !partner;
            let now = std::time::Instant::now();
            *AP_SESSION.lock().unwrap() = Some(ApSession {
                veh: veh_h,
                driver: driver_h,
                vehicle_kind,
                model_max_speed,
                ghost,
                partner,
                waypoint,
                saved_position,
                last_mode: mode,
                last_style: style_idx,
                last_speed: speed_idx,
                last_target: desired_target(mode, waypoint, saved_position, cop),
                last_evade_check: now,
                last_tick: now,
                stuck: StuckTracker::default(),
            });
            AUTOPILOT.store(true, Ordering::Relaxed);
            crate::warn!(
                "autopilot: start mode={} style={} speed={} km/h vehicle={:?}",
                AP_MODES[mode],
                AP_STYLES[style_idx].0,
                (cruise_speed(speed_idx, model_max_speed).unwrap_or(0.0) * 3.6).round() as u32,
                vehicle_kind
            );
            match mode {
                AP_EVADE_POLICE => "autopilot: evading police".into(),
                AP_WANDER => "autopilot: wandering".into(),
                AP_TO_SAVED_POSITION => {
                    let [x, y, _] = saved_position.unwrap_or([0.0; 3]);
                    format!("{} {x:.0}, {y:.0}", tr("Driving to saved position"))
                }
                _ => {
                    let [x, y, _] = waypoint.unwrap_or([0.0; 3]);
                    format!("driving you to the waypoint {x:.0}, {y:.0}")
                }
            }
        }
        Some(Err(error)) => {
            if let Some(gp) = ghost_ped {
                crate::people::delete(gp);
            }
            error
        }
        None => {
            if let Some(gp) = ghost_ped {
                crate::people::delete(gp);
            }
            NO_CAR.into()
        }
    }
}

pub fn autopilot_waypoint(g: &crate::locate::Game) -> String {
    if AUTOPILOT.load(Ordering::Relaxed) {
        return autopilot(g);
    }
    let previous_mode = AP_MODE.swap(AP_TO_WAYPOINT, Ordering::Relaxed);
    let status = autopilot(g);
    if !AUTOPILOT.load(Ordering::Relaxed) {
        AP_MODE.store(previous_mode, Ordering::Relaxed);
    }
    status
}

pub fn tick(g: &crate::locate::Game) {
    if !AUTOPILOT.load(Ordering::Relaxed) {
        return;
    }
    let (
        veh,
        driver,
        vehicle_kind,
        model_max_speed,
        waypoint,
        saved_position,
        mode,
        style_idx,
        speed_idx,
        last_target,
        need_reissue,
        need_evade,
        dt_ms,
    ) = {
        let mut guard = AP_SESSION.lock().unwrap();
        let Some(sess) = guard.as_mut() else {
            AUTOPILOT.store(false, Ordering::Relaxed);
            return;
        };
        let now = std::time::Instant::now();
        let dt_ms = now.duration_since(sess.last_tick).as_millis() as u64;
        sess.last_tick = now;
        let cur_mode = ap_mode_index();
        let cur_style = ap_style_index();
        let cur_speed = ap_speed_index();
        let changed = cur_mode != sess.last_mode
            || cur_style != sess.last_style
            || cur_speed != sess.last_speed;
        sess.last_mode = cur_mode;
        sess.last_style = cur_style;
        sess.last_speed = cur_speed;
        let evade_due = cur_mode == AP_EVADE_POLICE
            && now.duration_since(sess.last_evade_check) >= std::time::Duration::from_millis(1500);
        if evade_due {
            sess.last_evade_check = now;
        }
        (
            sess.veh,
            sess.driver,
            sess.vehicle_kind,
            sess.model_max_speed,
            sess.waypoint,
            sess.saved_position,
            cur_mode,
            cur_style,
            cur_speed,
            sess.last_target,
            changed,
            evade_due,
            dt_ms,
        )
    };

    if mode == AP_TO_SAVED_POSITION && saved_position.is_none() {
        stop_session(true);
        crate::menu::tell("no saved position".into());
        return;
    }
    let cop = if need_evade { nearest_cop(g) } else { None };
    let polled_target = if need_reissue || need_evade {
        Some(desired_target(mode, waypoint, saved_position, cop))
    } else {
        None
    };
    let target = polled_target.unwrap_or(last_target);
    let should_issue = need_reissue || polled_target.is_some_and(|t| t != last_target);
    let Some(speed) = cruise_speed(speed_idx, model_max_speed) else {
        crate::warn!("autopilot: vehicle maximum speed unavailable; stopping");
        stop_session(true);
        return;
    };

    let state = crate::scriptthread::call(move || {
        let me = native(PLAYER_PED_ID, &[])?;
        let cur_veh = native(GET_VEHICLE_PED_IS_USING, &[me[0], me[1], 0])
            .map(|r| r[0])
            .unwrap_or(0);
        if cur_veh != veh[0] {
            return Some((false, 0.0f32, None));
        }
        let spd = native(GET_ENTITY_SPEED, &veh).map_or(0.0, |r| f32::from_bits(r[0] as u32));
        if should_issue {
            issue_drive_task(DriveOrder {
                driver,
                vehicle: veh,
                kind: vehicle_kind,
                mode,
                style: style_idx,
                speed,
                waypoint,
                saved_position,
                cop_target: cop,
            });
        }
        let dist = native(GET_ENTITY_COORDS, &veh)
            .map(|r| crate::scriptthread::to_v3(&r))
            .zip(destination_for_mode(mode, waypoint, saved_position))
            .map(|(position, target)| waypoint_distance(position, target, vehicle_kind));
        Some((true, spd, dist))
    })
    .flatten();

    let Some((in_car, cur_spd, dist_to_waypoint)) = state else {
        return;
    };
    if !in_car {
        stop_session(false);
        return;
    }
    if should_issue {
        if let Some(sess) = AP_SESSION.lock().unwrap().as_mut() {
            sess.last_target = target;
        }
        crate::warn!("autopilot: target {target:?}");
    }
    if matches!(mode, AP_TO_WAYPOINT | AP_TO_SAVED_POSITION)
        && arrived(dist_to_waypoint, vehicle_kind)
    {
        crate::warn!("autopilot: arrived at the destination");
        stop_session(true);
        return;
    }
    let stuck_hit = recovery_allowed(style_idx) && {
        let mut guard = AP_SESSION.lock().unwrap();
        guard
            .as_mut()
            .is_some_and(|sess| sess.stuck.update(cur_spd, dt_ms))
    };
    if stuck_hit {
        crate::warn!("autopilot: stuck at {cur_spd:.1} m/s for {STUCK_MS} ms, reversing");
        crate::scriptthread::call(move || {
            native(
                TASK_VEHICLE_TEMP_ACTION,
                &[driver[0], driver[1], veh[0], veh[1], 28, STUCK_REVERSE_MS],
            );
            issue_drive_task(DriveOrder {
                driver,
                vehicle: veh,
                kind: vehicle_kind,
                mode,
                style: style_idx,
                speed,
                waypoint,
                saved_position,
                cop_target: cop,
            });
        });
    }
}

pub fn shutdown() {
    if AUTOPILOT.load(Ordering::Relaxed) {
        stop_session(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autopilot_style_flags_match_expected_modes() {
        assert_eq!(AP_STYLES[0].1, 0x000C_00AB);
        assert!(!AP_STYLES[0].2);
        assert_eq!(AP_STYLES[1].1, 0x0010_4014);
        assert!(!AP_STYLES[1].2);
        assert_eq!(AP_STYLES[2].1, 0x0010_4014);
        assert!(!AP_STYLES[2].2);
        assert_eq!(
            (AP_STYLES[2].3, AP_STYLES[2].4, AP_STYLES[2].5),
            (1.0, 0.5, 0.8)
        );
    }

    #[test]
    fn autopilot_speed_and_mode_sliders_wrap_cleanly() {
        AP_MODE.store(0, Ordering::Relaxed);
        AP_STYLE.store(0, Ordering::Relaxed);
        AP_SPEED_IDX.store(0, Ordering::Relaxed);
        AP_DRIVER.store(0, Ordering::Relaxed);
        step_ap_mode(false);
        assert_eq!(ap_mode_index(), AP_MODES.len() - 1);
        step_ap_style(true);
        assert_eq!(ap_style_index(), 1);
        step_ap_speed(false);
        assert_eq!(ap_speed_index(), AP_SPEEDS.len() - 1);
        step_ap_driver(true);
        assert_eq!(ap_driver_index(), 1);
    }

    #[test]
    fn engine_power_levels_wrap_between_stock_and_fifty_times() {
        assert_eq!(
            ENGINE_POWER_LEVELS,
            [1.0, 1.5, 2.0, 3.0, 5.0, 10.0, 25.0, 50.0]
        );
        assert_eq!(
            step_index(0, ENGINE_POWER_LEVELS.len(), false),
            ENGINE_POWER_LEVELS.len() - 1
        );
        assert_eq!(
            step_index(
                ENGINE_POWER_LEVELS.len() - 1,
                ENGINE_POWER_LEVELS.len(),
                true
            ),
            0
        );
    }

    #[test]
    fn brake_power_has_stock_progressive_and_instant_choices() {
        assert_eq!(
            BRAKE_POWER_LABELS,
            ["Stock", "2x", "3x", "5x", "10x", "Instant"]
        );
        assert_eq!(BRAKE_POWER_MULTIPLIERS, [1.0, 2.0, 3.0, 5.0, 10.0, 0.0]);
        assert_eq!(
            step_index(0, BRAKE_POWER_LABELS.len(), false),
            BRAKE_POWER_LABELS.len() - 1
        );
        assert_eq!(
            step_index(BRAKE_POWER_LABELS.len() - 1, BRAKE_POWER_LABELS.len(), true),
            0
        );
    }

    #[test]
    fn brake_velocity_adds_forward_deceleration_and_preserves_vertical_speed() {
        let velocity = brake_velocity([0.0, 12.0, 3.0], [0.0, 1.0, 0.0], 1, 0.1).unwrap();
        assert!((velocity[1] - 11.2).abs() < 0.001);
        assert_eq!(velocity[2], 3.0);
        assert_eq!(
            brake_velocity([0.0, -12.0, 3.0], [0.0, 1.0, 0.0], 1, 0.1),
            None,
            "braking must not accelerate a reversing vehicle"
        );
        assert_eq!(
            brake_velocity([0.0, 0.8, 0.0], [0.0, 1.0, 0.0], 1, 0.1),
            None,
            "do not inject a stop at low speed"
        );
        assert_eq!(
            brake_velocity([0.0, 12.0, 3.0], [0.0, 1.0, 0.0], 5, 0.1),
            Some([0.0, 0.0, 3.0])
        );
    }

    #[test]
    fn top_speed_percent_stays_between_zero_and_one_hundred() {
        assert_eq!(step_percent(0, false), 0);
        assert_eq!(step_percent(100, true), 100);
        assert_eq!(step_percent(40, false), 39);
        assert_eq!(step_percent(40, true), 41);
    }

    #[test]
    fn vehicle_speed_cap_uses_preset_or_estimated_model_maximum() {
        assert_eq!(cruise_speed(0, 120.0), Some(20.0));
        assert_eq!(cruise_speed(AP_SPEEDS.len() - 1, 120.0), Some(120.0));
        assert_eq!(cruise_speed(AP_SPEEDS.len() - 1, 0.0), None);
        assert_eq!(cruise_speed(AP_SPEEDS.len() - 1, f32::INFINITY), None);
    }

    #[test]
    fn vehicle_kind_prefers_aircraft_over_overlapping_classification() {
        assert_eq!(classify_vehicle(false, false, true), VehicleKind::Plane);
        assert_eq!(
            classify_vehicle(false, true, false),
            VehicleKind::Helicopter
        );
        assert_eq!(classify_vehicle(true, false, false), VehicleKind::Boat);
        assert_eq!(classify_vehicle(false, false, false), VehicleKind::Road);
    }

    #[test]
    fn vehicle_jump_frame_guard_ignores_a_paused_game_timer_and_handles_wrap() {
        assert_eq!(vehicle_jump_tick_elapsed(100, 100), None);
        assert_eq!(vehicle_jump_tick_elapsed(100, 116), Some(16));
        assert_eq!(vehicle_jump_tick_elapsed(u32::MAX - 15, 16), Some(32));
    }

    #[test]
    fn vehicle_jump_hotkey_accepts_supported_keys_and_skips_reserved_keys() {
        assert!(vehicle_jump_key_allowed(0x42, 0x77, 0x75, 0x74));
        assert!(vehicle_jump_key_allowed(0x70, 0x77, 0x75, 0x74));
        assert!(vehicle_jump_key_allowed(0, 0x77, 0x75, 0x74));
        assert!(!vehicle_jump_key_allowed(0x77, 0x77, 0x75, 0x74));
        assert!(!vehicle_jump_key_allowed(0x75, 0x77, 0x75, 0x74));
        assert!(!vehicle_jump_key_allowed(0x74, 0x77, 0x75, 0x74));
        assert!(!vehicle_jump_key_allowed(0x57, 0x77, 0x75, 0x74));
        assert!(!vehicle_jump_key_allowed(0x20, 0x77, 0x75, 0x74));
    }

    #[test]
    fn vehicle_jump_keyboard_binding_keeps_the_existing_settings_key() {
        let previous = VEHICLE_JUMP_KEY.swap(0x42, Ordering::Relaxed);
        assert!(vehicle_jump_settings().contains("vehicle_jump_key=42\n"));
        VEHICLE_JUMP_KEY.store(previous, Ordering::Relaxed);
    }

    #[test]
    fn vehicle_jump_kick_and_spring_correction_are_bounded() {
        assert!((vehicle_jump_kick(4).unwrap() - (2.0_f32 * 9.81 * 3.0).sqrt()).abs() < 0.001);
        assert!(vehicle_jump_kick(99).is_none());
        let kick = vehicle_jump_kick(4).unwrap();
        assert_eq!(vehicle_jump_top_up(kick, 0.0, kick, 0.0), None);
        let correction = vehicle_jump_top_up(kick, 0.1, 0.0, 0.0).unwrap();
        assert!(correction <= 0.5 * kick);
        assert_eq!(vehicle_jump_top_up(kick, 0.3, 0.0, 0.0), None);
        assert_eq!(vehicle_jump_top_up(kick, 0.1, 0.0, 0.5 * kick), None);
    }

    #[test]
    fn grip_downforce_scales_with_speed_and_level_and_is_bounded() {
        assert_eq!(grip_delta(0, 20.0, 0.1), None);
        assert!((grip_delta(4, 20.0, 0.1).unwrap() - 1.962).abs() < 0.001);
        assert!((grip_delta(8, 10.0, 0.1).unwrap() - 0.981).abs() < 0.001);
        assert_eq!(grip_delta(8, 0.99, 0.1), None);
        assert_eq!(grip_delta(8, f32::NAN, 0.1), None);
        assert_eq!(grip_delta(8, 20.0, 0.0), None);
        assert_eq!(grip_delta(99, 20.0, 0.1), None);
        assert!((grip_delta(8, 100.0, 1.0).unwrap() - 3.924).abs() < 0.001);
    }

    #[test]
    fn road_vehicle_type_excludes_water_aircraft_and_train_classes() {
        for class in [14, 15, 16, 21] {
            assert!(
                !road_vehicle_type(class, false, false, false, false),
                "excluded vehicle class {class}"
            );
        }
        for class in [0, 8, 9, 13, 17, 18, 20, 22, 23, 24, 25, 26, 27, 28, 29] {
            assert!(
                road_vehicle_type(class, false, false, false, false),
                "Kerosene treats this road class as eligible: {class}"
            );
        }
        assert!(!road_vehicle_type(0, true, false, false, false));
        assert!(!road_vehicle_type(0, false, true, false, false));
        assert!(!road_vehicle_type(0, false, false, true, false));
        assert!(!road_vehicle_type(0, false, false, false, true));
    }

    #[test]
    fn anti_stuck_requires_long_stop_and_respects_cooldown() {
        let mut t = StuckTracker::default();
        // A short stop (a traffic light) must not reverse the car.
        assert!(!t.update(0.0, STUCK_MS - 1));
        // Moving resets the counter.
        assert!(!t.update(5.0, 1));
        assert!(!t.update(0.0, STUCK_MS - 1));
        // Reaching the threshold fires the recovery.
        assert!(t.update(0.0, 1));
        // The cooldown prevents an immediate re-trigger.
        assert!(!t.update(0.0, STUCK_COOLDOWN_MS - 1));
        assert!(!t.update(0.0, 1));
        // After the cooldown the tracker can fire again.
        assert!(!t.update(0.0, STUCK_MS - 1));
        assert!(t.update(0.0, 1));
    }

    #[test]
    fn desired_target_distinguishes_police_waypoint_saved_position_and_wander() {
        let cop = Some([7u64, 0]);
        let wp = Some([1.0f32, 2.0, 3.0]);
        let saved = Some([4.0f32, 5.0, 6.0]);
        assert_eq!(
            desired_target(AP_EVADE_POLICE, wp, saved, cop),
            DriveTarget::Cop(7)
        );
        assert_eq!(
            desired_target(AP_EVADE_POLICE, wp, saved, None),
            DriveTarget::Waypoint
        );
        assert_eq!(
            desired_target(AP_EVADE_POLICE, None, saved, None),
            DriveTarget::Wander
        );
        // Wander never looks at a waypoint.
        assert_eq!(
            desired_target(AP_WANDER, wp, saved, cop),
            DriveTarget::Wander
        );
        assert_eq!(
            desired_target(AP_TO_WAYPOINT, wp, saved, cop),
            DriveTarget::Waypoint
        );
        assert_eq!(
            desired_target(AP_TO_WAYPOINT, None, saved, cop),
            DriveTarget::Wander
        );
        assert_eq!(
            desired_target(AP_TO_SAVED_POSITION, wp, saved, cop),
            DriveTarget::SavedPosition
        );
        assert_eq!(
            desired_target(AP_TO_SAVED_POSITION, wp, None, cop),
            DriveTarget::Wander
        );
        assert_eq!(destination_for_mode(AP_TO_SAVED_POSITION, wp, saved), saved);
        assert_eq!(destination_for_mode(AP_WANDER, wp, saved), None);
    }

    #[test]
    fn arrival_radius_marks_close_waypoints() {
        assert!(!arrived(None, VehicleKind::Road));
        assert!(arrived(Some(0.0), VehicleKind::Road));
        assert!(arrived(Some(ARRIVE_RADIUS), VehicleKind::Road));
        assert!(!arrived(Some(ARRIVE_RADIUS + 0.1), VehicleKind::Road));
        assert!(!arrived(Some(40.0), VehicleKind::Road));
        assert!(arrived(Some(40.0), VehicleKind::Plane));
    }

    #[test]
    fn plane_arrival_distance_includes_the_commanded_altitude() {
        let waypoint = [10.0, 20.0, 30.0];
        assert_eq!(
            waypoint_distance([10.0, 20.0, 180.0], waypoint, VehicleKind::Plane),
            0.0
        );
        assert_eq!(
            waypoint_distance([10.0, 20.0, 30.0], waypoint, VehicleKind::Plane),
            150.0
        );
        assert_eq!(
            waypoint_distance([10.0, 20.0, 30.0], waypoint, VehicleKind::Road),
            0.0
        );
    }

    #[test]
    fn only_keep_moving_styles_use_the_stuck_recovery() {
        assert!(!recovery_allowed(0)); // Normal stops for traffic and lights
        assert!(recovery_allowed(1)); // Fast
        assert!(recovery_allowed(2)); // Aggressive
    }

    #[test]
    fn siren_parts_are_added_only_when_missing() {
        assert_eq!(
            SIREN_PARTS,
            [0x4FD2_48B1, 0xE98F_6CA0, 0xECEA_BCD5, 0x8B99_F1D5]
        );
        assert_eq!(siren_parts_needed(&[]), SIREN_PARTS);
        assert_eq!(
            siren_parts_needed(&[SIREN_PARTS[0], SIREN_PARTS[2]]),
            [SIREN_PARTS[1], SIREN_PARTS[3]]
        );
        assert!(siren_parts_needed(&SIREN_PARTS).is_empty());
    }

    #[test]
    fn vehicle_stunt_velocity_uses_flat_normalized_forward_and_right() {
        assert_eq!(
            stunt_velocity([0.0, 2.0, 1.0], 36.0, 0.0, 1.5),
            [0.0, 36.0, 1.5]
        );
        let diagonal = stunt_velocity([3.0, 4.0, 8.0], 10.0, 18.0, 12.0);
        assert!((diagonal[0] - 20.4).abs() < 0.0001);
        assert!((diagonal[1] + 2.8).abs() < 0.0001);
        assert_eq!(diagonal[2], 12.0);
        assert_eq!(
            stunt_velocity([0.0, 0.0, 1.0], 10.0, 18.0, 12.0),
            [18.0, 10.0, 12.0]
        );
    }
}
