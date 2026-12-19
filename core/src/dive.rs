// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! The game's "get out of the way" move, given to the player as a dive straight ahead (a test). The game's people
//! step aside, brace, dash or dive when something comes at them. One script call gives a ped that task against
//! another thing in the world. The task then makes a request for the move with a set of switches: which of the
//! five moves it is, what kind of thing it is getting away from, whether that is a thing or only a point, whether
//! the player's stick may call the move off. The move starts by looking for room, and picks its kind once.
//!
//! Seen in play with the task given against the nearest car and the dive named where the game picks the kind: it
//! dived when the car was driving (five times out of five), gave up after 0.3 s when the car was parked (the game
//! then only allows directions across the car's way, and a parked car has none), and was called off at once
//! whenever the player was walking (the stick calls it off).
//!
//! So this takes the car out of it. The task is given against the player himself, and two small hooks act during a
//! try, for the player's own task and move only:
//! - where the task makes its request, the request is changed to: a dive, away from a point two metres behind the
//!   player (not from a thing), not to be called off by the stick;
//! - where the game picks the kind, the dive is named if it is not yet (and what the move holds is noted for the
//!   log).
//!
//! Left alone, the game ends the dive its own way: as the task ends it puts the player's motion into its state
//! "recover" (the get-up it plays after any fall), which takes 0.5 to 1.4 s; at times he is knocked over for a
//! moment first. From a crouch he lands in the crouch. Seen in play: the prone stance asked for in the air or at
//! once as he lands is taken, and 30 to 80 ms later the get-up stands him up again; asked for the game's own way
//! as he lands, he gets up and only goes down once the prone switch tells the game to switch at once, 1.4 s later.
//!
//! So the menu row can also end the dive by setting the motion's state, with the script call the game's scripts
//! have for that (its get-up is the same call, with "recover"): the stance prone at once and the state "prone
//! idle", once as the task ends, or held: set again whenever the game is seen to go back to its get-up, for 1.5 s.
//! Once he lies still (or that time is up), the prone switch is flipped on, so that everything of prone (the
//! buttons, weapons) is as ever. Whether either looks right is what this test is for.
//!
//! Everything else is the game's own code. What the game then does goes to the log. Nothing is kept: no setting,
//! nothing in the save. A task that does not end by itself is taken away again. Every address is of game build
//! 1.0.2.1 and is used only where the code found there is byte for byte the code this was written against.
//!
//! Tried before and dropped: the game's "combat dive" behaviour, asked for by name and taken up by hand. The
//! motion's list showed it running and nothing was to be seen; nothing in the game starts it.

use crate::lang::tr;
use crate::locate::Game;
use crate::mem::{ptr_ok, read, read_bytes};
use crate::scriptthread::{GET_ENTITY_COORDS, PLAYER_PED_ID, game_base, native, to_v3};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// (ped, the thing to get away from, switches). The task is given only when both are things in the world.
const TASK_EVASIVE_ANIM: u64 = 0xE431_64F7_A0DD_6D91;
/// (ped, out: 16 bytes) -> whether the ped has that task: any of its moves, not only a dive. Writes to `out`.
const IS_PED_EVASIVE_DIVING: u64 = 0x91EF_A767_BEB9_BE3D;
const GET_PED_IS_DOING_COMBAT_ROLL: u64 = 0x1106_790C_0F3A_8B35;
const CLEAR_PED_TASKS: u64 = 0xE950_0D32_1E10_C3ED;
const GET_ENTITY_HEADING: u64 = 0x91D0_AAF8_3DCF_226A;
const GET_STANCE: u64 = 0xC70D_6084_0447_3FE8;
/// (ped, stance, at once)
const SET_STANCE: u64 = 0xD1E1_C64D_F6DE_A04F;
const PRONE: u64 = 2;
/// (ped, state, reset, update at once, update the camera first) -> whether the game took it: puts the ped's motion
/// into one of its states. The game does the same by itself with "recover" as a fall ends.
const FORCE_PED_MOTION_STATE: u64 = 0xB0A8_F235_0D76_9A2F;
/// In the motion: the state it is in, by the game's name for it (hash of the lower-case "motionstate_..." word).
/// The game's code maps the prone states to its locomotion behaviour, "recover" to its full-body behaviour.
const MOTION_STATE: u64 = 0x16F0;
const RECOVER: u32 = 0xCB03_3DBF;
const PRONE_IDLE: u32 = 0x67F6_5CA9;
const STATE_WORDS: [&str; 20] = [
    "recover",
    "unconscious",
    "prone_idle",
    "prone_walk",
    "prone_jog",
    "prone_run",
    "prone_walkstart",
    "prone_walkstop",
    "prone_jogstart",
    "prone_jogstop",
    "prone_runstart",
    "prone_runstop",
    "pivot",
    "idle",
    "walk",
    "jog",
    "run",
    "sprint",
    "crouch_idle",
    "crouch_walk",
];
const LOCOMOTION: u32 = 0xB65C_BA9D;
const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
const IS_PED_ON_FOOT: u64 = 0x4C80_A64D_FE01_1982;
const IS_PED_RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688;
const IS_PED_SWIMMING: u64 = 0xED6A_4B3D_621C_D89C;
const IS_PED_DEAD_OR_DYING: u64 = 0x7736_AFC7_CCE8_2124;
const STANCES: [&str; 6] = [
    "standing",
    "crouching",
    "prone",
    "diving",
    "swimming",
    "none",
];

/// (move) -> where the move keeps the kind it is: picked on the first call after the move starts, kept after that.
/// `push r14; push rsi; push rdi; push rbx; sub rsp, 28h; cmp byte [rcx + 568h], 1; mov rax, rcx; jne (kept);
/// mov ecx, [rax + 1F0h]; test cl, 10h; jne (brace); test cl, 8; jne (dive)`.
const PICK: u64 = 0x013B_EA50;
const PICK_CODE: [u8; 49] = [
    0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x80, 0xB9, 0x68, 0x05, 0x00, 0x00, 0x01,
    0x48, 0x89, 0xC8, 0x0F, 0x85, 0x50, 0x01, 0x00, 0x00, 0x8B, 0x88, 0xF0, 0x01, 0x00, 0x00, 0xF6,
    0xC1, 0x10, 0x0F, 0x85, 0x00, 0x01, 0x00, 0x00, 0xF6, 0xC1, 0x08, 0x0F, 0x85, 0x03, 0x01, 0x00,
    0x00,
];
/// Where the dive switch leads: `mov dword [rax + 56Ch], (dive)`.
const PICK_DIVE: u64 = 0x013B_EB84;
const PICK_DIVE_CODE: [u8; 10] = [0xC7, 0x80, 0x6C, 0x05, 0x00, 0x00, 0xD4, 0x3A, 0xE4, 0xE7];
/// (task) -> makes the task's request for the move: `push r15; push r14; push rsi; push rdi; push rbp; push rbx;
/// sub rsp, 4D8h; mov r14, [rcx + 10h]; mov rsi, rcx; mov ecx, [r14 + 9Ch]`. Called once, as the task starts.
const REQUEST: u64 = 0x00F2_0F80;
const REQUEST_CODE: [u8; 29] = [
    0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0xD8, 0x04, 0x00, 0x00, 0x4C,
    0x8B, 0x71, 0x10, 0x48, 0x89, 0xCE, 0x41, 0x8B, 0x8E, 0x9C, 0x00, 0x00, 0x00,
];
/// In there: `mov ebx, [rsi + 148h]` (the thing), `mov ebp, [rsi + 280h]; test ebp, 1C0h` (the switches; with
/// none of these three set the game sets one itself), `test byte [rsi + 280h], 20h; jne` (a point, not a thing)
/// and, where that leads, `vmovaps xmm0, [rsi + 160h]` (the point).
const REQUEST_THING: u64 = 0x00F2_0FAB;
const REQUEST_THING_CODE: [u8; 6] = [0x8B, 0x9E, 0x48, 0x01, 0x00, 0x00];
const REQUEST_SWITCHES: u64 = 0x00F2_1021;
const REQUEST_SWITCHES_CODE: [u8; 12] = [
    0x8B, 0xAE, 0x80, 0x02, 0x00, 0x00, 0xF7, 0xC5, 0xC0, 0x01, 0x00, 0x00,
];
const REQUEST_POINT: u64 = 0x00F2_124A;
const REQUEST_POINT_CODE: [u8; 13] = [
    0xF6, 0x86, 0x80, 0x02, 0x00, 0x00, 0x20, 0x0F, 0x85, 0xB8, 0x00, 0x00, 0x00,
];
const REQUEST_POINT_READ: u64 = 0x00F2_130F;
const REQUEST_POINT_READ_CODE: [u8; 8] = [0xC5, 0xF8, 0x28, 0x86, 0x60, 0x01, 0x00, 0x00];
/// The move's "is it called off": `test byte [rcx + 1F1h], 80h; jne (no)` ahead of its look at the player's stick.
const CALLED_OFF: u64 = 0x0176_8A9D;
const CALLED_OFF_CODE: [u8; 13] = [
    0xF6, 0x81, 0xF1, 0x01, 0x00, 0x00, 0x80, 0x0F, 0x85, 0x06, 0x01, 0x00, 0x00,
];
/// The move's "what am I getting away from": `sub rsp, 38h; test byte [rcx + 1F0h], 20h; jne (the point)`.
const AWAY_FROM: u64 = 0x0139_D240;
const AWAY_FROM_CODE: [u8; 17] = [
    0x48, 0x83, 0xEC, 0x38, 0xF6, 0x81, 0xF0, 0x01, 0x00, 0x00, 0x20, 0x0F, 0x85, 0x83, 0x00, 0x00,
    0x00,
];
/// The five bytes a hook's jump replaces in either function: whole pushes, which run the same from anywhere.
const ENTRY: usize = 5;

