// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! A test: one of the game's own multi-person animation scenes, played on the player and the people standing next
//! to him.
//!
//! Nothing here has run in the game before this test; every step is from reading the game program and its scripts
//! (2026-12-08), and each is written to `scene-record.txt` beside the log so that a try that does nothing, or the
//! wrong thing, still says how far it got.
//!
//! What the scripts do, and what is done here in the same order:
//! 1. the scene is made from its key by a command, which gives a script object;
//! 2. each person is put into a role of it (`SetEntity`), and it is asked to load (`Load`);
//! 3. once it has loaded (`IsLoaded`) it is put where the player stands (`SetOrigin`: a picked scene has no place
//!    of its own, and would otherwise play at the middle of the map);
//! 4. the player is given the task that makes him take part (the scripts do this for the player and for nobody
//!    else), and the scene is started (`Start`);
//! 5. `Abort` ends it.
//!
//! The methods in capitals are not commands: they are functions of the game program that take their cells as a
//! command handler does. Their addresses are checked against the running game before the first call (each must
//! call the worker the reading found behind it, and the two commands of the chain must be where the reading has
//! them), and nothing is called when one does not match.
//!
//! The scenes come from a list in the trainer's folder, `scenes-picks.tsv`: numbers and hashes, no names.

use crate::locate::Game;
use crate::mem::{read, read_bytes};
use crate::scriptthread::{
    GET_ENTITY_COORDS, PLAYER_PED_ID, SET_ENTITY_COORDS, call_at, game_base, handle_of, handler,
    native, to_v3, v3,
};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The scene from its key: (key, flags, 0, 0, 1) gives the script object, or 0.
const CREATE: u64 = 0x6E60_C14F_B119_6778;
const CREATE_HANDLER: u64 = 0x04BF_3120;
/// The jump the creator's handler calls, and the five bytes it is (a jump on to the function itself).
const CREATE_ENTRY: u64 = 0x04C0_D080;
const CREATE_ENTRY_BYTES: [u8; 5] = [0xE9, 0x0B, 0x00, 0x00, 0x00];
/// The player's task for a scene. Its handler only takes a task object that lies in the script heap, so the
/// function behind it is called: (the player's 16 bytes, the task object).
const TASK_ENTER: u64 = 0xF9BD_99BB_3DCD_64FD;
const TASK_ENTER_HANDLER: u64 = 0x044C_4C90;
const TASK_ENTER_WORKER: u64 = 0x044E_98B0;
const GET_ENTITY_HEADING: u64 = 0x91D0_AAF8_3DCF_226A;
const CLEAR_PED_TASKS: u64 = 0xE950_0D32_1E10_C3ED;
const IS_PED_DEAD_OR_DYING: u64 = 0x7736_AFC7_CCE8_2124;

/// A method of the scene class: where it is in the game program, and the function it must be seen to call there.
struct Method {
    name: &'static str,
    at: u64,
    worker: u64,
}

const LOAD: Method = Method {
    name: "Load",
    at: 0x019A_B850,
    worker: 0x019A_B8D0,
};
const IS_LOADED: Method = Method {
    name: "IsLoaded",
    at: 0x04BF_D760,
    worker: 0x04BF_D720,
};
const SET_ENTITY: Method = Method {
    name: "SetEntity",
    at: 0x04BF_FC30,
    worker: 0x04BF_FB60,
};
const SET_ORIGIN: Method = Method {
    name: "SetOrigin",
    at: 0x04BF_F370,
    worker: 0x04BF_F300,
};
const GET_ID: Method = Method {
    name: "get_Id",
    at: 0x04C0_1540,
    worker: 0x04C0_14E0,
};
const START: Method = Method {
    name: "Start",
    at: 0x04BF_E460,
    worker: 0x04BF_E420,
};
const ABORT: Method = Method {
    name: "Abort",
    at: 0x04BF_E530,
    worker: 0x04BF_E4E0,
};
/// What a running scene says of itself, asked twice a second: each takes the scene alone. From the class's
/// method table (slots 0x1E, 0x1F, 0x23, 0x2D, 0x2E, 0x2F) and the function its registration stores for each.
const IS_RUNNING: Method = Method {
    name: "IsRunning",
    at: 0x04BF_E6D0,
    worker: 0x04BF_E690,
};
const IS_FINISHED: Method = Method {
    name: "IsFinished",
    at: 0x04BF_E790,
    worker: 0x04BF_E750,
};
const IS_ABORTED: Method = Method {
    name: "IsAborted",
    at: 0x04BF_EAA0,
    worker: 0x04BF_EA60,
};
const GET_PHASE: Method = Method {
    name: "GetPhase",
    at: 0x04BF_F1A0,
    worker: 0x04BF_F160,
};
const GET_TIME: Method = Method {
    name: "GetTime",
    at: 0x04BF_F270,
    worker: 0x04BF_F230,
};
const GET_DURATION: Method = Method {
    name: "GetDuration",
    at: 0x01A2_2B50,
    worker: 0x01A2_2BE0,
};
const METHODS: [&Method; 13] = [
    &LOAD,
    &IS_LOADED,
    &SET_ENTITY,
    &SET_ORIGIN,
    &GET_ID,
    &START,
    &ABORT,
    &IS_RUNNING,
    &IS_FINISHED,
    &IS_ABORTED,
    &GET_PHASE,
    &GET_TIME,
    &GET_DURATION,
];
/// The ones asked again and again, written down only the first time in a row.
const ASKED_OFTEN: [&str; 7] = [
    "IsLoaded",
    "IsRunning",
    "IsFinished",
    "IsAborted",
    "GetPhase",
    "GetTime",
    "GetDuration",
];
/// The game's script objects are garbage-collected: one that nothing in the game's script memory points at is
/// thrown away at the next collection, and the scene made with it goes with it (seen in the game: scenes were
/// gone 0 to 2.5 s after their start, neither finished nor aborted, and the next creator call handed out the
/// same object address again). The game's own code keeps such an object while it works on it by putting it in
/// a table of held objects and taking it out after: `ROOT_HOLD` (object) -> slot and `ROOT_DROP` (slot), which
/// pick the table of the thread they run on (index at +0x1458 of its thread-local block, tables of 0x30 bytes
/// from `ROOT_TABLES`) and go on to `ROOT_PUT` (table, object) -> slot and `ROOT_TAKE` (table, slot). The
/// creator's own object maker does exactly this around the object's set-up (0x4BFD570 and 0x4BFD5D4). The test
/// holds its scene object the same way from its creation to its end, calling the last two with the table it
/// read, so that it is taken out of the table it was put in whatever thread that frame runs on.
const ROOT_HOLD: u64 = 0x0517_1EC0;
const ROOT_DROP: u64 = 0x0517_1EF0;
const ROOT_PUT: u64 = 0x002A_5BB0;
const ROOT_TAKE: u64 = 0x002A_5C20;
const ROOT_TABLES: u64 = 0x0ABC_3B80;
const ROOT_PUT_BYTES: [u8; 13] = [
    0x56, 0x8B, 0x41, 0x14, 0x44, 0x8B, 0x41, 0x18, 0x44, 0x39, 0xC0, 0x74, 0x57,
];
const ROOT_TAKE_BYTES: [u8; 13] = [
    0x85, 0xD2, 0x78, 0x7B, 0x39, 0x51, 0x04, 0x7E, 0x76, 0x48, 0x8B, 0x41, 0x08,
];
/// A table with fewer free slots than this is left alone (the game stops on a full one).
const ROOT_ROOM: u32 = 16;
/// A scene that says for this long that it is over is ended; no scene is left running longer than the cap.
const OVER_FOR: Duration = Duration::from_millis(1500);
const CAP: f32 = 120.0;
/// How far into a function its call is looked for.
const REACH: usize = 0x140;

/// People this near (metres) can be the others of a scene.
const NEAR: f32 = 6.0;
/// A scene that has not loaded after this long is given up.
const LOAD_FOR: Duration = Duration::from_secs(15);
/// A scene is ended this long after its stated length.
const AFTER: f32 = 3.0;
/// The player is put back where he stood when a scene left him farther away than this (metres).
const TOO_FAR: f32 = 30.0;

/// The game's table of the scenes it has at hand, which the creator looks its key up in before anything else
/// (the function at 0x31473E0, then 0x4FFF40): a key that is not in it, or whose slot is not in use, gives no
/// scene. First try, 2026-12-09: the creator gave nothing for S0001 to S0003.
const STORE: u64 = 0x0A9E_C9E8;
/// The script heap's base, which the creator's result is checked against; the flag that the scene class's methods
/// are registered; the pool the scene objects come from (used at +0xC, room at +0x28).
const HEAP_BASE: u64 = 0x0ABC_E178;
const METHODS_SET: u64 = 0x0A9E_CAE0;
const SCENE_POOL: u64 = 0x0A9E_CAC8;
/// No slot, and no next entry.
const NONE: u32 = u32::MAX;

