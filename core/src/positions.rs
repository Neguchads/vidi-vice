// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::lang::tr;
use crate::locate::Game;
use std::sync::Mutex;

pub const COUNT: usize = 10;
const GET_ENTITY_HEADING: u64 = 0x91D0_AAF8_3DCF_226A;
const SET_ENTITY_HEADING: u64 = 0xBA3B_9AE4_30D4_63F9;

#[derive(Clone, Copy, PartialEq)]
struct Slot {
    p: [f32; 3],
    heading: f32,
    car: bool,
}

static SLOTS: Mutex<[Option<Slot>; COUNT]> = Mutex::new([None; COUNT]);
static LAST: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);

pub fn to_settings() -> String {
    SLOTS
        .lock()
        .unwrap()
        .iter()
        .enumerate()
        .filter_map(|(k, s)| {
            s.map(|s| {
                format!(
                    "slot{}={},{},{},{},{}\n",
                    k + 1,
                    s.p[0],
                    s.p[1],
                    s.p[2],
                    s.heading,
                    u8::from(s.car)
                )
            })
        })
        .collect()
}

pub fn from_settings(get: &dyn Fn(&str) -> Option<String>) {
    let mut slots = SLOTS.lock().unwrap();
    for (k, s) in slots.iter_mut().enumerate() {
        *s = get(&format!("slot{}", k + 1)).and_then(|v| parse(&v));
    }
    if slots.iter().all(Option::is_none)
        && let Some(t) =
            crate::log::beside("positions.txt").and_then(|p| std::fs::read_to_string(p).ok())
    {
        slots[0] = t.lines().last().and_then(|l| parse(&l.replace(' ', ",")));
    }
}

fn parse(v: &str) -> Option<Slot> {
    let n: Vec<f32> = v
        .split(',')
        .map(|x| x.trim().parse())
        .collect::<Result<_, _>>()
        .ok()?;
    (n.len() >= 3 && n.iter().all(|x| x.is_finite())).then(|| Slot {
        p: [n[0], n[1], n[2]],
        heading: n.get(3).copied().unwrap_or(0.0),
        car: n.get(4).is_some_and(|&c| c != 0.0),
    })
}

pub fn label(k: usize) -> String {
    match SLOTS.lock().unwrap().get(k).copied().flatten() {
        Some(s) => format!(
            "{} {}: {:.0}, {:.0}{}",
            tr("Slot"),
            k + 1,
            s.p[0],
            s.p[1],
            if s.car {
                format!(" {}", tr("(car)"))
            } else {
                String::new()
            }
        ),
        None => format!("{} {}: {}", tr("Slot"), k + 1, tr("empty")),
    }
}

pub fn is_saved(k: usize) -> bool {
    SLOTS.lock().unwrap().get(k).is_some_and(Option::is_some)
}

/// Returns the slot used by Go to last saved position without performing a teleport.
pub fn last_saved_target() -> Option<[f32; 3]> {
    let slots = SLOTS.lock().unwrap();
    let last = LAST.load(std::sync::atomic::Ordering::Relaxed);
    pick_slot(&slots, last).and_then(|k| slots[k].map(|slot| slot.p))
}

pub fn activate(g: &Game, k: usize, over: bool) -> String {
    let Ok(ped) = crate::game::player_ped(g) else {
        return "no player".into();
    };
    let (e, car) = crate::menu::carried(g, ped);
    let saved = SLOTS.lock().unwrap().get(k).copied().flatten();
    match saved {
        Some(s) if !over => {
            crate::gaps::remember(g);
            if !crate::spawn::teleport(g, e, s.p) {
                return "teleport failed".into();
            }
            crate::scriptthread::entity_cmd(
                g.base,
                e,
                SET_ENTITY_HEADING,
                &[u64::from(s.heading.to_bits())],
            );
            if car {
                crate::scriptthread::entity_cmd(
                    g.base,
                    e,
                    crate::scriptthread::SET_VEHICLE_ON_GROUND_PROPERLY,
                    &[0, 0, 0],
                );
            }
            format!(
                "at slot {}{}",
                k + 1,
                if car { ", with your car" } else { "" }
            )
        }
        _ => {
            let Some(p) = crate::game::world_position(e) else {
                return "no position".into();
            };
            let heading = crate::scriptthread::entity_cmd(g.base, e, GET_ENTITY_HEADING, &[])
                .map_or(0.0, |r| f32::from_bits(r[0] as u32));
            SLOTS.lock().unwrap()[k] = Some(Slot { p, heading, car });
            LAST.store(k, std::sync::atomic::Ordering::Relaxed);
            format!(
                "saved slot {}: {:.0}, {:.0}, {:.0}",
                k + 1,
                p[0],
                p[1],
                p[2]
            )
        }
    }
}