/// In the task: the ped, the thing it gets away from (an entity id; this value and its like mean none), the point
/// used in place of a thing, the switches.
const TASK_PED: u64 = 0x10;
const TASK_THING: u64 = 0x148;
const TASK_POINT: u64 = 0x160;
const TASK_SWITCHES: u64 = 0x280;
const NO_THING: u32 = 0x1FFFF;
/// In the move: the ped it moves, its switches, marks it sets as it goes, the thing, the way it faces at the end
/// and the way it means to go (radians), which side it tries, how many directions it has tried, the results of its
/// two looks for room (hits and state; state 4 is done), the point, what comes next, whether the kind is still to
/// be picked (1), the kind.
const MOVE_PED: u64 = 0x10;
const MOVE_SWITCHES: u64 = 0x1F0;
const MOVE_MARKS: u64 = 0x208;
const MOVE_THING: u64 = 0x220;
const MOVE_FACING: u64 = 0x250;
const MOVE_GOING: u64 = 0x254;
const MOVE_SIDE: u64 = 0x280;
const MOVE_ROOM: [u64; 2] = [0x436, 0x466];
const MOVE_ROOM_STATE: [u64; 2] = [0x438, 0x468];
const MOVE_TRIED: u64 = 0x470;
const MOVE_POINT: u64 = 0x550;
const MOVE_NEXT: u64 = 0x564;
const MOVE_TO_PICK: u64 = 0x568;
const MOVE_KIND: u64 = 0x56C;
const MOVE_SIZE: usize = 0x570;
const PED_ENTITY_ID: u64 = 0x9C;
/// The switches. The five kinds: soft step, sharp step, dash, dive, brace. Away from a point, not a thing. How the
/// thing moves (the game sets one of the three where none is set): unknown, standing, driving. What the thing is
/// (set by the game where neither is): a ped, a car; with either, only some directions are allowed. The player's
/// stick does not call the move off.
const KIND_SWITCHES: u32 = 0x1F;
const DIVE_SWITCH: u32 = 8;
const POINT_SWITCH: u32 = 0x20;
const MOVING_SWITCHES: u32 = 0x1C0;
const STANDING_SWITCH: u32 = 0x80;
const THING_SWITCHES: u32 = 0x6000;
const KEPT_SWITCH: u32 = 0x8000;
/// The kinds, by the game's names for them (hashes of the lower-case words).
const DIVE: u32 = 0xE7E4_3AD4;
const KINDS: [(u32, &str); 5] = [
    (0x77E2_AB45, "soft"),
    (0xE678_8B8C, "sharp"),
    (0xD3CE_0856, "brace"),
    (0x7F78_AA5E, "dash"),
    (DIVE, "dive"),
];

/// The game's behaviours of a ped's motion, by the words it hashes for them: what the motion's list holds is logged.
const BEHAVIOURS: u64 = 0x6E68;
const STATE: u64 = 0x1C;
const ASKED: u64 = 0x24;
const RUNNING: u64 = 0x30;
const NAMES: [(u32, &str); 9] = [
    (0, "nothing"),
    (0x4C53_9CD1, "combat dive"),
    (0xB65C_BA9D, "locomotion"),
    (0x2E90_C5D5, "jump"),
    (0xAA48_96AA, "fall"),
    (0x20CD_A4A9, "climb"),
    (0x38DB_99AC, "drop down"),
    (0x62D0_4E19, "full-body behaviour"),
    (0x1A10_B2A1, "transport"),
];
const MORE: [&str; 17] = [
    "sports",
    "ladder",
    "meleefullbody",
    "parachuting",
    "jetpack",
    "dead",
    "animation",
    "doorinteraction",
    "fishing",
    "dragged",
    "rappel",
    "melee",
    "weapon",
    "carryinglayer",
    "flinch",
    "primary",
    "secondary",
];

/// How far behind the player the point lies that the dive is away from.
const BEHIND: f32 = 2.0;
/// How the try ends: the game's own way (he gets up), or in prone: the stance asked for as he lands (the game's
/// own way down), the motion's state set as the task ends, or set and held.
const GETS_UP: usize = 0;
const ASKED_AT_LANDING: usize = 1;
const STATE_SET: usize = 2;
const STATE_HELD: usize = 3;
const LANDINGS: usize = 4;
static LANDING: AtomicUsize = AtomicUsize::new(GETS_UP);
/// Held: for this long after landing the state is set again whenever the game has gone back to its get-up, and
/// not more often than this many times.
const HOLD: Duration = Duration::from_millis(1500);
const MOST_SETS: u32 = 150;
/// Lying still for this long, the prone switch is flipped on.
const STEADY: Duration = Duration::from_millis(250);
/// With no task seen for this long, the game did not take it.
const NOT_TAKEN_AFTER: Duration = Duration::from_millis(1200);
/// What the player does after the task is over is still watched for this long (lying, getting up).
const WATCH_AFTER: Duration = Duration::from_millis(2500);
/// A task still there after this long is taken away again, so the player is never left stuck in it.
const STUCK_AFTER: Duration = Duration::from_secs(8);

static TRIES: AtomicUsize = AtomicUsize::new(0);
static WATCH: Mutex<Option<Watch>> = Mutex::new(None);
/// Where the two hooks sit (the pick, the request), 0 while they do not.
static HOOKED_AT: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
static UNUSABLE: AtomicBool = AtomicBool::new(false);
static IN_HOOK: AtomicUsize = AtomicUsize::new(0);
/// The player's entity id while a try is on, 0 while none is: the hooks do nothing at all while this is 0.
static WHO: AtomicU32 = AtomicU32::new(0);
/// The point the dive is away from (three floats, as bits), set before `WHO`.
static POINT: [AtomicU32; 3] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];
/// What the hooks saw during the try: how often the task made its request and with which switches it came, how
/// often the game came to pick or read the kind of the player's move, how often the dive was named there, and
/// what the move held the first and the last time.
static ASKED_TIMES: AtomicU32 = AtomicU32::new(0);
static CAME_WITH: AtomicU32 = AtomicU32::new(0);
static CAME: AtomicU32 = AtomicU32::new(0);
static SET: AtomicU32 = AtomicU32::new(0);
static SHOTS: Mutex<Option<(Shot, Shot)>> = Mutex::new(None);

/// What a move holds at one moment.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Shot {
    switches: u32,
    marks: u16,
    thing: u32,
    facing: f32,
    going: f32,
    side: u32,
    tried: u32,
    room: [u16; 2],
    room_state: [u32; 2],
    point: [f32; 3],
    next: u32,
    to_pick: u8,
    kind: u32,
}