fn slot_in_use(store: u64, slot: u32) -> bool {
    slot != 0x3F_FFFF
        && read::<u32>(store + 0x44).is_some_and(|n| slot < n)
        && read::<u64>(store + 0x38).is_some_and(|p| p != 0)
        && read::<u64>(store + 0x60)
            .and_then(|bits| read::<u8>(bits + u64::from(slot >> 3)))
            .is_some_and(|b| b >> (slot & 7) & 1 == 1)
}

/// The slot the game has for a scene key right now, as its own lookup finds it.
pub(crate) fn known(base: u64, key: u32) -> Option<u32> {
    let store = base + STORE;
    let (entries, buckets, n) = (
        read::<u64>(store + 0x80)?,
        read::<u64>(store + 0x90)?,
        read::<u32>(store + 0x98)?,
    );
    let mut i = read::<u32>(buckets + u64::from(key.checked_rem(n)?) * 4)?;
    // The table can change under the reading (the game loads on other threads): the walk is bounded.
    for _ in 0..4096 {
        if i == NONE {
            return None;
        }
        let e = entries + u64::from(i) * 12;
        if read::<u32>(e)? == key {
            let slot = read::<u32>(e + 4).filter(|&v| v != NONE)? & 0x3F_FFFF;
            return slot_in_use(store, slot).then_some(slot);
        }
        i = read::<u32>(e + 8)?;
    }
    None
}

/// Every key of that table: (key, slot, whether the slot is in use).
fn all_known(base: u64) -> Vec<(u32, u32, bool)> {
    let store = base + STORE;
    let (Some(entries), Some(buckets), Some(n)) = (
        read::<u64>(store + 0x80),
        read::<u64>(store + 0x90),
        read::<u32>(store + 0x98),
    ) else {
        return Vec::new();
    };
    if n == 0 || n > 0x40_0000 {
        return Vec::new();
    }
    let Some(heads) = read_bytes(buckets, n as usize * 4) else {
        return Vec::new();
    };
    // Which slots are in use, read once: the whole of the table's bit field.
    let slots = read::<u32>(store + 0x44)
        .filter(|_| read::<u64>(store + 0x38).is_some_and(|p| p != 0))
        .unwrap_or(0)
        .min(0x3F_FFFF);
    let bits = read::<u64>(store + 0x60)
        .and_then(|b| read_bytes(b, slots as usize / 8 + 1))
        .unwrap_or_default();
    let used = |slot: u32| {
        slot < slots
            && bits
                .get(slot as usize >> 3)
                .is_some_and(|b| b >> (slot & 7) & 1 == 1)
    };
    // The entries are read a block at a time; a block that cannot be read whole is read entry by entry.
    const BLOCK: u64 = 0x1_0000;
    let mut blocks: std::collections::HashMap<u64, Option<Vec<u8>>> =
        std::collections::HashMap::new();
    let mut entry = |i: u32| -> Option<[u32; 3]> {
        let at = u64::from(i) * 12;
        let bytes: Vec<u8> = match blocks
            .entry(at / BLOCK)
            .or_insert_with(|| read_bytes(entries + at / BLOCK * BLOCK, BLOCK as usize))
        {
            Some(b) if at % BLOCK + 12 <= BLOCK => {
                b[(at % BLOCK) as usize..(at % BLOCK) as usize + 12].to_vec()
            }
            _ => read_bytes(entries + at, 12)?,
        };
        let u = |o: usize| u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
        Some([u(0), u(4), u(8)])
    };
    let mut all = Vec::new();
    for head in heads.chunks_exact(4) {
        let mut i = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
        for _ in 0..4096 {
            if i == NONE || all.len() >= 2_000_000 {
                break;
            }
            let Some([key, value, next]) = entry(i) else {
                break;
            };
            let slot = value & 0x3F_FFFF;
            all.push((key, slot, value != NONE && used(slot)));
            i = next;
        }
    }
    all
}

/// What the game has at hand, written down: a line for the record, and every key to `scene-store.txt` (numbers
/// only), which is what shows what kind of key the creator wants.
fn snapshot(base: u64, why: &str) {
    let store = base + STORE;
    let q = |at: u64| read::<u64>(at).map_or("?".into(), |v| format!("{v:#x}"));
    let d = |at: u64| read::<u32>(at).map_or("?".into(), |v| v.to_string());
    let pool = read::<u64>(base + SCENE_POOL).unwrap_or(0);
    let all = all_known(base);
    let in_use = all.iter().filter(|k| k.2).count();
    let list = picks();
    let have: Vec<&str> = list
        .iter()
        .filter(|p| known(base, p.key).is_some())
        .map(|p| p.id.as_str())
        .collect();
    record(&format!(
        "what the game has ({why}): {} keys in its scene table, {in_use} in use; slots {}, buckets {}; of the list's {} scenes, {} are in it{}{}; script heap {}, methods set {}, scene objects {} of {}",
        all.len(),
        d(store + 0x44),
        d(store + 0x98),
        list.len(),
        have.len(),
        if have.is_empty() { "" } else { ": " },
        have.iter().take(60).copied().collect::<Vec<_>>().join(" "),
        q(base + HEAP_BASE),
        q(base + METHODS_SET),
        d(pool + 0xC),
        d(pool + 0x28),
    ));
    let Some(path) = crate::log::beside("scene-store.txt") else {
        return;
    };
    let mut text = format!(
        "# {why}; the table's first bytes: {}\r\n# key slot in-use\r\n",
        read_bytes(store, 0xA0).map_or("?".into(), |b| b
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect::<String>())
    );
    for (key, slot, used) in &all {
        text.push_str(&format!("{key:08X} {slot} {}\r\n", u8::from(*used)));
    }
    let _ = std::fs::write(path, text);
}

/// One scene of the list.
#[derive(Clone, Debug, PartialEq)]
struct Pick {
    id: String,
    category: String,
    key: u32,
    /// The role hashes of its people, in the scene's order.
    people: Vec<u32>,
    /// The roles that are not people (a light, a prop, a vehicle, a camera).
    others: usize,
    seconds: f32,
}

/// One line of `scenes-picks.tsv`: pick, category, key hash, role count, role hashes, role kinds, dictionaries,
/// clips, seconds, and columns not used here.
fn pick_in(line: &str) -> Option<Pick> {
    let c: Vec<&str> = line.split('\t').collect();
    let (hashes, kinds): (Vec<&str>, Vec<&str>) = (
        c.get(4)?.split(',').collect(),
        c.get(5)?.split(',').collect(),
    );
    if hashes.len() != kinds.len() {
        return None;
    }
    let people: Vec<u32> = hashes
        .iter()
        .zip(&kinds)
        .filter(|(_, k)| **k == "person")
        .map(|(h, _)| u32::from_str_radix(h, 16))
        .collect::<Result<_, _>>()
        .ok()?;
    Some(Pick {
        id: (*c.first()?).to_string(),
        category: (*c.get(1)?).to_string(),
        key: u32::from_str_radix(c.get(2)?, 16).ok()?,
        others: kinds.len() - people.len(),
        people,
        seconds: c
            .get(8)?
            .parse()
            .ok()
            .filter(|s: &f32| s.is_finite() && *s > 0.0)?,
    })
}

/// The list, read once; while there is none, the file is looked for again every two seconds at most (the menu
/// asks for it at every draw).
fn picks() -> Arc<Vec<Pick>> {
    static LIST: Mutex<Option<(Arc<Vec<Pick>>, Instant)>> = Mutex::new(None);
    let mut list = LIST.lock().unwrap();
    let now = Instant::now();
    if list
        .as_ref()
        .is_none_or(|(l, read)| l.is_empty() && now.duration_since(*read) > Duration::from_secs(2))
    {
        let text = crate::log::beside("scenes-picks.tsv")
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        *list = Some((
            Arc::new(text.lines().skip(1).filter_map(pick_in).collect()),
            now,
        ));
    }
    list.as_ref().map(|l| l.0.clone()).unwrap_or_default()
}

