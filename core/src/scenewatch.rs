//! Writes down which animation scenes the game itself plays, and when: `scene-watch.txt` beside the log.
//!
//! The scene test can play the scenes that are files of their own, by key. Which key a scene seen in the game
//! has (a staged moment at home, say) cannot be told from names without reading story names, and most scenes
//! are not files of their own at all. So the game is watched instead: four times a second the game's table of
//! live scene objects is read, and every scene that has appeared or gone since is written down with its key,
//! whether that key is one of the stand-alone scenes, and what it was made from when it is not. Nothing is
//! called and nothing is written to the game: this only reads the trainer's own process.
//!
//! As read in the game program (image offsets):
//! * the live scenes: the qword at `POOL` points at a table with the number of groups at +8 and the groups at
//!   +0x10; a group is 16 control bytes (below 0x80: taken) and 16 entries of 16 bytes, the scene's number at
//!   +0 and its object at +8 (the look-up at 0x5172084 walks it this way);
//! * a scene object (made at 0x3147240, set up at 0x313EBB0): its class at +0 (`SCENE_CLASS`), the key it was
//!   made with at +0x5C, its number at +0x60, the stand-alone table's slot at +0x68, what it was made from
//!   instead of a stand-alone file at +0x70 (0 for those), two values of the request at +0x78 and +0x9A8, and
//!   its roles in a table of the same build at +0x4D0 (groups) and +0x4E0.
use crate::mem::{read, read_bytes};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const POOL: u64 = 0x0A9E_CAC8;
const SCENE_CLASS: u64 = 0x063C_D830;
const GROUP: usize = 0x110;
/// More groups than this is not a table of 768 scenes or of one scene's roles: the read was torn.
const MOST_GROUPS: u32 = 256;
const EVERY: Duration = Duration::from_millis(250);
const GAP: Duration = Duration::from_secs(2);
/// A scene whose object does not look as read for this many looks in a row is written down raw, once.
const PATIENCE: u8 = 8;

/// The taken entries of a table of the build above: (number, pointer) pairs.
fn taken(groups: &[u8]) -> Vec<(u32, u64)> {
    groups
        .chunks_exact(GROUP)
        .flat_map(|g| {
            (0..16).filter(move |&i| g[i] < 0x80).map(move |i| {
                let e = &g[0x10 + i * 16..0x20 + i * 16];
                (
                    u32::from_le_bytes([e[0], e[1], e[2], e[3]]),
                    u64::from_le_bytes([e[8], e[9], e[10], e[11], e[12], e[13], e[14], e[15]]),
                )
            })
        })
        .collect()
}

/// A table of that build at `at` (groups) and `groups_at` (their address), read whole.
fn table(count: u32, groups_at: u64) -> Option<Vec<(u32, u64)>> {
    (count > 0 && count <= MOST_GROUPS && groups_at != 0)
        .then(|| read_bytes(groups_at, count as usize * GROUP))
        .flatten()
        .map(|b| taken(&b))
}

/// What a scene object says of itself in its first 0x80 bytes.
#[derive(Debug, PartialEq, Clone, Copy)]
struct Fields {
    key: u32,
    number: u32,
    slot: u32,
    from: u64,
    kind: u32,
}

/// None when the bytes are not a scene object of class `class`.
fn fields(first: &[u8], class: u64) -> Option<Fields> {
    let u32_at = |o: usize| Some(u32::from_le_bytes(first.get(o..o + 4)?.try_into().ok()?));
    let u64_at = |o: usize| Some(u64::from_le_bytes(first.get(o..o + 8)?.try_into().ok()?));
    (u64_at(0)? == class).then_some(())?;
    Some(Fields {
        key: u32_at(0x5C)?,
        number: u32_at(0x60)?,
        slot: u32_at(0x68)?,
        from: u64_at(0x70)?,
        kind: u32_at(0x78)?,
    })
}

struct Live {
    key: u32,
    since: Instant,
}

struct State {
    last: Option<Instant>,
    live: HashMap<u32, Live>,
    unread: HashMap<u32, u8>,
    sources: HashSet<u64>,
    began: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn note(line: &str) {
    let Some(path) = crate::log::beside("scene-watch.txt") else {
        return;
    };
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        let _ = writeln!(f, "[{secs:.1}] {line}");
    }
}

