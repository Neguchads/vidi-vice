// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
use crate::lang::tr;

use crate::scriptthread::{GET_ENTITY_COORDS, PLAYER_PED_ID, native};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
const SET_VEHICLE_ENGINE_ON: u64 = 0x3465_D187_49B3_05EB;
const IS_VEHICLE_ENGINE_ON: u64 = 0xD336_13CF_E552_CF8A;
const SET_VEHICLE_LIGHTS: u64 = 0x6AD3_5182_9D60_F5F1;
const SET_VEHICLE_INDICATOR_LIGHTS: u64 = 0x1561_A233_A564_614A;
const SET_VEHICLE_DOOR_OPEN: u64 = 0x5B98_DBED_AAF3_1C6D;
const SET_VEHICLE_DOORS_SHUT: u64 = 0xA4EE_0DA5_5B00_329B;
const GET_VEHICLE_DOOR_ANGLE_RATIO: u64 = 0x098A_5D55_219F_EBD4;
const GET_ENTITY_FORWARD_VECTOR: u64 = 0xA44F_6468_DBED_263F;
const SET_ENTITY_VELOCITY: u64 = 0x9169_2E90_E366_4484;

pub const LIGHTS: [(&str, u64); 3] = [("game", 0), ("on", 2), ("off", 1)];
pub static LIGHT: AtomicUsize = AtomicUsize::new(0);
pub static HAZARDS: AtomicBool = AtomicBool::new(false);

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
        let velocity = crate::scriptthread::v3(stunt_velocity(direction, forward_speed, side_speed, vertical_speed));
        if native(SET_ENTITY_VELOCITY, &[vehicle[0], vehicle[1], velocity[0], velocity[1]]).is_some() {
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
        native(SET_VEHICLE_ENGINE_ON, &[v[0], v[1], u64::from(!on), 1, u64::from(on)]);
        if on { "engine off" } else { "engine on" }
    })
    .unwrap_or(NO_CAR)
    .into()
}

pub fn lights_label() -> String {
    format!("{}: {}", tr("Lights"), match LIGHTS[LIGHT.load(Ordering::Relaxed) % LIGHTS.len()].0 { "game" => tr("game"), v => v })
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
        let open = (0..6).any(|d| native(GET_VEHICLE_DOOR_ANGLE_RATIO, &[v[0], v[1], d]).is_some_and(|r| f32::from_bits(r[0] as u32) > 0.1));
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
            native(SET_VEHICLE_INDICATOR_LIGHTS, &[v[0], v[1], side, u64::from(on)]);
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
    let Ok(ped) = crate::game::player_ped(g) else { return "no player".into() };
    let (Some(p), Some(rot)) = (crate::game::world_position(ped), crate::mem::read::<[f32; 2]>(ped + 0x50)) else { return "no player".into() };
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
const TASK_VEHICLE_TEMP_ACTION: u64 = 0x4CC6_1ED6_3BD6_2311;
const SET_DRIVER_ABILITY: u64 = 0xFBD0_3A3C_4E6A_0057;
const SET_DRIVER_AGGRESSIVENESS: u64 = 0x35EF_B1C3_58CE_09F7;
const SET_DRIVER_RACING_MODIFIER: u64 = 0xF15B_4D68_212A_50A5;
const SET_DRIVE_TASK_CRUISE_SPEED: u64 = 0x82CE_26F7_A364_7B42;
const SET_DRIVE_TASK_MAX_CRUISE_SPEED: u64 = 0x460F_48B9_BFB5_A556;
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
/// Within this distance (m) of the waypoint the car has arrived and must not
/// be pushed back onto the road by the anti-stuck watchdog.
const ARRIVE_RADIUS: f32 = 25.0;

/// The normal driving style stops for traffic and lights; reversing there
/// would hit whatever is behind. Only the styles meant to keep moving use the
/// anti-stuck recovery.
fn recovery_allowed(style_idx: usize) -> bool {
    style_idx != 0
}

pub const AP_MODES: [&str; 3] = ["To waypoint", "Evade police", "Wander"];
pub const AP_STYLES: [(&str, u32, bool, f32, f32, f32); 3] = [
    ("Normal", 0x000C_00AB, false, 0.7, 0.3, 0.2),
    ("Fast (skip lights)", 0x0010_4014, false, 1.0, 0.85, 0.8),
    ("Aggressive (cut traffic)", 0x0004_002C, true, 1.0, 1.0, 1.0),
];
pub const AP_SPEEDS: [f32; 6] = [20.0, 30.0, 45.0, 60.0, 75.0, 90.0];
pub const AP_DRIVERS: [&str; 3] = ["Solo (you drive)", "Ghost driver (you shoot)", "Partner (you shoot)"];

pub static AUTOPILOT: AtomicBool = AtomicBool::new(false);
pub static AP_MODE: AtomicUsize = AtomicUsize::new(0);
pub static AP_STYLE: AtomicUsize = AtomicUsize::new(0);
pub static AP_SPEED_IDX: AtomicUsize = AtomicUsize::new(1);
pub static AP_DRIVER: AtomicUsize = AtomicUsize::new(0);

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
}

