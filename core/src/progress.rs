// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
// Skill ranks and gym levels: stat ids, code checks and call order from Chiev VI (GPL-3.0), skill ranks from gta6master (MIT); see NOTICE.md.

use crate::locate::Game;
use crate::mem::{read, read_bytes};
use crate::scriptthread::{PLAYER_PED_ID, native};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

const SET_ATTRIBUTE_RANK: u64 = 0xC944_1974_E6FA_0BD7;
const GET_ATTRIBUTE_RANK: u64 = 0xD6FB_F21F_5B37_1DC1;
const STAT_ID_SET_INT: u64 = 0x6A19_A111_5B22_0A20;

// joaat("charjason"), joaat("charlucia"), in character::lead() order.
const SCOPES: [u32; 2] = [0x2535_0E5C, 0xB363_4B85];
// joaat of "healthmax", "staminamax", "meleestaminamax", "specialabilitymax".
const ATTRS: [u32; 4] = [0x9DCA_FF51, 0xBCE5_4899, 0x5370_CE85, 0x3FCF_821A];
const ATTR_PAIR: u64 = 30;
const STAT_RANK: u32 = 0xE118_B47E;
const STAT_POINTS: u32 = 0x87F4_1B44;
pub const RANK_NAMES: [&str; 4] = [
    "Max health rank",
    "Max stamina rank",
    "Max melee stamina rank",
    "Max focus rank",
];
const RANK_STEP: i32 = 5;
const RANK_MAX: i32 = 100;

// The "current level" stat of the muscle, cardio and focus tracks; the weight track did not change in Chiev's test.
const GYM_LEVEL: u32 = 0x29BF_0DEE;
const GYM_TRACKS: [u32; 3] = [0xBA36_579A, 0x151F_A137, 0xE391_E9E5];
pub const GYM_NAMES: [&str; 3] = ["Gym muscle level", "Gym cardio level", "Gym focus level"];
const GYM_MAX: i32 = 5;

// Build 1.0.2.1: the game's stat functions, called only when their first bytes match.
const STAT_VALID: (u64, &[u8]) = (
    0x012D_0610,
    &[
        0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE, 0x48, 0x8B, 0x0D, 0x79, 0x29, 0x65, 0x09,
        0x48, 0x8B, 0x01, 0xFF, 0x50,
    ],
);
const STAT_GET: (u64, &[u8]) = (
    0x00CA_3610,
    &[
        0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE, 0x48, 0x8B, 0x0D, 0x79, 0xF9, 0xC7, 0x09,
        0x48, 0x8B, 0x01, 0xFF, 0x50,
    ],
);
const STAT_SET: (u64, &[u8]) = (
    0x0332_F990,
    &[
        0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCB, 0x48, 0x8B, 0x0D, 0xF7, 0x35,
        0x5F, 0x07, 0x4C, 0x89, 0xC6,
    ],
);
const STAT_GATE_CODE: (u64, &[u8]) = (0x04ED_D480, &[0x8A, 0x05, 0x3A, 0xB3, 0x68, 0x03, 0xC3]);
const STAT_GATE: u64 = 0x0856_87C0;
const STATS_IFACE: u64 = 0x0A92_2F98;

#[repr(C, align(16))]
struct StatId {
    kind: u32,
    item: u32,
    scope: u32,
    index: i32,
}

#[repr(C)]
struct EngineId {
    base: u32,
    perm: u32,
    prefix: u32,
}

pub static RANK: [AtomicI32; 4] = [const { AtomicI32::new(RANK_MAX) }; 4];
pub static GYM: [AtomicI32; 3] = [const { AtomicI32::new(GYM_MAX) }; 3];
static BACKED_UP: AtomicBool = AtomicBool::new(false);

pub fn label(k: usize) -> String {
    match k {
        0..=3 => format!(
            "{}: {}",
            crate::lang::tr(RANK_NAMES[k]),
            RANK[k].load(Ordering::Relaxed)
        ),
        _ => format!(
            "{}: {} / {GYM_MAX}",
            crate::lang::tr(GYM_NAMES[k - 4]),
            GYM[k - 4].load(Ordering::Relaxed)
        ),
    }
}

pub fn slider(k: usize) -> (Option<usize>, usize) {
    match k {
        0..=3 => (
            Some((RANK[k].load(Ordering::Relaxed) / RANK_STEP) as usize),
            (RANK_MAX / RANK_STEP + 1) as usize,
        ),
        _ => (
            Some((GYM[k - 4].load(Ordering::Relaxed) - 1) as usize),
            GYM_MAX as usize,
        ),
    }
}

pub fn step(k: usize, fwd: bool) -> String {
    let (cell, lo, hi, d) = match k {
        0..=3 => (&RANK[k], 0, RANK_MAX, RANK_STEP),
        _ => (&GYM[k - 4], 1, GYM_MAX, 1),
    };
    let v = cell.load(Ordering::Relaxed) + if fwd { d } else { -d };
    cell.store(
        if v > hi {
            lo
        } else if v < lo {
            hi
        } else {
            v
        },
        Ordering::Relaxed,
    );
    label(k)
}