fn at<T: Copy>(block: &[u8], offset: u64) -> T {
    let offset = offset as usize;
    assert!(offset + size_of::<T>() <= block.len());
    unsafe { (block.as_ptr().add(offset) as *const T).read_unaligned() }
}

impl Shot {
    fn of(block: &[u8]) -> Option<Self> {
        (block.len() >= MOVE_SIZE).then(|| Self {
            switches: at(block, MOVE_SWITCHES),
            marks: at(block, MOVE_MARKS),
            thing: at(block, MOVE_THING),
            facing: at(block, MOVE_FACING),
            going: at(block, MOVE_GOING),
            side: at(block, MOVE_SIDE),
            tried: at(block, MOVE_TRIED),
            room: MOVE_ROOM.map(|o| at(block, o)),
            room_state: MOVE_ROOM_STATE.map(|o| at(block, o)),
            point: at(block, MOVE_POINT),
            next: at(block, MOVE_NEXT),
            to_pick: at(block, MOVE_TO_PICK),
            kind: at(block, MOVE_KIND),
        })
    }

    fn told(&self) -> String {
        format!(
            "switches {:#x}, marks {:#x}, kind {}{}, away from {}, going {:.0} deg, facing {:.0} deg, side {}, directions tried {}, room looked for: hits {} and {} (states {} and {}), next {}",
            self.switches,
            self.marks,
            kind_name(self.kind),
            if self.to_pick == 1 {
                " (still to be picked)"
            } else {
                ""
            },
            if self.switches & POINT_SWITCH != 0 || self.thing & NO_THING == NO_THING {
                format!(
                    "the point {:.1} {:.1} {:.1}",
                    self.point[0], self.point[1], self.point[2]
                )
            } else {
                format!("the thing {:#x}", self.thing)
            },
            self.going.to_degrees(),
            self.facing.to_degrees(),
            self.side,
            self.tried,
            self.room[0],
            self.room[1],
            self.room_state[0],
            self.room_state[1],
            self.next
        )
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Seen {
    task: bool,
    roll: bool,
    down: bool,
    stance: u64,
    state: Option<u32>,
    list: Option<[u32; 3]>,
    asked: u32,
    came: bool,
    set: u32,
    kind: Option<u32>,
}

struct Watch {
    since: Instant,
    motion: Option<u64>,
    from: Option<[f32; 3]>,
    /// The way the player faced at the start, as a unit vector on the ground.
    ahead: [f32; 2],
    was: Option<Seen>,
    first_told: bool,
    had: bool,
    gone: Option<Instant>,
    far: [f32; 2],
    /// How it is to end, when he landed (prone first asked for), how often the motion's state was set, since when
    /// he has been lying still, and whether the prone switch has been flipped.
    landing: usize,
    landed: Option<Instant>,
    sets: u32,
    steady: Option<Instant>,
    handed: bool,
}
#[derive(PartialEq, Debug)]
enum End {
    NotTaken,
    Over,
    Stuck,
}

/// How a try ends: `had` the task at some time, the task has been `gone` for so long, `waited` since the try.
fn ended(had: bool, gone: Option<Duration>, waited: Duration) -> Option<End> {
    match (had, gone) {
        (false, _) => (waited > NOT_TAKEN_AFTER).then_some(End::NotTaken),
        (true, Some(gone)) => (gone > WATCH_AFTER).then_some(End::Over),
        (true, None) => (waited > STUCK_AFTER).then_some(End::Stuck),
    }
}

/// Whether the player has landed, for the way the try is to end: the task has been seen (`had`) and is over; for
/// the stance asked the game's own way also as soon as he is knocked over (`down`), which comes a frame earlier.
fn lands(landing: usize, task: bool, had: bool, down: bool) -> bool {
    match landing {
        ASKED_AT_LANDING => had && (down || !task),
        STATE_SET | STATE_HELD => had && !task,
        _ => false,
    }
}

/// Held: whether the motion's state is to be set again now. He has gone back to standing or to the game's get-up.
fn set_again(
    landing: usize,
    since_landing: Duration,
    sets: u32,
    stance: u64,
    state: Option<u32>,
) -> bool {
    landing == STATE_HELD
        && since_landing < HOLD
        && sets < MOST_SETS
        && (stance != PRONE || state == Some(RECOVER))
}

/// Whether the player lies still in prone: the stance, the motion's state and its running behaviour.
fn lying(stance: u64, state: Option<u32>, list: Option<[u32; 3]>) -> bool {
    stance == PRONE && state != Some(RECOVER) && list.is_none_or(|l| l[2] == LOCOMOTION)
}

/// Whether the prone switch is to be flipped on now: he has landed and is not knocked over; with the stance asked
/// the game's own way at once (the switch asks again and waits), with the state set once he has been `steady`
/// long enough, or when the time the state is held for is up.
fn hand_over(
    landing: usize,
    task: bool,
    down: bool,
    steady: Option<Duration>,
    since_landing: Duration,
) -> bool {
    !task
        && !down
        && match landing {
            ASKED_AT_LANDING => true,
            STATE_SET | STATE_HELD => steady.is_some_and(|s| s >= STEADY) || since_landing >= HOLD,
            _ => false,
        }
}

fn state_name(state: u32) -> String {
    STATE_WORDS
        .iter()
        .find(|w| crate::garage::joaat(&format!("motionstate_{w}")) == state)
        .map_or_else(|| format!("{state:#010x}"), |w| w.replace('_', " "))
}

/// The stance prone at once and the motion's state "prone idle". Returns whether each call was found and what the
/// second said.
fn set_prone_state(ped: [u64; 2]) -> (bool, Option<bool>) {
    let stance = native(SET_STANCE, &[ped[0], ped[1], PRONE, 1]).is_some();
    let state = native(
        FORCE_PED_MOTION_STATE,
        &[ped[0], ped[1], u64::from(PRONE_IDLE), 0, 0, 0],
    )
    .map(|r| r[0] & 0xff != 0);
    (stance, state)
}
pub fn landing_choice() -> usize {
    LANDING.load(Ordering::Relaxed) % LANDINGS
}

pub fn landing_label(k: usize) -> String {
    match k % LANDINGS {
        GETS_UP => tr("gets up"),
        ASKED_AT_LANDING => tr("prone, asked at landing"),
        STATE_SET => tr("prone state set at landing"),
        _ => tr("prone state set and held at landing"),
    }
    .to_string()
}

/// Left / Right on the menu row. Returns the toast.
pub fn step_landing(fwd: bool) -> String {
    let k = (landing_choice() + if fwd { 1 } else { LANDINGS - 1 }) % LANDINGS;
    LANDING.store(k, Ordering::Relaxed);
    format!("{}: {}", tr("Dive (test)"), landing_label(k))
}

/// The switches with the dive named in place of any other kind; every other switch is left as it is.
fn with_dive(switches: u32) -> u32 {
    (switches & !KIND_SWITCHES) | DIVE_SWITCH
}

/// The switches of the request this asks for: a dive, away from a point and not from a thing of any kind (so no
/// direction is ruled out), the point standing still, not to be called off by the stick. The rest stays.
fn asked_for(switches: u32) -> u32 {
    (with_dive(switches) & !(MOVING_SWITCHES | THING_SWITCHES))
        | POINT_SWITCH
        | STANDING_SWITCH
        | KEPT_SWITCH
}

/// The way a ped with this heading (degrees, the game's way round) faces, as a unit vector on the ground.
fn ahead_of(heading: f32) -> [f32; 2] {
    let h = heading.to_radians();
    [-h.sin(), h.cos()]
}

/// The point this far behind a place, for someone facing `ahead`.
fn behind(place: [f32; 3], ahead: [f32; 2], by: f32) -> [f32; 3] {
    [place[0] - ahead[0] * by, place[1] - ahead[1] * by, place[2]]
}

/// How far `to` lies from `from`: (ahead, to the right) for someone facing `ahead`.
fn gone(from: [f32; 3], to: [f32; 3], ahead: [f32; 2]) -> [f32; 2] {
    let d = [to[0] - from[0], to[1] - from[1]];
    [
        d[0] * ahead[0] + d[1] * ahead[1],
        d[0] * ahead[1] - d[1] * ahead[0],
    ]
}

pub(crate) fn name(behaviour: u32) -> String {
    let more = || {
        MORE.iter()
            .find(|w| crate::garage::joaat(w) == behaviour)
            .map(|w| w.to_string())
    };
    NAMES
        .iter()
        .find(|n| n.0 == behaviour)
        .map(|n| n.1.to_string())
        .or_else(more)
        .unwrap_or_else(|| format!("{behaviour:#010x}"))
}

fn kind_name(kind: u32) -> String {
    KINDS
        .iter()
        .find(|k| k.0 == kind)
        .map_or_else(|| format!("{kind:#010x}"), |k| k.1.to_string())
}

fn code_is<const N: usize>(at: u64, want: &[u8; N]) -> bool {
    read::<[u8; N]>(at).is_some_and(|b| b == *want)
}

fn yes(id: u64, args: &[u64]) -> bool {
    native(id, args).is_some_and(|r| r[0] & 0xff != 0)
}

fn place(ped: [u64; 2]) -> Option<[f32; 3]> {
    native(GET_ENTITY_COORDS, &[ped[0], ped[1], 0]).map(|r| to_v3(&r))
}

/// (state, asked for, running) of the motion's behaviours.
fn list(motion: u64) -> Option<[u32; 3]> {
    let b = read::<u64>(motion + BEHAVIOURS).filter(|&b| ptr_ok(b))?;
    Some([read(b + STATE)?, read(b + ASKED)?, read(b + RUNNING)?])
}

fn blocked(ped: [u64; 2]) -> Option<&'static str> {
    use crate::toggles::{JETPACK, NOCLIP, is_on};
    if is_on(NOCLIP) || is_on(JETPACK) {
        Some("noclip or fly is on")
    } else if native(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0]).is_some_and(|r| r[0] != 0)
        || native(IS_PED_ON_FOOT, &ped).is_some_and(|r| r[0] & 0xff == 0)
    {
        Some("not on foot")
    } else if yes(IS_PED_DEAD_OR_DYING, &[ped[0], ped[1], 1]) {
        Some("dead or dying")
    } else if yes(IS_PED_RAGDOLL, &ped) {
        Some("knocked over")
    } else if yes(IS_PED_SWIMMING, &ped) {
        Some("swimming")
    } else {
        None
    }
}

