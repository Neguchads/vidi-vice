// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::lang::tr;
use crate::scriptthread::{GET_ENTITY_COORDS, PLAYER_PED_ID, native};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const GET_GAME_TIMER: u64 = 0x582C_0998_B098_1713;
const GET_ENTITY_FORWARD_VECTOR: u64 = 0xA44F_6468_DBED_263F;
const GET_ENTITY_SPEED_VECTOR: u64 = 0x95BE_623A_0D24_F67E;
const SET_ENTITY_VELOCITY: u64 = 0x9169_2E90_E366_4484;
const APPLY_FORCE_TO_ENTITY: u64 = 0xCCC0_F63B_0EA1_70A2;
const IS_PED_JUMPING: u64 = 0xFF5F_4068_3125_43A6;
const IS_PED_ON_FOOT: u64 = 0x4C80_A64D_FE01_1982;
const IS_PED_FALLING: u64 = 0x0E3B_205C_046D_5EFD;
const IS_ENTITY_IN_AIR: u64 = 0xB68D_FF49_7791_C813;
const IS_PED_SWIMMING: u64 = 0xED6A_4B3D_621C_D89C;
const IS_PED_CLIMBING: u64 = 0xB740_19DC_AC17_34B0;
const IS_PED_DEAD_OR_DYING: u64 = 0x7736_AFC7_CCE8_2124;
const IS_PED_RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688;
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const SET_ENTITY_INVINCIBLE: u64 = 0x3BD9_0347_5A3C_78C9;
const SET_PED_CAN_RAGDOLL: u64 = 0xA95A_B1D5_4ED7_C88F;
const CLEAR_PED_TASKS_IMMEDIATELY: u64 = 0xE950_0D32_1E10_C3ED;
const GET_GROUND_Z_AND_NORMAL: u64 = 0x9CE6_1954_D5D6_3565;
#[cfg(feature = "experiments")]
const ADD_EXPLOSION: u64 = 0x6256_DACF_8290_A709;

const GRAVITY: f32 = 9.81;
const LIFT_SECONDS: f32 = 0.12;
const SAFE_FALL_SPEED: f32 = 15.0;
const LAND_SPEED: f32 = 12.0;
const PUSH_P: f32 = 0.8;
const PUSH_I_VERTICAL: f32 = 2.0;
const PUSH_I_GROUND: f32 = 4.0;
const PUSH_CAP: f32 = 20.0;
const TELEPORT_DISTANCE: f32 = 15.0;
const HEIGHT_MIN: usize = 2;
const HEIGHT_MAX: usize = 50;

static ENABLED: AtomicBool = AtomicBool::new(false);
static HEIGHT: AtomicUsize = AtomicUsize::new(8);
static FORWARD: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "experiments")]
static EXPLOSIVE_LANDING: AtomicBool = AtomicBool::new(false);
static NATIVE_WARNING: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<Option<Jump>> = Mutex::new(None);

#[derive(Clone, Copy, Debug)]
struct Jump {
    ped: [u64; 2],
    lifted: bool,
    touched_ground: bool,
    ready_again: bool,
    in_air: f32,
    flight: f32,
    landed: f32,
    horizontal: [f32; 2],
    direction: [f32; 2],
    top_z: f32,
    last: [f32; 3],
    last_ms: u32,
    integral: [f32; 3],
    previous_speed: [f32; 3],
    has_previous_speed: bool,
    blocked_frames: u8,
    #[cfg(feature = "experiments")]
    blasted: bool,
}