/// The values of a try that are not on the menu, from `scene-test.txt` beside the log: words of the form
/// `name=value`, read at every try, so they can be changed while the game runs.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Opts {
    /// The creator's second cell. The scripts pass 0, 4, 32, 512 or 0x220.
    flags: u64,
    /// The scene's place is this far above the player's own position (metres); a ped's position is its middle.
    dz: f32,
    /// The rotation order `SetOrigin` is given (0 to 5). Only the turn about the upright axis is set, so the
    /// order makes no difference.
    order: u64,
    /// The qword of the player's task object at +0x20. The scripts store 9, 0x488, 0x408, 8, 1 or 0xC00008.
    task: u64,
    /// The dword at +0x28: 10000 or 20000 in the scripts.
    wait: u32,
    /// The hash at +0x18, when not the player's role (0): the scripts store a character's name hash there, which
    /// in their scenes is the player's role too.
    who: u32,
}

const OPTS: Opts = Opts {
    flags: 4,
    dz: -1.0,
    order: 2,
    task: 9,
    wait: 20000,
    who: 0,
};

fn opts_in(text: &str) -> Opts {
    let mut o = OPTS;
    let int = |v: &str| {
        v.strip_prefix("0x").map_or_else(
            || v.parse::<u64>().ok(),
            |h| u64::from_str_radix(h, 16).ok(),
        )
    };
    for (name, value) in text.split_whitespace().filter_map(|w| w.split_once('=')) {
        match name {
            "flags" => o.flags = int(value).unwrap_or(o.flags),
            "dz" => {
                o.dz = value
                    .parse()
                    .ok()
                    .filter(|v: &f32| v.is_finite() && v.abs() <= 5.0)
                    .unwrap_or(o.dz)
            }
            "order" => o.order = int(value).filter(|v| *v < 6).unwrap_or(o.order),
            "task" => o.task = int(value).unwrap_or(o.task),
            "wait" => {
                o.wait = int(value)
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or(o.wait)
            }
            "who" => {
                o.who = int(value)
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or(o.who)
            }
            _ => {}
        }
    }
    o
}

static CHOICE: AtomicUsize = AtomicUsize::new(0);
/// How the player joins: 0 with no task (he is only put into his role), 1 the task before `Start`, 2 after it.
static JOIN: AtomicUsize = AtomicUsize::new(0);
pub const JOINS: [&str; 3] = ["role only, no task", "task, then start", "start, then task"];
/// Which of the scene's people the player is: 0 the first, 1 the second.
static ROLE: AtomicUsize = AtomicUsize::new(0);
pub const ROLES: [&str; 2] = ["first", "second"];

pub fn choice() -> usize {
    CHOICE.load(Ordering::Relaxed)
}

pub fn count() -> usize {
    picks().len().max(1)
}

pub fn join() -> usize {
    JOIN.load(Ordering::Relaxed)
}

pub fn role() -> usize {
    ROLE.load(Ordering::Relaxed)
}

fn describe(p: &Pick, at: usize, of: usize) -> String {
    let extra = if p.others == 0 {
        String::new()
    } else {
        format!(" + {} other", p.others)
    };
    format!(
        "{} {}, {} people{extra}, {:.0} s ({}/{of})",
        p.id,
        p.category,
        p.people.len(),
        p.seconds,
        at + 1
    )
}

pub fn label() -> String {
    let all = picks();
    match all.get(choice() % all.len().max(1)) {
        Some(p) => format!(
            "Scene test: {}{}",
            describe(p, choice() % all.len(), all.len()),
            if known(game_base(), p.key).is_some() {
                ", the game has it now"
            } else {
                ", NOT in the game right now"
            }
        ),
        None => "Scene test: no list (scenes-picks.tsv is not in the trainer folder)".into(),
    }
}

fn stepped(v: &AtomicUsize, n: usize, forward: bool) -> usize {
    let n = n.max(1);
    let next = (v.load(Ordering::Relaxed) % n + if forward { 1 } else { n - 1 }) % n;
    v.store(next, Ordering::Relaxed);
    next
}

/// Left / Right: the next scene of the list that the game has right now; the next of the list when it has none.
pub fn step(forward: bool) -> String {
    let (all, base) = (picks(), game_base());
    let first = stepped(&CHOICE, count(), forward);
    if !all.is_empty() && all.iter().any(|p| known(base, p.key).is_some()) {
        let mut at = first;
        for _ in 0..all.len() {
            if all.get(at).is_none_or(|p| known(base, p.key).is_some()) {
                break;
            }
            at = stepped(&CHOICE, all.len(), forward);
        }
    }
    label()
}

pub fn join_label() -> String {
    format!("Scene test, you join by: {}", JOINS[join() % JOINS.len()])
}

pub fn step_join(forward: bool) -> String {
    stepped(&JOIN, JOINS.len(), forward);
    join_label()
}

pub fn role_label() -> String {
    format!("Scene test, your role: {}", ROLES[role() % ROLES.len()])
}

pub fn step_role(forward: bool) -> String {
    stepped(&ROLE, ROLES.len(), forward);
    role_label()
}

pub fn stop_label() -> String {
    format!(
        "Scene test, stop: {}",
        if RUNNING.load(Ordering::Relaxed) {
            "one is running"
        } else {
            "none running"
        }
    )
}

enum Ask {
    Play {
        pick: Pick,
        near: Vec<u64>,
        opts: Opts,
        join: usize,
        role: usize,
    },
    Stop,
}

static ASK: Mutex<Option<Ask>> = Mutex::new(None);

enum Stage {
    Loading,
    Playing,
}

struct Run {
    pick: Pick,
    scene: u64,
    me: [u64; 2],
    /// The player's role.
    mine: u32,
    others: Vec<[u64; 2]>,
    from: [f32; 3],
    heading: f32,
    opts: Opts,
    join: usize,
    stage: Stage,
    since: Instant,
    told: u64,
    /// The scene's own handle, which the script object carries at +0x10: when it is no longer there, the game
    /// has dropped the object, and nothing more is asked of it.
    handle: u64,
    /// Since when the scene has said it is over, which counts only once it has said that it runs: a scene that
    /// never says so is left to its time.
    over: Option<Instant>,
    ran: bool,
    /// Where the scene object is held against the game's garbage collection, if it is.
    root: Option<Root>,
    /// The scene object's first bytes as last seen: a change says the game has reused its memory.
    bytes: Option<Vec<u8>>,
    /// What the try was asked with, for starting it again.
    near: Vec<u64>,
    role: usize,
    /// Where everyone stood when the try began: the player, then the others.
    stood: Vec<[f32; 3]>,
    /// How far the scene's place is raised above the ground the player stood on, and how often it has been
    /// raised in this try.
    lift: f32,
    lifted: u8,
    /// How far below their own place the lowest of the people is held, and since when (within `STILL` of it).
    deep: Option<(f32, Instant)>,
    /// The lift to start again with, once the scene has been seen to put people under the floor.
    again: Option<f32>,
}

/// A scene that holds someone more than this far below where they stood (metres) has its floor lower than its
/// place: lying down on the ground lowers a person's middle by less than a metre.
const DEEP: f32 = 1.2;
/// Further down than this is a fall, not the scene's floor.
const DEEPEST: f32 = 6.0;
/// Held means still: within this of one depth (metres) for this long. A fall leaves it within a frame or two, and
/// so does being moved down to the scene's floor.
const STILL: f32 = 0.05;
const HELD: Duration = Duration::from_millis(250);
/// A try is started again with a raised place this often at most.
const MOST_LIFTS: u8 = 2;

/// How much higher a scene's place must be, when its people have been `deep` below where they stood for `held`:
/// by that depth, if they are held there.
fn lift_for(deep: f32, held: Duration) -> Option<f32> {
    (deep > DEEP && deep <= DEEPEST && held >= HELD).then_some(deep)
}

/// For how long the depth has been what it is now, given the depth it was last seen at rest and since when; a
/// depth that has moved on starts its own time.
fn held_for(seen: &mut Option<(f32, Instant)>, deep: f32, now: Instant) -> Duration {
    match *seen {
        Some((at, since)) if (at - deep).abs() < STILL => now.saturating_duration_since(since),
        _ => {
            *seen = Some((deep, now));
            Duration::ZERO
        }
    }
}

/// The lifts found so far this session, by scene key: the next try of the same scene starts with its own.
static LIFTS: Mutex<Vec<(u32, f32)>> = Mutex::new(Vec::new());

fn lift_of(key: u32) -> f32 {
    LIFTS
        .lock()
        .unwrap()
        .iter()
        .find(|l| l.0 == key)
        .map_or(0.0, |l| l.1)
}

fn keep_lift(key: u32, lift: f32) {
    let mut all = LIFTS.lock().unwrap();
    all.retain(|l| l.0 != key);
    all.push((key, lift));
}

/// Puts a person back where they stood (their middle, as `place` reads it).
fn put_back(ped: [u64; 2], at: [f32; 3]) {
    let p = v3(at);
    native(
        SET_ENTITY_COORDS,
        &[
            ped[0],
            ped[1],
            p[0],
            p[1],
            0,
            1,
            1,
            0,
            u64::from((-1.0f32).to_bits()),
        ],
    );
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);
/// Whether there is one, for the menu, which must not wait for the script thread while it draws.
static RUNNING: AtomicBool = AtomicBool::new(false);