/// Whether this is something of the player's (it keeps its ped at `ped_at`) while a try is on.
fn of_the_player(thing: u64, ped_at: u64) -> bool {
    let who = WHO.load(Ordering::Relaxed);
    who != 0
        && ptr_ok(thing)
        && read::<u64>(thing + ped_at)
            .filter(|&p| ptr_ok(p))
            .and_then(|p| read::<u32>(p + PED_ENTITY_ID))
            == Some(who)
}

/// Runs in the game's threads at the top of its pick function, with the move it was called for. Must not panic and
/// must not wait. While no try is on it reads nothing. During a try, a move of the player that is still to be
/// picked gets the dive switch; the game's function then runs as ever.
extern "system" fn on_pick(moving: u64) {
    IN_HOOK.fetch_add(1, Ordering::SeqCst);
    if of_the_player(moving, MOVE_PED)
        && let Some(shot) = read_bytes(moving, MOVE_SIZE).and_then(|b| Shot::of(&b))
    {
        CAME.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut shots) = SHOTS.try_lock() {
            *shots = Some((shots.map_or(shot, |s| s.0), shot));
        }
        if shot.to_pick == 1 && shot.switches != with_dive(shot.switches) {
            // The game's function reads this very field next, so it is there to be written.
            unsafe {
                ((moving + MOVE_SWITCHES) as *mut u32).write_unaligned(with_dive(shot.switches))
            };
            SET.fetch_add(1, Ordering::Relaxed);
        }
    }
    IN_HOOK.fetch_sub(1, Ordering::SeqCst);
}

/// Runs in the game's threads at the top of the function that makes a task's request for the move, with the task.
/// Must not panic and must not wait. While no try is on it reads nothing. During a try, the player's task is
/// changed before the game reads it: no thing, the point behind the player, the switches of `asked_for`.
extern "system" fn on_request(task: u64) {
    IN_HOOK.fetch_add(1, Ordering::SeqCst);
    if of_the_player(task, TASK_PED)
        && let Some(switches) = read::<u32>(task + TASK_SWITCHES)
        && read::<u32>(task + TASK_THING).is_some()
        && read::<[f32; 4]>(task + TASK_POINT).is_some()
    {
        let point = [0, 1, 2].map(|i: usize| f32::from_bits(POINT[i].load(Ordering::Relaxed)));
        // The game's function reads these three fields of the task it was handed, so they are there to be written.
        unsafe {
            ((task + TASK_THING) as *mut u32).write_unaligned(NO_THING);
            ((task + TASK_POINT) as *mut [f32; 4])
                .write_unaligned([point[0], point[1], point[2], 0.0]);
            ((task + TASK_SWITCHES) as *mut u32).write_unaligned(asked_for(switches));
        }
        if ASKED_TIMES.fetch_add(1, Ordering::Relaxed) == 0 {
            CAME_WITH.store(switches, Ordering::Relaxed);
        }
    }
    IN_HOOK.fetch_sub(1, Ordering::SeqCst);
}

/// Saves what a call may change, hands what the game's function was called with (still in rcx) to `handler`, puts
/// everything back, runs the pushes the jump replaced and goes on in the game's function.
fn trampoline(handler: extern "system" fn(u64), replaced: &[u8], back: u64) -> Vec<u8> {
    let mut c = vec![
        0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53,
    ];
    c.extend([0x48, 0x83, 0xec, 0x20]);
    c.extend([0x48, 0xb8]);
    c.extend((handler as usize as u64).to_le_bytes());
    c.extend([0xff, 0xd0]);
    c.extend([0x48, 0x83, 0xc4, 0x20]);
    c.extend([
        0x41, 0x5b, 0x41, 0x5a, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59, 0x58,
    ]);
    c.extend(replaced);
    c.extend([0xff, 0x25, 0, 0, 0, 0]);
    c.extend(back.to_le_bytes());
    c
}

/// The two hooks: where, the first eight bytes found there, what is called.
fn hooks() -> [(u64, u64, extern "system" fn(u64)); 2] {
    let first = |code: &[u8]| u64::from_le_bytes(code[..8].try_into().unwrap());
    [
        (PICK, first(&PICK_CODE), on_pick),
        (REQUEST, first(&REQUEST_CODE), on_request),
    ]
}

/// Whether the game's code is, in every place this relies on, the code this was written against.
fn known(base: u64) -> bool {
    base != 0
        && code_is(base + PICK, &PICK_CODE)
        && code_is(base + PICK_DIVE, &PICK_DIVE_CODE)
        && code_is(base + REQUEST, &REQUEST_CODE)
        && code_is(base + REQUEST_THING, &REQUEST_THING_CODE)
        && code_is(base + REQUEST_SWITCHES, &REQUEST_SWITCHES_CODE)
        && code_is(base + REQUEST_POINT, &REQUEST_POINT_CODE)
        && code_is(base + REQUEST_POINT_READ, &REQUEST_POINT_READ_CODE)
        && code_is(base + CALLED_OFF, &CALLED_OFF_CODE)
        && code_is(base + AWAY_FROM, &AWAY_FROM_CODE)
}

/// The two hooks, put in if they are not there yet. Script thread.
fn hook_in(base: u64) -> bool {
    if HOOKED_AT.iter().all(|h| h.load(Ordering::SeqCst) != 0) {
        return true;
    }
    if UNUSABLE.load(Ordering::Relaxed) {
        return false;
    }
    if !known(base) {
        UNUSABLE.store(true, Ordering::Relaxed);
        crate::note!(
            "dive test: the game's code for the get-out-of-the-way move is not the code this was written for; nothing is changed"
        );
        return false;
    }
    for (i, (at, entry, handler)) in hooks().into_iter().enumerate() {
        let site = base + at;
        let replaced = entry.to_le_bytes();
        if !crate::vmhook::patch(
            site,
            entry,
            |back| trampoline(handler, &replaced[..ENTRY], back),
            0,
        ) {
            UNUSABLE.store(true, Ordering::Relaxed);
            crate::note!(
                "dive test: the hook at game+{at:#x} could not be put in; nothing more is tried"
            );
            return false;
        }
        HOOKED_AT[i].store(site, Ordering::SeqCst);
    }
    crate::note!(
        "dive test: hooks in where the game makes the request for a get-out-of-the-way move (game+{REQUEST:#x}) and where it picks the kind (game+{PICK:#x})"
    );
    true
}

