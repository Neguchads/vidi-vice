// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! Enemy map blips: a red person blip on the minimap and pause map for everyone fighting or hating the player,
//! removed when they die, calm down or leave range. The blip calls follow Kerosene (MIT, see NOTICE.md): a point
//! blip pinned to the ped with the hash the game's own scripts pass. blip_style_enemy isn't used: the game's threat
//! rules fade blips of that style that its scripts didn't make.

use crate::locate::Game;
use crate::scriptthread::{PLAYER_PED_ID, handle_of, native, v3};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const BLIP_ADD_FOR_COORDS: u64 = 0x0969_2FFD_AAB2_62AC;
const BLIP_SET_ATTACHED_ENTITY: u64 = 0x6291_8CED_7CBC_0752;
const SET_BLIP_SPRITE: u64 = 0xF812_ADA3_8B08_B2CD;
const SET_BLIP_COORDS: u64 = 0x1DC2_B631_B009_8B0A;
const DOES_BLIP_EXIST: u64 = 0xBF7F_4C4E_327D_05E8;
const REMOVE_BLIP: u64 = 0xB855_5AB5_0D3C_3625;
const IS_PED_DEAD_OR_DYING: u64 = 0x7736_AFC7_CCE8_2124;
const IS_PED_IN_COMBAT: u64 = 0x9959_D871_B7A6_0E03;
const GET_RELATIONSHIP_BETWEEN_PEDS: u64 = 0xF150_8EDE_145A_52C5;
const ATTACH_HASH: u64 = 0x48C7_6438;
const HATE: u32 = 5;

const RANGE: f32 = 200.0;
const MAX_BLIPS: usize = 30;
const NEW_PER_TICK: usize = 6;
/// IS_PED_IN_COMBAT flickers during a chase, so a ped stays an enemy this long after it last said so.
const HOLD: Duration = Duration::from_secs(4);
const EVERY: Duration = Duration::from_millis(250);

struct Mark {
    key: (u64, u32),
    blip: u32,
    pinned: bool,
    seen: Instant,
}

static MARKS: Mutex<Vec<Mark>> = Mutex::new(Vec::new());
static ANY: AtomicBool = AtomicBool::new(false);

fn style() -> u64 {
    u64::from(crate::garage::joaat("blip_style_heat_vehicle"))
}

fn icon() -> u64 {
    u64::from(crate::garage::joaat("blip_npc"))
}

fn yes(id: u64, a: &[u64]) -> bool {
    native(id, a).is_some_and(|r| r[0] & 0xff != 0)
}

fn exists(blip: u32) -> bool {
    blip != 0 && yes(DOES_BLIP_EXIST, &[u64::from(blip)])
}

fn remove(blip: u32) {
    if blip == 0 {
        return;
    }
    #[repr(C, align(16))]
    struct Cell([u64; 2]);
    let cell = Cell([u64::from(blip), 0]);
    native(REMOVE_BLIP, &[cell.0.as_ptr() as u64]);
}

fn point(at: [f32; 3]) -> u32 {
    let p = v3(at);
    let b = native(BLIP_ADD_FOR_COORDS, &[style(), p[0], p[1]]).map_or(0, |r| r[0] as u32);
    if b != 0 && b != u32::MAX {
        native(SET_BLIP_SPRITE, &[u64::from(b), icon(), 0]);
        b
    } else {
        0
    }
}

/// A blip pinned to `ped` so the game moves it, or a point blip moved every tick when the game won't pin it.
fn make(ped: [u64; 2], at: [f32; 3]) -> Option<(u32, bool)> {
    let b = point(at);
    if b == 0 {
        return None;
    }
    let got = native(
        BLIP_SET_ATTACHED_ENTITY,
        &[u64::from(b), ped[0], ped[1], ATTACH_HASH, 0, 1],
    )
    .map_or(0, |r| r[0] as u32);
    let pinned = if got != 0 && got != u32::MAX { got } else { b };
    if exists(pinned) {
        return Some((pinned, true));
    }
    let b = point(at);
    (b != 0).then_some((b, false))
}