/// From the trainer's own worker thread, which runs whatever the game's scripts do (a staged scene may well
/// stop the script the trainer otherwise runs in). `own` is the number of the scene test's own scene, 0 for
/// none; `stand_alone` says which slot of the stand-alone table a key has.
pub fn tick(base: u64, own: u32, stand_alone: impl Fn(u32) -> Option<u32>) {
    let mut state = STATE.lock().unwrap();
    let s = state.get_or_insert_with(|| State {
        last: None,
        live: HashMap::new(),
        unread: HashMap::new(),
        sources: HashSet::new(),
        began: false,
    });
    if s.last.is_some_and(|t| t.elapsed() < EVERY) {
        return;
    }
    // A gap says so: scenes that came and went within it are not in the record.
    if let Some(gap) = s.last.map(|t| t.elapsed()).filter(|&g| g > GAP)
        && s.began
    {
        note(&format!("(not looked for {:.1} s)", gap.as_secs_f32()));
    }
    s.last = Some(Instant::now());
    let Some(pool) = read::<u64>(base + POOL).filter(|&p| p != 0) else {
        return;
    };
    let (Some(count), Some(groups)) = (read::<u32>(pool + 8), read::<u64>(pool + 0x10)) else {
        return;
    };
    // No groups yet: no scenes yet. A count that cannot be: a torn read, looked at again next time.
    let now = if count == 0 {
        Vec::new()
    } else if let Some(t) = table(count, groups) {
        t
    } else {
        return;
    };
    if !s.began {
        s.began = true;
        note(&format!(
            "watching the game's scenes: {} live at the start (game at {base:#x})",
            now.len()
        ));
    }
    for &(number, object) in &now {
        if s.live.contains_key(&number) {
            continue;
        }
        let first = read_bytes(object, 0x80);
        let Some(f) = first
            .as_deref()
            .and_then(|b| fields(b, base + SCENE_CLASS))
            .filter(|f| f.number == number)
        else {
            // Not as read (or caught half made): looked at again, and written down raw if it stays so.
            let tries = s.unread.entry(number).or_insert(0);
            *tries = tries.saturating_add(1);
            if *tries == PATIENCE {
                note(&format!(
                    "scene {number} at {object:#x} is not as read: {:02x?}",
                    first.as_deref().unwrap_or_default()
                ));
            }
            continue;
        };
        s.unread.remove(&number);
        let roles = match (read::<u32>(object + 0x4D0), read::<u64>(object + 0x4E0)) {
            (Some(count), Some(at)) => table(count & 0x0FFF_FFFF, at).map_or("?".into(), |t| {
                t.iter()
                    .map(|r| format!("{:08x}", r.0))
                    .collect::<Vec<_>>()
                    .join(",")
            }),
            _ => "?".into(),
        };
        let what = match (f.from, stand_alone(f.key)) {
            (0, Some(slot)) => format!("a stand-alone scene (slot {slot})"),
            (0, None) => "made from nothing else, yet not a stand-alone key".into(),
            (from, slot) => format!(
                "made from {from:#x}{}",
                slot.map_or(String::new(), |s| format!(
                    ", and also a stand-alone key (slot {s})"
                ))
            ),
        };
        note(&format!(
            "start: scene {number} key {:#010x}, {what}; kind {}, flags {:#x}; roles [{roles}]{}",
            f.key,
            f.kind,
            read::<u32>(object + 0x9A8).unwrap_or(0),
            if own != 0 && number == own {
                " (the scene test's own)"
            } else {
                ""
            }
        ));
        // What a scene was made from, once each: its first bytes, to be read later.
        if f.from != 0 && s.sources.insert(f.from) {
            note(&format!(
                "  source {:#x}: {:02x?}",
                f.from,
                read_bytes(f.from, 0x60).unwrap_or_default()
            ));
        }
        s.live.insert(
            number,
            Live {
                key: f.key,
                since: Instant::now(),
            },
        );
    }
    let there: HashSet<u32> = now.iter().map(|n| n.0).collect();
    s.unread.retain(|n, _| there.contains(n));
    let gone: Vec<u32> = s
        .live
        .keys()
        .copied()
        .filter(|n| !there.contains(n))
        .collect();
    for number in gone {
        if let Some(l) = s.live.remove(&number) {
            note(&format!(
                "end: scene {number} key {:#010x} after {:.1} s",
                l.key,
                l.since.elapsed().as_secs_f32()
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two groups: one with entries 0 and 5 taken, one empty; an entry whose control byte says free or deleted
    /// is not listed even when its bytes hold something.
    #[test]
    fn the_taken_entries_of_a_table_are_listed() {
        let mut groups = vec![0u8; 2 * GROUP];
        groups[..16].fill(0x80);
        groups[GROUP..GROUP + 16].fill(0x80);
        let mut put = |group: usize, i: usize, control: u8, number: u32, pointer: u64| {
            groups[group * GROUP + i] = control;
            let e = group * GROUP + 0x10 + i * 16;
            groups[e..e + 4].copy_from_slice(&number.to_le_bytes());
            groups[e + 8..e + 16].copy_from_slice(&pointer.to_le_bytes());
        };
        put(0, 0, 0x12, 0x6A, 0x1_0000_1000);
        put(0, 5, 0x7F, 0x70, 0x1_0000_2000);
        put(0, 6, 0xFE, 0x71, 0x1_0000_3000);
        put(1, 3, 0x80, 0x72, 0x1_0000_4000);
        assert_eq!(
            taken(&groups),
            vec![(0x6A, 0x1_0000_1000), (0x70, 0x1_0000_2000)]
        );
        // A cut-off last group is left out, not read past.
        assert_eq!(
            taken(&groups[..GROUP + 0x20]),
            vec![(0x6A, 0x1_0000_1000), (0x70, 0x1_0000_2000)]
        );
        assert_eq!(taken(&[]), vec![]);
    }

    #[test]
    fn a_scene_object_gives_its_key_its_number_and_what_it_was_made_from() {
        let class = 0x7FF7_063C_D830u64;
        let mut first = vec![0u8; 0x80];
        first[..8].copy_from_slice(&class.to_le_bytes());
        first[0x5C..0x60].copy_from_slice(&0xD5B6_AF85u32.to_le_bytes());
        first[0x60..0x64].copy_from_slice(&0x6Au32.to_le_bytes());
        first[0x68..0x6C].copy_from_slice(&0x1234u32.to_le_bytes());
        first[0x78..0x7C].copy_from_slice(&1u32.to_le_bytes());
        assert_eq!(
            fields(&first, class),
            Some(Fields {
                key: 0xD5B6_AF85,
                number: 0x6A,
                slot: 0x1234,
                from: 0,
                kind: 1
            })
        );
        first[0x70..0x78].copy_from_slice(&0x2_8000_0040u64.to_le_bytes());
        assert_eq!(fields(&first, class).map(|f| f.from), Some(0x2_8000_0040));
        // Another class at +0, or too few bytes: not a scene object.
        assert_eq!(fields(&first, class + 8), None);
        assert_eq!(fields(&first[..0x7A], class), None);
    }
}