/// How many tries so far.
pub fn tries() -> usize {
    TRIES.load(Ordering::Relaxed)
}

/// The menu row: gives the player the task once, to be made a dive straight ahead. Returns the toast.
pub fn try_it(g: &Game) -> String {
    // One try at a time: a held key must not ask again while the last try is still watched.
    if WATCH.lock().is_ok_and(|w| w.is_some()) {
        return format!("{}: {}", tr("Dive (test)"), tries());
    }
    let body = match crate::game::player_ped(g) {
        Ok(body) => body,
        Err(why) => {
            crate::note!("dive test: not tried: {why}");
            return format!("{}: -", tr("Dive (test)"));
        }
    };
    let given = crate::scriptthread::call(move || {
        let base = game_base();
        let ped = native(PLAYER_PED_ID, &[]).map(|p| [p[0], p[1]])?;
        if let Some(why) = blocked(ped) {
            crate::note!("dive test: not tried: {why}");
            return None;
        }
        let Some(id) = read::<u32>(body + PED_ENTITY_ID).filter(|&id| id != 0) else {
            crate::note!("dive test: not tried: the player's entity id could not be read");
            return None;
        };
        let (Some(from), Some(heading)) = (place(ped), native(GET_ENTITY_HEADING, &ped).map(|r| f32::from_bits(r[0] as u32)).filter(|h| h.is_finite())) else {
            crate::note!("dive test: not tried: where the player stands and faces could not be read");
            return None;
        };
        if !hook_in(base) {
            return None;
        }
        let ahead = ahead_of(heading);
        let point = behind(from, ahead, BEHIND);
        let motion = crate::prone_probe::motion_of_ped(body).ok().filter(|m| m.1 == id).map(|m| m.0);
        for seen in [&ASKED_TIMES, &CAME_WITH, &CAME, &SET] {
            seen.store(0, Ordering::Relaxed);
        }
        *SHOTS.lock().unwrap() = None;
        for (kept, value) in POINT.iter().zip(point) {
            kept.store(value.to_bits(), Ordering::Relaxed);
        }
        WHO.store(id, Ordering::Relaxed);
        // Already prone: nothing to ask for at the end.
        let landing = if crate::prone::is_on() { GETS_UP } else { landing_choice() };
        if native(TASK_EVASIVE_ANIM, &[ped[0], ped[1], ped[0], ped[1], 0]).is_none() {
            WHO.store(0, Ordering::Relaxed);
            crate::note!("dive test: not tried: the task could not be given");
            return None;
        }
        crate::note!(
            "dive test {}: the player (at {:.1} {:.1} {:.1}, heading {heading:.0} deg) is given the game's get-out-of-the-way task; its request is to become a dive away from the point {:.1} {:.1} {:.1}, {BEHIND} m behind him; how it is to end: {}",
            tries() + 1,
            from[0],
            from[1],
            from[2],
            point[0],
            point[1],
            point[2],
            ["the game's own way", "prone, the stance asked for as he lands", "prone, the motion's state set as the task ends", "prone, the motion's state set as the task ends and held"][landing]
        );
        *WATCH.lock().unwrap() = Some(Watch { since: Instant::now(), motion, from: Some(from), ahead, was: None, first_told: false, had: false, gone: None, far: [0.0; 2], landing, landed: None, sets: 0, steady: None, handed: false });
        Some(())
    })
    .flatten();
    if given.is_some() {
        format!(
            "{}: {}",
            tr("Dive (test)"),
            TRIES.fetch_add(1, Ordering::Relaxed) + 1
        )
    } else {
        format!("{}: -", tr("Dive (test)"))
    }
}

/// Every frame, on the game's script thread: while a try is watched, what the game does goes to the log.
pub fn frame() {
    let Ok(mut w) = WATCH.try_lock() else { return };
    let Some(watch) = w.as_mut() else { return };
    let Some(ped) = native(PLAYER_PED_ID, &[]).map(|p| [p[0], p[1]]) else {
        return;
    };
    let mut out = [0u64; 2];
    let shots = SHOTS.try_lock().ok().and_then(|s| *s);
    let now = Seen {
        task: yes(
            IS_PED_EVASIVE_DIVING,
            &[ped[0], ped[1], out.as_mut_ptr() as u64],
        ),
        roll: yes(GET_PED_IS_DOING_COMBAT_ROLL, &ped),
        down: yes(IS_PED_RAGDOLL, &ped),
        stance: native(GET_STANCE, &ped).map_or(5, |r| r[0] & 0xffff_ffff),
        state: watch.motion.and_then(|m| read::<u32>(m + MOTION_STATE)),
        list: watch.motion.and_then(list),
        asked: ASKED_TIMES.load(Ordering::Relaxed),
        came: CAME.load(Ordering::Relaxed) != 0,
        set: SET.load(Ordering::Relaxed),
        kind: shots.map(|s| s.1.kind).or(watch.was.and_then(|s| s.kind)),
    };
    let (at, waited) = (Instant::now(), watch.since.elapsed());
    if let (Some(a), Some(b)) = (watch.from, place(ped)) {
        watch.far = gone(a, b, watch.ahead);
    }
    if let (false, Some((first, _))) = (watch.first_told, shots) {
        watch.first_told = true;
        crate::note!(
            "dive test: after {} ms: the move as the game first came for its kind: {}",
            waited.as_millis(),
            first.told()
        );
    }
    if watch.was != Some(now) {
        watch.was = Some(now);
        let asked = match now.asked {
            0 => "the task has not made its request".to_string(),
            n => format!(
                "the task made its request {n} time(s) (it came with switches {:#x}, changed to {:#x})",
                CAME_WITH.load(Ordering::Relaxed),
                asked_for(CAME_WITH.load(Ordering::Relaxed))
            ),
        };
        let picked = match (now.came, now.kind) {
            (true, Some(kind)) => format!(
                "the move is a {} (dive named at the pick {} time(s))",
                kind_name(kind),
                now.set
            ),
            _ => "the game has not come for the move's kind".to_string(),
        };
        let listed = now.list.map_or_else(
            || "not read".to_string(),
            |l| {
                format!(
                    "state {}, asked for {}, running {}",
                    l[0],
                    name(l[1]),
                    name(l[2])
                )
            },
        );
        crate::note!(
            "dive test: after {} ms: task {}; {asked}; {picked}; counted as rolling {}, knocked over {}, stance {}, motion state {}, {:.1} m ahead and {:.1} m to the right of the start; the motion's list: {listed}",
            waited.as_millis(),
            if now.task { "running" } else { "not there" },
            if now.roll { "yes" } else { "no" },
            if now.down { "yes" } else { "no" },
            STANCES
                .get(now.stance as usize)
                .copied()
                .unwrap_or("unknown"),
            now.state.map_or_else(|| "not read".to_string(), state_name),
            watch.far[0],
            watch.far[1]
        );
    }
    watch.had |= now.task;
    let stance = STANCES
        .get(now.stance as usize)
        .copied()
        .unwrap_or("unknown");
    match watch.landed {
        None if lands(watch.landing, now.task, watch.had, now.down) => {
            watch.landed = Some(at);
            if watch.landing == ASKED_AT_LANDING {
                let found = native(SET_STANCE, &[ped[0], ped[1], PRONE, 0]).is_some();
                crate::note!(
                    "dive test: after {} ms: landed (task {}, knocked over {}, stance {stance}): prone asked for (call found: {found})",
                    waited.as_millis(),
                    if now.task { "running" } else { "not there" },
                    if now.down { "yes" } else { "no" }
                );
            } else {
                watch.sets = 1;
                let (found, took) = set_prone_state(ped);
                crate::note!(
                    "dive test: after {} ms: landed (knocked over {}, stance {stance}, motion state {}): the stance set to prone at once (call found: {found}) and the motion's state to prone idle (the game took it: {took:?})",
                    waited.as_millis(),
                    if now.down { "yes" } else { "no" },
                    now.state.map_or_else(|| "not read".to_string(), state_name)
                );
            }
        }
        Some(landed)
            if set_again(
                watch.landing,
                at - landed,
                watch.sets,
                now.stance,
                now.state,
            ) =>
        {
            watch.sets += 1;
            let (found, took) = set_prone_state(ped);
            if watch.sets <= 4 {
                crate::note!(
                    "dive test: after {} ms: back to stance {stance}, motion state {}: set again, time {} (stance call found: {found}; the game took the state: {took:?})",
                    waited.as_millis(),
                    now.state.map_or_else(|| "not read".to_string(), state_name),
                    watch.sets
                );
            }
        }
        _ => {}
    }
    watch.steady = if lying(now.stance, now.state, now.list) {
        watch.steady.or(Some(at))
    } else {
        None
    };
    if let Some(landed) = watch.landed
        && !watch.handed
        && hand_over(
            watch.landing,
            now.task,
            now.down,
            watch.steady.map(|t| at - t),
            at - landed,
        )
    {
        watch.handed = true;
        crate::note!(
            "dive test: after {} ms ({} ms after landing): stance {stance}, lying still for {} ms, the motion's state set {} time(s): the prone switch is flipped on",
            waited.as_millis(),
            (at - landed).as_millis(),
            watch.steady.map_or(0, |t| (at - t).as_millis()),
            watch.sets
        );
        crate::prone::from_dive();
    }
    watch.gone = if now.task {
        None
    } else {
        watch.gone.or(Some(at))
    };
    let Some(end) = ended(watch.had, watch.gone.map(|t| at - t), waited) else {
        return;
    };
    let how = match end {
        End::NotTaken => "the game did not take the task",
        End::Over => "the task ran and ended by itself",
        End::Stuck => {
            native(CLEAR_PED_TASKS, &[ped[0], ped[1], 1, 0]);
            "the task did not end, so it was taken away again"
        }
    };
    WHO.store(0, Ordering::Relaxed);
    crate::note!(
        "dive test: {how}; the motion's state was set {} time(s); the game came for the move's kind {} time(s); {:.1} m ahead and {:.1} m to the right of the start after {} ms; the move as last seen: {}",
        watch.sets,
        CAME.load(Ordering::Relaxed),
        watch.far[0],
        watch.far[1],
        waited.as_millis(),
        shots.map_or_else(|| "never seen".to_string(), |s| s.1.told())
    );
    *w = None;
}