/// The number of the test's own scene while it has one, 0 otherwise: for the watcher of the game's scenes.
static OWN: AtomicU32 = AtomicU32::new(0);

pub(crate) fn own_number() -> u32 {
    OWN.load(Ordering::Relaxed)
}

fn record(line: &str) {
    let Some(path) = crate::log::beside("scene-record.txt") else {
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
        let _ = writeln!(f, "[{secs:.3}] {line}");
    }
}

fn say(line: String) {
    record(&line);
    crate::menu::tell(line);
}

/// Enter on the row: asks for the chosen scene with the people standing next to the player.
pub fn play(g: &Game) -> String {
    let all = picks();
    let Some(pick) = all.get(choice() % all.len().max(1)).cloned() else {
        return label();
    };
    if RUNNING.load(Ordering::Relaxed) {
        return "Scene test: one is running; stop it first".into();
    }
    let me = match crate::game::player_ped(g) {
        Ok(me) => me,
        Err(e) => return format!("Scene test: no player ({e})"),
    };
    let Some(p) = crate::game::world_position(me) else {
        return "Scene test: where the player stands could not be read".into();
    };
    let mut near: Vec<(f32, u64)> = crate::people::peds_near(g, me, p, NEAR)
        .into_iter()
        .filter_map(|e| {
            crate::game::world_position(e).map(|q| ((q[0] - p[0]).hypot(q[1] - p[1]), e))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let need = pick.people.len().saturating_sub(1);
    if near.len() < need {
        return format!(
            "Scene test: {} needs {need} other {} within {NEAR:.0} m of you; {} there",
            pick.id,
            if need == 1 { "person" } else { "people" },
            near.len()
        );
    }
    // Not a change to the save, but a first run of untried calls: the saves are copied first, once a session.
    #[cfg(feature = "skills")]
    if let Err(e) = crate::progress::backup() {
        record(&format!("the saves were not copied before this try: {e}"));
    }
    let opts = crate::log::beside("scene-test.txt")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map_or(OPTS, |t| opts_in(&t));
    let said = format!("Scene test: {} asked for", pick.id);
    *ASK.lock().unwrap() = Some(Ask::Play {
        pick,
        near: near.into_iter().map(|n| n.1).collect(),
        opts,
        join: join(),
        role: role(),
    });
    said
}

pub fn stop() -> String {
    if !RUNNING.load(Ordering::Relaxed) {
        return "Scene test: none running".into();
    }
    *ASK.lock().unwrap() = Some(Ask::Stop);
    "Scene test: stop asked for".into()
}

/// Whether the code at `from` (`bytes`, read there) calls or jumps to `to` with a 32-bit relative operand.
fn goes_to(bytes: &[u8], from: u64, to: u64) -> bool {
    bytes.windows(5).enumerate().any(|(i, w)| {
        (w[0] == 0xE8 || w[0] == 0xE9)
            && (from + i as u64 + 5)
                .wrapping_add(i32::from_le_bytes([w[1], w[2], w[3], w[4]]) as i64 as u64)
                == to
    })
}

/// `mov rax, gs:[0x58]`: the thread's array of thread-local blocks, as the game program file has it.
const TLS_LOAD: [u8; 9] = [0x65, 0x48, 0x8B, 0x04, 0x25, 0x58, 0, 0, 0];

/// What stands where the game program file has `mov rax, gs:[0x58]`. LarpCity's loader maps the game program
/// as a library, whose thread-local block is not the array's first, so it rewrites each such load as a call to
/// a small function of its own that gives the address of the right element instead (`call rel32; nop4`).
#[derive(Debug, PartialEq)]
enum TlsLoad {
    /// As in the file: the block is the array's first element.
    Plain,
    /// The loader's call, with its relative operand.
    Call(i32),
}

fn tls_load(first: &[u8]) -> Option<TlsLoad> {
    match *first.get(..9)? {
        [a, b, c, d, e, f, g, h, i] if [a, b, c, d, e, f, g, h, i] == TLS_LOAD => {
            Some(TlsLoad::Plain)
        }
        [0xE8, a, b, c, d, 0x0F, 0x1F, 0x40, 0x00] => {
            Some(TlsLoad::Call(i32::from_le_bytes([a, b, c, d])))
        }
        _ => None,
    }
}

/// The loader's small function for `rax`: `mov rax, gs:[0x58]; lea rax, [rax + n]; ret`. Its n: how far into
/// the thread's array the game's block pointer is.
fn thunk_offset(bytes: &[u8]) -> Option<u32> {
    (bytes.len() >= 17
        && bytes[..9] == TLS_LOAD
        && bytes[9..12] == [0x48, 0x8D, 0x80]
        && bytes[16] == 0xC3)
        .then(|| u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]))
}

/// How far into a thread's array of thread-local blocks the game's own block pointer is, as the function at
/// image offset `at` finds it in the running game.
fn tls_offset(base: u64, at: u64) -> Option<u64> {
    match tls_load(&read_bytes(base + at, 9)?)? {
        TlsLoad::Plain => Some(0),
        TlsLoad::Call(rel) => thunk_offset(&read_bytes(
            (base + at + 5).wrapping_add(rel as i64 as u64),
            17,
        )?)
        .map(u64::from),
    }
}

/// Whether the code at image offset `at` (`bytes`, read there) is one of the two functions that pick a thread's
/// table of held objects: the thread-local block, `skip` bytes that move the argument, the tables' address,
/// the index at +0x1458, and a jump on to `to`.
fn picks_root_table(bytes: &[u8], at: u64, skip: usize, to: u64) -> bool {
    let lea = 9 + skip;
    bytes.len() >= lea + 17
        && tls_load(&bytes[..9]).is_some()
        && bytes[lea..lea + 3] == [0x48, 0x8D, 0x0D]
        && (at + lea as u64 + 7).wrapping_add(i32::from_le_bytes([
            bytes[lea + 3],
            bytes[lea + 4],
            bytes[lea + 5],
            bytes[lea + 6],
        ]) as i64 as u64)
            == ROOT_TABLES
        && bytes[lea + 7..lea + 17] == [0x48, 0x8B, 0x00, 0x48, 0x63, 0x80, 0x58, 0x14, 0, 0]
        && goes_to(bytes, at, to)
}

/// Whether the four functions that hold a script object are in the running game as read: once a session. When
/// they are not, the bytes that are there go into the record, and scenes are played without being held.
fn holding_checked(base: u64) -> bool {
    static DONE: Mutex<Option<bool>> = Mutex::new(None);
    let mut done = DONE.lock().unwrap();
    if let Some(ok) = *done {
        return ok;
    }
    let picks = |at: u64, skip: usize, to: u64| {
        read_bytes(base + at, 0x30).is_some_and(|b| picks_root_table(&b, at, skip, to))
    };
    let mut wrong = Vec::new();
    if !picks(ROOT_HOLD, 3, ROOT_PUT) || !picks(ROOT_DROP, 2, ROOT_TAKE) {
        wrong.push("the two that pick the table are not as read");
    }
    if tls_offset(base, ROOT_HOLD).is_none()
        || tls_offset(base, ROOT_HOLD) != tls_offset(base, ROOT_DROP)
    {
        wrong.push("where the game's thread-local block is could not be read from them");
    }
    if read_bytes(base + ROOT_PUT, 13).as_deref() != Some(&ROOT_PUT_BYTES[..])
        || read_bytes(base + ROOT_TAKE, 13).as_deref() != Some(&ROOT_TAKE_BYTES[..])
    {
        wrong.push("the two that put an object in and take it out are not as read");
    }
    if wrong.is_empty() {
        record(&format!(
            "check: the four functions that hold a script object are where the reading has them; the game's thread-local block is {:#x} into a thread's array",
            tls_offset(base, ROOT_HOLD).unwrap_or(0)
        ));
    } else {
        let bytes = |at: u64, n: usize| {
            read_bytes(at, n).map_or("unreadable".into(), |b| format!("{b:02x?}"))
        };
        record(&format!(
            "check: the scene object will NOT be held: {}",
            wrong.join("; ")
        ));
        for at in [ROOT_HOLD, ROOT_DROP, ROOT_PUT, ROOT_TAKE] {
            record(&format!("  at {at:#x}: {}", bytes(base + at, 0x30)));
        }
        if let Some(TlsLoad::Call(rel)) = read_bytes(base + ROOT_HOLD, 9).and_then(|b| tls_load(&b))
        {
            record(&format!(
                "  the call there goes to: {}",
                bytes((base + ROOT_HOLD + 5).wrapping_add(rel as i64 as u64), 0x20)
            ));
        }
    }
    *done = Some(wrong.is_empty());
    wrong.is_empty()
}