fn desired_target(mode: usize, waypoint: Option<[f32; 3]>, cop: Option<[u64; 2]>) -> DriveTarget {
    match mode {
        1 => match (cop, waypoint) {
            (Some(c), _) => DriveTarget::Cop(c[0]),
            (None, Some(_)) => DriveTarget::Waypoint,
            (None, None) => DriveTarget::Wander,
        },
        2 => DriveTarget::Wander,
        _ => {
            if waypoint.is_some() {
                DriveTarget::Waypoint
            } else {
                DriveTarget::Wander
            }
        }
    }
}

fn arrived(dist_to_waypoint: Option<f32>) -> bool {
    dist_to_waypoint.is_some_and(|d| d <= ARRIVE_RADIUS)
}

struct ApSession {
    veh: [u64; 2],
    driver: [u64; 2],
    ghost: bool,
    partner: bool,
    waypoint: Option<[f32; 3]>,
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
    let cur = atom.load(Ordering::Relaxed) % len;
    let next = if fwd { (cur + 1) % len } else { (cur + len - 1) % len };
    atom.store(next, Ordering::Relaxed);
    next
}

pub fn ap_mode_index() -> usize { AP_MODE.load(Ordering::Relaxed) % AP_MODES.len() }
pub fn ap_style_index() -> usize { AP_STYLE.load(Ordering::Relaxed) % AP_STYLES.len() }
pub fn ap_speed_index() -> usize { AP_SPEED_IDX.load(Ordering::Relaxed) % AP_SPEEDS.len() }
pub fn ap_driver_index() -> usize { AP_DRIVER.load(Ordering::Relaxed) % AP_DRIVERS.len() }

pub fn ap_mode_label() -> String { format!("{}: {}", tr("Autopilot mode"), tr(AP_MODES[ap_mode_index()])) }
pub fn ap_style_label() -> String { format!("{}: {}", tr("Autopilot style"), tr(AP_STYLES[ap_style_index()].0)) }
pub fn ap_speed_label() -> String {
    let kmh = (AP_SPEEDS[ap_speed_index()] * 3.6).round() as u32;
    format!("{}: {} km/h", tr("Autopilot speed"), kmh)
}
pub fn ap_driver_label() -> String { format!("{}: {}", tr("Autopilot driver"), tr(AP_DRIVERS[ap_driver_index()])) }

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
    native(SET_DRIVER_ABILITY, &[driver[0], driver[1], f32_bits(ability)]);
    native(SET_DRIVER_AGGRESSIVENESS, &[driver[0], driver[1], f32_bits(aggr)]);
    native(SET_DRIVER_RACING_MODIFIER, &[driver[0], driver[1], f32_bits(racing)]);
    native(SET_DRIVE_TASK_MAX_CRUISE_SPEED, &[driver[0], driver[1], f32_bits(95.0)]);
    native(SET_DRIVE_TASK_CRUISE_SPEED, &[driver[0], driver[1], f32_bits(speed)]);
    native(SET_DRIVE_TASK_DRIVING_STYLE, &[driver[0], driver[1], u64::from(style)]);
}