/// Ends any try, takes the hooks out and waits until no thread is inside them, before this DLL goes.
pub fn shutdown() {
    crate::dive_scan::shutdown();
    WHO.store(0, Ordering::Relaxed);
    if let Ok(mut w) = WATCH.lock() {
        *w = None;
    }
    let mut back = Vec::new();
    for (kept, (_, entry, _)) in HOOKED_AT.iter().zip(hooks()) {
        let site = kept.swap(0, Ordering::SeqCst);
        if site != 0 {
            back.push(
                read::<u8>(site) == Some(0xe9) && unsafe { crate::vmhook::store_code(site, entry) },
            );
        }
    }
    if back.is_empty() {
        return;
    }
    std::thread::sleep(Duration::from_millis(200));
    let t = Instant::now();
    while IN_HOOK.load(Ordering::SeqCst) != 0 && t.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(5));
    }
    crate::note!("dive test: hooks removed (the game's code put back: {back:?})");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_try_ends_as_not_taken_over_or_stuck_and_never_before_its_time() {
        let ms = Duration::from_millis;
        assert_eq!(
            ended(false, Some(ms(100)), ms(100)),
            None,
            "the game may take a moment to start the task"
        );
        assert_eq!(ended(false, Some(ms(1300)), ms(1300)), Some(End::NotTaken));
        assert_eq!(
            ended(true, None, ms(3000)),
            None,
            "a running task is left alone"
        );
        assert_eq!(
            ended(true, Some(ms(500)), ms(3000)),
            None,
            "what follows the task is still watched"
        );
        assert_eq!(ended(true, Some(ms(2600)), ms(5000)), Some(End::Over));
        assert_eq!(
            ended(true, None, ms(8100)),
            Some(End::Stuck),
            "a task that never ends is taken away"
        );
        assert_eq!(
            ended(true, Some(ms(10)), ms(8100)),
            None,
            "a task that just ended is not taken for a stuck one"
        );
    }

    #[test]
    fn prone_is_asked_for_as_he_lands_held_against_the_get_up_and_handed_to_the_prone_switch() {
        let ms = Duration::from_millis;
        // The game's own way: never. Nothing before the task has been seen, whichever way.
        for landing in 0..LANDINGS {
            assert!(!lands(landing, false, false, false), "{landing}");
            assert!(!lands(landing, false, false, true), "{landing}");
            assert!(
                !lands(landing, true, true, false),
                "{landing}: still in the air"
            );
            assert_eq!(
                lands(landing, false, true, false),
                landing != GETS_UP,
                "{landing}: the task is over"
            );
        }
        // Knocked over while the task still runs: the stance is asked for then; the state waits for the task's end.
        assert!(lands(ASKED_AT_LANDING, true, true, true));
        assert!(!lands(STATE_SET, true, true, true));
        assert!(!lands(STATE_HELD, true, true, true));

        // Held: set again while he is back on his feet or in the game's get-up, for a time and not without end.
        let standing = 0;
        assert!(set_again(
            STATE_HELD,
            ms(100),
            1,
            standing,
            Some(PRONE_IDLE)
        ));
        assert!(set_again(STATE_HELD, ms(100), 1, PRONE, Some(RECOVER)));
        assert!(
            !set_again(STATE_HELD, ms(100), 1, PRONE, Some(PRONE_IDLE)),
            "lying as asked: left alone"
        );
        assert!(
            !set_again(STATE_HELD, ms(100), 1, PRONE, None),
            "the state not read: the stance decides"
        );
        assert!(
            !set_again(STATE_HELD, ms(1500), 1, standing, Some(RECOVER)),
            "the time is up"
        );
        assert!(!set_again(
            STATE_HELD,
            ms(100),
            MOST_SETS,
            standing,
            Some(RECOVER)
        ));
        assert!(
            !set_again(STATE_SET, ms(100), 1, standing, Some(RECOVER)),
            "set once is set once"
        );
        assert!(!set_again(
            ASKED_AT_LANDING,
            ms(100),
            0,
            standing,
            Some(RECOVER)
        ));

        // Lying still: prone, not in the get-up, the motion running its locomotion.
        assert!(lying(
            PRONE,
            Some(PRONE_IDLE),
            Some([2, LOCOMOTION, LOCOMOTION])
        ));
        assert!(
            lying(PRONE, None, None),
            "what cannot be read does not stand in the way"
        );
        assert!(!lying(
            standing,
            Some(PRONE_IDLE),
            Some([2, LOCOMOTION, LOCOMOTION])
        ));
        assert!(!lying(
            PRONE,
            Some(RECOVER),
            Some([2, LOCOMOTION, LOCOMOTION])
        ));
        assert!(
            !lying(PRONE, Some(PRONE_IDLE), Some([2, 0x62D0_4E19, 0x62D0_4E19])),
            "the full-body behaviour is the get-up"
        );

        // The prone switch: at once where the stance was asked the game's own way; else once he lies still, or
        // when the time is up; never while the task runs or he is knocked over, never for the game's own way.
        assert!(hand_over(ASKED_AT_LANDING, false, false, None, ms(0)));
        assert!(!hand_over(ASKED_AT_LANDING, false, true, None, ms(0)));
        assert!(!hand_over(ASKED_AT_LANDING, true, false, None, ms(0)));
        for landing in [STATE_SET, STATE_HELD] {
            assert!(
                !hand_over(landing, false, false, None, ms(300)),
                "{landing}"
            );
            assert!(
                !hand_over(landing, false, false, Some(ms(249)), ms(300)),
                "{landing}"
            );
            assert!(
                hand_over(landing, false, false, Some(ms(250)), ms(300)),
                "{landing}"
            );
            assert!(
                hand_over(landing, false, false, None, ms(1500)),
                "{landing}: the time is up"
            );
            assert!(
                !hand_over(landing, false, true, Some(ms(400)), ms(1600)),
                "{landing}: knocked over"
            );
        }
        assert!(!hand_over(GETS_UP, false, false, Some(ms(400)), ms(1600)));

        // The states by the game's names; the game's code compares against these two numbers.
        assert_eq!(crate::garage::joaat("motionstate_recover"), RECOVER);
        assert_eq!(crate::garage::joaat("motionstate_prone_idle"), PRONE_IDLE);
        assert_eq!(crate::garage::joaat("locomotion"), LOCOMOTION);
        assert_eq!(state_name(RECOVER), "recover");
        assert_eq!(state_name(PRONE_IDLE), "prone idle");
        assert_eq!(state_name(0x86C9_EB50), "prone walk");
        assert_eq!(
            state_name(0x1234_5678),
            "0x12345678",
            "a state without a name here is shown as its number"
        );

        // The row goes round its four ends both ways, and each has its own name.
        let was = landing_choice();
        let names: std::collections::BTreeSet<String> = (0..LANDINGS).map(landing_label).collect();
        assert_eq!(names.len(), LANDINGS);
        for _ in 0..LANDINGS {
            step_landing(true);
        }
        assert_eq!(landing_choice(), was);
        step_landing(false);
        assert_eq!(landing_choice(), (was + LANDINGS - 1) % LANDINGS);
        step_landing(true);
        assert_eq!(landing_choice(), was);
    }
    #[test]
    fn the_dive_is_named_in_place_of_any_other_kind_and_no_other_switch_is_touched() {
        assert_eq!(
            with_dive(0),
            DIVE_SWITCH,
            "with no kind named the game would pick by itself"
        );
        assert_eq!(with_dive(0x4), DIVE_SWITCH, "the dash");
        assert_eq!(
            with_dive(0x10),
            DIVE_SWITCH,
            "brace is looked at before dive, so it must go"
        );
        assert_eq!(with_dive(0x1F), DIVE_SWITCH);
        assert_eq!(
            with_dive(0x2084),
            0x2088,
            "the switches that are not a kind stay"
        );
        assert_eq!(with_dive(with_dive(0x6C1)), with_dive(0x6C1));
    }

    #[test]
    fn the_request_becomes_a_dive_away_from_a_standing_point_that_the_stick_does_not_call_off() {
        // As the task comes from the script call with no switches.
        assert_eq!(asked_for(0), 0x80A8);
        // As the game left it in play: a parked car (4080h), a driving car (4100h), the player himself (2080h).
        for seen in [0x4080, 0x4100, 0x2080] {
            assert_eq!(asked_for(seen), 0x80A8, "{seen:#x}");
        }
        assert_eq!(
            asked_for(0x1_0000 | 0x4104),
            0x1_80A8,
            "what the game adds for other reasons stays"
        );
        let asked = asked_for(0);
        assert_eq!(asked & KIND_SWITCHES, DIVE_SWITCH);
        assert_ne!(
            asked & MOVING_SWITCHES,
            0,
            "one of the three is set, so the game does not look at the thing to set one"
        );
        assert_eq!(
            asked & THING_SWITCHES,
            0,
            "neither a ped nor a car: no direction is ruled out"
        );
        assert_eq!(asked_for(asked), asked);
    }

    #[test]
    fn the_point_lies_behind_the_player_and_the_way_gone_is_told_ahead_and_to_the_right() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        // Heading 0 faces +y, 90 faces -x (the game's way round).
        let north = ahead_of(0.0);
        assert!(near(north[0], 0.0) && near(north[1], 1.0));
        let west = ahead_of(90.0);
        assert!(near(west[0], -1.0) && near(west[1], 0.0));
        let p = behind([10.0, 20.0, 5.0], north, 2.0);
        assert!(near(p[0], 10.0) && near(p[1], 18.0) && near(p[2], 5.0));
        let p = behind([10.0, 20.0, 5.0], west, 2.0);
        assert!(near(p[0], 12.0) && near(p[1], 20.0));
        // Facing +y: +y is ahead, +x is to the right.
        let g = gone([0.0, 0.0, 0.0], [1.0, 3.0, 0.0], north);
        assert!(near(g[0], 3.0) && near(g[1], 1.0));
        // Facing -x: -x is ahead, +y is to the right.
        let g = gone([0.0, 0.0, 0.0], [-2.0, 0.5, 9.0], west);
        assert!(near(g[0], 2.0) && near(g[1], 0.5));
    }

    #[test]
    fn the_games_code_is_the_code_this_was_written_against() {
        // push r14; push rsi; push rdi; push rbx: what the hook's jump replaces, whole instructions only.
        assert_eq!(PICK_CODE[..ENTRY], [0x41, 0x56, 0x56, 0x57, 0x53]);
        assert_eq!(
            PICK_CODE[ENTRY..9],
            [0x48, 0x83, 0xEC, 0x28],
            "the jump comes back to `sub rsp, 28h`"
        );
        // cmp byte [rcx + 568h], 1: the kind is picked only while this is 1.
        assert_eq!(PICK_CODE[9..11], [0x80, 0xB9]);
        assert_eq!(
            u64::from(u32::from_le_bytes(PICK_CODE[11..15].try_into().unwrap())),
            MOVE_TO_PICK
        );
        assert_eq!(PICK_CODE[15], 1);
        // mov ecx, [rax + 1F0h]: the switches.
        assert_eq!(PICK_CODE[25..27], [0x8B, 0x88]);
        assert_eq!(
            u64::from(u32::from_le_bytes(PICK_CODE[27..31].try_into().unwrap())),
            MOVE_SWITCHES
        );
        // test cl, 10h; jne (brace); test cl, 8; jne (dive)
        assert_eq!(
            PICK_CODE[31..34],
            [0xF6, 0xC1, 0x10],
            "brace is looked at first"
        );
        assert_eq!(PICK_CODE[40..43], [0xF6, 0xC1, DIVE_SWITCH as u8]);
        let rel = u64::from(u32::from_le_bytes(PICK_CODE[45..49].try_into().unwrap()));
        assert_eq!(
            PICK + 49 + rel,
            PICK_DIVE,
            "the dive switch leads to where the dive is stored"
        );
        // mov dword [rax + 56Ch], (dive)
        assert_eq!(
            u64::from(u32::from_le_bytes(PICK_DIVE_CODE[2..6].try_into().unwrap())),
            MOVE_KIND
        );
        assert_eq!(
            u32::from_le_bytes(PICK_DIVE_CODE[6..10].try_into().unwrap()),
            DIVE
        );
        assert_eq!(KIND_SWITCHES & DIVE_SWITCH, DIVE_SWITCH);

        // push r15; push r14; push rsi: again whole instructions; then push rdi; push rbp; push rbx; sub rsp, 4D8h.
        assert_eq!(REQUEST_CODE[..ENTRY], [0x41, 0x57, 0x41, 0x56, 0x56]);
        assert_eq!(
            REQUEST_CODE[ENTRY..15],
            [0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0xD8, 0x04, 0x00, 0x00]
        );
        // mov r14, [rcx + 10h]; mov rsi, rcx; mov ecx, [r14 + 9Ch]: the task's ped and that ped's entity id.
        assert_eq!(REQUEST_CODE[15..18], [0x4C, 0x8B, 0x71]);
        assert_eq!(u64::from(REQUEST_CODE[18]), TASK_PED);
        assert_eq!(
            u64::from(u32::from_le_bytes(REQUEST_CODE[25..29].try_into().unwrap())),
            PED_ENTITY_ID
        );
        let field = |code: &[u8], at: usize| {
            u64::from(u32::from_le_bytes(code[at..at + 4].try_into().unwrap()))
        };
        assert_eq!(field(&REQUEST_THING_CODE, 2), TASK_THING);
        assert_eq!(field(&REQUEST_SWITCHES_CODE, 2), TASK_SWITCHES);
        assert_eq!(
            u32::from_le_bytes(REQUEST_SWITCHES_CODE[8..12].try_into().unwrap()),
            MOVING_SWITCHES
        );
        assert_eq!(field(&REQUEST_POINT_CODE, 2), TASK_SWITCHES);
        assert_eq!(u32::from(REQUEST_POINT_CODE[6]), POINT_SWITCH);
        assert_eq!(
            REQUEST_POINT + 13 + field(&REQUEST_POINT_CODE, 9),
            REQUEST_POINT_READ,
            "with the point switch the point is read"
        );
        assert_eq!(field(&REQUEST_POINT_READ_CODE, 4), TASK_POINT);
        assert!(
            REQUEST_THING > REQUEST && REQUEST_POINT_READ < REQUEST + 0x400,
            "all of it in the one function"
        );

        // test byte [rcx + 1F1h], 80h: the second byte of the move's switches, so 8000h.
        assert_eq!(field(&CALLED_OFF_CODE, 2), MOVE_SWITCHES + 1);
        assert_eq!(u32::from(CALLED_OFF_CODE[6]) << 8, KEPT_SWITCH);
        // sub rsp, 38h; test byte [rcx + 1F0h], 20h
        assert_eq!(field(&AWAY_FROM_CODE, 6), MOVE_SWITCHES);
        assert_eq!(u32::from(AWAY_FROM_CODE[10]), POINT_SWITCH);
        assert!(!known(0), "nothing is hooked where the code cannot be read");
    }

    #[test]
    fn the_kinds_and_behaviours_are_the_games_hashes_of_their_lower_case_names() {
        use crate::garage::joaat;
        for (hash, word) in KINDS {
            assert_eq!(joaat(word), hash, "{word}");
        }
        assert_eq!(kind_name(DIVE), "dive");
        assert_eq!(
            kind_name(0x1234_5678),
            "0x12345678",
            "a kind without a name here is shown as its number"
        );
        for (hash, word) in [
            (0x4C53_9CD1, "combatdive"),
            (0xB65C_BA9D, "locomotion"),
            (0x2E90_C5D5, "jump"),
            (0xAA48_96AA, "fall"),
            (0x20CD_A4A9, "climb"),
            (0x38DB_99AC, "dropdown"),
            (0x62D0_4E19, "behaviorfullbody"),
            (0x1A10_B2A1, "transport"),
        ] {
            assert_eq!(joaat(word), hash, "{word}");
            assert!(NAMES.iter().any(|n| n.0 == hash));
        }
        assert_eq!(name(0x1A53_E8E4), "ladder");
        assert_eq!(
            name(0x1234_5678),
            "0x12345678",
            "a behaviour without a name here is shown as its number"
        );
    }

    #[test]
    fn the_hooks_run_the_replaced_pushes_go_back_and_touch_only_the_players_own_during_a_try() {
        let back = 0x1122_3344_5566_7788u64;
        for (_, entry, handler) in hooks() {
            let replaced = entry.to_le_bytes();
            let t = trampoline(handler, &replaced[..ENTRY], back);
            assert_eq!(t[t.len() - 8..], back.to_le_bytes());
            assert_eq!(
                t[t.len() - 14..t.len() - 8],
                [0xff, 0x25, 0, 0, 0, 0],
                "jmp [rip]: the address right after it"
            );
            assert_eq!(
                t[t.len() - 14 - ENTRY..t.len() - 14],
                replaced[..ENTRY],
                "the pushes, after everything is put back"
            );
            // Seven pushes on the eight bytes of the return address, then 20h: the stack is even for the call.
            assert_eq!(
                t[..11],
                [
                    0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53
                ]
            );
            assert_eq!(t[11..15], [0x48, 0x83, 0xec, 0x20]);
            assert_eq!(t[17..25], (handler as usize as u64).to_le_bytes());
        }
        assert_eq!(hooks()[0].1.to_le_bytes(), PICK_CODE[..8]);
        assert_eq!(hooks()[1].1.to_le_bytes(), REQUEST_CODE[..8]);

        let mut ped = [0u32; 0x28];
        ped[(PED_ENTITY_ID / 4) as usize] = 7;
        let mut moving = vec![0u64; MOVE_SIZE / 8];
        moving[(MOVE_PED / 8) as usize] = ped.as_ptr() as u64;
        moving[(MOVE_TO_PICK / 8) as usize] = 1;
        moving[(MOVE_SWITCHES / 8) as usize] = 0x2004;
        let mut task = vec![0u64; 0x288 / 8];
        task[(TASK_PED / 8) as usize] = ped.as_ptr() as u64;
        task[(TASK_THING / 8) as usize] = 0x0123_4567;
        task[(TASK_SWITCHES / 8) as usize] = 0x4080;
        let seen = || {
            (
                ASKED_TIMES.load(Ordering::Relaxed),
                CAME.load(Ordering::Relaxed),
                SET.load(Ordering::Relaxed),
                IN_HOOK.load(Ordering::SeqCst),
            )
        };

        // No try: the hooks touch nothing, whatever they are handed.
        assert_eq!(WHO.load(Ordering::Relaxed), 0);
        for handler in [on_pick, on_request] {
            handler(0);
            handler(0x10);
        }
        on_pick(moving.as_mut_ptr() as u64);
        on_request(task.as_mut_ptr() as u64);
        assert_eq!(seen(), (0, 0, 0, 0));
        // A try for someone else: a move and a task whose ped has another id are left alone.
        WHO.store(9, Ordering::Relaxed);
        on_pick(moving.as_mut_ptr() as u64);
        on_request(task.as_mut_ptr() as u64);
        assert_eq!(seen(), (0, 0, 0, 0));
        assert_eq!(
            (
                moving[(MOVE_SWITCHES / 8) as usize],
                task[(TASK_SWITCHES / 8) as usize],
                task[(TASK_THING / 8) as usize]
            ),
            (0x2004, 0x4080, 0x0123_4567)
        );

        // The player's own task: no thing, the point, the switches asked for.
        for (kept, value) in POINT.iter().zip([1.5f32, -2.5, 30.0]) {
            kept.store(value.to_bits(), Ordering::Relaxed);
        }
        WHO.store(7, Ordering::Relaxed);
        on_request(task.as_mut_ptr() as u64);
        assert_eq!(task[(TASK_THING / 8) as usize] as u32, NO_THING);
        assert_eq!(task[(TASK_SWITCHES / 8) as usize] as u32, 0x80A8);
        let point: [f32; 4] = unsafe {
            (task.as_ptr() as *const u8)
                .add(TASK_POINT as usize)
                .cast::<[f32; 4]>()
                .read_unaligned()
        };
        assert_eq!(point, [1.5, -2.5, 30.0, 0.0]);
        assert_eq!(
            (
                ASKED_TIMES.load(Ordering::Relaxed),
                CAME_WITH.load(Ordering::Relaxed)
            ),
            (1, 0x4080)
        );
        // The player's own move, still to be picked: the dive is named and the other switches stay.
        on_pick(moving.as_mut_ptr() as u64);
        assert_eq!(moving[(MOVE_SWITCHES / 8) as usize], 0x2008);
        assert_eq!(
            (CAME.load(Ordering::Relaxed), SET.load(Ordering::Relaxed)),
            (1, 1)
        );
        // Already a dive, or already picked: only looked at.
        on_pick(moving.as_mut_ptr() as u64);
        moving[(MOVE_TO_PICK / 8) as usize] = 0;
        moving[(MOVE_SWITCHES / 8) as usize] = 0x2004;
        on_pick(moving.as_mut_ptr() as u64);
        assert_eq!(moving[(MOVE_SWITCHES / 8) as usize], 0x2004);
        assert_eq!(
            (CAME.load(Ordering::Relaxed), SET.load(Ordering::Relaxed)),
            (3, 1)
        );
        let (first, last) = SHOTS.lock().unwrap().unwrap();
        assert_eq!(
            (first.switches, first.to_pick, last.switches, last.to_pick),
            (0x2004, 1, 0x2004, 0)
        );
        assert!(
            last.told().starts_with(
                "switches 0x2004, marks 0x0, kind 0x00000000, away from the thing 0x0"
            ),
            "{}",
            last.told()
        );

        WHO.store(0, Ordering::Relaxed);
        for kept in [&ASKED_TIMES, &CAME_WITH, &CAME, &SET] {
            kept.store(0, Ordering::Relaxed);
        }
        *SHOTS.lock().unwrap() = None;
    }
}