fn sync(g: &Game) {
    let Some(people) = crate::esp::people_near(g, RANGE) else {
        return;
    };
    let Some(me) = native(PLAYER_PED_ID, &[]) else {
        return;
    };
    let now = Instant::now();
    let mut marks = MARKS.lock().unwrap();
    let mut fresh: Vec<((u64, u32), [u64; 2], [f32; 3], f32)> = Vec::new();
    let mut alive = Vec::with_capacity(marks.len());
    let at = crate::game::player_ped(g)
        .ok()
        .and_then(crate::game::world_position)
        .unwrap_or([0.0; 3]);
    for (ptr, generation, pos) in people {
        let key = (ptr, generation);
        let ped = handle_of(g.base, ptr);
        if ped[0] == 0 || yes(IS_PED_DEAD_OR_DYING, &[ped[0], ped[1], 1]) {
            continue;
        }
        let fighting = yes(IS_PED_IN_COMBAT, &[ped[0], ped[1], me[0], me[1]])
            || native(
                GET_RELATIONSHIP_BETWEEN_PEDS,
                &[ped[0], ped[1], me[0], me[1]],
            )
            .is_some_and(|r| r[0] as u32 == HATE);
        if let Some(m) = marks.iter_mut().find(|m| m.key == key) {
            if fighting {
                m.seen = now;
            }
            if now - m.seen < HOLD {
                alive.push((key, pos));
            }
        } else if fighting {
            let d = (0..3).map(|i| (pos[i] - at[i]).powi(2)).sum::<f32>();
            fresh.push((key, ped, pos, d));
        }
    }
    marks.retain_mut(|m| {
        let Some(&(_, pos)) = alive.iter().find(|(k, _)| *k == m.key) else {
            remove(m.blip);
            return false;
        };
        if !exists(m.blip) {
            if !m.pinned {
                return false;
            }
            match point(pos) {
                0 => return false,
                b => (m.blip, m.pinned) = (b, false),
            }
        } else if !m.pinned {
            let p = v3(pos);
            native(SET_BLIP_COORDS, &[u64::from(m.blip), p[0], p[1]]);
        }
        true
    });
    fresh.sort_by(|a, b| a.3.total_cmp(&b.3));
    for (key, ped, pos, _) in fresh.into_iter().take(NEW_PER_TICK) {
        if marks.len() >= MAX_BLIPS {
            break;
        }
        match make(ped, pos) {
            Some((blip, pinned)) => marks.push(Mark {
                key,
                blip,
                pinned,
                seen: now,
            }),
            None => crate::note!("blips: the game made no blip for ped {:#x}", ped[0]),
        }
    }
    ANY.store(!marks.is_empty(), Ordering::Relaxed);
    static SHOWN: Mutex<(usize, usize)> = Mutex::new((0, 0));
    let counts = (marks.len(), marks.iter().filter(|m| m.pinned).count());
    if std::mem::replace(&mut *SHOWN.lock().unwrap(), counts) != counts {
        crate::note!(
            "blips: {} enemy blips ({} pinned to their ped, the rest follow it)",
            counts.0,
            counts.1
        );
    }
}

fn clear() {
    let mut marks = MARKS.lock().unwrap();
    let n = marks.len();
    for m in marks.drain(..) {
        remove(m.blip);
    }
    ANY.store(false, Ordering::Relaxed);
    if n > 0 {
        crate::note!("blips: removed {n} enemy blips");
    }
}

pub fn tick(g: &Game) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    if crate::menu::clean_recording() {
        if ANY.load(Ordering::Relaxed) {
            crate::scriptthread::call(clear);
        }
        return;
    }
    let on = crate::toggles::is_on(crate::toggles::ENEMY_BLIPS);
    if !on {
        if ANY.load(Ordering::Relaxed) {
            crate::scriptthread::call(clear);
        }
        return;
    }
    {
        let mut l = LAST.lock().unwrap();
        if l.is_some_and(|t| t.elapsed() < EVERY) {
            return;
        }
        *l = Some(Instant::now());
    }
    let g = *g;
    crate::scriptthread::call(move || sync(&g));
}

/// Takes every enemy blip off the map (trainer unload or hot reload).
pub fn shutdown() {
    if ANY.load(Ordering::Relaxed) {
        crate::scriptthread::call(clear);
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn style_and_icon_hashes() {
        assert_eq!(
            super::style() as u32,
            crate::garage::joaat("blip_style_heat_vehicle")
        );
        assert_eq!(crate::garage::joaat("blip_style_enemy"), 0x318c_617c);
    }
}