/// One-press teleport: goes to the slot saved last, or to the highest filled
/// slot when nothing was saved this session (slots loaded from settings).
pub fn go_last(g: &Game) -> String {
    let slots = SLOTS.lock().unwrap();
    let last = LAST.load(std::sync::atomic::Ordering::Relaxed);
    let Some(k) = pick_slot(&slots, last) else {
        return "no saved position".into();
    };
    drop(slots);
    activate(g, k, false)
}

fn pick_slot(slots: &[Option<Slot>; COUNT], last: usize) -> Option<usize> {
    if slots.get(last).copied().flatten().is_some() {
        Some(last)
    } else {
        slots.iter().rposition(Option::is_some)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse_old_and_new() {
        let s = super::parse("1.5,-2,3").unwrap();
        assert_eq!((s.p, s.heading, s.car), ([1.5, -2.0, 3.0], 0.0, false));
        let s = super::parse("1,2,3,90,1").unwrap();
        assert!(s.car && s.heading == 90.0);
        assert!(
            super::parse("1,2").is_none()
                && super::parse("a,b,c").is_none()
                && super::parse("NaN,1,2").is_none()
        );
    }

    #[test]
    fn pick_slot_prefers_last_saved_then_highest_filled() {
        let slot = || {
            Some(super::Slot {
                p: [0.0, 0.0, 0.0],
                heading: 0.0,
                car: false,
            })
        };
        let mut slots: [Option<super::Slot>; super::COUNT] = Default::default();
        assert_eq!(super::pick_slot(&slots, usize::MAX), None);
        slots[2] = slot();
        slots[5] = slot();
        assert_eq!(super::pick_slot(&slots, usize::MAX), Some(5));
        assert_eq!(super::pick_slot(&slots, 2), Some(2));
        slots[2] = None;
        assert_eq!(super::pick_slot(&slots, 2), Some(5));
    }

    #[test]
    fn saved_position_lookup_checks_bounds_and_empty_slots() {
        let previous = *super::SLOTS.lock().unwrap();
        assert!(!super::is_saved(0));
        assert!(!super::is_saved(super::COUNT));
        super::SLOTS.lock().unwrap()[3] = Some(super::Slot {
            p: [1.0, 2.0, 3.0],
            heading: 0.0,
            car: false,
        });
        assert!(super::is_saved(3));
        *super::SLOTS.lock().unwrap() = previous;
    }

    #[test]
    fn last_saved_target_uses_the_same_slot_choice_as_last_position_teleport() {
        let previous_slots = *super::SLOTS.lock().unwrap();
        let previous_last = super::LAST.load(std::sync::atomic::Ordering::Relaxed);
        *super::SLOTS.lock().unwrap() = [None; super::COUNT];
        super::SLOTS.lock().unwrap()[2] = Some(super::Slot {
            p: [3.0, 4.0, 5.0],
            heading: 0.0,
            car: false,
        });
        super::SLOTS.lock().unwrap()[5] = Some(super::Slot {
            p: [6.0, 7.0, 8.0],
            heading: 90.0,
            car: true,
        });
        super::LAST.store(2, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(super::last_saved_target(), Some([3.0, 4.0, 5.0]));
        super::LAST.store(usize::MAX, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(super::last_saved_target(), Some([6.0, 7.0, 8.0]));
        *super::SLOTS.lock().unwrap() = previous_slots;
        super::LAST.store(previous_last, std::sync::atomic::Ordering::Relaxed);
    }
}