impl Jump {
    fn new(ped: [u64; 2], position: [f32; 3], now: u32, direction: [f32; 2]) -> Self {
        Self {
            ped,
            lifted: false,
            touched_ground: false,
            ready_again: false,
            in_air: 0.0,
            flight: 0.0,
            landed: 0.0,
            horizontal: [0.0; 2],
            direction,
            top_z: position[2],
            last: position,
            last_ms: now,
            integral: [0.0; 3],
            previous_speed: [0.0; 3],
            has_previous_speed: false,
            blocked_frames: 0,
            #[cfg(feature = "experiments")]
            blasted: false,
        }
    }
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn toggle() -> bool {
    let on = !ENABLED.fetch_xor(true, Ordering::Relaxed);
    crate::settings::save();
    on
}

pub fn height_index() -> usize {
    HEIGHT.load(Ordering::Relaxed).min(HEIGHT_MAX - HEIGHT_MIN)
}

pub fn height_m() -> usize {
    HEIGHT_MIN + height_index()
}

pub fn height_label() -> String {
    format!("{} m", height_m())
}

pub fn step_height(forward: bool) -> String {
    let count = HEIGHT_MAX - HEIGHT_MIN + 1;
    let next = if forward {
        (height_index() + 1) % count
    } else {
        (height_index() + count - 1) % count
    };
    HEIGHT.store(next, Ordering::Relaxed);
    crate::settings::save();
    format!("{}: {}", tr("Jump Height"), height_label())
}

pub fn forward() -> bool {
    FORWARD.load(Ordering::Relaxed)
}

pub fn toggle_forward() -> bool {
    let on = !FORWARD.fetch_xor(true, Ordering::Relaxed);
    crate::settings::save();
    on
}

#[cfg(feature = "experiments")]
pub fn explosive_landing() -> bool {
    EXPLOSIVE_LANDING.load(Ordering::Relaxed)
}

#[cfg(feature = "experiments")]
pub fn toggle_explosive_landing() -> bool {
    let on = !EXPLOSIVE_LANDING.fetch_xor(true, Ordering::Relaxed);
    crate::settings::save();
    on
}

pub fn to_settings() -> String {
    #[cfg(feature = "experiments")]
    let experimental = format!(
        "super_jump_explosive_landing={}\n",
        u8::from(explosive_landing())
    );
    #[cfg(not(feature = "experiments"))]
    let experimental = "";
    format!(
        "super_jump={}\nsuper_jump_height={}\nsuper_jump_forward={}\n{}",
        u8::from(enabled()),
        height_index(),
        u8::from(forward()),
        experimental,
    )
}

pub fn from_settings(get: &dyn Fn(&str) -> Option<String>) {
    ENABLED.store(get("super_jump").as_deref() == Some("1"), Ordering::Relaxed);
    HEIGHT.store(
        get("super_jump_height")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(8)
            .min(HEIGHT_MAX - HEIGHT_MIN),
        Ordering::Relaxed,
    );
    FORWARD.store(
        get("super_jump_forward").as_deref() == Some("1"),
        Ordering::Relaxed,
    );
    #[cfg(feature = "experiments")]
    EXPLOSIVE_LANDING.store(
        get("super_jump_explosive_landing").as_deref() == Some("1"),
        Ordering::Relaxed,
    );
}

pub fn reset() {
    ENABLED.store(false, Ordering::Relaxed);
    HEIGHT.store(8, Ordering::Relaxed);
    FORWARD.store(false, Ordering::Relaxed);
    #[cfg(feature = "experiments")]
    EXPLOSIVE_LANDING.store(false, Ordering::Relaxed);
}

pub fn shutdown() {
    if crate::scriptthread::call(|| {
        let mut state = STATE.lock().unwrap();
        finish(&mut state);
    })
    .is_none()
    {
        crate::warn!("super jump: could not restore player protection during shutdown");
    }
}

fn finite3(v: [f32; 3]) -> bool {
    v.into_iter().all(f32::is_finite)
}

fn distance3(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

fn cap(value: f32, limit: f32) -> f32 {
    value.clamp(-limit, limit)
}

fn launch_speed(height_m: usize) -> f32 {
    (2.0 * GRAVITY * height_m.clamp(HEIGHT_MIN, HEIGHT_MAX) as f32).sqrt()
}

fn desired_vertical_speed(initial: f32, seconds: f32) -> f32 {
    initial - GRAVITY * seconds.max(0.0)
}

fn controller_force(
    measured: [f32; 3],
    target_horizontal: [f32; 2],
    target_vertical: f32,
    carry_horizontal: bool,
    dt: f32,
    integral: &mut [f32; 3],
) -> [f32; 3] {
    let dt = dt.clamp(0.0, 0.1);
    let ex = if carry_horizontal {
        target_horizontal[0] - measured[0]
    } else {
        0.0
    };
    let ey = if carry_horizontal {
        target_horizontal[1] - measured[1]
    } else {
        0.0
    };
    let ez = if measured[2] < -SAFE_FALL_SPEED {
        0.0
    } else {
        target_vertical - measured[2]
    };
    integral[0] = if carry_horizontal {
        cap(integral[0] + ex * dt, PUSH_CAP)
    } else {
        0.0
    };
    integral[1] = if carry_horizontal {
        cap(integral[1] + ey * dt, PUSH_CAP)
    } else {
        0.0
    };
    integral[2] = cap(integral[2] + ez * dt, PUSH_CAP);
    [
        cap(PUSH_P * ex + PUSH_I_GROUND * integral[0], PUSH_CAP),
        cap(PUSH_P * ey + PUSH_I_GROUND * integral[1], PUSH_CAP),
        cap(PUSH_P * ez + PUSH_I_VERTICAL * integral[2], PUSH_CAP),
    ]
}

fn bool_native(id: u64, ped: &[u64; 2]) -> Option<bool> {
    native(id, ped).map(|result| result[0] & 0xff != 0)
}

fn protect(ped: &[u64; 2]) {
    native(SET_ENTITY_INVINCIBLE, &[ped[0], ped[1], 1]);
    native(SET_PED_CAN_RAGDOLL, &[ped[0], ped[1], 0]);
}

fn restore(ped: &[u64; 2]) {
    if native(DOES_ENTITY_EXIST, ped).is_none_or(|result| result[0] & 0xff == 0) {
        return;
    }
    if !crate::player::GOD.load(Ordering::Relaxed) {
        native(SET_ENTITY_INVINCIBLE, &[ped[0], ped[1], 0]);
    }
    if !crate::toggles::is_on(1) {
        native(SET_PED_CAN_RAGDOLL, &[ped[0], ped[1], 1]);
    }
}

fn finish(state: &mut Option<Jump>) {
    if let Some(jump) = state.take() {
        restore(&jump.ped);
    }
}

fn position(ped: &[u64; 2]) -> Option<[f32; 3]> {
    native(GET_ENTITY_COORDS, &[ped[0], ped[1], 0])
        .map(|result| crate::scriptthread::to_v3(&result))
        .filter(|value| finite3(*value))
}

fn set_velocity(ped: &[u64; 2], velocity: [f32; 3]) -> bool {
    if !finite3(velocity) || crate::scriptthread::handler(SET_ENTITY_VELOCITY).is_none() {
        return false;
    }
    let packed = crate::scriptthread::v3(velocity);
    native(SET_ENTITY_VELOCITY, &[ped[0], ped[1], packed[0], packed[1]]).is_some()
}

fn apply_force(ped: &[u64; 2], force: [f32; 3]) -> bool {
    if !finite3(force) || crate::scriptthread::handler(APPLY_FORCE_TO_ENTITY).is_none() {
        return false;
    }
    native(
        APPLY_FORCE_TO_ENTITY,
        &[
            ped[0],
            ped[1],
            1,
            u64::from(force[0].to_bits()),
            u64::from(force[1].to_bits()),
            u64::from(force[2].to_bits()),
            0,
            0,
            0,
            0,
            0,
            1,
            1,
            0,
            1,
        ],
    )
    .is_some()
}

fn ground_z(at: [f32; 3]) -> Option<f32> {
    let (mut z, mut normal) = (0.0f32, [0u64; 2]);
    let packed = crate::scriptthread::v3(at);
    native(
        GET_GROUND_Z_AND_NORMAL,
        &[
            packed[0],
            packed[1],
            &mut z as *mut f32 as u64,
            normal.as_mut_ptr() as u64,
        ],
    )
    .filter(|result| result[0] & 0xff != 0)
    .map(|_| z)
    .filter(|value| value.is_finite())
}

#[cfg(feature = "experiments")]
fn add_explosion(at: [f32; 3], scale: f32, audible: bool, shake: f32) -> bool {
    let packed = crate::scriptthread::v3(at);
    native(
        ADD_EXPLOSION,
        &[
            packed[0],
            packed[1],
            0,
            u64::from(scale.to_bits()),
            u64::from(audible),
            0,
            u64::from(shake.to_bits()),
        ],
    )
    .is_some()
}

#[cfg(feature = "experiments")]
fn landing_explosion(at: [f32; 3], height: usize) {
    let height = height.clamp(HEIGHT_MIN, HEIGHT_MAX) as f32;
    let feet = [at[0], at[1], at[2] - 1.0];
    let scale = 0.5 + height / 10.0;
    let shake = (0.5 + height / 20.0).min(3.0);
    if !add_explosion(feet, scale, true, shake) {
        crate::warn!("super jump: explosive landing native unavailable");
        return;
    }
    let ring = if height >= 8.0 {
        (3 + (height / 10.0) as usize).min(8)
    } else {
        0
    };
    let radius = 1.5 + height * 0.12;
    for index in 0..ring {
        let angle = std::f32::consts::TAU * index as f32 / ring as f32;
        let x = at[0] + radius * angle.cos();
        let y = at[1] + radius * angle.sin();
        let ground = ground_z([x, y, at[2]]).filter(|z| *z > feet[2] - 3.0 && *z < feet[2] + 1.5);
        let _ = add_explosion([x, y, ground.unwrap_or(feet[2])], scale * 0.6, false, 0.0);
    }
}

fn can_start(ped: &[u64; 2]) -> bool {
    bool_native(IS_PED_JUMPING, ped) == Some(true)
        && bool_native(IS_PED_ON_FOOT, ped) == Some(true)
        && bool_native(IS_PED_SWIMMING, ped) == Some(false)
        && bool_native(IS_PED_CLIMBING, ped) == Some(false)
        && bool_native(IS_PED_RAGDOLL, ped) == Some(false)
        && !crate::toggles::is_on(crate::toggles::NOCLIP)
}

fn direction(ped: &[u64; 2]) -> [f32; 2] {
    let speed = native(GET_ENTITY_SPEED_VECTOR, &[ped[0], ped[1], 0])
        .map(|result| crate::scriptthread::to_v3(&result))
        .filter(|value| finite3(*value))
        .unwrap_or([0.0; 3]);
    let horizontal_speed = speed[0].hypot(speed[1]);
    if horizontal_speed > 1.0 {
        return [speed[0] / horizontal_speed, speed[1] / horizontal_speed];
    }
    let forward = native(GET_ENTITY_FORWARD_VECTOR, ped)
        .map(|result| crate::scriptthread::to_v3(&result))
        .filter(|value| finite3(*value))
        .unwrap_or([0.0, 1.0, 0.0]);
    let magnitude = forward[0].hypot(forward[1]).max(0.001);
    [forward[0] / magnitude, forward[1] / magnitude]
}

fn start(state: &mut Option<Jump>, ped: &[u64; 2], at: [f32; 3], now: u32) {
    protect(ped);
    *state = Some(Jump::new(*ped, at, now, direction(ped)));
}

fn restart(jump: &mut Jump, ped: &[u64; 2], at: [f32; 3], now: u32) {
    protect(ped);
    *jump = Jump::new(*ped, at, now, direction(ped));
}

fn native_set_available() -> bool {
    [
        PLAYER_PED_ID,
        GET_GAME_TIMER,
        GET_ENTITY_COORDS,
        GET_ENTITY_FORWARD_VECTOR,
        GET_ENTITY_SPEED_VECTOR,
        SET_ENTITY_VELOCITY,
        APPLY_FORCE_TO_ENTITY,
        IS_PED_JUMPING,
        IS_PED_ON_FOOT,
        IS_PED_FALLING,
        IS_ENTITY_IN_AIR,
        IS_PED_SWIMMING,
        IS_PED_CLIMBING,
        IS_PED_DEAD_OR_DYING,
        IS_PED_RAGDOLL,
        DOES_ENTITY_EXIST,
        SET_ENTITY_INVINCIBLE,
        SET_PED_CAN_RAGDOLL,
    ]
    .into_iter()
    .all(|id| crate::scriptthread::handler(id).is_some())
}

fn takeover(ped: &[u64; 2], previous: [f32; 3], current: [f32; 3]) -> bool {
    crate::toggles::is_on(crate::toggles::NOCLIP)
        || bool_native(IS_PED_ON_FOOT, ped) != Some(true)
        || bool_native(IS_PED_SWIMMING, ped) == Some(true)
        || bool_native(IS_PED_CLIMBING, ped) == Some(true)
        || bool_native(IS_PED_DEAD_OR_DYING, ped) != Some(false)
        || distance3(previous, current) > TELEPORT_DISTANCE
}

pub fn frame() {
    let mut state = STATE.lock().unwrap();
    if !enabled() {
        finish(&mut state);
        return;
    }
    if !native_set_available() {
        finish(&mut state);
        if !NATIVE_WARNING.swap(true, Ordering::Relaxed) {
            crate::warn!(
                "super jump: required natives are unavailable; no jump controls were applied"
            );
        }
        return;
    }
    let Some(ped_result) = native(PLAYER_PED_ID, &[]) else {
        finish(&mut state);
        return;
    };
    let ped = [ped_result[0], ped_result[1]];
    if ped[0] == 0 || native(DOES_ENTITY_EXIST, &ped).is_none_or(|result| result[0] & 0xff == 0) {
        finish(&mut state);
        return;
    }
    if state.as_ref().is_some_and(|jump| jump.ped != ped) {
        finish(&mut state);
    }
    let Some(at) = position(&ped) else {
        finish(&mut state);
        return;
    };
    let Some(now) = native(GET_GAME_TIMER, &[]).map(|result| result[0] as u32) else {
        finish(&mut state);
        return;
    };

    if state.is_none() {
        if !can_start(&ped) {
            return;
        }
        start(&mut state, &ped, at, now);
    }
    let Some(jump) = state.as_mut() else { return };
    if takeover(&ped, jump.last, at) {
        finish(&mut state);
        return;
    }

    let elapsed_ms = now.wrapping_sub(jump.last_ms);
    let dt = (elapsed_ms.min(100) as f32 / 1000.0).max(0.001);
    jump.last_ms = now;
    protect(&ped);

    let jumping = bool_native(IS_PED_JUMPING, &ped) == Some(true);
    let in_air = bool_native(IS_ENTITY_IN_AIR, &ped) == Some(true)
        || bool_native(IS_PED_FALLING, &ped) == Some(true);

    if !jump.lifted {
        if !in_air {
            if !jumping {
                finish(&mut state);
            } else {
                jump.in_air += dt;
                jump.last = at;
            }
            return;
        }
        jump.in_air += dt;
        let Some(speed) = native(GET_ENTITY_SPEED_VECTOR, &[ped[0], ped[1], 0])
            .map(|result| crate::scriptthread::to_v3(&result))
            .filter(|value| finite3(*value))
        else {
            finish(&mut state);
            return;
        };
        let upward = launch_speed(height_m());
        if forward() {
            jump.horizontal = [jump.direction[0] * upward, jump.direction[1] * upward];
            if !set_velocity(
                &ped,
                [jump.horizontal[0], jump.horizontal[1], speed[2].max(upward)],
            ) {
                finish(&mut state);
                return;
            }
        } else {
            if speed[2] < upward && !set_velocity(&ped, [speed[0], speed[1], upward]) {
                finish(&mut state);
                return;
            }
            if speed[0].hypot(speed[1]) > jump.horizontal[0].hypot(jump.horizontal[1]) {
                jump.horizontal = [speed[0], speed[1]];
            }
        }
        if jump.in_air >= LIFT_SECONDS {
            jump.lifted = true;
            jump.flight = 0.0;
            jump.integral = [0.0; 3];
            jump.has_previous_speed = false;
        }
        jump.last = at;
        return;
    }

    if in_air && !jump.touched_ground {
        jump.landed = 0.0;
        jump.top_z = jump.top_z.max(at[2]);
        let Some(speed) = native(GET_ENTITY_SPEED_VECTOR, &[ped[0], ped[1], 0])
            .map(|result| crate::scriptthread::to_v3(&result))
            .filter(|value| finite3(*value))
        else {
            finish(&mut state);
            return;
        };
        jump.flight += dt;
        let carry_horizontal = jump.horizontal[0].hypot(jump.horizontal[1]) > 0.5;
        let requested_distance = jump.horizontal[0].hypot(jump.horizontal[1]) * dt;
        let moved_distance = (at[0] - jump.last[0]).hypot(at[1] - jump.last[1]);
        if carry_horizontal
            && requested_distance > 0.02
            && moved_distance < requested_distance / 3.0
        {
            jump.blocked_frames = jump.blocked_frames.saturating_add(1);
        } else {
            jump.blocked_frames = 0;
        }
        if jump.blocked_frames >= 6 {
            jump.horizontal = [0.0; 2];
        }
        let measured = if jump.has_previous_speed {
            [
                (speed[0] + jump.previous_speed[0]) * 0.5,
                (speed[1] + jump.previous_speed[1]) * 0.5,
                (speed[2] + jump.previous_speed[2]) * 0.5,
            ]
        } else {
            speed
        };
        jump.previous_speed = speed;
        jump.has_previous_speed = true;
        let vertical_target = desired_vertical_speed(launch_speed(height_m()), jump.flight);
        let force = controller_force(
            measured,
            jump.horizontal,
            vertical_target,
            jump.horizontal[0].hypot(jump.horizontal[1]) > 0.5,
            dt,
            &mut jump.integral,
        );
        if !apply_force(&ped, force) {
            finish(&mut state);
            return;
        }

        if speed[2] < -SAFE_FALL_SPEED {
            let near = ground_z(at).is_some_and(|ground| {
                at[2] - ground < 4.0f32.max(-speed[2] * 0.25) && at[2] > ground - 1.0
            });
            if near && !set_velocity(&ped, [speed[0], speed[1], -LAND_SPEED]) {
                finish(&mut state);
                return;
            }
        }
        jump.last = at;
        return;
    }

    jump.last = at;
    if in_air {
        return;
    }
    jump.touched_ground = true;
    #[cfg(feature = "experiments")]
    if !jump.blasted && explosive_landing() && jump.top_z - at[2] >= 1.5 {
        jump.blasted = true;
        landing_explosion(at, height_m());
    }
    if !jumping {
        jump.ready_again = true;
    } else if jump.ready_again {
        restart(jump, &ped, at, now);
        return;
    }
    if jump.landed == 0.0 && jump.top_z - at[2] >= 3.5 {
        let _ = native(CLEAR_PED_TASKS_IMMEDIATELY, &[ped[0], ped[1], 0, 0]);
        let _ = set_velocity(&ped, [0.0, 0.0, 0.0]);
        jump.top_z = at[2];
    }
    jump.landed += dt;
    if jump.landed >= 1.0 {
        finish(&mut state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jump_height_is_bounded_and_has_physical_takeoff_speed() {
        assert_eq!(height_m(), 10);
        assert!((launch_speed(2) - (2.0 * GRAVITY * 2.0).sqrt()).abs() < 0.001);
        assert!((launch_speed(50) - (2.0 * GRAVITY * 50.0).sqrt()).abs() < 0.001);
        assert_eq!(launch_speed(0), launch_speed(2));
        assert_eq!(launch_speed(100), launch_speed(50));
    }

    #[test]
    fn flight_controller_compensates_gravity_and_caps_each_force_axis() {
        let mut integral = [0.0; 3];
        let force = controller_force(
            [0.0, 0.0, 0.0],
            [100.0, -100.0],
            100.0,
            true,
            0.1,
            &mut integral,
        );
        assert_eq!(force, [PUSH_CAP, -PUSH_CAP, PUSH_CAP]);
        assert!(integral.into_iter().all(|value| value.abs() <= PUSH_CAP));

        let mut integral = [0.0; 3];
        let force = controller_force([0.0, 0.0, 0.0], [0.0; 2], 0.0, false, 0.1, &mut integral);
        assert_eq!(force, [0.0; 3]);
    }

    #[test]
    fn vertical_flight_target_reduces_by_gravity_and_respects_fast_fall() {
        let initial = launch_speed(10);
        assert!(desired_vertical_speed(initial, 0.5) < desired_vertical_speed(initial, 0.1));
        let mut integral = [0.0; 3];
        let force = controller_force(
            [0.0, 0.0, -16.0],
            [0.0; 2],
            100.0,
            false,
            0.05,
            &mut integral,
        );
        assert_eq!(force[2], 0.0);
    }

    #[test]
    fn teleport_displacement_threshold_ends_only_discontinuous_motion() {
        assert!(distance3([0.0; 3], [16.0, 0.0, 0.0]) > TELEPORT_DISTANCE);
        assert!(distance3([0.0; 3], [0.0, 0.0, 10.0]) < TELEPORT_DISTANCE);
    }

    #[test]
    fn persisted_height_clamps_and_toggles_default_off() {
        ENABLED.store(false, Ordering::Relaxed);
        HEIGHT.store(8, Ordering::Relaxed);
        FORWARD.store(false, Ordering::Relaxed);
        #[cfg(feature = "experiments")]
        EXPLOSIVE_LANDING.store(false, Ordering::Relaxed);
        from_settings(&|key| match key {
            "super_jump" => Some("1".into()),
            "super_jump_height" => Some("99".into()),
            "super_jump_forward" => Some("1".into()),
            #[cfg(feature = "experiments")]
            "super_jump_explosive_landing" => Some("1".into()),
            _ => None,
        });
        assert!(enabled());
        assert_eq!(height_index(), HEIGHT_MAX - HEIGHT_MIN);
        assert!(forward());
        #[cfg(feature = "experiments")]
        {
            assert!(explosive_landing());
            assert!(to_settings().contains("super_jump_explosive_landing=1"));
        }
        from_settings(&|_| None);
        assert!(!enabled());
        assert_eq!(height_m(), 10);
        assert!(!forward());
        #[cfg(feature = "experiments")]
        assert!(!explosive_landing());
    }
}