/// The table of held objects the game's code would pick on this thread, read the way that code reads it.
fn root_table(base: u64) -> Option<(i32, u64)> {
    let tls: u64;
    // Safety: reads the thread's own thread-local storage pointer, as the game's two functions do first.
    unsafe {
        core::arch::asm!("mov {}, gs:[0x58]", out(reg) tls, options(nostack, readonly, preserves_flags))
    };
    let index = read::<i32>(read::<u64>(tls + tls_offset(base, ROOT_HOLD)?)? + 0x1458)?;
    (0..128)
        .contains(&index)
        .then(|| (index, base + ROOT_TABLES + index as u64 * 0x30))
}

/// A held scene object: the table and the slot it sits in.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Root {
    table: u64,
    slot: u32,
}

/// Puts the scene object among the objects the game holds on to. None, with the reason in the record, when the
/// table does not look as read: the try then goes on without, as before.
fn hold(base: u64, scene: u64) -> Option<Root> {
    if !holding_checked(base) {
        return None;
    }
    let Some((index, table)) = root_table(base) else {
        record(
            "the scene object is not held: this thread's table of held objects could not be read",
        );
        return None;
    };
    let (Some(size), Some(head), Some(tail), Some(slots)) = (
        read::<u32>(table + 0x10),
        read::<u32>(table + 0x14),
        read::<u32>(table + 0x18),
        read::<u64>(table + 8),
    ) else {
        record(&format!(
            "the scene object is not held: table {index} could not be read"
        ));
        return None;
    };
    let free = tail.wrapping_sub(head);
    if slots == 0 || !size.is_power_of_two() || free < ROOT_ROOM || free > size {
        record(&format!(
            "the scene object is not held: table {index} has {free} free of {size}, slots at {slots:#x}"
        ));
        return None;
    }
    // Safety: `holding_checked` has seen this function's first bytes and the game's own way to it in the game;
    // it takes the table and the object and gives the slot, and the table has room.
    let put: unsafe extern "system" fn(u64, u64) -> u32 =
        unsafe { std::mem::transmute(base + ROOT_PUT) };
    let slot = unsafe { put(table, scene) };
    let holds = (slot as i32) >= 0 && read::<u64>(slots + u64::from(slot) * 8) == Some(scene);
    record(&format!(
        "the scene object is held in slot {slot} of table {index} ({free} of {size} were free): {}",
        if holds {
            "the slot holds it"
        } else {
            "the slot does NOT hold it"
        }
    ));
    let root = Root { table, slot };
    if !holds {
        if (slot as i32) >= 0 {
            release(base, root);
        }
        return None;
    }
    Some(root)
}

/// Takes the scene object out of the table again: from then on the game may throw it away.
fn release(base: u64, root: Root) {
    // Safety: as in `hold`; the slot is the one that call gave, in the same table.
    let take: unsafe extern "system" fn(u64, u32) =
        unsafe { std::mem::transmute(base + ROOT_TAKE) };
    unsafe { take(root.table, root.slot) };
    record(&format!(
        "the scene object is no longer held (slot {})",
        root.slot
    ));
}

/// The functions this test calls are where the reading of the game program has them: once a session, before
/// the first call. What does not match, if anything.
fn checked(base: u64) -> Result<(), String> {
    static DONE: Mutex<Option<Result<(), String>>> = Mutex::new(None);
    let mut done = DONE.lock().unwrap();
    if let Some(r) = done.as_ref() {
        return r.clone();
    }
    let mut wrong = Vec::new();
    let calls = |from: u64, to: u64| {
        read_bytes(base + from, REACH).is_some_and(|b| goes_to(&b, base + from, base + to))
    };
    for (name, id, at) in [
        ("the scene creator", CREATE, CREATE_HANDLER),
        ("the scene task", TASK_ENTER, TASK_ENTER_HANDLER),
    ] {
        match handler(id) {
            Some(h) if h == base + at => {}
            Some(h) => wrong.push(format!(
                "{name} is at {:#x}, not {at:#x}",
                h.wrapping_sub(base)
            )),
            None => wrong.push(format!("{name} is not among the game's commands")),
        }
    }
    if !calls(CREATE_HANDLER, CREATE_ENTRY)
        || read_bytes(base + CREATE_ENTRY, 5).as_deref() != Some(&CREATE_ENTRY_BYTES[..])
    {
        wrong.push("the scene creator does not go on as read".into());
    }
    if !calls(TASK_ENTER_HANDLER, TASK_ENTER_WORKER) {
        wrong.push("the scene task does not call the function read behind it".into());
    }
    for m in METHODS {
        if !calls(m.at, m.worker) {
            wrong.push(format!(
                "{} at {:#x} does not call {:#x}",
                m.name, m.at, m.worker
            ));
        }
    }

    let r = if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("; "))
    };
    record(&match &r {
        Ok(()) => format!(
            "check: the two commands and the {} scene functions are where the reading has them (game at {base:#x})",
            METHODS.len()
        ),
        Err(e) => format!("check failed, nothing is called: {e}"),
    });
    *done = Some(r.clone());
    r
}

/// Each call is written down before it is made (the one asked every frame only the first time), so that a call
/// the game does not survive is the last line of the record.
fn method(base: u64, m: &Method, cells: &[u64]) -> [u64; 4] {
    static POLLED: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut polled = POLLED.lock().unwrap();
    if !ASKED_OFTEN.contains(&m.name) {
        polled.clear();
        record(&format!("calling {} {cells:x?}", m.name));
    } else if !polled.contains(&m.name) {
        polled.push(m.name);
        record(&format!(
            "calling {} {cells:x?}, and again from here on",
            m.name
        ));
    }
    drop(polled);
    // Safety: `checked` has seen this function call its worker in the running game; the cells are the ones the
    // game's scripts pass; this is the game's script thread.
    unsafe { call_at(base + m.at, cells) }
}

fn place(ped: [u64; 2]) -> Option<[f32; 3]> {
    native(GET_ENTITY_COORDS, &[ped[0], ped[1], 0])
        .map(|r| to_v3(&r))
        .filter(|p| p.iter().all(|v| v.is_finite()))
}

/// Who takes which role: the player the first or the second of the scene's people, the others the rest in order.
fn cast(people: &[u32], me: [u64; 2], others: &[[u64; 2]], second: bool) -> Vec<(u32, [u64; 2])> {
    let mine = usize::from(second && people.len() > 1);
    let mut rest = others.iter();
    people
        .iter()
        .enumerate()
        .filter_map(|(i, &role)| {
            if i == mine {
                Some((role, me))
            } else {
                rest.next().map(|&o| (role, o))
            }
        })
        .collect()
}