fn issue_drive_task(driver: [u64; 2], veh: [u64; 2], mode: usize, style_idx: usize, speed: f32, waypoint: Option<[f32; 3]>, cop_target: Option<[u64; 2]>) {
    let (_, style, against_traffic, _, _, _) = AP_STYLES[style_idx % AP_STYLES.len()];
    apply_driver_profile(driver, speed, style_idx);
    let ag = u64::from(against_traffic);
    match mode {
        1 => {
            if let Some(cop) = cop_target {
                native(
                    TASK_VEHICLE_MISSION_PED_TARGET,
                    &[driver[0], driver[1], veh[0], veh[1], cop[0], cop[1], 8, f32_bits(speed), u64::from(style), f32_bits(150.0), f32_bits(12.0), ag],
                );
                return;
            }
            if let Some([x, y, z]) = waypoint {
                let at = crate::scriptthread::v3([x, y, z]);
                native(
                    TASK_VEHICLE_MISSION_COORS_TARGET,
                    &[driver[0], driver[1], veh[0], veh[1], at[0], at[1], 4, f32_bits(speed), u64::from(style), f32_bits(6.0), f32_bits(12.0), ag],
                );
                return;
            }
            // Sem policial nem waypoint: anda sozinho. A tarefa só é reemitida
            // quando o alvo muda (ver `tick`), então isto não reseta a direção.
            native(TASK_VEHICLE_DRIVE_WANDER, &[driver[0], driver[1], veh[0], veh[1], f32_bits(speed), u64::from(style), 0]);
        }
        2 => {
            native(TASK_VEHICLE_DRIVE_WANDER, &[driver[0], driver[1], veh[0], veh[1], f32_bits(speed), u64::from(style), 0]);
        }
        _ => {
            if let Some([x, y, z]) = waypoint {
                let at = crate::scriptthread::v3([x, y, z]);
                if against_traffic {
                    native(
                        TASK_VEHICLE_MISSION_COORS_TARGET,
                        &[driver[0], driver[1], veh[0], veh[1], at[0], at[1], 4, f32_bits(speed), u64::from(style), f32_bits(6.0), f32_bits(12.0), ag],
                    );
                } else {
                    native(
                        TASK_VEHICLE_DRIVE_TO_DESTINATION,
                        &[driver[0], driver[1], veh[0], veh[1], at[0], at[1], f32_bits(speed), u64::from(style), 1, f32_bits(4.0), f32_bits(5.0), 0, 0],
                    );
                }
            } else {
                native(TASK_VEHICLE_DRIVE_WANDER, &[driver[0], driver[1], veh[0], veh[1], f32_bits(speed), u64::from(style), 0]);
            }
        }
    }
}

fn nearest_cop(g: &crate::locate::Game) -> Option<[u64; 2]> {
    let Ok(me_e) = crate::game::player_ped(g) else { return None };
    let at = crate::game::world_position(me_e)?;
    let mut near: Vec<(f32, u64)> = crate::people::peds_near(g, me_e, at, 180.0)
        .into_iter()
        .filter_map(|e| crate::game::world_position(e).map(|q| ((q[0] - at[0]).hypot(q[1] - at[1]), e)))
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let base = g.base;
    crate::scriptthread::call(move || {
        let p = native(GET_PLAYER_INDEX, &[]).map_or(0, |r| r[0]);
        let wanted = native(GET_PLAYER_WANTED_LEVEL, &[p]).map_or(0, |r| r[0] as u32);
        if wanted == 0 {
            return None;
        }
        near.into_iter().map(|(_, e)| crate::scriptthread::handle_of(base, e)).find(|&h| {
            h[0] != 0
                && native(DOES_ENTITY_EXIST, &h).is_some_and(|r| r[0] & 0xff != 0)
                && native(IS_PED_DEAD_OR_DYING, &[h[0], h[1], 1]).is_some_and(|r| r[0] & 0xff == 0)
                && native(IS_PED_A_COP, &h).is_some_and(|r| r[0] & 0xff != 0)
        })
    })
    .flatten()
}

