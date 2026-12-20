// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! Scenario animations (dance, sit, smoke, phone, workout...) played through the
//! game's own scenario task. The list comes from `animations.tsv` in the data
//! folder, built outside this repository (AGENTS.md rule 2), one row per line:
//! `hash\tgroup\tname`. The technique is the one Kerosene (MIT) ships: individual
//! clips cannot be started on their own in this build, scenarios can.

use crate::lang::tr;
use crate::locate::Game;
use crate::log;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const TASK_START_SCENARIO_IN_PLACE_HASH: u64 = 0xEDD6_EAB0_ADB4_ABC9;
const CLEAR_PED_TASKS: u64 = 0xE950_0D32_1E10_C3ED;
const IS_PED_HUMAN: u64 = 0x566D_8862_467F_F9E2;

/// 0 plays on you, 1 on the nearest person.
static TARGET: AtomicUsize = AtomicUsize::new(0);
static LAST: Mutex<Option<(u64, String)>> = Mutex::new(None);

pub struct Anim {
    pub group: String,
    pub hash: u64,
    pub name: String,
}

pub fn parse(text: &str) -> Vec<Anim> {
    let mut v: Vec<Anim> = Vec::new();
    for l in text.lines() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let mut it = l.split('\t');
        let (Some(h), Some(g), Some(n)) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        let h = h.trim().trim_start_matches("0x");
        if h.len() != 8 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let Ok(hash) = u64::from_str_radix(h, 16) else {
            continue;
        };
        let (g, n) = (g.trim(), n.trim());
        if g.is_empty() || n.is_empty() {
            continue;
        }
        v.push(Anim {
            group: g.to_string(),
            hash,
            name: n.to_string(),
        });
    }
    v.sort_by(|a, b| (&a.group, &a.name).cmp(&(&b.group, &b.name)));
    v.dedup_by(|a, b| a.hash == b.hash);
    v
}

pub fn entries() -> Vec<Anim> {
    match crate::props::data_text("animations.tsv") {
        Some(t) => parse(&t),
        None => {
            log!("animations.tsv not found beside the log; the Animations list stays empty");
            Vec::new()
        }
    }
}

fn targets(g: &Game) -> Vec<u64> {
    let Ok(me) = crate::game::player_ped(g) else {
        return Vec::new();
    };
    if TARGET.load(Ordering::Relaxed) == 0 {
        return vec![me];
    }
    let p = crate::game::world_position(me).unwrap_or([0.0; 3]);
    let near = crate::people::peds_near(g, me, p, 25.0);
    let base = g.base;
    let humans = crate::scriptthread::call(move || {
        near.into_iter()
            .filter(|&e| {
                let h = crate::scriptthread::handle_of(base, e);
                h[0] != 0
                    && crate::scriptthread::native(IS_PED_HUMAN, &h)
                        .is_some_and(|r| r[0] & 0xff != 0)
            })
            .collect::<Vec<u64>>()
    })
    .unwrap_or_default();
    match humans.into_iter().min_by_key(|&e| {
        let q = crate::game::world_position(e).unwrap_or([0.0; 3]);
        (q[0] - p[0]).hypot(q[1] - p[1]) as u64
    }) {
        Some(e) => vec![e],
        None => Vec::new(),
    }
}

/// Start the scenario on whoever "Play on" points at.
pub fn play(g: &Game, hash: u64, name: &str) -> String {
    let ents = targets(g);
    if ents.is_empty() {
        return format!("{}: no person nearby", tr("Play on"));
    }
    *LAST.lock().unwrap() = Some((hash, name.to_string()));
    for e in &ents {
        crate::scriptthread::entity_cmd(g.base, *e, CLEAR_PED_TASKS, &[1, 0]);
        // ped, scenarioHash, duration (-1 = until stopped), playEnterAnim, conditionalHash, heading, arg6
        crate::scriptthread::entity_cmd(
            g.base,
            *e,
            TASK_START_SCENARIO_IN_PLACE_HASH,
            &[hash, 0xffff_ffff, 1, 0, u64::from((-1.0f32).to_bits()), 0],
        );
    }
    format!("playing {name}")
}

/// End whatever scenario is running on the same target.
pub fn stop(g: &Game) -> String {
    let ents = targets(g);
    if ents.is_empty() {
        return format!("{}: no person nearby", tr("Play on"));
    }
    for e in &ents {
        crate::scriptthread::entity_cmd(g.base, *e, CLEAR_PED_TASKS, &[1, 0]);
    }
    "stopped".into()
}

pub fn replay(g: &Game) -> String {
    let last = LAST.lock().unwrap().clone();
    match last {
        Some((hash, name)) => play(g, hash, &name),
        None => "nothing played yet".into(),
    }
}

pub fn cycle_target() -> String {
    TARGET.store((TARGET.load(Ordering::Relaxed) + 1) % 2, Ordering::Relaxed);
    target_label()
}

pub fn target_label() -> String {
    if TARGET.load(Ordering::Relaxed) == 0 {
        tr("You").into()
    } else {
        tr("Nearest person").into()
    }
}

pub fn last_label() -> String {
    LAST.lock()
        .unwrap()
        .as_ref()
        .map_or_else(|| tr("none").into(), |(_, n)| n.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rows_sorts_by_group_and_drops_duplicates() {
        let v = parse(
            "# comment\n663e823f\tStand\tApply Sun Lotion\n03f4c5c7\tDance\tClub Dance #1\n663e823f\tStand\tApply Sun Lotion again\nbad\tStand\tx\n",
        );
        assert_eq!(v.len(), 2);
        assert_eq!(
            (v[0].group.as_str(), v[0].name.as_str(), v[0].hash),
            ("Dance", "Club Dance #1", 0x03f4_c5c7)
        );
        assert_eq!((v[1].group.as_str(), v[1].hash), ("Stand", 0x663e_823f));
    }

    #[test]
    fn empty_rows_are_skipped() {
        assert!(parse("\n\n#x\n\t\t\nabc\t\tname\n").is_empty());
    }
}