/// `again`: a try started again, with how often its place has been raised and where everyone stood at first.
fn begin(
    base: u64,
    pick: Pick,
    near: Vec<u64>,
    opts: Opts,
    join: usize,
    role: usize,
    again: Option<(u8, Vec<[f32; 3]>, f32)>,
) -> Option<Run> {
    let lift = lift_of(pick.key);
    record(&format!(
        "try: {} key {:#010x}, people {:x?}, other roles {}, {:.1} s; {opts:?}; join: {}; role: {}; place raised by {lift:.2} m{}",
        pick.id,
        pick.key,
        pick.people,
        pick.others,
        pick.seconds,
        JOINS[join % JOINS.len()],
        ROLES[role % ROLES.len()],
        if again.is_some() {
            " (started again)"
        } else {
            ""
        }
    ));
    if let Err(e) = checked(base) {
        say(format!(
            "Scene test: not tried, the game is not as read ({e})"
        ));
        return None;
    }
    let me = native(PLAYER_PED_ID, &[])
        .map(|p| [p[0], p[1]])
        .filter(|p| p[0] != 0 || p[1] != 0)?;
    let (Some(from), Some(heading)) = (
        place(me),
        native(GET_ENTITY_HEADING, &me)
            .map(|r| f32::from_bits(r[0] as u32))
            .filter(|h| h.is_finite()),
    ) else {
        say("Scene test: not tried, where the player stands and faces could not be read".into());
        return None;
    };
    let others: Vec<[u64; 2]> = near
        .iter()
        .copied()
        .filter(|&e| read::<u64>(e).is_some())
        .map(|e| handle_of(base, e))
        .filter(|h| {
            h[0] != 0
                && native(IS_PED_DEAD_OR_DYING, &[h[0], h[1], 1]).is_some_and(|r| r[0] & 0xff == 0)
        })
        .take(pick.people.len().saturating_sub(1))
        .collect();
    if others.len() + 1 < pick.people.len() {
        say(format!(
            "Scene test: not tried, {} living people next to you, {} needed",
            others.len(),
            pick.people.len() - 1
        ));
        return None;
    }
    snapshot(base, "at this try");
    record(&format!(
        "the game {} this scene's key; calling the creator",
        if known(base, pick.key).is_some() {
            "has"
        } else {
            "does not have"
        }
    ));
    let scene = native(CREATE, &[u64::from(pick.key), opts.flags, 0, 0, 1]).map_or(0, |r| r[0]);
    record(&format!("the creator gave {scene:#x}"));
    if scene == 0 {
        say(if known(base, pick.key).is_some() {
            format!(
                "Scene test: the game has {} but made no scene from it",
                pick.id
            )
        } else {
            format!(
                "Scene test: {} is not in the game right now, so it cannot be played yet",
                pick.id
            )
        });
        return None;
    }
    // Before anything else: from here to the end of the try the game must not throw the object away.
    let root = hold(base, scene);
    let roles = cast(&pick.people, me, &others, role == 1);
    let mine = roles.iter().find(|r| r.1 == me).map_or(0, |r| r.0);
    for (role, who) in &roles {
        let r = method(
            base,
            &SET_ENTITY,
            &[scene, u64::from(*role), who[0], who[1], 0],
        );
        record(&format!(
            "SetEntity role {role:#010x} <- {}: {}",
            if *who == me { "the player" } else { "a person" },
            r[0]
        ));
    }
    method(base, &LOAD, &[scene]);
    let handle = read::<u64>(scene + 0x10).unwrap_or(0);
    record(&format!(
        "the scene's handle {handle:#x}; made on script thread {}",
        thread()
    ));
    // Where everyone stands now; a try started again keeps the places of its first start (the scene has moved
    // people since), as long as it is still about the same people.
    let now: Vec<[f32; 3]> = std::iter::once(from)
        .chain(others.iter().map(|&o| place(o).unwrap_or(from)))
        .collect();
    let (lifted, stood, heading) = match again {
        Some((lifted, stood, heading)) if stood.len() == now.len() => (lifted, stood, heading),
        _ => (0, now, heading),
    };
    let from = stood[0];
    Some(Run {
        pick,
        scene,
        me,
        mine,
        others,
        from,
        heading,
        opts,
        join,
        stage: Stage::Loading,
        since: Instant::now(),
        told: 0,
        handle,
        over: None,
        ran: false,
        root,
        bytes: read_bytes(scene, 0x18),
        near,
        role,
        stood,
        lift,
        lifted,
        deep: None,
        again: None,
    })
}

/// The script thread this frame runs on: the game ties a scene to the script that made it.
fn thread() -> String {
    native(crate::scriptthread::GET_ID_OF_THIS_THREAD, &[])
        .map_or("?".into(), |r| (r[0] as u32).to_string())
}

/// Whether the script object still carries the scene it was made with.
fn still_there(r: &Run) -> bool {
    r.handle != 0 && read::<u64>(r.scene + 0x10) == Some(r.handle)
}

/// The player's task for the scene, as the scripts build it: the scene's id, the role, and the values they store.
fn task(base: u64, r: &Run, id: [u64; 2]) -> u64 {
    // Kept for good: the game may hold on to the object for as long as the task lives, and a test makes few.
    let obj: &'static mut [u8; 0x80] = Box::leak(Box::new([0u8; 0x80]));
    let mut put = |at: usize, bytes: &[u8]| obj[at..at + bytes.len()].copy_from_slice(bytes);
    put(0x08, &id[0].to_le_bytes());
    put(0x10, &id[1].to_le_bytes());
    put(
        0x18,
        &(if r.opts.who != 0 { r.opts.who } else { r.mine }).to_le_bytes(),
    );
    put(0x1C, &(-1.0f32).to_le_bytes());
    put(0x20, &r.opts.task.to_le_bytes());
    put(0x28, &r.opts.wait.to_le_bytes());
    for at in [0x2C, 0x30, 0x34] {
        put(at, &(-1.0f32).to_le_bytes());
    }
    // Safety: `checked` has seen the task command's handler call this function; it takes the player's 16 bytes
    // and the task object, and reads the object no further than 0x40.
    record(&format!(
        "calling the player's task: role {:#010x}, flags {:#x}, wait {}",
        if r.opts.who != 0 { r.opts.who } else { r.mine },
        r.opts.task,
        r.opts.wait
    ));
    let f: unsafe extern "system" fn(*const [u64; 2], *const u8) -> u64 =
        unsafe { std::mem::transmute(base + TASK_ENTER_WORKER) };
    unsafe { f(&r.me, obj.as_ptr()) }
}

/// One frame of a running try. Why it is over, when it is.
fn advance(base: u64, r: &mut Run) -> Option<String> {
    let since = r.since.elapsed();
    match r.stage {
        Stage::Loading => {
            if !still_there(r) {
                return Some("the game dropped the scene before it had loaded".into());
            }
            if method(base, &IS_LOADED, &[r.scene, 0])[0] & 0xff == 0 {
                return (since > LOAD_FOR)
                    .then(|| format!("it did not load in {} s", LOAD_FOR.as_secs()));
            }
            record(&format!("loaded after {:.2} s", since.as_secs_f32()));
            let height = r.from[2] + r.opts.dz + r.lift;
            let (at, turn) = (
                v3([r.from[0], r.from[1], height]),
                v3([0.0, 0.0, r.heading.to_radians()]),
            );
            method(
                base,
                &SET_ORIGIN,
                &[r.scene, at[0], at[1], turn[0], turn[1], r.opts.order],
            );
            record(&format!(
                "SetOrigin at {:.2} {:.2} {height:.2} ({:.2} m above the ground the player stood on), facing {:.0} deg",
                r.from[0], r.from[1], r.lift, r.heading
            ));
            let id = method(base, &GET_ID, &[r.scene]);
            record(&format!("get_Id: {:#x} {:#x}", id[0], id[1]));
            if r.join == 1 {
                record(&format!(
                    "the player's task, before Start: {:#x}",
                    task(base, r, [id[0], id[1]])
                ));
            }
            method(base, &START, &[r.scene]);
            if r.join == 2 {
                record(&format!(
                    "the player's task, after Start: {:#x}",
                    task(base, r, [id[0], id[1]])
                ));
            }
            r.stage = Stage::Playing;
            r.since = Instant::now();
            say(format!(
                "Scene test: {} started{}",
                r.pick.id,
                if r.root.is_some() { "" } else { " (NOT held)" }
            ));
            None
        }
        Stage::Playing => {
            if !still_there(r) {
                return Some(format!(
                    "the game dropped the scene after {:.1} s",
                    since.as_secs_f32()
                ));
            }
            let bytes = read_bytes(r.scene, 0x18);
            if bytes != r.bytes {
                record(&format!(
                    "{:4.1} s: the scene object's first bytes changed: {:02x?} -> {:02x?}",
                    since.as_secs_f32(),
                    r.bytes.as_deref().unwrap_or_default(),
                    bytes.as_deref().unwrap_or_default()
                ));
                r.bytes = bytes;
            }
            // What the scene says of itself, every frame (it decides when the try is over), and twice a second
            // into the record with where everyone is: that is what shows how far a scene really played.
            let yes = |m: &Method| method(base, m, &[r.scene, 0])[0] & 0xff != 0;
            let (running, finished, aborted) =
                (yes(&IS_RUNNING), yes(&IS_FINISHED), yes(&IS_ABORTED));
            let float = |m: &Method| f32::from_bits(method(base, m, &[r.scene])[0] as u32);
            let (time, length) = (float(&GET_TIME), float(&GET_DURATION));
            let tick = (since.as_secs_f32() * 2.0) as u64;
            if tick >= r.told {
                r.told = tick + 1;
                let at = |p: [u64; 2]| {
                    place(p).map_or("?".into(), |q| {
                        format!(
                            "{:.2} {:.2} {:.2}",
                            q[0] - r.from[0],
                            q[1] - r.from[1],
                            q[2] - r.from[2]
                        )
                    })
                };
                record(&format!(
                    "{:4.1} s: scene time {time:.2} of {length:.2} (phase {:.2}), running {running} finished {finished} aborted {aborted}, thread {}; the player at {} of where he stood; the others at {}",
                    since.as_secs_f32(),
                    float(&GET_PHASE),
                    thread(),
                    at(r.me),
                    r.others
                        .iter()
                        .map(|&o| at(o))
                        .collect::<Vec<_>>()
                        .join(" | ")
                ));
            }
            // A scene whose floor is lower than its place holds its people under the ground: seen once, the try
            // starts again with the place raised by as much, and the scene keeps that for the session.
            if r.lifted < MOST_LIFTS {
                let deep = std::iter::once(r.me)
                    .chain(r.others.iter().copied())
                    .zip(&r.stood)
                    .filter_map(|(p, s)| place(p).map(|q| s[2] - q[2]))
                    .fold(0.0f32, f32::max);
                if let Some(more) = lift_for(deep, held_for(&mut r.deep, deep, Instant::now())) {
                    let lift = r.lift + more;
                    keep_lift(r.pick.key, lift);
                    r.again = Some(lift);
                    return Some(format!(
                        "after {:.1} s it held someone {more:.2} m below where they stood: starting again with its place {lift:.2} m higher",
                        since.as_secs_f32()
                    ));
                }
            }
            r.ran |= running;
            if r.ran && (finished || aborted || !running) {
                let over = *r.over.get_or_insert_with(Instant::now);
                if over.elapsed() > OVER_FOR {
                    return Some(format!(
                        "the game says it is {} after {:.1} s, at scene time {time:.2} of {length:.2}",
                        if aborted {
                            "aborted"
                        } else if finished {
                            "finished"
                        } else {
                            "not running"
                        },
                        since.as_secs_f32()
                    ));
                }
            } else {
                r.over = None;
            }
            let longest = if length.is_finite() && length > 0.0 {
                length.max(r.pick.seconds)
            } else {
                r.pick.seconds
            };
            (since.as_secs_f32() > (longest + AFTER).min(CAP)).then(|| "its time is up".into())
        }
    }
}