fn stats_ready(base: u64) -> Result<(), &'static str> {
    static CODE: OnceLock<bool> = OnceLock::new();
    let ok = *CODE.get_or_init(|| {
        [STAT_VALID, STAT_GET, STAT_SET, STAT_GATE_CODE]
            .iter()
            .all(|(rva, code)| read_bytes(base + rva, code.len()).is_some_and(|b| b == *code))
    });
    if !ok {
        return Err("this game build's stat code differs: gym levels are off");
    }
    if read::<u64>(base + STATS_IFACE).is_none_or(|p| p < 0x10000) {
        return Err("the game's stats are not loaded yet");
    }
    Ok(())
}

// Runs on the script thread.
fn gym_get(base: u64, track: u32, scope: u32) -> Option<i32> {
    let id = EngineId {
        base: GYM_LEVEL,
        perm: track,
        prefix: scope,
    };
    let valid: unsafe extern "system" fn(*const EngineId) -> u8 =
        unsafe { std::mem::transmute(base + STAT_VALID.0) };
    let get: unsafe extern "system" fn(*const EngineId) -> i32 =
        unsafe { std::mem::transmute(base + STAT_GET.0) };
    (unsafe { valid(&id) } != 0).then(|| unsafe { get(&id) })
}

// Runs on the script thread.
fn gym_set(base: u64, track: u32, scope: u32, v: i32) -> Result<(), &'static str> {
    if read::<u8>(base + STAT_GATE).unwrap_or(0) == 0 {
        return Err("the game does not take stat changes right now; try again in free roam");
    }
    let id = EngineId {
        base: GYM_LEVEL,
        perm: track,
        prefix: scope,
    };
    let valid: unsafe extern "system" fn(*const EngineId) -> u8 =
        unsafe { std::mem::transmute(base + STAT_VALID.0) };
    let set: unsafe extern "system" fn(*const EngineId, i32, u64) -> u8 =
        unsafe { std::mem::transmute(base + STAT_SET.0) };
    if unsafe { valid(&id) } == 0 {
        return Err("the game did not recognise a gym stat");
    }
    unsafe { set(&id, v, 1) };
    Ok(())
}

pub fn read_current(g: &Game) -> String {
    let base = g.base;
    let r = crate::scriptthread::call(move || {
        let lead = crate::character::lead().ok_or("play as Jason or Lucia")?;
        let me = native(PLAYER_PED_ID, &[]).ok_or("no player")?;
        let ranks: Vec<i32> = (0..4u64)
            .map(|a| {
                native(GET_ATTRIBUTE_RANK, &[me[0], me[1], a]).map_or(-1, |r| r[0] as u32 as i32)
            })
            .collect();
        let gym: Vec<i32> = match stats_ready(base) {
            Ok(()) => GYM_TRACKS
                .iter()
                .map(|&t| gym_get(base, t, SCOPES[lead]).unwrap_or(-1))
                .collect(),
            Err(_) => vec![-1; 3],
        };
        Ok::<_, &str>((lead, ranks, gym))
    });
    match r {
        None => "script thread not ready".into(),
        Some(Err(e)) => e.into(),
        Some(Ok((lead, ranks, gym))) => {
            for (cell, &v) in RANK
                .iter()
                .zip(&ranks)
                .filter(|(_, v)| (0..=RANK_MAX).contains(*v))
            {
                cell.store(v, Ordering::Relaxed);
            }
            for (cell, &v) in GYM
                .iter()
                .zip(&gym)
                .filter(|(_, v)| (1..=GYM_MAX).contains(*v))
            {
                cell.store(v, Ordering::Relaxed);
            }
            crate::log!(
                "progress: read {}: ranks {ranks:?}, gym muscle/cardio/focus {gym:?}",
                ["Jason", "Lucia"][lead]
            );
            format!(
                "{}: ranks {}, gym {}",
                ["Jason", "Lucia"][lead],
                join(&ranks),
                join(&gym)
            )
        }
    }
}