fn stop_session(restore_driver_seat: bool) {
    AUTOPILOT.store(false, Ordering::Relaxed);
    let Some(sess) = AP_SESSION.lock().unwrap().take() else { return };
    crate::warn!("autopilot: stopped");
    crate::scriptthread::call(move || {
        if let Some(me) = native(PLAYER_PED_ID, &[]) {
            native(CLEAR_PED_TASKS, &[me[0], me[1], 1, 0]);
            if (sess.ghost || sess.partner) && restore_driver_seat {
                let in_v = native(GET_VEHICLE_PED_IS_USING, &[me[0], me[1], 0]).is_some_and(|r| r[0] == sess.veh[0]);
                if in_v {
                    native(SET_PED_INTO_VEHICLE, &[me[0], me[1], sess.veh[0], sess.veh[1], u64::from((-1i32) as u32)]);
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
    let speed = AP_SPEEDS[speed_idx];
    let driver_pref = ap_driver_index();

    let waypoint = crate::spawn::waypoint(g).map(|[x, y]| {
        let z = crate::spawn::ground_z(g, x, y, 1000.0).unwrap_or(0.0);
        [x, y, z]
    });
    if mode == 0 && waypoint.is_none() {
        return "no waypoint set on the map".into();
    }

    let cop = if mode == 1 { nearest_cop(g) } else { None };
    let mut ghost_ped: Option<[u64; 2]> = None;
    let mut used_partner = false;

    let partner_ped = if driver_pref == 2 {
        crate::scriptthread::call(|| {
            let partner = native(GET_PARTNER_CHARACTER_HASH, &[])?[0] as u32;
            let e = native(QUERY_PERSCHAR_INDEX_FROM_HASH, &[u64::from(partner)]).filter(|r| r[0] != 0)?;
            native(GET_PERSCHAR_PED_INDEX, &[e[0], e[1]])
                .map(|r| [r[0], r[1]])
                .filter(|p| p[0] != 0 && native(DOES_ENTITY_EXIST, p).is_some_and(|r| r[0] & 0xff != 0))
        })
        .flatten()
    } else {
        None
    };

    if driver_pref == 1 || (driver_pref == 2 && partner_ped.is_none()) {
        if let Ok(gp) = crate::people::spawn_story(g, GHOST_DRIVER_MODEL) {
            ghost_ped = Some(gp);
        }
    }

    let res = crate::scriptthread::call(move || {
        let me = native(PLAYER_PED_ID, &[])?;
        let me_h = [me[0], me[1]];
        let veh = native(GET_VEHICLE_PED_IS_USING, &[me[0], me[1], 0]).filter(|r| r[0] != 0)?;
        let veh_h = [veh[0], veh[1]];
        let driver_h = if let Some(pp) = partner_ped {
            used_partner = true;
            native(SET_PED_INTO_VEHICLE, &[me_h[0], me_h[1], veh_h[0], veh_h[1], 0]);
            native(SET_PED_INTO_VEHICLE, &[pp[0], pp[1], veh_h[0], veh_h[1], u64::from((-1i32) as u32)]);
            pp
        } else if let Some(gp) = ghost_ped {
            native(SET_ENTITY_ALPHA, &[gp[0], gp[1], 0, 0]);
            native(SET_ENTITY_INVINCIBLE, &[gp[0], gp[1], 1]);
            native(SET_PED_INTO_VEHICLE, &[me_h[0], me_h[1], veh_h[0], veh_h[1], 0]);
            native(SET_PED_INTO_VEHICLE, &[gp[0], gp[1], veh_h[0], veh_h[1], u64::from((-1i32) as u32)]);
            gp
        } else {
            me_h
        };
        issue_drive_task(driver_h, veh_h, mode, style_idx, speed, waypoint, cop);
        Some((veh_h, driver_h, used_partner))
    })
    .flatten();

    match res {
        Some((veh_h, driver_h, partner)) => {
            let ghost = ghost_ped.is_some() && !partner;
            let now = std::time::Instant::now();
            *AP_SESSION.lock().unwrap() = Some(ApSession {
                veh: veh_h,
                driver: driver_h,
                ghost,
                partner,
                waypoint,
                last_mode: mode,
                last_style: style_idx,
                last_speed: speed_idx,
                last_target: desired_target(mode, waypoint, cop),
                last_evade_check: now,
                last_tick: now,
                stuck: StuckTracker::default(),
            });
            AUTOPILOT.store(true, Ordering::Relaxed);
            crate::warn!(
                "autopilot: start mode={} style={} speed={} km/h",
                AP_MODES[mode],
                AP_STYLES[style_idx].0,
                (speed * 3.6).round() as u32
            );
            match mode {
                1 => "autopilot: evading police".into(),
                2 => "autopilot: wandering".into(),
                _ => {
                    let [x, y, _] = waypoint.unwrap_or([0.0; 3]);
                    format!("driving you to the waypoint {x:.0}, {y:.0}")
                }
            }
        }
        None => {
            if let Some(gp) = ghost_ped {
                crate::people::delete(gp);
            }
            NO_CAR.into()
        }
    }
}

pub fn tick(g: &crate::locate::Game) {
    if !AUTOPILOT.load(Ordering::Relaxed) {
        return;
    }
    let (veh, driver, waypoint, mode, style_idx, speed_idx, last_target, need_reissue, need_evade, dt_ms) = {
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
        let changed = cur_mode != sess.last_mode || cur_style != sess.last_style || cur_speed != sess.last_speed;
        sess.last_mode = cur_mode;
        sess.last_style = cur_style;
        sess.last_speed = cur_speed;
        let evade_due = cur_mode == 1 && now.duration_since(sess.last_evade_check) >= std::time::Duration::from_millis(1500);
        if evade_due {
            sess.last_evade_check = now;
        }
        (
            sess.veh,
            sess.driver,
            sess.waypoint,
            cur_mode,
            cur_style,
            cur_speed,
            sess.last_target,
            changed,
            evade_due,
            dt_ms,
        )
    };

    // A cop is only looked up when the evade poll is due. If the resolved
    // target did not change, the drive task is left alone: re-issuing it every
    // 1.5 s resets the AI driver's steering and makes the car swerve and hit
    // traffic.
    let cop = if need_evade { nearest_cop(g) } else { None };
    let polled_target = if need_reissue || need_evade {
        Some(desired_target(mode, waypoint, cop))
    } else {
        None
    };
    let target = polled_target.unwrap_or(last_target);
    let should_issue = need_reissue || polled_target.is_some_and(|t| t != last_target);
    let speed = AP_SPEEDS[speed_idx];

    let state = crate::scriptthread::call(move || {
        let me = native(PLAYER_PED_ID, &[])?;
        let cur_veh = native(GET_VEHICLE_PED_IS_USING, &[me[0], me[1], 0]).map(|r| r[0]).unwrap_or(0);
        if cur_veh != veh[0] {
            return Some((false, 0.0f32, None));
        }
        let spd = native(GET_ENTITY_SPEED, &veh).map_or(0.0, |r| f32::from_bits(r[0] as u32));
        if should_issue {
            issue_drive_task(driver, veh, mode, style_idx, speed, waypoint, cop);
        }
        let dist = native(GET_ENTITY_COORDS, &veh)
            .map(|r| crate::scriptthread::to_v3(&r))
            .zip(waypoint)
            .map(|(q, [x, y, _])| (q[0] - x).hypot(q[1] - y));
        Some((true, spd, dist))
    })
    .flatten();

    let Some((in_car, cur_spd, dist_to_waypoint)) = state else { return };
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

    // Arrived at the waypoint: stop cleanly. Without this the anti-stuck
    // watchdog treats the parked car as stuck and reverses it away.
    if mode == 0 && arrived(dist_to_waypoint) {
        crate::warn!("autopilot: arrived at the waypoint");
        stop_session(true);
        return;
    }

    let stuck_hit = recovery_allowed(style_idx) && {
        let mut guard = AP_SESSION.lock().unwrap();
        guard.as_mut().is_some_and(|s| s.stuck.update(cur_spd, dt_ms))
    };
    if stuck_hit {
        crate::warn!("autopilot: stuck at {cur_spd:.1} m/s for {STUCK_MS} ms, reversing");
        crate::scriptthread::call(move || {
            native(TASK_VEHICLE_TEMP_ACTION, &[driver[0], driver[1], veh[0], veh[1], 28, STUCK_REVERSE_MS]);
            issue_drive_task(driver, veh, mode, style_idx, speed, waypoint, cop);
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
        assert_eq!(AP_STYLES[2].1, 0x0004_002C);
        assert!(AP_STYLES[2].2);
        assert_eq!((AP_STYLES[2].3, AP_STYLES[2].4, AP_STYLES[2].5), (1.0, 1.0, 1.0));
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
    fn desired_target_prefers_cop_then_waypoint_then_wander() {
        let cop = Some([7u64, 0]);
        let wp = Some([1.0f32, 2.0, 3.0]);
        assert_eq!(desired_target(1, wp, cop), DriveTarget::Cop(7));
        assert_eq!(desired_target(1, wp, None), DriveTarget::Waypoint);
        assert_eq!(desired_target(1, None, None), DriveTarget::Wander);
        // Wander never looks at a waypoint.
        assert_eq!(desired_target(2, wp, cop), DriveTarget::Wander);
        assert_eq!(desired_target(0, wp, cop), DriveTarget::Waypoint);
        assert_eq!(desired_target(0, None, cop), DriveTarget::Wander);
    }

    #[test]
    fn arrival_radius_marks_close_waypoints() {
        assert!(!arrived(None));
        assert!(arrived(Some(0.0)));
        assert!(arrived(Some(ARRIVE_RADIUS)));
        assert!(!arrived(Some(ARRIVE_RADIUS + 0.1)));
    }

    #[test]
    fn only_keep_moving_styles_use_the_stuck_recovery() {
        assert!(!recovery_allowed(0)); // Normal stops for traffic and lights
        assert!(recovery_allowed(1)); // Fast
        assert!(recovery_allowed(2)); // Aggressive
    }


    #[test]
    fn siren_parts_are_added_only_when_missing() {
        assert_eq!(SIREN_PARTS, [0x4FD2_48B1, 0xE98F_6CA0, 0xECEA_BCD5, 0x8B99_F1D5]);
        assert_eq!(siren_parts_needed(&[]), SIREN_PARTS);
        assert_eq!(
            siren_parts_needed(&[SIREN_PARTS[0], SIREN_PARTS[2]]),
            [SIREN_PARTS[1], SIREN_PARTS[3]]
        );
        assert!(siren_parts_needed(&SIREN_PARTS).is_empty());
    }

    #[test]
    fn vehicle_stunt_velocity_uses_flat_normalized_forward_and_right() {
        assert_eq!(stunt_velocity([0.0, 2.0, 1.0], 36.0, 0.0, 1.5), [0.0, 36.0, 1.5]);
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