fn end(base: u64, r: Run, why: &str) {
    // A script object the game has dropped is not asked anything, Abort included.
    if still_there(&r) {
        method(base, &ABORT, &[r.scene, 1, 0, 0]);
    } else {
        record("the scene object is no longer the game's: Abort not called");
    }
    for ped in std::iter::once(r.me).chain(r.others.iter().copied()) {
        native(CLEAR_PED_TASKS, &[ped[0], ped[1], 1, 0]);
    }
    let away = place(r.me).map(|p| {
        ((p[0] - r.from[0]).powi(2) + (p[1] - r.from[1]).powi(2) + (p[2] - r.from[2]).powi(2))
            .sqrt()
    });
    if away.is_none_or(|d| d > TOO_FAR) {
        put_back(r.me, r.from);
        record(&format!(
            "the player was {} m from where he stood: put back",
            away.map_or("?".into(), |d| format!("{d:.0}"))
        ));
    }
    // Nobody is left under the ground: whoever ends well below where they stood goes back there, and so does
    // everyone of a try that starts again.
    for (ped, stood) in std::iter::once(r.me)
        .chain(r.others.iter().copied())
        .zip(&r.stood)
    {
        let below = place(ped).map(|p| stood[2] - p[2]);
        if r.again.is_some() || below.is_some_and(|b| b > DEEP) {
            put_back(ped, *stood);
            record(&format!(
                "{} was {} m below where they stood: put back",
                if ped == r.me {
                    "the player"
                } else {
                    "a person"
                },
                below.map_or("?".into(), |b| format!("{b:.2}"))
            ));
        }
    }
    if let Some(root) = r.root {
        release(base, root);
    }
    say(format!("Scene test: {} ended ({why})", r.pick.id));
}