fn join(v: &[i32]) -> String {
    v.iter()
        .map(|&x| {
            if x < 0 {
                "?".to_string()
            } else {
                x.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" / ")
}

pub fn apply_ranks() -> String {
    if let Err(e) = backup() {
        return e;
    }
    let ranks: Vec<i32> = RANK.iter().map(|c| c.load(Ordering::Relaxed)).collect();
    let sent = ranks.clone();
    let r = crate::scriptthread::call(move || {
        let lead = crate::character::lead().ok_or_else(|| "play as Jason or Lucia".to_string())?;
        let key = u64::from(crate::character::LEADS[lead]);
        for (a, &rank) in sent.iter().enumerate() {
            let v = u64::from(rank as u32);
            native(SET_ATTRIBUTE_RANK, &[key, a as u64, v])
                .ok_or("the game has no attribute rank command")?;
            native(SET_ATTRIBUTE_RANK, &[key, a as u64 + ATTR_PAIR, v]);
            for kind in [STAT_RANK, STAT_POINTS] {
                let id = StatId {
                    kind,
                    item: ATTRS[a],
                    scope: SCOPES[lead],
                    index: -1,
                };
                if !native(STAT_ID_SET_INT, &[&id as *const StatId as u64, v])
                    .is_some_and(|r| r[0] & 0xff != 0)
                {
                    return Err(format!(
                        "the game refused the {} stat",
                        RANK_NAMES[a].to_lowercase()
                    ));
                }
            }
        }
        Ok(lead)
    });
    match r {
        None => "script thread not ready".into(),
        Some(Err(e)) => e,
        Some(Ok(lead)) => {
            crate::log!(
                "progress: skill ranks of {} set to {ranks:?}",
                ["Jason", "Lucia"][lead]
            );
            format!("{}: skill ranks set", ["Jason", "Lucia"][lead])
        }
    }
}

pub fn apply_gym(g: &Game) -> String {
    let base = g.base;
    if let Err(e) = stats_ready(base) {
        return e.into();
    }
    if let Err(e) = backup() {
        return e;
    }
    let want: Vec<i32> = GYM.iter().map(|c| c.load(Ordering::Relaxed)).collect();
    let sent = want.clone();
    let r = crate::scriptthread::call(move || {
        let lead = crate::character::lead().ok_or("play as Jason or Lucia")?;
        for (k, &v) in sent.iter().enumerate() {
            gym_set(base, GYM_TRACKS[k], SCOPES[lead], v)?;
        }
        let back: Vec<i32> = GYM_TRACKS
            .iter()
            .map(|&t| gym_get(base, t, SCOPES[lead]).unwrap_or(-1))
            .collect();
        Ok::<_, &str>((lead, back))
    });
    match r {
        None => "script thread not ready".into(),
        Some(Err(e)) => e.into(),
        Some(Ok((lead, back))) => {
            crate::log!(
                "progress: gym levels of {} set to {want:?}, read back {back:?}",
                ["Jason", "Lucia"][lead]
            );
            format!(
                "{}: gym levels now {}",
                ["Jason", "Lucia"][lead],
                join(&back)
            )
        }
    }
}

pub fn max_all(g: &Game) -> String {
    RANK.iter()
        .for_each(|c| c.store(RANK_MAX, Ordering::Relaxed));
    GYM.iter().for_each(|c| c.store(GYM_MAX, Ordering::Relaxed));
    format!("{}; {}", apply_ranks(), apply_gym(g))
}

// Once per session, before the first stat write: copies every title's saves folder from LARP_DATA_DIR.
pub(crate) fn backup() -> Result<(), String> {
    if BACKED_UP.load(Ordering::Relaxed) {
        return Ok(());
    }
    let data = std::env::var_os("LARP_DATA_DIR")
        .map(PathBuf::from)
        .ok_or("no save folder known (LARP_DATA_DIR): nothing changed")?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let dest = crate::log::beside("save-backups")
        .ok_or("no trainer folder for the backup: nothing changed")?
        .join(format!("unix-{stamp}"));
    let mut copied = 0usize;
    for title in std::fs::read_dir(&data)
        .map_err(|_| "could not read the save folder: nothing changed")?
        .flatten()
    {
        let saves = title.path().join("saves");
        if saves.is_dir() {
            copied += copy_tree(&saves, &dest.join(title.file_name()).join("saves"))
                .map_err(|e| format!("save backup failed ({e}): nothing changed"))?;
        }
    }
    if copied == 0 {
        return Err("no saves found to back up: nothing changed".into());
    }
    crate::log!(
        "progress: backed up {copied} save files to {}",
        dest.display()
    );
    BACKED_UP.store(true, Ordering::Relaxed);
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<usize> {
    std::fs::create_dir_all(to)?;
    let mut n = 0;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let dst = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            n += copy_tree(&e.path(), &dst)?;
        } else {
            std::fs::copy(e.path(), dst)?;
            n += 1;
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_wrap_within_range() {
        RANK[0].store(RANK_MAX, Ordering::Relaxed);
        step(0, true);
        assert_eq!(RANK[0].load(Ordering::Relaxed), 0);
        step(0, false);
        assert_eq!(RANK[0].load(Ordering::Relaxed), RANK_MAX);
        GYM[0].store(1, Ordering::Relaxed);
        step(4, false);
        assert_eq!(GYM[0].load(Ordering::Relaxed), GYM_MAX);
        assert_eq!(slider(4), (Some(4), 5));
        assert_eq!(slider(0), (Some(20), 21));
    }

    #[test]
    fn stat_id_matches_the_game_layout() {
        assert_eq!(std::mem::size_of::<StatId>(), 16);
        assert_eq!(std::mem::size_of::<EngineId>(), 12);
    }
}
