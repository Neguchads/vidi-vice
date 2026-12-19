// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::locate::Game;
use crate::scriptthread::{cmd, entity_cmd};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

const DAMAGE_TYPES: i32 = 19;
const INFINITE_STAMINA_FLAG: u32 = 540;
const SET_ENTITY_INVINCIBLE: u64 = 0x3BD9_0347_5A3C_78C9;
const SET_PED_INFINITE_AMMO_CLIP: u64 = 0x4943_58BE_0455_E1F9;
const SET_PED_INFINITE_AMMO_ALL_WEAPONS: u64 = 0xB974_9640_0434_A90C;
const SET_PED_CONFIG_FLAG: u64 = 0x40BE_3B9C_E6EC_01B3;
const SET_ENTITY_HEALTH: u64 = 0x7420_54EA_53D8_9812;
const GET_PED_MAX_HEALTH: u64 = 0x17CD_B10C_B8FF_5BE9;
pub(crate) const VI_GET_PED_VITAL: u64 = 0x8A0D_0444_46E8_FB87;
pub(crate) const VI_GET_PED_VITAL_MAX: u64 = 0x9B2B_5774_6024_69A3;
pub(crate) const VI_SET_PED_VITAL: u64 = 0xC335_7AF4_A6E5_DEC9;
const SET_VEHICLE_FIXED: u64 = 0x562E_51A9_867E_ED7D;
const SET_VEHICLE_ENGINE_HEALTH: u64 = 0x74B9_AB10_7423_A466;
const SET_VEHICLE_BODY_HEALTH: u64 = 0x0D73_985F_AA33_551B;
const SET_VEHICLE_PETROL_TANK_HEALTH: u64 = 0x1C41_36B3_954D_6E71;
const SET_VEHICLE_DIRT_LEVEL: u64 = 0x116E_A2F5_8A73_CB9F;
const GET_VEHICLE_DIRT_LEVEL: u64 = 0x08DE_C777_10F8_6AAA;
const SET_VEHICLE_TYRE_FIXED: u64 = 0xE96D_F8FD_94B9_3678;
const FIXABLE_TYRE_INDICES: [u64; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
const SET_CLOCK_TIME: u64 = 0x04D2_1127_C5AD_3A60;

pub static GOD: AtomicBool = AtomicBool::new(false);
pub static AMMO: AtomicBool = AtomicBool::new(false);
pub static STAMINA: AtomicBool = AtomicBool::new(false);

fn on_game<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Option<R> {
    crate::gamethread::call(f)
}

pub fn set_god(g: &Game, ped: u64, on: bool) {
    if entity_cmd(g.base, ped, SET_ENTITY_INVINCIBLE, &[u64::from(on)]).is_some() {
        return;
    }
    let base = g.base;
    on_game(move || unsafe {
        let f: unsafe extern "system" fn(u64, i32, f32) = std::mem::transmute(base + 0x04be_3640);
        for t in 0..DAMAGE_TYPES {
            f(ped, t, if on { 0.0 } else { 1.0 });
        }
    });
}

// Spare ammo is refilled but magazines still empty and need reloading; "No reload" is the separate magazine cheat.
pub fn set_ammo(g: &Game, ped: u64, on: bool) {
    crate::toggles::set_reserve(on);
    entity_cmd(g.base, ped, SET_PED_INFINITE_AMMO_ALL_WEAPONS, &[0]);
    if !crate::toggles::is_on(crate::toggles::AMMO) {
        entity_cmd(g.base, ped, SET_PED_INFINITE_AMMO_CLIP, &[0]);
    }
}

pub fn set_stamina(g: &Game, ped: u64, on: bool) {
    if entity_cmd(
        g.base,
        ped,
        SET_PED_CONFIG_FLAG,
        &[u64::from(INFINITE_STAMINA_FLAG), u64::from(on)],
    )
    .is_some()
    {
        return;
    }
    let base = g.base;
    on_game(move || unsafe {
        let f: unsafe extern "system" fn(u64, u32, u8) = std::mem::transmute(base + 0x0126_7370);
        f(ped, INFINITE_STAMINA_FLAG, u8::from(on));
    });
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HealOutcome {
    pub health_restored: bool,
    pub vitals_restored: usize,
}

fn vital_fill_targets(maxima: [f32; 6]) -> Vec<(usize, u32)> {
    maxima
        .into_iter()
        .enumerate()
        .filter_map(|(index, maximum)| {
            (maximum.is_finite() && maximum > 0.0).then_some((index, maximum.to_bits()))
        })
        .collect()
}

pub fn heal(g: &Game, ped: u64) -> HealOutcome {
    let base = g.base;
    let by_cmd = crate::scriptthread::call(move || {
        let h = crate::scriptthread::handle_of(base, ped);
        let max = crate::scriptthread::native(GET_PED_MAX_HEALTH, &h)?[0] as u32;
        crate::scriptthread::native(SET_ENTITY_HEALTH, &[h[0], h[1], u64::from(max), 0, 0, 1, 1])?;
        let maxima = std::array::from_fn(|index| {
            crate::scriptthread::native(VI_GET_PED_VITAL_MAX, &[h[0], h[1], index as u64])
                .map_or(0.0, |result| f32::from_bits(result[0] as u32))
        });
        let vitals_restored = vital_fill_targets(maxima)
            .into_iter()
            .filter(|(index, value)| {
                crate::scriptthread::native(
                    VI_SET_PED_VITAL,
                    &[h[0], h[1], u64::from(*value), *index as u64],
                )
                .is_some()
            })
            .count();
        Some(HealOutcome {
            health_restored: true,
            vitals_restored,
        })
    })
    .flatten();
    if let Some(result) = by_cmd {
        return result;
    }
    let base = g.base;
    let health_restored = on_game(move || unsafe {
        let max: unsafe extern "system" fn(u64) -> f32 = std::mem::transmute(base + 0x0088_b860);
        let set: unsafe extern "system" fn(u64, f32, u8) = std::mem::transmute(base + 0x0191_d9b0);
        set(ped, max(ped), 0);
    })
    .is_some();
    HealOutcome {
        health_restored,
        vitals_restored: 0,
    }
}

pub fn fix_car(g: &Game, veh: u64) -> bool {
    let base = g.base;
    let repaired = crate::scriptthread::call(move || {
        let handle = crate::scriptthread::handle_of(base, veh);
        if crate::scriptthread::native(SET_VEHICLE_FIXED, &handle).is_none() {
            return false;
        }
        let full_health = u64::from(1000.0f32.to_bits());
        for native in [
            SET_VEHICLE_ENGINE_HEALTH,
            SET_VEHICLE_BODY_HEALTH,
            SET_VEHICLE_PETROL_TANK_HEALTH,
        ] {
            if crate::scriptthread::native(native, &[handle[0], handle[1], full_health]).is_none() {
                return false;
            }
        }
        crate::scriptthread::native(
            SET_VEHICLE_DIRT_LEVEL,
            &[handle[0], handle[1], u64::from(0.0f32.to_bits())],
        )
        .is_some()
    })
    .unwrap_or(false);
    if repaired {
        return true;
    }
    on_game(move || unsafe {
        let f: unsafe extern "system" fn(u64) = std::mem::transmute(base + 0x01d1_b1c0);
        f(veh);
    })
    .is_some()
}

/// Normalizes a supported dirt value. Non-finite values are rejected before native calls.
pub(crate) fn normalized_vehicle_dirt(value: f32) -> Option<f32> {
    value.is_finite().then_some(value.clamp(0.0, 1.0))
}

pub(crate) fn vehicle_dirt_from_bits(bits: u32) -> Option<f32> {
    normalized_vehicle_dirt(f32::from_bits(bits))
}

/// Reads dirt through the verified 1.0.2.1 script native and returns only finite 0..1 values.
pub fn vehicle_dirt_level(g: &Game, vehicle: u64) -> Option<f32> {
    if g.build.name != "1.0.2.1" || !crate::spawn::is_live_vehicle(g, vehicle) {
        return None;
    }
    let base = g.base;
    crate::scriptthread::call(move || {
        let handle = crate::scriptthread::handle_of(base, vehicle);
        if handle[0] == 0 {
            return None;
        }
        let value = crate::scriptthread::native(GET_VEHICLE_DIRT_LEVEL, &handle)?[0] as u32;
        normalized_vehicle_dirt(f32::from_bits(value))
    })
    .flatten()
}

/// Writes a bounded dirt value, then confirms the game reports the requested value.
pub fn set_vehicle_dirt_level(g: &Game, vehicle: u64, value: f32) -> bool {
    let Some(value) = normalized_vehicle_dirt(value) else {
        return false;
    };
    if g.build.name != "1.0.2.1" || !crate::spawn::is_live_vehicle(g, vehicle) {
        return false;
    }
    let base = g.base;
    crate::scriptthread::call(move || {
        let handle = crate::scriptthread::handle_of(base, vehicle);
        if handle[0] == 0 {
            return false;
        }
        if crate::scriptthread::native(
            SET_VEHICLE_DIRT_LEVEL,
            &[handle[0], handle[1], u64::from(value.to_bits())],
        )
        .is_none()
        {
            return false;
        }
        let Some(actual) = crate::scriptthread::native(GET_VEHICLE_DIRT_LEVEL, &handle)
            .map(|ret| f32::from_bits(ret[0] as u32))
        else {
            return false;
        };
        normalized_vehicle_dirt(actual).is_some_and(|actual| (actual - value).abs() <= 0.02)
    })
    .unwrap_or(false)
}

pub(crate) fn vehicle_health_is_damaged(health: f32) -> bool {
    health.is_finite() && health < 1000.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixTyresOutcome {
    Fixed,
    NativeUnavailable { tyre: u8 },
    ScriptThreadUnavailable,
}

/// Fix the game's eight indexed vehicle tyres on its script thread.
/// This only reports whether every native call completed, not whether the game rendered each tyre as repaired.
pub fn fix_tyres(g: &Game, veh: u64) -> FixTyresOutcome {
    let base = g.base;
    let Some(result) = crate::scriptthread::call(move || {
        let handle = crate::scriptthread::handle_of(base, veh);
        for tyre in FIXABLE_TYRE_INDICES {
            if crate::scriptthread::native(SET_VEHICLE_TYRE_FIXED, &[handle[0], handle[1], tyre])
                .is_none()
            {
                return Err(tyre as u8);
            }
        }
        Ok(())
    }) else {
        return FixTyresOutcome::ScriptThreadUnavailable;
    };
    match result {
        Ok(()) => FixTyresOutcome::Fixed,
        Err(tyre) => FixTyresOutcome::NativeUnavailable { tyre },
    }
}

pub fn set_time(g: &Game, hour: i32) {
    if cmd(SET_CLOCK_TIME, &[hour as u32 as u64, 0, 0, 0]).is_some() {
        return;
    }
    let base = g.base;
    on_game(move || unsafe {
        let f: unsafe extern "system" fn(i32, i32, i32) = std::mem::transmute(base + 0x01ab_9b20);
        f(hour, 0, 0);
    });
}

pub fn tick(g: &Game) {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if now < LAST.load(Ordering::Relaxed) + 2 {
        return;
    }
    LAST.store(now, Ordering::Relaxed);
    let (god, ammo, stamina) = (
        GOD.load(Ordering::Relaxed),
        AMMO.load(Ordering::Relaxed),
        STAMINA.load(Ordering::Relaxed),
    );
    if !(god || ammo || stamina) {
        return;
    }
    let Ok(ped) = crate::game::player_ped(g) else {
        return;
    };
    if god {
        set_god(g, ped, true);
    }
    if ammo {
        set_ammo(g, ped, true);
    }
    if stamina {
        set_stamina(g, ped, true);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        FIXABLE_TYRE_INDICES, normalized_vehicle_dirt, vehicle_dirt_from_bits,
        vehicle_health_is_damaged, vital_fill_targets,
    };

    #[test]
    fn fix_tyre_indices_are_the_documented_eight_wheel_range() {
        assert_eq!(FIXABLE_TYRE_INDICES, [0, 1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn vehicle_health_damage_uses_the_full_thousand_point_scale() {
        assert!(!vehicle_health_is_damaged(1000.0));
        assert!(vehicle_health_is_damaged(999.0));
        assert!(!vehicle_health_is_damaged(f32::NAN));
    }

    #[test]
    fn heal_fills_only_vitals_with_a_finite_positive_maximum() {
        let targets = vital_fill_targets([100.0, 0.0, 25.0, -1.0, f32::NAN, f32::INFINITY]);
        assert_eq!(targets, [(0, 100.0f32.to_bits()), (2, 25.0f32.to_bits())]);
        let with_armour = vital_fill_targets([0.0, 150.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(with_armour, [(1, 150.0f32.to_bits())]);
    }

    #[test]
    fn vehicle_dirt_accepts_finite_values_and_clamps_to_supported_range() {
        assert_eq!(normalized_vehicle_dirt(0.4), Some(0.4));
        assert_eq!(normalized_vehicle_dirt(-0.2), Some(0.0));
        assert_eq!(normalized_vehicle_dirt(1.2), Some(1.0));
        assert_eq!(vehicle_dirt_from_bits(0.75f32.to_bits()), Some(0.75));
        assert_eq!(normalized_vehicle_dirt(f32::NAN), None);
        assert_eq!(normalized_vehicle_dirt(f32::INFINITY), None);
        assert_eq!(normalized_vehicle_dirt(f32::NEG_INFINITY), None);
        assert_eq!(vehicle_dirt_from_bits(f32::NAN.to_bits()), None);
    }
}