/// Every frame, on the game's script thread.
pub fn frame() {
    let ask = ASK.lock().unwrap().take();
    let mut run = RUN.lock().unwrap();
    let base = game_base();
    OWN.store(
        run.as_ref().map_or(0, |r| r.handle as u32),
        Ordering::Relaxed,
    );
    // Once a session, by itself: what the game has, twenty seconds after the player is there.
    static SEEN: Mutex<Option<Instant>> = Mutex::new(None);
    static TOLD: AtomicBool = AtomicBool::new(false);
    if !TOLD.load(Ordering::Relaxed) && native(PLAYER_PED_ID, &[]).is_some_and(|p| p[0] != 0) {
        let since = *SEEN.lock().unwrap().get_or_insert_with(Instant::now);
        if since.elapsed() > Duration::from_secs(20) {
            TOLD.store(true, Ordering::Relaxed);
            snapshot(base, "by itself, 20 s into the game");
        }
    }
    match ask {
        Some(Ask::Play {
            pick,
            near,
            opts,
            join,
            role,
        }) if run.is_none() => *run = begin(base, pick, near, opts, join, role, None),
        Some(Ask::Play { .. }) | None => {}
        Some(Ask::Stop) => {
            if let Some(r) = run.take() {
                end(base, r, "stopped from the menu");
            }
        }
    }
    if let Some(why) = run.as_mut().and_then(|r| advance(base, r))
        && let Some(r) = run.take()
    {
        let again = r.again.map(|_| {
            (
                r.pick.clone(),
                r.near.clone(),
                r.opts,
                r.join,
                r.role,
                (r.lifted + 1, r.stood.clone(), r.heading),
            )
        });
        end(base, r, &why);
        if let Some((pick, near, opts, join, role, first)) = again {
            *run = begin(base, pick, near, opts, join, role, Some(first));
        }
    }
    RUNNING.store(run.is_some(), Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As recorded in the game: a scene held the other person 2.04 m below where she stood (frame after frame the
    /// same), another let her fall, and lying down lowers a person by less than a metre.
    #[test]
    fn a_scene_that_holds_people_under_the_floor_is_raised_by_that_much_and_a_fall_is_not() {
        let (start, frame) = (Instant::now(), Duration::from_millis(16));
        // Frame by frame: the depth of the lowest person, and what the try makes of it.
        let run = |depths: &[f32]| -> Vec<Option<f32>> {
            let mut seen = None;
            depths
                .iter()
                .enumerate()
                .map(|(i, &d)| lift_for(d, held_for(&mut seen, d, start + frame * i as u32)))
                .collect()
        };
        let held: Vec<f32> = [0.0, 0.7, 1.5]
            .into_iter()
            .chain(std::iter::repeat_n(2.04, 20))
            .collect();
        let lifts = run(&held);
        assert_eq!(
            lifts.iter().position(Option::is_some),
            Some(3 + 16),
            "held 2.04 m down for a quarter of a second, not sooner: {lifts:?}"
        );
        assert_eq!(
            lifts[19],
            Some(2.04),
            "raised by as much as she was held down"
        );
        let fall: Vec<f32> = (0..60)
            .map(|i| 0.5 * 9.8 * (i as f32 / 60.0).powi(2) + 1.0)
            .collect();
        assert!(
            run(&fall).iter().all(Option::is_none),
            "a fall is never still"
        );
        assert!(
            run(&[8.04; 40]).iter().all(Option::is_none),
            "lying at the bottom of a fall"
        );
        assert!(
            run(&[0.9; 40]).iter().all(Option::is_none),
            "lying on the ground"
        );
        assert!(
            run(&[-0.5; 40]).iter().all(Option::is_none),
            "above where she stood"
        );
        let moving: Vec<f32> = (0..40).map(|i| 1.9 + 0.02 * (i % 2) as f32).collect();
        assert_eq!(
            run(&moving).iter().flatten().count(),
            40 - 16,
            "an animated person a few centimetres up and down is held all the same"
        );

        assert_eq!(lift_of(0xABCD_0001), 0.0);
        keep_lift(0xABCD_0001, 1.85);
        keep_lift(0xABCD_0001, 2.04);
        assert_eq!(
            lift_of(0xABCD_0001),
            2.04,
            "the latest lift of a scene is the one kept"
        );
        assert_eq!(lift_of(0xABCD_0002), 0.0);
    }

    /// The two functions that pick a thread's table of held objects, as they stand in the game program
    /// (0x5171EC0 and 0x5171EF0): recognised, each with its own jump, and not with the other's or when moved.
    #[test]
    fn the_functions_that_pick_the_table_of_held_objects_are_recognised() {
        let hold = [
            0x65, 0x48, 0x8B, 0x04, 0x25, 0x58, 0x00, 0x00, 0x00, 0x48, 0x89, 0xCA, 0x48, 0x8D,
            0x0D, 0xAD, 0x1C, 0xA5, 0x05, 0x48, 0x8B, 0x00, 0x48, 0x63, 0x80, 0x58, 0x14, 0x00,
            0x00, 0x48, 0x8D, 0x04, 0x40, 0x48, 0xC1, 0xE0, 0x04, 0x48, 0x01, 0xC1, 0xE9, 0xC3,
            0x3C, 0x13, 0xFB, 0xCC, 0xCC, 0xCC,
        ];
        let drop = [
            0x65, 0x48, 0x8B, 0x04, 0x25, 0x58, 0x00, 0x00, 0x00, 0x89, 0xCA, 0x48, 0x8D, 0x0D,
            0x7E, 0x1C, 0xA5, 0x05, 0x48, 0x8B, 0x00, 0x48, 0x63, 0x80, 0x58, 0x14, 0x00, 0x00,
            0x48, 0x8D, 0x04, 0x40, 0x48, 0xC1, 0xE0, 0x04, 0x48, 0x01, 0xC1, 0xE9, 0x04, 0x3D,
            0x13, 0xFB, 0xCC, 0xCC, 0xCC, 0xCC,
        ];
        assert!(picks_root_table(&hold, ROOT_HOLD, 3, ROOT_PUT));
        assert!(picks_root_table(&drop, ROOT_DROP, 2, ROOT_TAKE));
        assert!(!picks_root_table(&hold, ROOT_HOLD, 3, ROOT_TAKE));
        assert!(!picks_root_table(&hold, ROOT_HOLD, 2, ROOT_PUT));
        assert!(!picks_root_table(&hold, ROOT_HOLD + 0x10, 3, ROOT_PUT));
        assert!(!picks_root_table(&hold[..20], ROOT_HOLD, 3, ROOT_PUT));
        let mut other = hold;
        other[25] = 0x60;
        assert!(!picks_root_table(&other, ROOT_HOLD, 3, ROOT_PUT));
        // In the running game the loader has rewritten the first instruction as a call of its own: still
        // recognised, and the call's operand is read; anything else in its place is not.
        let mut loaded = hold;
        loaded[..9].copy_from_slice(&[0xE8, 0x10, 0x32, 0x54, 0x76, 0x0F, 0x1F, 0x40, 0x00]);
        assert!(picks_root_table(&loaded, ROOT_HOLD, 3, ROOT_PUT));
        assert_eq!(tls_load(&loaded[..9]), Some(TlsLoad::Call(0x7654_3210)));
        assert_eq!(tls_load(&hold[..9]), Some(TlsLoad::Plain));
        loaded[5] = 0x90;
        assert_eq!(tls_load(&loaded[..9]), None);
        assert!(!picks_root_table(&loaded, ROOT_HOLD, 3, ROOT_PUT));
        // The loader's function for rax with the game's block third in the array, and not one for another
        // register or a cut-off one.
        let thunk = [
            0x65, 0x48, 0x8B, 0x04, 0x25, 0x58, 0x00, 0x00, 0x00, 0x48, 0x8D, 0x80, 0x18, 0x00,
            0x00, 0x00, 0xC3,
        ];
        assert_eq!(thunk_offset(&thunk), Some(0x18));
        let mut rcx = thunk;
        rcx[11] = 0x89;
        assert_eq!(thunk_offset(&rcx), None);
        assert_eq!(thunk_offset(&thunk[..16]), None);
    }

    #[test]
    fn a_line_of_the_list_gives_the_key_the_people_and_the_length() {
        let line = "S0001\tsex\t0043E1F5\t3\t6F0783F5,2C9C4E99,DE68628E\tperson,person,unknown\tAC836197\tAC836197:C849898B\t16.333\t0\t0\t0\torigin\tfemale,female,unknown";
        let p = pick_in(line).unwrap();
        assert_eq!(
            p,
            Pick {
                id: "S0001".into(),
                category: "sex".into(),
                key: 0x0043_E1F5,
                people: vec![0x6F07_83F5, 0x2C9C_4E99],
                others: 1,
                seconds: 16.333
            }
        );
        assert_eq!(
            describe(&p, 0, 518),
            "S0001 sex, 2 people + 1 other, 16 s (1/518)"
        );
        // The header, a short line, and a line whose roles and kinds do not pair up are not picks.
        assert_eq!(
            pick_in(
                "pick\tcategory\tkey_hash\troles\trole_hashes\trole_kinds\tdict_hashes\tclip_hashes\tseconds"
            ),
            None
        );
        assert_eq!(pick_in("S0002\tsex\t9A6F005E"), None);
        assert_eq!(
            pick_in("S0003\tsex\t9A6F005E\t2\t6F0783F5\tperson,person\tA\tB\t1.0"),
            None
        );
        // A person role in the middle keeps its place among the people.
        let p = pick_in("S0010\tintimate\t00000001\t5\tA1,A2,B1,B2,A3\tunknown,unknown,person,person,unknown\tD\tC\t10.1").unwrap();
        assert_eq!((p.people, p.others), (vec![0xB1, 0xB2], 3));
    }

    #[test]
    fn the_test_values_are_words_of_name_and_value_and_what_is_not_given_keeps_its_default() {
        assert_eq!(opts_in(""), OPTS);
        assert_eq!(
            opts_in("flags=32 dz=0 task=0x488\nwait=10000 who=0x2FE5AF54 order=5"),
            Opts {
                flags: 32,
                dz: 0.0,
                order: 5,
                task: 0x488,
                wait: 10000,
                who: 0x2FE5_AF54
            }
        );
        // What cannot be right is not taken: an order past the six, a height that would bury or launch him.
        assert_eq!(opts_in("order=6 dz=40 flags=x unknown=1"), OPTS);
    }

    #[test]
    fn a_key_is_looked_up_the_way_the_game_does_it() {
        // A table of three buckets and four slots, of which slots 1 and 2 are in use. Keys 7 and 10 share a
        // bucket (7 % 3 == 10 % 3), 8 has a slot that is not in use, 9 has no slot, 11 is not there.
        let entries: Vec<u32> = vec![
            7,
            1,
            1,
            /**/ 10,
            2 | 5 << 22,
            NONE,
            /**/ 8,
            3,
            NONE,
            /**/ 9,
            NONE,
            NONE,
        ];
        let buckets: Vec<u32> = vec![3, 0, 2];
        let bits: Vec<u8> = vec![0b0110, 0];
        let mut store = vec![0u64; 0x14];
        store[0x38 / 8] = 1;
        store[0x40 / 8] = 4 << 32;
        store[0x60 / 8] = bits.as_ptr() as u64;
        store[0x80 / 8] = entries.as_ptr() as u64;
        store[0x90 / 8] = buckets.as_ptr() as u64;
        store[0x98 / 8] = 3;
        let base = (store.as_ptr() as u64).wrapping_sub(STORE);
        assert_eq!(
            (
                known(base, 7),
                known(base, 10),
                known(base, 8),
                known(base, 9),
                known(base, 11)
            ),
            (Some(1), Some(2), None, None, None)
        );
        let mut all = all_known(base);
        all.sort_unstable();
        assert_eq!(
            all,
            [
                (7, 1, true),
                (8, 3, false),
                (9, 0x3F_FFFF, false),
                (10, 2, true)
            ]
        );
        // No table (the game not there yet): nothing is known, and nothing is read out of place.
        store[0x98 / 8] = 0;
        assert_eq!((known(base, 7), all_known(base)), (None, vec![]));
        assert_eq!(known(0, 7), None);
    }

    #[test]
    fn a_call_is_found_by_where_it_goes() {
        // At 0x1010: call +0x20 (to 0x1035), then at 0x1018 a jump back by 0x100 (to 0xF1D).
        let mut code = vec![0x90u8; 0x20];
        code[0x10..0x15].copy_from_slice(&[0xE8, 0x20, 0x00, 0x00, 0x00]);
        code[0x18..0x1D].copy_from_slice(&[0xE9, 0x00, 0xFF, 0xFF, 0xFF]);
        assert!(goes_to(&code, 0x1000, 0x1035));
        assert!(goes_to(&code, 0x1000, 0xF1D));
        assert!(!goes_to(&code, 0x1000, 0x1036));
        assert!(
            !goes_to(&code, 0x2000, 0x1035),
            "the same bytes elsewhere go elsewhere"
        );
    }

    #[test]
    fn the_player_takes_the_first_or_the_second_role_and_the_others_the_rest() {
        let (me, a, b) = ([1, 1], [2, 2], [3, 3]);
        assert_eq!(cast(&[10, 20], me, &[a], false), [(10, me), (20, a)]);
        assert_eq!(cast(&[10, 20], me, &[a], true), [(10, a), (20, me)]);
        assert_eq!(
            cast(&[10, 20, 30], me, &[a, b], true),
            [(10, a), (20, me), (30, b)]
        );
        // A scene of one person: the player, whichever role is asked for.
        assert_eq!(cast(&[10], me, &[], true), [(10, me)]);
        // The choices on the menu wrap both ways.
        let v = AtomicUsize::new(0);
        assert_eq!(
            (
                stepped(&v, 3, false),
                stepped(&v, 3, true),
                stepped(&v, 3, true)
            ),
            (2, 0, 1)
        );
    }
}
