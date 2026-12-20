// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! Prone. On foot the game knows three stances (standing, crouching, prone) and has one script call that asks a
//! ped's motion for any of them; its own scripts only ever ask for the first two. This asks for the third and leaves
//! the rest to the game: its own way down, its own crawl, its own way up. Nothing is animated from here.
//!
//! From standing the way down is a crouch first and prone from there: asked for prone straight from standing, the
//! game lies down its own way only some of the time and otherwise puts the body on the ground with no animation
//! (see `frame`).
//!
//! The game stands a prone ped up again as soon as it holds an item that is not marked as usable lying down.
//! "Weapons while prone" answers that one check with yes while the player is prone, so that what the game then does
//! with a gun (aim, fire, reload) can be tried. It changes the running game's memory only and is undone on getting up.
//!
//! What was asked, what the game answered and what the ped did meanwhile all go to the log, so that a play session
//! shows what works instead of a guess.

use crate::hotkey::{
    PAD_A, PAD_B, PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP, PAD_L3, PAD_LB,
    PAD_MUTE, PAD_PS, PAD_R3, PAD_RB, PAD_X, PAD_Y,
};
use crate::lang::tr;
use crate::scriptthread::{GET_ENTITY_COORDS, PLAYER_PED_ID, native};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// (ped, stance, instant): asks the ped's motion for a stance. Unnamed in the native lists; read from the game's code.
const SET_STANCE: u64 = 0xD1E1_C64D_F6DE_A04F;
/// (clip set hash): asks the game to stream a movement clip set. A different channel from an animation dictionary.
const REQUEST_CLIP_SET: u64 = 0x857D_FED9_1089_EE4A;
const HAS_CLIP_SET_LOADED: u64 = 0x25E3_3C4D_E0DC_2949;
/// (ped) -> how the game is blending the ped's move, the number it uses to pick a walk or a run.
const GET_PED_DESIRED_MOVE_BLEND_RATIO: u64 = 0x357A_EC12_7AE8_2B59;
/// () -> the aim camera is up.
const IS_AIM_CAM_ACTIVE: u64 = 0x46F6_1F88_9670_BA90;
/// (ped, state hash, reset, update at once, camera first) -> whether the game took the movement state.
const FORCE_PED_MOTION_STATE: u64 = 0xB0A8_F235_0D76_9A2F;
/// (entity, dictionary, clip, flags) -> the entity is playing that clip. Bit 0 of the flags has to be set.
const IS_ENTITY_PLAYING_ANIM: u64 = 0x593B_6EB7_211B_62A3;
/// Lie-down dictionaries, then the short names, then the parent set. The log's `clips` letters are this order:
/// y when that name is loaded as a clip set, n when it is not.
const CLIP_SETS: [&str; 9] = [
    "gameplay@locomotion@male_generic@normal@prone@transition@on_foot_to_prone",
    "gameplay@locomotion@male_generic@normal@prone@transition@walk_to_prone_walk",
    "gameplay@locomotion@male_generic@normal@prone@transition@run_to_prone_run",
    "gameplay@locomotion@male_generic@normal@prone@transition@crouch_to_prone",
    "on_foot_to_prone",
    "walk_to_prone_walk",
    "run_to_prone_run",
    "crouch_to_prone",
    "clip_male_generic",
];
const PLAYING: [(&str, &str); 4] = [
    (
        "gameplay@locomotion@male_generic@normal@prone@transition@on_foot_to_prone",
        "idle_transition",
    ),
    (
        "gameplay@locomotion@male_generic@normal@prone@transition@crouch_to_prone",
        "idle_transition",
    ),
    (
        "gameplay@locomotion@male_generic@normal@prone@transition@walk_to_prone_walk",
        "transition_l",
    ),
    (
        "gameplay@locomotion@male_generic@normal@prone@transition@run_to_prone_run",
        "transition_l",
    ),
];
/// (ped) -> the stance the ped is in now.
const GET_STANCE: u64 = 0xC70D_6084_0447_3FE8;
const STANDING: u64 = 0;
const CROUCHING: u64 = 1;
const PRONE: u64 = 2;
pub(crate) const STANCES: [&str; 6] = [
    "standing",
    "crouching",
    "prone",
    "diving",
    "swimming",
    "none",
];

const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
const GET_PLAYER_INDEX: u64 = 0x26A8_372B_B81C_7A4F;
const IS_PED_ON_FOOT: u64 = 0x4C80_A64D_FE01_1982;
const IS_PED_RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688;
const IS_PED_SWIMMING: u64 = 0xED6A_4B3D_621C_D89C;
const IS_PED_FALLING: u64 = 0x0E3B_205C_046D_5EFD;
const IS_PED_DEAD_OR_DYING: u64 = 0x7736_AFC7_CCE8_2124;
const IS_PED_ARMED: u64 = 0xF5C1_568E_3496_F097;
const GET_HELD_WEAPON: u64 = 0xA8FE_D254_7BDA_3A0F;
const IS_PLAYER_FREE_AIMING: u64 = 0xB41E_3162_6C90_6982;
const IS_PED_SHOOTING: u64 = 0x32F8_0E5E_CB9E_97D7;
/// For the log only (see `lab_state`). Both take the ped and answer yes or no.
const IS_PED_WEAPON_READY_TO_SHOOT: u64 = 0x0D0D_98B6_47F3_5D6B;
const IS_PED_CURRENT_WEAPON_HOLSTERED: u64 = 0x272E_FAD1_4226_3DCA;

/// Names a motion type might have, for the log: the game holds the hashes only.
const SET_NAMES: [&str; 40] = [
    "normal",
    "combat",
    "ready",
    "cautious",
    "casual",
    "action",
    "stealth",
    "injured",
    "drunk",
    "default",
    "relaxed",
    "alert",
    "injured_prone",
    "downed",
    "cover",
    "searching",
    "sidling",
    "carry",
    "emotion",
    "robbery",
    "handcuffed",
    "terrain",
    "evasion",
    "special",
    "prone",
    "crouch",
    "crouching",
    "standing",
    "aiming",
    "strafing",
    "strafe",
    "weapon",
    "armed",
    "unarmed",
    "onfoot",
    "on_foot",
    "generic",
    "player",
    "sprint",
    "swimming",
];
const IS_PED_RELOADING: u64 = 0x739B_A6AE_DB4E_FF39;
/// (pad, action, value): the game reads this value for the action in its next frame, as if the button were held.
const SET_CONTROL_VALUE_NEXT_FRAME: u64 = 0x045C_4FA1_175D_A798;
/// The aim action, as the game's own scripts name it (the hash of `input_aim`).
const INPUT_AIM: u64 = 0xF84F_A74F;
/// The reload action (the hash of `input_reload`; it stands in the game's table of actions beside the aim action).
const INPUT_RELOAD: u64 = 0xE30C_D707;
const IS_CONTROL_PRESSED: u64 = 0x6A8D_A5B5_0C5D_E432;
/// (pad, action, related actions too): the game reads the action as not held for this frame. Its script calls
/// read it so as well, which is why the button itself is watched while this is in force.
const DISABLE_CONTROL_ACTION: u64 = 0xF863_0943_0166_4992;
/// (ped) -> asked: the ped's weapon is asked to reload, as its own code asks when the clip is empty. The handler in
/// this build takes the ped alone and sets one request flag on the ped's weapons if the weapon in hand can reload.
const MAKE_PED_RELOAD: u64 = 0x0081_04EC_861E_1AEE;
/// (ped, weapon) -> rounds a full clip holds.
const GET_MAX_AMMO_IN_CLIP: u64 = 0x1576_9D05_5C72_3003;
/// Buttons the reload action may be on. Which one it is is learned by watching the action and the buttons together.
const RELOAD_BUTTONS: u32 = PAD_A
    | PAD_B
    | PAD_X
    | PAD_Y
    | PAD_LB
    | PAD_RB
    | PAD_DPAD_UP
    | PAD_DPAD_DOWN
    | PAD_DPAD_LEFT
    | PAD_DPAD_RIGHT;
/// The button the reload action has been seen to be on; 0 until seen.
static RELOAD_BUTTON: AtomicU32 = AtomicU32::new(0);
/// (ped, out count, item id) -> found: rounds in the clip of an item the ped carries. Its handler in this build
/// writes four bytes to the count, reads sixteen of the id, and takes an all-zero id as the weapon in hand.
const GET_AMMO_IN_CLIP_BY_ITEM: u64 = 0x767F_0AE9_9870_FF7A;
/// The fire action (the hash of `input_attack`).
const INPUT_ATTACK: u64 = 0x07CE_1E61;
/// (pad, action) -> how far the action's control is pressed, 0 to 1.
const GET_CONTROL_NORMAL: u64 = 0xACD8_4A9C_13C3_6472;
/// The fire action counts as wanted from this far in. The triggers are not among the buttons the trainer is shown,
/// so the action is read from the game; a trigger is felt here on its way down, before the game fires.
const TRIGGER_FELT: f32 = 0.1;
/// (weapon) -> yes or no, each: what kind of weapon it is. The handlers in this build take the weapon alone.
const IS_WEAPON_A_GUN: u64 = 0x1142_46A2_8FA4_1D68;
const IS_WEAPON_PISTOL: u64 = 0xCE11_2549_2239_B0A1;
const IS_WEAPON_REVOLVER: u64 = 0xA57D_CD44_3DED_0E2F;
const IS_WEAPON_RIFLE: u64 = 0x8140_3BDF_F57D_CE84;
const IS_WEAPON_SNIPER: u64 = 0x7BFB_8D1A_9529_9AB7;
const IS_WEAPON_SHOTGUN: u64 = 0xB131_6A2A_38AC_79E8;
const IS_WEAPON_TWO_HANDED: u64 = 0x130C_62FE_FAA9_162D;
/// The actions a click of the right stick may be read as while aiming. The first is the one kept from the game
/// while lying (the closer aim has no lying pose: the arms take a standing one); all are watched, to show in the
/// log which one the click really is.
const INPUT_ACCURATE_AIM: u64 = 0x406A_DFAE;
const ZOOMS: [(u64, &str); 5] = [
    (INPUT_ACCURATE_AIM, "input_accurate_aim"),
    (0x7ABC_6A66, "input_sniper_zoom"),
    (0xA5BD_CD3C, "input_sniper_zoom_in_only"),
    (0x6BE9_C207, "input_sniper_zoom_in_secondary"),
    (0x5329_6B75, "input_inspect_zoom"),
];
const IS_CONTROL_JUST_PRESSED: u64 = 0xE224_B6D0_A7FB_E8EF;
/// (ped) -> yes or no, each: what the game's movement for the ped is like right now (its readier way of moving
/// after a fight or a shot, by two of its own tests; moving while facing a target). Asked for the log only.
const IS_PED_USING_ACTION_MODE: u64 = 0x2F7A_08BA_FF18_CB97;
const IS_PED_USING_ACTION_MODE_2: u64 = 0x518E_D3FC_144D_F729;
const IS_PED_STRAFING: u64 = 0xD21B_81F6_1BA4_80DD;

/// `toggles::NAMES` index of the free camera (private there); a test keeps the two in step.
const FREE_CAMERA: usize = 35;

/// The game's "may this ped lie down with what it holds" check (build 1.0.2.1): `mov edx, 26h; xor r8d, r8d; jmp`
/// into its item walk, called from one place only, the prone test. Changed only when all of it reads exactly so.
const ITEM_CHECK: u64 = 0x0077_D0E0;
const ITEM_CHECK_GAME: [u8; 13] = [
    0xBA, 0x26, 0x00, 0x00, 0x00, 0x45, 0x31, 0xC0, 0xE9, 0xB3, 0xFB, 0xFF, 0xFF,
];
/// `mov al, 1; ret`. Bytes 5 to 7 stay the game's: a thread that had already run the first instruction goes on
/// through code that is still whole.
const ITEM_CHECK_YES: [u8; 8] = [0xB0, 0x01, 0xC3, 0x90, 0x90, 0x45, 0x31, 0xC0];
const ITEM_CHECK_CALLER: u64 = 0x0077_D083;
const ITEM_CHECK_CALL: [u8; 7] = [0xE8, 0x58, 0x00, 0x00, 0x00, 0x84, 0xC0];

/// A test the game makes before a ped uses the item in its hand (build 1.0.2.1). It answers no for a ped that is
/// prone, going prone or leaving it, unless the ped is in first person: `call <in first person>; test al, al;
/// jne <rest of the test>` and then the three prone checks. Seen in play: held prone, a gun does nothing in third
/// person and fires in first person; this test is the likely reason, not a proven one. Open, the `jne` is a `jmp`:
/// prone is passed as first person is.
const USE_CHECK: u64 = 0x00C7_B0E0;
const USE_CHECK_GAME: [u8; 24] = [
    0x89, 0xE9, 0x49, 0x89, 0xC7, 0xE8, 0x86, 0xC6, 0x59, 0xFF, 0x84, 0xC0, 0x75, 0x40, 0x4C, 0x89,
    0xF9, 0xBA, 0x02, 0x00, 0x00, 0x00, 0xE8, 0x85,
];
const USE_JUMP: usize = 12;
const USE_JUMP_GAME: u8 = 0x75;
const USE_JUMP_ALWAYS: u8 = 0xEB;
static USE_OPEN: AtomicBool = AtomicBool::new(false);
static USE_SEEN: AtomicBool = AtomicBool::new(false);

const TWICE_WITHIN: Duration = Duration::from_millis(400);
const SETTLE: Duration = Duration::from_millis(45);
/// The buttons of a choice also do their own thing in the game, and L3 does it when it is let go (crouch or stand
/// up). Prone is asked for this long after the last of them is up, so that it comes after that and is not undone by it.
const AFTER_LET_GO: Duration = Duration::from_millis(120);
/// Held this long, L3 is the game's own rest and no longer a press.
const HELD_TOO_LONG: Duration = Duration::from_millis(500);
/// With the crouch button among the prone buttons: how long after they were last seen down together the crouch
/// that button asks for is kept from the game (it asks as the button comes up).
const CHORD_KEEPS_CROUCH_OUT_MS: u64 = 600;
/// While going down: how soon and how often prone is asked for again when the game wants another stance instead.
const ASK_AGAIN_AFTER: Duration = Duration::from_millis(150);
/// From standing: how long the crouch that comes first may take before prone is asked for anyway.
const CROUCH_WITHIN: Duration = Duration::from_millis(900);
const MOST_ASKS: u8 = 4;
/// How often the game's own prone test is asked while the probe watches.
#[cfg(feature = "experiments")]
const TEST_EVERY: Duration = Duration::from_millis(100);
/// The aim given ahead of a reload is given back if no reload begins within the first, and never kept longer than
/// the second, whatever the game reports.
const RELOAD_AIM_WAIT: Duration = Duration::from_millis(2500);
const RELOAD_AIM_AT_MOST: Duration = Duration::from_secs(8);
/// A reload button press that was caught: how long the game is left to settle in the aim before the reload is asked
/// for, how often it is asked for again, and how long a reload is waited for before the aim is given back.
const AIM_SETTLES: Duration = Duration::from_millis(120);
const ASK_RELOAD_EVERY: Duration = Duration::from_millis(200);
const CAUGHT_WAIT: Duration = Duration::from_millis(900);
/// A long gun fired while lying and not aiming: how long the aim is kept after the trigger is let go, so that it
/// stays between single shots.
const TRIGGER_AIM_LINGERS: Duration = Duration::from_millis(700);
#[cfg(feature = "experiments")]
const CALLS_EVERY: Duration = Duration::from_millis(250);
const RETRY_AFTER: Duration = Duration::from_millis(1500);
/// Asked for prone straight from standing, how long the old builds waited before "at once". "At once" is not used on the way down now.
const STRAIGHT_WAIT: Duration = Duration::from_millis(1400);
/// The pace on the way down is taken over this long from the moment prone is asked for.
const PACE_OVER: Duration = Duration::from_millis(100);
const GIVE_UP_AFTER: Duration = Duration::from_secs(3);
const SAY_EVERY: Duration = Duration::from_secs(5);

static WANT: AtomicBool = AtomicBool::new(false);
/// Hide aim and fire during a lie-down and a get-up. On by default.
static HOLD_FIRE: AtomicBool = AtomicBool::new(true);
static WEAPONS: AtomicBool = AtomicBool::new(false);
/// From standing, prone is asked for straight, with no crouch first (`prone_straight=1` in the settings file; no
/// row in the menu: it is there to look into what the game's own way down from standing depends on).
static STRAIGHT: AtomicBool = AtomicBool::new(false);
static GATED: AtomicBool = AtomicBool::new(false);
/// F3: free in the game, in Larp and in this menu.
pub static KEY: AtomicU16 = AtomicU16::new(0x72);
static PAD: AtomicUsize = AtomicUsize::new(1);

/// (buttons, pressed twice rather than held together, name). Buttons are named as on both kinds of controller: the
/// bottom face button is Cross on one and A on the other, the left one Square and X.
pub const PADS: [(u32, bool, &str); 7] = [
    (0, false, "Off"),
    (PAD_A | PAD_L3, false, "Cross (A) + L3"),
    (PAD_X | PAD_L3, false, "Square (X) + L3"),
    (PAD_L3, true, "L3 twice"),
    (PAD_LB | PAD_RB, false, "LB + RB"),
    (PAD_MUTE, false, "Mute button (DualSense)"),
    (PAD_PS, false, "PS button (DualSense)"),
];
/// The DualSense's own two buttons: the game does nothing with them, so a choice of one flips prone as the button
/// goes down, and the pad is read for them (`dualsense.rs`) only while such a choice is made.
const OWN: u32 = PAD_MUTE | PAD_PS;

/// Whether the chosen buttons are the DualSense's own, which the trainer has to read from the pad itself.
pub fn wants_dualsense() -> bool {
    PADS[pad_choice()].0 & OWN != 0
}
/// Buttons that turn a choice into something else: L3 + R3 is the game's focus, the others are chords of this menu.
const NOT_ALONE: u32 =
    PAD_R3 | PAD_LB | PAD_RB | PAD_DPAD_UP | PAD_DPAD_DOWN | PAD_DPAD_LEFT | PAD_DPAD_RIGHT;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Up,
    /// `straight`: asked for prone from standing with no crouch first.
    Down {
        since: Instant,
        asked: Instant,
        asks: u8,
        retried: bool,
        straight: bool,
    },
    Prone,
    Rising {
        since: Instant,
    },
    /// The count has left prone. Presses wait here until the settle time has passed.
    Settle {
        since: Instant,
    },
}

struct State {
    phase: Phase,
    from: u64,
    tally: Tally,
    watch: Watch,
    reload_aim: ReloadAim,
    trigger_aim: TriggerAim,
    /// The weapon last looked at, and whether it is a long gun.
    kind: (u32, bool),
    /// The right stick was down in the last frame.
    stick_was: bool,
    /// The way down now under way, for the log.
    entry: Option<Entry>,
    flags: Flags,
    shots: Vec<Shot>,
    /// When this way down began.
    mark: Option<Instant>,
    /// Milliseconds from `mark` until prone itself was asked for.
    prone_at_ms: Option<u64>,
    /// Milliseconds from `mark` until prone was asked for with the at-once argument.
    instant_ms: Option<u64>,
    prone_asks: u8,
    lab_open: bool,
    /// When the player was last fully up, for the next ask line.
    last_up: Option<Instant>,
    /// Last time a shot was seen, and last time the game reported aiming. Kept across getting up.
    last_shot: Option<Instant>,
    last_aim: Option<Instant>,
    /// The stand that is under way.
    up_mark: Option<Instant>,
    up_asks: u8,
    up_forced: bool,
    up_stuck_said: bool,
    up_samples: Vec<(u64, u8)>,
    up_open: bool,
    up_frames: u8,
    up_sent: bool,
    up_last: Option<Instant>,
    /// 0 none, 1 the reload aim hold, 2 the long-gun trigger aim hold. Taken before those holds are let go.
    aim_hold: u8,
    /// A press that arrived during a move. `true` means lie down.
    pending: Option<bool>,
    pending_at: Option<Instant>,
    /// When the move now under way started.
    move_at: Option<Instant>,
    /// When the count became prone, for the short settle before a stand is allowed.
    lie_at: Option<Instant>,
    /// The stick is being pressed forward for a get-up.
    stick_on: bool,
    stick_at: Option<Instant>,
    stick_from: Option<[f32; 3]>,
    stick_at_last: Option<[f32; 3]>,
    /// The press settle after the count reached prone has been logged.
    lie_press_done: bool,
    /// Last trigger line, so the log gets changes only.
    trigger_line: String,
    /// Last count and wanted, so the log gets changes only.
    read_line: String,
    /// The "still down, not giving up" line has been written for this lie-down.
    give_noted: bool,
    /// The "press kept" line has been written for this lie-down.
    press_noted: bool,
    /// A shot has been seen since the game started, prone or not.
    shot_seen: bool,
    /// The game's motion types, read once; and why not, said once.
    types: Vec<crate::prone_probe::MotionType>,
    types_said: bool,
    /// The second look at the motion has been written for this lie-down.
    mid_noted: bool,
}

/// How the current way down asks. Lives beside the phase so the phase itself stays what the released code matches on.
struct Flags {
    direct: bool,
    fallback: bool,
    retries: bool,
    burst: u8,
    /// Milliseconds after the crouch ask at which prone is asked for anyway. `None` is the released wait.
    prone_after_ms: Option<u64>,
    prone_if_crouch: bool,
    way: u8,
    /// Straight was asked. If the game's count becomes crouching, ask for prone from that crouch.
    yield_on_crouch: bool,
    yielded: bool,
    /// `straight`, `crouch` or `prone`, and why, for the ask line.
    branch: &'static str,
    why: &'static str,
}

impl Flags {
    const fn released() -> Self {
        Flags {
            direct: false,
            fallback: false,
            retries: true,
            burst: 0,
            prone_after_ms: None,
            prone_if_crouch: false,
            way: 0,
            yield_on_crouch: false,
            yielded: false,
            branch: "off",
            why: "none",
        }
    }
}

/// One sample from the start of a way down, for the lab line.
struct Shot {
    ms: u64,
    stance: u8,
}

/// One way down: when and where prone was asked for, how fast the player was moving then, and whether a crouch
/// came first.
#[derive(Clone, Copy)]
struct Entry {
    at: Instant,
    from: Option<[f32; 3]>,
    pace: Option<f32>,
    /// The player was seen crouching on the way down.
    crouched: bool,
}

/// What the player's movement is like as prone is asked for, of the things that stay as they are for a while. For
/// the log: the game's own way down from standing comes in runs of tries that work and runs that do not, so it
/// depends on something of this kind, not yet known.
fn manner(ped: [u64; 2]) -> String {
    let [mode, mode_2, strafing] = [
        IS_PED_USING_ACTION_MODE,
        IS_PED_USING_ACTION_MODE_2,
        IS_PED_STRAFING,
    ]
    .map(|test| u8::from(yes(test, &ped)));
    format!(
        "action mode {mode} / {mode_2}, strafing {strafing}, first person {}",
        u8::from(crate::toggles::FIRST_PERSON_ON.load(Ordering::Relaxed))
    )
}

/// Metres over the ground between two places.
fn over_ground(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Asked for prone straight from standing, the game still counts the player as standing. Seen in play, standing
/// still: the body is on the ground at once, with no animation, and the game's count never follows; so it is told
/// to switch at once, which then shows nothing.
fn straight_failed(straight: bool, stance: Option<u64>, waited: Duration) -> bool {
    straight && stance == Some(STANDING) && waited > STRAIGHT_WAIT
}

/// The stance asked for first on the way down: from standing a crouch, with prone asked for once the game counts
/// the player as crouching; from anything else, and from standing when the straight way is chosen, prone itself.
fn first_stance(stance: Option<u64>, straight: bool) -> u64 {
    if stance == Some(STANDING) && !straight {
        CROUCHING
    } else {
        PRONE
    }
}

fn place(ped: [u64; 2]) -> Option<[f32; 3]> {
    native(GET_ENTITY_COORDS, &[ped[0], ped[1], 0]).map(|r| crate::scriptthread::to_v3(&r))
}

static STATE: Mutex<State> = Mutex::new(State {
    phase: Phase::Up,
    from: 0,
    tally: Tally::new(),
    watch: Watch::new(),
    reload_aim: ReloadAim::new(),
    trigger_aim: TriggerAim::new(),
    kind: (0, false),
    stick_was: false,
    entry: None,
    flags: Flags::released(),
    shots: Vec::new(),
    mark: None,
    prone_at_ms: None,
    instant_ms: None,
    prone_asks: 0,
    lab_open: false,
    last_up: None,
    last_shot: None,
    last_aim: None,
    up_mark: None,
    up_asks: 0,
    up_forced: false,
    up_stuck_said: false,
    up_samples: Vec::new(),
    up_open: false,
    up_frames: 0,
    up_sent: false,
    up_last: None,
    aim_hold: 0,
    pending: None,
    pending_at: None,
    move_at: None,
    lie_at: None,
    stick_on: false,
    stick_at: None,
    stick_from: None,
    stick_at_last: None,
    lie_press_done: false,
    trigger_line: String::new(),
    read_line: String::new(),
    give_noted: false,
    press_noted: false,
    shot_seen: false,
    types: Vec::new(),
    types_said: false,
    mid_noted: false,
});

/// What the probe saw last, so that the log gets what changed and not every frame.
/// The notes are a development recorder. The crouch hook does not use these fields.
struct Watch {
    #[cfg(feature = "experiments")]
    reads: Option<crate::prone_probe::Reads>,
    #[cfg(feature = "experiments")]
    asked: Option<crate::prone_probe::Asked>,
    #[cfg(feature = "experiments")]
    tested: Option<Instant>,
    #[cfg(feature = "experiments")]
    drained: Option<Instant>,
    #[cfg(feature = "experiments")]
    told: Vec<String>,
    hold_failed: bool,
    /// The count of kept-out crouches when this prone began, and the last count written down.
    #[cfg(feature = "experiments")]
    kept_out: Option<(u32, u32)>,
}

impl Watch {
    const fn new() -> Self {
        Watch {
            #[cfg(feature = "experiments")]
            reads: None,
            #[cfg(feature = "experiments")]
            asked: None,
            #[cfg(feature = "experiments")]
            tested: None,
            #[cfg(feature = "experiments")]
            drained: None,
            #[cfg(feature = "experiments")]
            told: Vec::new(),
            hold_failed: false,
            #[cfg(feature = "experiments")]
            kept_out: None,
        }
    }

    /// `last`: prone is over, everything is written down once more whether it changed or not.
    /// Public build: the probe's log notes are not compiled, and nothing here is asked of the game.
    fn step(&mut self, now: Instant, last: bool) {
        #[cfg(not(feature = "experiments"))]
        {
            let _ = (self, now, last);
            return;
        }
        #[cfg(feature = "experiments")]
        {
            use crate::prone_probe as probe;
            if !probe::watching() {
                return;
            }
            let kept = probe::kept_out_so_far();
            let (began, said) = *self.kept_out.get_or_insert((kept, kept));
            if kept != said && (said == began || last) {
                crate::note!(
                    "prone: kept out the game's crouch {} time(s) this time down{}",
                    kept.wrapping_sub(began),
                    if said == began {
                        " (the first; the rest is counted at the end)"
                    } else {
                        ""
                    }
                );
                self.kept_out = Some((began, kept));
            }
            if last || self.drained.is_none_or(|t| now - t >= CALLS_EVERY) {
                self.drained = Some(now);
                for (what, times) in probe::calls() {
                    let new = !self.told.contains(&what);
                    if new && self.told.len() < 64 {
                        self.told.push(what.clone());
                    }
                    if new || last {
                        crate::note!(
                            "prone: probe: {what}, {times} time(s){}",
                            if new { "" } else { " in the last moments" }
                        );
                    }
                }
            }
            let reads = probe::reads();
            let changed = reads != self.reads;
            self.reads = reads;
            if let Some(r) = reads.filter(|_| changed || last) {
                crate::note!("prone: probe: {r}");
            }
            if changed || last || self.tested.is_none_or(|t| now - t >= TEST_EVERY) {
                self.tested = Some(now);
                let asked = probe::asked();
                let changed = asked != self.asked;
                self.asked = asked;
                if let Some(a) = asked.filter(|_| changed || last) {
                    crate::note!("prone: probe: {a}");
                }
            }
        }
    }
}

/// What the ped did while prone, for the log.
struct Tally {
    since: Option<Instant>,
    last: Option<Instant>,
    said: Option<Instant>,
    at: Option<[f32; 3]>,
    crawled: f32,
    armed: f32,
    aiming: f32,
    reloading: f32,
    shots: u32,
    weapon: u32,
    now: [bool; 4],
    told: ([bool; 3], u32, u32),
}

impl Tally {
    const fn new() -> Self {
        Tally {
            since: None,
            last: None,
            said: None,
            at: None,
            crawled: 0.0,
            armed: 0.0,
            aiming: 0.0,
            reloading: 0.0,
            shots: 0,
            weapon: 0,
            now: [false; 4],
            told: ([false; 3], 0, 0),
        }
    }

    fn step(&mut self, ped: [u64; 2], now: Instant) {
        let dt = self
            .last
            .replace(now)
            .map_or(0.0, |t| (now - t).as_secs_f32())
            .min(0.1);
        self.since.get_or_insert(now);
        if let Some(p) =
            native(GET_ENTITY_COORDS, &[ped[0], ped[1], 0]).map(|r| crate::scriptthread::to_v3(&r))
        {
            let d = self
                .at
                .replace(p)
                .map_or(0.0, |q| (p[0] - q[0]).hypot(p[1] - q[1]));
            if d < 2.0 {
                self.crawled += d;
            }
        }
        let armed = yes(IS_PED_ARMED, &[ped[0], ped[1], 7]);
        let aiming =
            native(GET_PLAYER_INDEX, &[]).is_some_and(|r| yes(IS_PLAYER_FREE_AIMING, &[r[0]]));
        let (reloading, shooting) = (yes(IS_PED_RELOADING, &ped), yes(IS_PED_SHOOTING, &ped));
        if shooting && !self.now[3] {
            self.shots += 1;
        }
        self.weapon = native(GET_HELD_WEAPON, &ped).map_or(0, |r| r[0] as u32);
        for (on, sum) in [
            (armed, &mut self.armed),
            (aiming, &mut self.aiming),
            (reloading, &mut self.reloading),
        ] {
            if on {
                *sum += dt;
            }
        }
        self.now = [armed, aiming, reloading, shooting];
        let key = ([armed, aiming, reloading], self.weapon, self.shots);
        let since_said = self.said.map_or(Duration::MAX, |t| now - t);
        if since_said >= SAY_EVERY || (key != self.told && since_said >= Duration::from_secs(1)) {
            self.told = key;
            self.said = Some(now);
            crate::note!("prone: {}", self.line(now));
        }
    }

    fn line(&self, now: Instant) -> String {
        let [armed, aiming, reloading, _] = self.now;
        format!(
            "{:.1} s down, crawled {:.1} m; now armed={} weapon={:#010x} aiming={} reloading={}; so far armed {:.1} s, aiming {:.1} s, reloading {:.1} s, shots seen {}",
            self.since.map_or(0.0, |t| (now - t).as_secs_f32()),
            self.crawled,
            u8::from(armed),
            self.weapon,
            u8::from(aiming),
            u8::from(reloading),
            self.armed,
            self.aiming,
            self.reloading,
            self.shots
        )
    }
}

fn yes(id: u64, args: &[u64]) -> bool {
    native(id, args).is_some_and(|r| r[0] & 0xff != 0)
}

fn stance_name(s: Option<u64>) -> &'static str {
    s.map_or("unknown", |s| {
        STANCES.get(s as usize).copied().unwrap_or("unknown")
    })
}

fn carrying(ped: [u64; 2]) -> String {
    if yes(IS_PED_ARMED, &[ped[0], ped[1], 7]) {
        format!(
            "holding weapon {:#010x}",
            native(GET_HELD_WEAPON, &ped).map_or(0, |r| r[0] as u32)
        )
    } else {
        "unarmed".into()
    }
}

/// Why prone cannot be asked for right now, if anything.
fn blocked(ped: [u64; 2]) -> Option<&'static str> {
    use crate::toggles::{JETPACK, NOCLIP, is_on};
    if is_on(NOCLIP) || is_on(JETPACK) || is_on(FREE_CAMERA) {
        Some("noclip, fly or the free camera is on")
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
    } else if yes(IS_PED_FALLING, &ped) {
        Some("falling")
    } else {
        None
    }
}

fn head(b: &[u8]) -> u64 {
    u64::from_le_bytes(b[..8].try_into().unwrap())
}

/// What to do with the eight bytes at the item check, given the code read there and around it.
#[derive(PartialEq, Debug)]
enum Gate {
    /// Already as wanted.
    Same,
    Write(u64),
    /// Not the code this was written for: hands off.
    Unknown,
}

fn gate_plan(now: &[u8; 13], caller: Option<[u8; 7]>, open: bool) -> Gate {
    let (game, yes) = (head(&ITEM_CHECK_GAME), head(&ITEM_CHECK_YES));
    let want = if open { yes } else { game };
    if now[8..] != ITEM_CHECK_GAME[8..]
        || (head(now) != game && head(now) != yes)
        || caller != Some(ITEM_CHECK_CALL)
    {
        Gate::Unknown
    } else if head(now) == want {
        Gate::Same
    } else {
        Gate::Write(want)
    }
}

/// Opens or closes the item check. Does nothing unless the game's code there is byte for byte what this was written for.
fn gate(open: bool) {
    let base = crate::scriptthread::game_base();
    if base == 0 {
        return;
    }
    let at = base + ITEM_CHECK;
    let Some(now) = crate::mem::read::<[u8; 13]>(at) else {
        return;
    };
    match gate_plan(&now, crate::mem::read(base + ITEM_CHECK_CALLER), open) {
        Gate::Same => GATED.store(open, Ordering::Relaxed),
        Gate::Unknown => {
            if WEAPONS.swap(false, Ordering::Relaxed) || open {
                crate::note!(
                    "prone: the game's item check at {at:#x} is not the code this was written for ({now:02x?}); weapons while prone turned off, nothing changed"
                );
            }
        }
        Gate::Write(want) => {
            let ok = unsafe { crate::vmhook::store_code(at, want) };
            if ok {
                GATED.store(open, Ordering::Relaxed);
            } else if open {
                WEAPONS.store(false, Ordering::Relaxed);
            }
            crate::note!(
                "prone: item check {} (written: {ok})",
                if open {
                    "answers yes: held items no longer stand you up"
                } else {
                    "is the game's own again"
                }
            );
        }
    }
}

fn use_plan(now: &[u8; 24], open: bool) -> Gate {
    let want = if open { USE_JUMP_ALWAYS } else { USE_JUMP_GAME };
    let rest_is_known = now
        .iter()
        .zip(&USE_CHECK_GAME)
        .enumerate()
        .all(|(i, (a, b))| i == USE_JUMP || a == b);
    if !rest_is_known || (now[USE_JUMP] != USE_JUMP_GAME && now[USE_JUMP] != USE_JUMP_ALWAYS) {
        Gate::Unknown
    } else if now[USE_JUMP] == want {
        Gate::Same
    } else {
        let mut b: [u8; 8] = now[8..16].try_into().unwrap();
        b[USE_JUMP - 8] = want;
        Gate::Write(u64::from_le_bytes(b))
    }
}

/// Lets a prone ped use what it holds as the game lets one in first person, or puts the game's own test back.
/// Does nothing unless the game's code there is byte for byte what this was written for.
fn use_gate(open: bool) {
    let base = crate::scriptthread::game_base();
    if base == 0 || (!open && !USE_OPEN.load(Ordering::Relaxed) && USE_SEEN.load(Ordering::Relaxed))
    {
        return;
    }
    USE_SEEN.store(true, Ordering::Relaxed);
    let Some(now) = crate::mem::read::<[u8; 24]>(base + USE_CHECK) else {
        return;
    };
    match use_plan(&now, open) {
        Gate::Same => USE_OPEN.store(open, Ordering::Relaxed),
        Gate::Unknown => {
            if open {
                crate::note!(
                    "prone: the game's use-while-prone test is not the code this was written for ({now:02x?}); left alone"
                );
            }
        }
        Gate::Write(want) => {
            let ok = unsafe { crate::vmhook::store_code(base + USE_CHECK + 8, want) };
            if ok {
                USE_OPEN.store(open, Ordering::Relaxed);
            }
            crate::note!(
                "prone: use-while-prone test {} (written: {ok})",
                if open {
                    "passes a prone ped as it passes one in first person"
                } else {
                    "is the game's own again"
                }
            );
        }
    }
}

/// Seen in play: prone and firing without aiming, the game plays its standing reload, so the body stands up, reloads
/// and lies down again, though the stance stays prone throughout; with the aim button held the reload is done lying
/// down. Giving the aim once that reload has begun changes nothing: the reload is chosen when it begins. So the aim
/// button is held for the player ahead of it, as soon as the clip is empty, and let go when the reload is over.
/// Seen in play: the game takes the aim within a frame or two and begins its reload some 230 to 280 ms after the
/// clip is empty, so that is early enough; held any earlier, at the last rounds, the aim got in the way of firing.
/// A reload begun with the reload button, rounds left, is chosen in the frame of the press, and the aim given from
/// then on comes too late (seen in play: the body stands up all the same). So while the player lies armed and not
/// aiming, the game is kept from reading the reload action; a press of its button is caught here, the aim button is
/// held first, and once the game has settled in the aim the weapon is asked to reload. (Seen in play: holding the
/// reload action for the player instead, as the aim is held, starts no reload.) Which button the action is on is
/// learned by watching (see `reload_button`); until it is known nothing is kept from the game.
struct ReloadAim {
    /// Since when the player is made to aim.
    on: Option<Instant>,
    /// A reload has been seen since then.
    reloaded: bool,
    /// The clip count at which the aim was last given back with no reload seen; not given again at that count.
    spent: Option<u32>,
    was_reloading: bool,
    /// A reload began in the last step.
    began: bool,
    /// The game has reported the player as aiming since the aim was given.
    taken: bool,

    /// When the reload button was last seen held.
    pressed_at: Option<Instant>,
    /// The aim was given for a caught press of the reload button.
    caught: bool,
    /// When the weapon was last asked to reload for it.
    asked_at: Option<Instant>,
    /// Since when the game has reported the player as aiming.
    taken_at: Option<Instant>,
    /// The game read the reload action as held in the last frame; its button was down in the last frame.
    action_was: bool,
    button_was: bool,
}

/// What is known of the weapon in hand in one frame.
#[derive(Clone, Copy)]
struct Hand {
    armed: bool,
    aiming: bool,
    reloading: bool,
    clip: Option<u32>,
    /// The reload button went down in this frame, kept from the game.
    press: bool,
}

impl ReloadAim {
    const fn new() -> Self {
        ReloadAim {
            on: None,
            reloaded: false,
            spent: None,
            was_reloading: false,
            began: false,
            taken: false,
            pressed_at: None,
            caught: false,
            asked_at: None,
            taken_at: None,
            action_was: false,
            button_was: false,
        }
    }

    /// Whether the aim is to be given (`Some(true)`) or given back (`Some(false)`) now.
    fn step(&mut self, h: Hand, now: Instant) -> Option<bool> {
        if !h.armed || h.clip.is_some_and(|n| n > 0) {
            self.spent = None;
        }
        self.began = h.reloading && !self.was_reloading;
        self.was_reloading = h.reloading;
        match self.on {
            None => {
                let ahead = !h.reloading && h.clip == Some(0) && h.clip != self.spent;
                let caught = !h.reloading && !ahead && h.press;
                (h.armed && !h.aiming && (ahead || caught)).then(|| {
                    self.on = Some(now);
                    self.reloaded = false;
                    self.caught = caught;
                    self.asked_at = None;
                    self.taken = false;
                    self.taken_at = None;
                    true
                })
            }
            Some(since) => {
                let held = now - since;
                self.reloaded |= h.reloading;
                let idle = match self.caught {
                    true => self.reloaded || held > AIM_SETTLES + CAUGHT_WAIT,
                    false => {
                        self.reloaded || h.clip.is_some_and(|n| n > 0) || held > RELOAD_AIM_WAIT
                    }
                };
                (!h.armed || held > RELOAD_AIM_AT_MOST || (!h.reloading && idle)).then(|| {
                    if !self.reloaded && h.armed && !self.caught {
                        self.spent = h.clip;
                    }
                    self.on = None;
                    false
                })
            }
        }
    }

    /// A press was caught and no reload has come of it yet.
    fn holds_press(&self) -> bool {
        self.on.is_some() && self.caught && !self.reloaded
    }

    /// The weapon is to be asked to reload now, for a caught press: the game has settled in the aim.
    fn asks_reload(&mut self, now: Instant) -> bool {
        let due = self.holds_press()
            && self.taken_at.is_some_and(|t| now - t >= AIM_SETTLES)
            && self.asked_at.is_none_or(|t| now - t >= ASK_RELOAD_EVERY);
        if due {
            self.asked_at = Some(now);
        }
        due
    }
}

/// The button the reload action is on: the one button down, of those it may be on, as the action goes down.
fn reload_button(known: u32, rose: bool, buttons: u32) -> u32 {
    let down = buttons & RELOAD_BUTTONS;
    if rose && down.count_ones() == 1 {
        down
    } else {
        known
    }
}

/// Watches the reload action and the controller together, prone or not, to learn which button the action is on.
/// Not while a reload is being helped: then the action is held for the player, whatever the buttons are.
fn watch_reload_button(s: &mut State, now: Instant) {
    let held = native(IS_CONTROL_PRESSED, &[0, INPUT_RELOAD]).is_some_and(|r| r[0] & 0xff != 0);
    let rose = held && !s.reload_aim.action_was;
    s.reload_aim.action_was = held;
    if held {
        s.reload_aim.pressed_at = Some(now);
    }
    if rose && s.reload_aim.on.is_none() && !crate::padmenu::active() {
        let known = RELOAD_BUTTON.load(Ordering::Relaxed);
        let button = reload_button(known, rose, crate::hotkey::pad_buttons());
        if button != known {
            RELOAD_BUTTON.store(button, Ordering::Relaxed);
            crate::note!(
                "prone: the reload action is on controller button 0x{button:04x} (was 0x{known:04x})"
            );
        }
    }
}

fn reload_aimed(s: &mut State, ped: [u64; 2], now: Instant) {
    let [armed, aiming, reloading, _] = s.tally.now;
    let clip = if armed { clip(ped) } else { None };
    let given = s.reload_aim.on.map(|since| (now - since).as_millis());
    let button = if crate::padmenu::active() {
        0
    } else {
        RELOAD_BUTTON.load(Ordering::Relaxed)
    };
    // Armed, lying, not aiming, rounds in the clip: a press of the reload button now would stand the body up.
    let exposed = armed && !aiming && !reloading && button != 0 && clip.is_some_and(|n| n > 0);
    // The button is watched whether exposed or not, so that one held through a reload is not taken for a new press.
    let down = armed && button != 0 && crate::hotkey::pad_buttons() & button != 0;
    let mut press = exposed && s.reload_aim.on.is_none() && down && !s.reload_aim.button_was;
    s.reload_aim.button_was = down;
    if press {
        let full = native(
            GET_MAX_AMMO_IN_CLIP,
            &[ped[0], ped[1], u64::from(s.tally.weapon)],
        )
        .map(|r| r[0] as u32);
        press = !full.is_some_and(|full| full > 0 && clip.is_some_and(|n| n >= full));
        crate::note!(
            "prone: reload button pressed while not aiming (clip {clip:?} of {full:?}); {}",
            if press {
                "kept from the game: the aim button is held first"
            } else {
                "nothing to reload"
            }
        );
    }
    let turn = s.reload_aim.step(
        Hand {
            armed,
            aiming,
            reloading,
            clip,
            press,
        },
        now,
    );
    if s.reload_aim.began {
        let pressed = s.reload_aim.pressed_at.map(|t| (now - t).as_millis());
        match given {
            Some(ms) => crate::note!(
                "prone: reload began {ms} ms after the aim was given (clip {clip:?}, the game reporting the player aiming: {aiming}; the game last read the reload button held {pressed:?} ms before)"
            ),
            None => crate::note!(
                "prone: reload began with no aim given by this (clip {clip:?}, aiming: {aiming}; the game last read the reload button held {pressed:?} ms before; its button known: {})",
                button != 0
            ),
        }
    }
    match turn {
        Some(true) if s.reload_aim.caught => {}
        Some(true) => crate::note!(
            "prone: clip {clip:?} and not aiming; the aim button is held for the player ahead of the reload"
        ),
        Some(false) => crate::note!(
            "prone: the aim button is the player's own again after {} ms (reload seen: {}, reloading now: {reloading}, clip {clip:?}, armed: {armed})",
            given.unwrap_or_default(),
            s.reload_aim.reloaded
        ),
        None => {}
    }
    let held = |action: u64| {
        native(
            SET_CONTROL_VALUE_NEXT_FRAME,
            &[0, action, u64::from(1.0f32.to_bits())],
        )
        .is_some()
    };
    if s.reload_aim.on.is_some() {
        let sent = held(INPUT_AIM);
        if aiming && !s.reload_aim.taken {
            s.reload_aim.taken = true;
            s.reload_aim.taken_at = Some(now);
            crate::note!(
                "prone: the game reports the player aiming {} ms after the aim button was held for them (clip {clip:?})",
                given.unwrap_or_default()
            );
        } else if turn == Some(true) && !sent {
            crate::note!(
                "prone: the game has no call to hold a button; the reload cannot be helped"
            );
        }
    }
    if (exposed && s.reload_aim.on.is_none()) || s.reload_aim.holds_press() {
        native(DISABLE_CONTROL_ACTION, &[0, INPUT_RELOAD, 0]);
    }
    if s.reload_aim.asks_reload(now) {
        let asked = native(MAKE_PED_RELOAD, &ped).map(|r| r[0] & 0xff != 0);
        crate::note!(
            "prone: the weapon is asked to reload {} ms after the press was caught (the game took the request: {asked:?}, aiming: {aiming})",
            given.unwrap_or_default()
        );
    }
}
/// Rounds in the clip of the weapon in hand.
fn clip(ped: [u64; 2]) -> Option<u32> {
    let mut count = [0u64; 1];
    let in_hand = [0u64; 4];
    let found = native(
        GET_AMMO_IN_CLIP_BY_ITEM,
        &[
            ped[0],
            ped[1],
            count.as_mut_ptr() as u64,
            in_hand.as_ptr() as u64,
        ],
    )?;
    (found[0] & 0xff != 0).then_some(count[0] as u32)
}

/// Seen in play: lying, a handgun fired without the aim button turns the body to where the camera looks; a long gun
/// fires straight ahead from a fixed pose (the game has ready poses for long guns lying, and they do not turn),
/// while with the aim button it follows the camera. So for a long gun the aim button is held for the player from
/// the moment the trigger starts down (or, failing that, from the first shot) until a while after it is let go.
struct TriggerAim {
    /// Since when the player is made to aim.
    on: Option<Instant>,
    /// When the trigger was last seen down.
    pulled: Option<Instant>,
    /// Since when the game has reported the player as aiming.
    taken_at: Option<Instant>,
    /// Shots seen since the aim was given: all of them, and those before the game reported the player as aiming.
    shots: (u32, u32),
    shooting_was: bool,
    /// The furthest the fire action has been read pressed, for the log.
    felt: f32,
}

/// What is known of the weapon in hand and the trigger in one frame.
#[derive(Clone, Copy)]
struct Grip {
    /// Armed with a long gun.
    long: bool,
    aiming: bool,
    reloading: bool,
    trigger: bool,
}

impl TriggerAim {
    const fn new() -> Self {
        TriggerAim {
            on: None,
            pulled: None,
            taken_at: None,
            shots: (0, 0),
            shooting_was: false,
            felt: 0.0,
        }
    }

    /// Whether the aim is to be given (`Some(true)`) or given back (`Some(false)`) now.
    fn step(&mut self, g: Grip, now: Instant) -> Option<bool> {
        if g.trigger {
            self.pulled = Some(now);
        }
        match self.on {
            None => (g.long && g.trigger && !g.aiming).then(|| {
                self.on = Some(now);
                self.taken_at = None;
                self.shots = (0, 0);
                true
            }),
            Some(_) => {
                if g.aiming {
                    self.taken_at.get_or_insert(now);
                }
                let let_go = self.pulled.is_none_or(|t| now - t > TRIGGER_AIM_LINGERS);
                (!g.long || (let_go && !g.reloading)).then(|| {
                    self.on = None;
                    false
                })
            }
        }
    }
}

/// A long gun, by the game's own tests of the weapon: `[gun, pistol, revolver, rifle, sniper, shotgun, two-handed]`.
fn long_kind([gun, pistol, revolver, rifle, sniper, shotgun, two_handed]: [bool; 7]) -> bool {
    gun && !pistol && !revolver && (two_handed || rifle || sniper || shotgun)
}

/// Whether the weapon in hand is a long gun; asked of the game once for each weapon taken in hand.
fn long_gun(s: &mut State) -> bool {
    let weapon = s.tally.weapon;
    if s.kind.0 != weapon {
        let kind = [
            IS_WEAPON_A_GUN,
            IS_WEAPON_PISTOL,
            IS_WEAPON_REVOLVER,
            IS_WEAPON_RIFLE,
            IS_WEAPON_SNIPER,
            IS_WEAPON_SHOTGUN,
            IS_WEAPON_TWO_HANDED,
        ]
        .map(|test| weapon != 0 && yes(test, &[u64::from(weapon)]));
        s.kind = (weapon, long_kind(kind));
        if weapon != 0 {
            let [gun, pistol, revolver, rifle, sniper, shotgun, two_handed] = kind.map(u8::from);
            crate::note!(
                "prone: weapon {weapon:#010x}: gun={gun} pistol={pistol} revolver={revolver} rifle={rifle} sniper={sniper} shotgun={shotgun} two-handed={two_handed}; {}",
                if s.kind.1 {
                    "a long gun: the trigger alone aims it"
                } else {
                    "not a long gun: left as the game has it"
                }
            );
        }
    }
    s.kind.1
}

/// Says when the right stick is clicked, and which of the actions it may be read as goes down with it, prone or
/// not: the log then shows which action the closer aim is.
fn watch_zoom(s: &mut State) {
    let down = !crate::padmenu::active() && crate::hotkey::pad_buttons() & PAD_R3 != 0;
    let lying = s.phase == Phase::Prone;
    if down && !s.stick_was {
        crate::note!(
            "prone: right stick clicked ({}, the game reporting the player aiming: {})",
            if lying { "lying" } else { "not lying" },
            s.tally.now[1]
        );
    }
    s.stick_was = down;
    if down {
        for (action, name) in ZOOMS {
            if yes(IS_CONTROL_JUST_PRESSED, &[0, action]) {
                crate::note!(
                    "prone: right stick down and the game reads {name} as just pressed ({})",
                    if lying { "lying" } else { "not lying" }
                );
            }
        }
    }
}

fn trigger_aimed(s: &mut State, now: Instant) {
    let [armed, aiming, reloading, shooting] = s.tally.now;
    let long = armed && long_gun(s);
    let pull = if crate::padmenu::active() {
        0.0
    } else {
        native(GET_CONTROL_NORMAL, &[0, INPUT_ATTACK]).map_or(0.0, |r| f32::from_bits(r[0] as u32))
    };
    let pull = if pull.is_finite() { pull } else { 0.0 };
    if long && pull > s.trigger_aim.felt + 0.25 {
        s.trigger_aim.felt = pull;
        crate::note!(
            "prone: the fire action reads {pull:.2} (the game reporting the player aiming: {aiming})"
        );
    }
    let (given, was_taken) = (
        s.trigger_aim.on.map(|since| (now - since).as_millis()),
        s.trigger_aim.taken_at.is_some(),
    );
    let trigger = pull >= TRIGGER_FELT || (long && shooting);
    match s.trigger_aim.step(
        Grip {
            long,
            aiming,
            reloading,
            trigger,
        },
        now,
    ) {
        Some(true) => crate::note!(
            "prone: long gun, not aiming, the fire action at {pull:.2} (a shot already seen: {shooting}); the aim button is held for the player"
        ),
        Some(false) => {
            let (shots, early) = s.trigger_aim.shots;
            crate::note!(
                "prone: the aim button is the player's own again after {} ms (trigger aim; the game aimed: {was_taken}; shots {shots}, {early} of them before it aimed; reloading now: {reloading}, armed: {armed})",
                given.unwrap_or_default()
            );
        }
        None => {}
    }
    if s.trigger_aim.on.is_some() {
        native(
            SET_CONTROL_VALUE_NEXT_FRAME,
            &[0, INPUT_AIM, u64::from(1.0f32.to_bits())],
        );
        if s.trigger_aim.taken_at.is_some() && !was_taken {
            crate::note!(
                "prone: the game reports the player aiming {} ms after the aim button was held for the trigger (the fire action at {pull:.2})",
                given.unwrap_or_default()
            );
        }
        if shooting && !s.trigger_aim.shooting_was {
            s.trigger_aim.shots.0 += 1;
            s.trigger_aim.shots.1 += u32::from(!aiming);
            if s.trigger_aim.shots.0 == 1 {
                crate::note!(
                    "prone: first shot {} ms after the aim button was held for the trigger (the fire action at {pull:.2}, the game reporting the player aiming: {aiming})",
                    given.unwrap_or_default()
                );
            }
        }
    }
    s.trigger_aim.shooting_was = shooting;
}
/// The held buttons and the actions kept from the game are asked for frame by frame, so nothing is left to undo.
fn reload_aim_off(s: &mut State) {
    s.reload_aim = ReloadAim::new();
    s.trigger_aim = TriggerAim::new();
    s.kind = (0, false);
}

fn travelled(s: &State) -> f32 {
    s.stick_from
        .zip(s.stick_at_last)
        .map(|(a, b)| over_ground(a, b))
        .unwrap_or(0.0)
}

fn stick_let_go(s: &mut State, why: &str) {
    if !s.stick_on {
        return;
    }
    s.stick_on = false;
    let ms = s.stick_at.map(|t| t.elapsed().as_millis()).unwrap_or(0);
    crate::note!(
        "prone-lab: move-first off reason={why} ms={ms} travelled_m={:.1}",
        travelled(s)
    );
    s.stick_at = None;
    s.stick_from = None;
    s.stick_at_last = None;
}

fn hold_press(s: &mut State, now: Instant) {
    let lying = matches!(s.phase, Phase::Down { .. });
    let getting_up = matches!(s.phase, Phase::Rising { .. });
    let settling = matches!(s.phase, Phase::Settle { .. })
        || s.lie_at.is_some_and(|t| {
            now.saturating_duration_since(t)
                < Duration::from_millis(crate::prone_lab::LIE_SETTLE_MS)
                && matches!(s.phase, Phase::Prone)
        });
    let Some(reason) = crate::prone_lab::hold_reason(lying, getting_up, settling) else {
        return;
    };
    let keep_prone = lying || (matches!(s.phase, Phase::Prone) && settling);
    let want = WANT.load(Ordering::Relaxed);
    if want == keep_prone {
        return;
    }
    if s.pending != Some(want) {
        s.pending = Some(want);
        s.pending_at = Some(now);
        let into = s
            .move_at
            .map(|t| now.saturating_duration_since(t).as_millis())
            .unwrap_or(0);
        crate::note!("prone-lab: press held reason={reason} ms={into}");
    }
    WANT.store(keep_prone, Ordering::Relaxed);
}

fn wanted_now(ped: [u64; 2]) -> Option<u32> {
    crate::prone_probe::motion_reads()
        .map(|(w, _)| w)
        .or_else(|| crate::prone_probe::wanted(ped))
}

fn body_is_down(stance: Option<u64>, ped: [u64; 2]) -> bool {
    crate::prone_lab::body_down(stance == Some(PRONE), wanted_now(ped) == Some(PRONE as u32))
}

fn note_read(s: &mut State, ped: [u64; 2], stance: Option<u64>, now: Instant) {
    let wanted = wanted_now(ped);
    let line = format!(
        "{}:{}",
        stance.unwrap_or(255),
        wanted.map(|n| n.to_string()).unwrap_or_else(|| "-".into())
    );
    if line == s.read_line {
        return;
    }
    s.read_line = line;
    let ms = s
        .move_at
        .map(|t| now.saturating_duration_since(t).as_millis())
        .unwrap_or(0);
    crate::note!(
        "prone-lab: read ms={ms} count={} wanted={} is_prone=none",
        stance_name(stance),
        wanted
            .map(|n| stance_name(Some(u64::from(n))))
            .unwrap_or("unknown"),
    );
}

/// A press stored while lying down. Returns true when a get-up has been started. `prone_asked` is when prone
/// itself was asked for, and nothing while a crouch that comes first is still under way: the wait for a count
/// that does not follow is from the prone ask.
fn follow_lie_press(
    s: &mut State,
    ped: [u64; 2],
    stance: Option<u64>,
    prone_asked: Option<Instant>,
    now: Instant,
) -> bool {
    if s.pending != Some(false) {
        return false;
    }
    let into = prone_asked
        .map(|t| now.saturating_duration_since(t).as_millis() as u64)
        .unwrap_or(0);
    // The press is judged by when it came, and looked at again every frame until the lie-down ends.
    let pressed = s
        .pending_at
        .zip(s.move_at)
        .map(|(p, m)| p.saturating_duration_since(m).as_millis() as u64)
        .unwrap_or(u64::MAX);
    if pressed < crate::prone_lab::PRESS_DROP_MS {
        s.pending = None;
        s.pending_at = None;
        crate::note!("prone-lab: press dropped reason=bounce ms={pressed}");
        return false;
    }
    match crate::prone_lab::lie_press(into, wanted_now(ped) == Some(PRONE as u32)) {
        "get_up" => {
            s.pending = None;
            s.pending_at = None;
            crate::note!(
                "prone-lab: press acted what=get_up reason=count_late ms={into} pressed_ms={pressed}"
            );
            lab_finish(s, ped, "late", stance);
            WANT.store(false, Ordering::Relaxed);
            begin_stand(s, ped, stance, now);
            true
        }
        _ => {
            if !s.press_noted {
                s.press_noted = true;
                crate::note!(
                    "prone-lab: press kept reason=lying_down ms={pressed} count={}",
                    stance_name(stance)
                );
            }
            false
        }
    }
}

fn release_pending(s: &mut State, getting_up: bool) -> Option<bool> {
    let want = s.pending.take()?;
    let at = s.pending_at.take();
    let into = at
        .zip(s.move_at)
        .map(|(p, m)| p.saturating_duration_since(m).as_millis() as u64)
        .unwrap_or(0);
    let word = crate::prone_lab::remembered(into, getting_up);
    if word == "drop" {
        let why = if getting_up { "too_soon" } else { "lying_down" };
        crate::note!("prone-lab: press dropped reason={why} ms={into}");
        None
    } else {
        crate::note!("prone-lab: press acted ms={into}");
        Some(want)
    }
}

fn control_felt(action: u64) -> bool {
    native(GET_CONTROL_NORMAL, &[0, action])
        .map(|r| f32::from_bits(r[0] as u32))
        .is_some_and(|n| n.is_finite() && n >= TRIGGER_FELT)
}

fn in_fire_window(s: &State, now: Instant) -> bool {
    if crate::menu::is_open() {
        return false;
    }
    match s.phase {
        Phase::Down { .. } | Phase::Rising { .. } | Phase::Settle { .. } => true,
        Phase::Prone => s.lie_at.is_some_and(|t| {
            now.saturating_duration_since(t).as_millis() as u64
                <= crate::prone_lab::FIRE_HOLD_AFTER_MS
        }),
        Phase::Up => false,
    }
}

fn note_triggers(s: &mut State, stance: Option<u64>, now: Instant) {
    let window = in_fire_window(s, now);
    let block = crate::prone_lab::block_triggers(HOLD_FIRE.load(Ordering::Relaxed), window);
    let aim_held = control_felt(INPUT_AIM);
    let fire_held = control_felt(INPUT_ATTACK);
    if block {
        native(DISABLE_CONTROL_ACTION, &[0, INPUT_AIM, 0]);
        native(DISABLE_CONTROL_ACTION, &[0, INPUT_ATTACK, 0]);
    }
    let aim_seen = control_felt(INPUT_AIM);
    let fire_seen = control_felt(INPUT_ATTACK);
    let bit = |held: bool, seen: bool| {
        format!(
            "{}/{}/{}",
            if held { "held" } else { "up" },
            if seen { "seen" } else { "unseen" },
            if block { "blocked" } else { "open" }
        )
    };
    let line = format!(
        "aim={} fire={} stance={}",
        bit(aim_held, aim_seen),
        bit(fire_held, fire_seen),
        stance_name(stance)
    );
    let changed = line != s.trigger_line;
    let leaving = !window && s.trigger_line.contains("blocked");
    if changed && (window || leaving) {
        let ms = s
            .move_at
            .map(|t| now.saturating_duration_since(t).as_millis())
            .unwrap_or(0);
        crate::note!("prone-lab: triggers ms={ms} {line}");
        s.trigger_line = if window { line } else { String::new() };
    }
}

fn apply_stick(s: &mut State, ped: Option<[u64; 2]>) {
    if !s.stick_on {
        return;
    }
    if crate::menu::is_open() {
        stick_let_go(s, "menu");
        return;
    }
    let getting_up = matches!(s.phase, Phase::Rising { .. } | Phase::Settle { .. });
    if !crate::prone_lab::stick_while_getting_up(getting_up) {
        stick_let_go(s, "not_getting_up");
        return;
    }
    if let Some(ped) = ped {
        s.stick_at_last = place(ped);
    }
    native(
        SET_CONTROL_VALUE_NEXT_FRAME,
        &[
            0,
            crate::prone_lab::INPUT_MOVE_UD,
            u64::from(crate::prone_lab::MOVE_FORWARD.to_bits()),
        ],
    );
}

fn end(s: &mut State, toast: &'static str) {
    stick_let_go(s, "ended");
    reload_aim_off(s);
    WANT.store(false, Ordering::Relaxed);
    gate(false);
    use_gate(false);
    crate::prone_probe::stop();
    s.phase = Phase::Up;
    s.entry = None;
    s.tally = Tally::new();
    s.watch = Watch::new();
    s.last_up = Some(Instant::now());
    s.lab_open = false;
    s.shots.clear();
    s.mark = None;
    s.up_open = false;
    s.lie_at = None;
    s.pending = None;
    s.pending_at = None;
    s.lie_press_done = false;
    s.flags = Flags::released();
    if !toast.is_empty() {
        crate::menu::toast(toast.to_string());
    }
}

/// Every frame, on the game's script thread.
pub fn frame() {
    #[cfg(feature = "experiments")]
    crate::dive::frame();
    let Ok(mut s) = STATE.try_lock() else { return };
    let now = Instant::now();
    if WEAPONS.load(Ordering::Relaxed) {
        watch_reload_button(&mut s, now);
        watch_zoom(&mut s);
    }
    let (mask, twice, ..) = PADS[pad_choice()];
    if crouch_in_chord(mask, twice) {
        crate::prone_probe::arm();
    }
    hold_press(&mut s, now);
    let want = WANT.load(Ordering::Relaxed);
    let ped = native(PLAYER_PED_ID, &[]).map(|p| [p[0], p[1]]);
    // Every frame, prone or not: a straight lie-down soon after a shot asks for the everyday set first.
    if let Some(ped) = ped
        && ped[0] != 0
        && yes(IS_PED_SHOOTING, &ped)
    {
        if !s.shot_seen {
            crate::note!("prone-lab: first shot seen");
        }
        s.shot_seen = true;
        s.last_shot = Some(now);
    }
    if !want && s.phase == Phase::Up {
        note_triggers(&mut s, None, now);
        return;
    }
    let Some(ped) = ped else { return };
    apply_stick(&mut s, Some(ped));
    let stance = native(GET_STANCE, &ped).map(|r| r[0] & 0xffff_ffff);
    note_triggers(&mut s, stance, now);
    note_read(&mut s, ped, stance, now);
    let ask = |stance: u64, instant: u64| {
        native(SET_STANCE, &[ped[0], ped[1], stance, instant]).is_some()
    };
    let phase = s.phase;
    match phase {
        Phase::Up => {
            let why = if stance.is_none() {
                Some("this game build has no stance call")
            } else {
                blocked(ped)
            };
            if let Some(why) = why {
                crate::note!(
                    "prone: not asked for: {why} (stance {})",
                    stance_name(stance)
                );
                return end(&mut s, tr("Prone: not possible right now"));
            }
            s.from = stance.unwrap_or(STANDING);
            if WEAPONS.load(Ordering::Relaxed) {
                gate(true);
                crate::prone_probe::start(ped);
            }
            // The game has its own ways down from standing still, from a walk and from a run, and asked for prone
            // straight from standing it sometimes takes one. Seen in play, 88 tries with a known end: it did in 23
            // (5 of 35 with a weapon in hand), in runs of tries that worked and runs that did not; in the others
            // the body was on the ground at once with no animation, the game went on counting the player as
            // standing, and the way up was as sudden. Asking the game to hold the clips of those ways in memory
            // changed nothing. From a crouch it lay down its own way every time (12 of 12 there, and every time
            // on the day a crouch came first). So from standing it is a crouch first and prone from there, unless
            // the menu (or, with no menu line yet, prone_straight=1) chooses another way. See prone_lab.
            // Down when the count is prone or the game still wants prone. A press then gets them up.
            if !crate::prone_lab::press_starts_a_lie_down(stance == Some(PRONE))
                || body_is_down(stance, ped)
            {
                crate::note!(
                    "prone-lab: press acted what=get_up reason={}",
                    if stance == Some(PRONE) {
                        "count"
                    } else {
                        "wanted"
                    }
                );
                WANT.store(false, Ordering::Relaxed);
                return begin_stand(&mut s, ped, stance, now);
            }
            let standing = stance == Some(STANDING);
            let way = crate::prone_lab::down_choice();
            let (plan, branch, why) = crate::prone_lab::down_plan(way, standing);
            let first = if plan.first_is_crouch {
                CROUCHING
            } else {
                PRONE
            };
            let straight = branch == "straight";

            s.flags = Flags {
                direct: straight,
                fallback: plan.fallback,
                retries: plan.retries,
                burst: 0,
                prone_after_ms: None,
                prone_if_crouch: false,
                way: way as u8,
                yield_on_crouch: straight,
                yielded: false,
                branch,
                why,
            };
            s.pending = None;
            s.pending_at = None;
            s.move_at = Some(now);
            s.lie_at = None;
            s.give_noted = false;
            s.press_noted = false;
            s.read_line.clear();
            open_lab(&mut s, now);
            note_types(&mut s);
            s.mid_noted = false;
            let sent = ask(first, 0);
            if first == PRONE {
                note_prone_sent(&mut s);
            }
            lab_shot(&mut s, ped, stance, now);
            lab_ask(&mut s, ped, stance, first, sent);
            s.phase = Phase::Down {
                since: now,
                asked: now,
                asks: u8::from(first == PRONE),
                retried: false,
                straight,
            };
            s.entry = Some(Entry {
                at: now,
                from: place(ped),
                pace: None,
                crouched: false,
            });
            crate::note!(
                "prone: as it is asked for: {}; the crouch button's own crouch kept out for the prone buttons {} time(s) so far",
                manner(ped),
                crate::prone_probe::chord_kept_out_so_far()
            );
            crate::note!(
                "prone: asked the game for {} from {} (call found: {sent}); {}; weapons while prone {}",
                stance_name(Some(first)),
                stance_name(stance),
                carrying(ped),
                if GATED.load(Ordering::Relaxed) {
                    "on"
                } else {
                    "off"
                }
            );
        }
        Phase::Down {
            since,
            asked,
            asks: 0,
            retried,
            straight,
        } if want => {
            if follow_lie_press(&mut s, ped, stance, None, now) {
                return;
            }
            s.watch.step(now, false);
            lab_shot(&mut s, ped, stance, now);
            let due = crate::prone_lab::crouch_phase_done(
                asked.elapsed().as_millis() as u64,
                stance == Some(CROUCHING),
                CROUCH_WITHIN.as_millis() as u64,
            );
            if due {
                ask(PRONE, 0);
                note_prone_sent(&mut s);
                // The waits that follow count from here: the crouch has had its own time.
                s.phase = Phase::Down {
                    since: now,
                    asked: now,
                    asks: 1,
                    retried,
                    straight,
                };
                crate::note!(
                    "prone: {} after {} ms; asked for prone",
                    stance_name(stance),
                    since.elapsed().as_millis()
                );
            }
        }
        Phase::Down {
            since,
            asked,
            asks,
            retried,
            straight,
        } if want => {
            if follow_lie_press(&mut s, ped, stance, Some(asked), now) {
                return;
            }
            s.watch.step(now, false);
            lab_shot(&mut s, ped, stance, now);
            if let Some(e) = s
                .entry
                .as_mut()
                .filter(|e| e.pace.is_none() && e.at.elapsed() >= PACE_OVER)
            {
                e.pace = e
                    .from
                    .zip(place(ped))
                    .map(|(a, b)| over_ground(a, b) / e.at.elapsed().as_secs_f32());
                crate::note!(
                    "prone: pace as prone was asked for: {:.1} m/s",
                    e.pace.unwrap_or(-1.0)
                );
            }
            if let Some(e) = s.entry.as_mut() {
                e.crouched |= stance == Some(CROUCHING);
            }
            if !s.mid_noted && asked.elapsed().as_millis() as u64 >= crate::prone_lab::MID_LOOK_MS {
                s.mid_noted = true;
                lab_state(&s, ped, "mid");
            }
            if stance == Some(PRONE) {
                lab_finish(&mut s, ped, "prone", stance);
                s.phase = Phase::Prone;
                s.lie_at = Some(now);
                s.tally = Tally::new();
                let from_standing = s.from == STANDING;
                let way = s.entry.take().map_or(String::new(), |e| {
                    let road = match (straight, e.crouched) {
                        (true, true) => "from standing, through a crouch the game began by itself",
                        (true, false) => "straight from standing, no crouch seen",
                        (false, _) if from_standing => "from standing, through a crouch asked for first",
                        (false, _) => "from where it was",
                    };
                    format!("; {road}, {} ms after the first asking, {:.1} m on, pace at the asking {:.1} m/s", e.at.elapsed().as_millis(), e.from.zip(place(ped)).map_or(-1.0, |(a, b)| over_ground(a, b)), e.pace.unwrap_or(-1.0))
                });
                crate::note!(
                    "prone: the game took it after {} ms{}{}; {}{way}",
                    since.elapsed().as_millis(),
                    if asks > 1 {
                        format!(" (asked {asks} times)")
                    } else {
                        String::new()
                    },
                    if retried {
                        " (only when asked to switch at once)"
                    } else {
                        ""
                    },
                    carrying(ped)
                );
            } else if crate::prone_lab::straight_should_yield(
                s.flags.yield_on_crouch && stance == Some(CROUCHING),
                s.flags.yielded,
            ) {
                s.flags.yielded = true;
                s.flags.branch = "crouch";
                s.flags.why = "game_started_crouch";
                let sent = ask(PRONE, 0);
                note_prone_sent(&mut s);
                // `asked` restarts here so the at-once wait is for this prone ask, not the straight one that the game turned into a crouch.
                s.phase = Phase::Down {
                    since,
                    asked: now,
                    asks: asks.saturating_add(1),
                    retried,
                    straight,
                };
                crate::note!(
                    "prone-lab: auto=crouch reason=game_started_crouch call={}",
                    u8::from(sent)
                );
                crate::note!(
                    "prone: the game began a crouch after {} ms; asked for prone from it (not at once)",
                    since.elapsed().as_millis()
                );
            } else if !retried
                && crate::prone_lab::sync_count_now(
                    asked.elapsed().as_millis() as u64,
                    wanted_now(ped) == Some(PRONE as u32),
                    false,
                    crate::prone_lab::soon_after_a_shot(
                        straight && s.from == STANDING,
                        ago(s.last_shot, now),
                    ),
                )
            {
                // The game wants prone and its count has not followed: the body is down and aim and fire are
                // still held back. Telling it to switch at once brings the count into line.
                let sent = ask(PRONE, 1);
                note_instant(&mut s);
                s.phase = Phase::Down {
                    since,
                    asked,
                    asks,
                    retried: true,
                    straight,
                };
                crate::note!(
                    "prone-lab: count told at once ms={} call={} since_shot_ms={}",
                    asked.elapsed().as_millis(),
                    u8::from(sent),
                    ago(s.last_shot, now)
                );
            } else if crate::prone_lab::give_up_now(
                since.elapsed().as_millis() as u64,
                body_is_down(stance, ped),
            ) {
                let before = wanted_now(ped);
                lab_finish(&mut s, ped, "giveup", stance);
                if stance != Some(STANDING) {
                    ask(STANDING, 0);
                }
                let after = wanted_now(ped);
                crate::note!(
                    "prone-lab: give up ms={} count={} wanted_before={} wanted_after={}",
                    since.elapsed().as_millis(),
                    stance_name(stance),
                    before
                        .map(|n| stance_name(Some(u64::from(n))))
                        .unwrap_or("unknown"),
                    after
                        .map(|n| stance_name(Some(u64::from(n))))
                        .unwrap_or("unknown"),
                );
                if s.pending.take().is_some() {
                    s.pending_at = None;
                    crate::note!("prone-lab: press cleared reason=standing");
                }
                end(&mut s, tr("Prone: the game did not allow it here"));
            } else if since.elapsed() > GIVE_UP_AFTER && !s.give_noted {
                s.give_noted = true;
                crate::note!(
                    "prone-lab: give up skipped reason=down ms={}",
                    since.elapsed().as_millis()
                );
            } else if !retried
                && s.flags.retries
                && asks < MOST_ASKS
                && asked.elapsed() > ASK_AGAIN_AFTER
            {
                // Something else asked for another stance meanwhile (the game's own crouch button, most of all).
                if let Some(other) =
                    crate::prone_probe::wanted(ped).filter(|&w| u64::from(w) != PRONE)
                {
                    ask(PRONE, 0);
                    note_prone_sent(&mut s);
                    s.phase = Phase::Down {
                        since,
                        asked: now,
                        asks: asks + 1,
                        retried,
                        straight,
                    };
                    crate::note!(
                        "prone: {} ms in, the game wants {} instead (stance {}); asked again",
                        since.elapsed().as_millis(),
                        stance_name(Some(u64::from(other))),
                        stance_name(stance)
                    );
                }
            }
        }
        Phase::Prone if want => {
            if let Some(t) = s.lie_at {
                let ms = now.saturating_duration_since(t).as_millis() as u64;
                if !s.lie_press_done && ms >= crate::prone_lab::LIE_SETTLE_MS {
                    s.lie_press_done = true;
                    crate::note!(
                        "prone-lab: settle ended by timer ms={}",
                        crate::prone_lab::LIE_SETTLE_MS
                    );
                    if crate::prone_lab::ending_press(s.pending == Some(false), false) == "get_up" {
                        s.pending = None;
                        s.pending_at = None;
                        crate::note!("prone-lab: press acted what=get_up reason=lie_down_ended");
                        begin_stand(&mut s, ped, stance, now);
                        return;
                    }
                }
                if ms > crate::prone_lab::FIRE_HOLD_AFTER_MS {
                    s.lie_at = None;
                    s.lie_press_done = false;
                }
            }
            let weapons = WEAPONS.load(Ordering::Relaxed);
            if stance == Some(PRONE) {
                if weapons != GATED.load(Ordering::Relaxed) {
                    gate(weapons);
                }
                if weapons && !crate::prone_probe::watching() {
                    crate::prone_probe::start(ped);
                } else if !weapons {
                    crate::prone_probe::stop();
                    use_gate(false);
                }
                if weapons && !crate::prone_probe::holding() && !s.watch.hold_failed {
                    let held = crate::prone_probe::hold(true);
                    s.watch.hold_failed = !held;
                    if held {
                        use_gate(true);
                    }
                    crate::note!(
                        "prone: {}",
                        if held {
                            "held: the game's own crouch-from-prone (aim button, crouch button, moving fast) is not passed on; get up with the prone buttons"
                        } else {
                            "not held: the player's motion is not known yet or the game's code is not what this was written for"
                        }
                    );
                }
                s.tally.step(ped, now);
                if s.tally.now[3] {
                    s.last_shot = Some(now);
                }
                if s.tally.now[1] {
                    s.last_aim = Some(now);
                }
                if weapons && crate::prone_probe::holding() {
                    reload_aimed(&mut s, ped, now);
                    trigger_aimed(&mut s, now);
                    native(DISABLE_CONTROL_ACTION, &[0, INPUT_ACCURATE_AIM, 0]);
                } else {
                    reload_aim_off(&mut s);
                }
                s.watch.step(now, false);
            } else {
                crate::note!(
                    "prone: the game ended it, stance now {}; {}; weapons while prone {}; {}",
                    stance_name(stance),
                    carrying(ped),
                    if GATED.load(Ordering::Relaxed) {
                        "on"
                    } else {
                        "off"
                    },
                    s.tally.line(now)
                );
                s.watch.step(now, true);
                let left_standing = stance == Some(STANDING) && !body_is_down(stance, ped);
                match crate::prone_lab::ending_press(s.pending == Some(false), left_standing) {
                    "get_up" => {
                        s.pending = None;
                        s.pending_at = None;
                        crate::note!("prone-lab: press acted what=get_up reason=game_ended");
                        begin_stand(&mut s, ped, stance, now);
                    }
                    "clear" => {
                        s.pending = None;
                        s.pending_at = None;
                        crate::note!("prone-lab: press cleared reason=standing");
                        end(&mut s, tr("Prone ended by the game"));
                    }
                    _ => end(&mut s, tr("Prone ended by the game")),
                }
            }
        }
        Phase::Settle { since } => {
            if blocked(ped).is_some() {
                stick_let_go(&mut s, "blocked");
                end(&mut s, "");
                return;
            }
            if since.elapsed() >= Duration::from_millis(crate::prone_lab::UP_SETTLE_MS) {
                crate::note!(
                    "prone-lab: settle ended by timer ms={}",
                    crate::prone_lab::UP_SETTLE_MS
                );
                stick_let_go(&mut s, "settled");
                let again = release_pending(&mut s, true);
                end(&mut s, "");
                if again == Some(true) {
                    WANT.store(true, Ordering::Relaxed);
                }
            }
        }
        Phase::Down { .. } | Phase::Prone => {
            if matches!(phase, Phase::Down { .. }) {
                lab_finish(&mut s, ped, "cancelled", stance);
            }
            s.watch.step(now, true);
            begin_stand(&mut s, ped, stance, now);
        }
        Phase::Rising { since } => step_rise(&mut s, ped, stance, since, want, now),
    }
}

fn ago(t: Option<Instant>, now: Instant) -> i64 {
    t.and_then(|t| now.checked_duration_since(t))
        .map(|d| d.as_millis() as i64)
        .unwrap_or(-1)
}

fn open_lab(s: &mut State, now: Instant) {
    s.mark = Some(now);
    s.shots.clear();
    s.prone_at_ms = None;
    s.instant_ms = None;
    s.prone_asks = 0;
    s.lab_open = true;
    let _ = now;
}

fn note_prone_sent(s: &mut State) {
    if s.prone_at_ms.is_none() {
        s.prone_at_ms = s.mark.map(|t| t.elapsed().as_millis() as u64);
    }
    s.prone_asks = s.prone_asks.saturating_add(1);
}

fn note_instant(s: &mut State) {
    if s.instant_ms.is_none() {
        s.instant_ms = s.mark.map(|t| t.elapsed().as_millis() as u64);
    }
}

fn request_clip_sets() {
    for name in CLIP_SETS {
        native(REQUEST_CLIP_SET, &[u64::from(crate::garage::joaat(name))]);
    }
}

fn clip_letters() -> String {
    CLIP_SETS
        .iter()
        .map(|name| {
            if yes(
                HAS_CLIP_SET_LOADED,
                &[u64::from(crate::garage::joaat(name))],
            ) {
                'y'
            } else {
                'n'
            }
        })
        .collect()
}

fn force_motion(ped: [u64; 2], state: u32) -> bool {
    native(
        FORCE_PED_MOTION_STATE,
        &[ped[0], ped[1], u64::from(state), 0, 0, 0],
    )
    .is_some_and(|r| r[0] & 0xff != 0)
}

fn playing_lie_down(ped: [u64; 2]) -> bool {
    PLAYING.iter().any(|(dict, clip)| {
        yes(
            IS_ENTITY_PLAYING_ANIM,
            &[
                ped[0],
                ped[1],
                u64::from(crate::garage::joaat(dict)),
                u64::from(crate::garage::joaat(clip)),
                3,
            ],
        )
    })
}

fn weapon_tag(ped: [u64; 2]) -> (u32, &'static str) {
    if !yes(IS_PED_ARMED, &[ped[0], ped[1], 7]) {
        return (0, "unarmed");
    }
    let weapon = native(GET_HELD_WEAPON, &ped).map_or(0, |r| r[0] as u32);
    if weapon == 0 {
        return (0, "unarmed");
    }
    let is = |id| yes(id, &[u64::from(weapon)]);
    let kind = if is(IS_WEAPON_PISTOL) {
        "pistol"
    } else if is(IS_WEAPON_REVOLVER) {
        "revolver"
    } else if is(IS_WEAPON_RIFLE) {
        "rifle"
    } else if is(IS_WEAPON_SNIPER) {
        "sniper"
    } else if is(IS_WEAPON_SHOTGUN) {
        "shotgun"
    } else if is(IS_WEAPON_A_GUN) {
        "gun"
    } else {
        "other"
    };
    (weapon, kind)
}

fn blend_of(ped: [u64; 2]) -> f32 {
    native(GET_PED_DESIRED_MOVE_BLEND_RATIO, &ped)
        .map(|r| f32::from_bits(r[0] as u32))
        .filter(|n| n.is_finite())
        .unwrap_or(-1.0)
}

fn lab_shot(s: &mut State, _ped: [u64; 2], stance: Option<u64>, _now: Instant) {
    let Some(t0) = s.mark else { return };
    let ms = t0.elapsed().as_millis() as u64;
    let st = stance.unwrap_or(255) as u8;
    let prev = s.shots.last().map(|p| p.stance);
    if prev == Some(st)
        && s.shots
            .last()
            .is_some_and(|p| ms.saturating_sub(p.ms) < 100)
    {
        return;
    }
    if s.shots.len() >= 64 {
        if let Some(i) = s.shots.windows(2).position(|w| w[0].stance == w[1].stance) {
            s.shots.remove(i);
        } else if prev == Some(st) {
            return;
        }
    }
    if prev.is_some() && prev != Some(st) {
        let wanted = crate::prone_probe::motion_reads()
            .map(|(w, _)| stance_name(Some(u64::from(w))))
            .unwrap_or("unknown");
        crate::note!(
            "prone-lab: count={} wanted={wanted} ms={ms}",
            stance_name(stance)
        );
    }
    s.shots.push(Shot { ms, stance: st });
}

fn motion_fields() -> String {
    let Some((wanted, _)) = crate::prone_probe::motion_reads() else {
        return String::new();
    };
    format!(" wanted={}", stance_name(Some(u64::from(wanted))))
}

/// The name of a motion type where it is one of the names tried, its hash where it is not.
fn set_name(hash: u32) -> String {
    SET_NAMES
        .iter()
        .find(|n| crate::garage::joaat(n) == hash)
        .map_or_else(|| format!("{hash:08x}"), |n| n.to_string())
}

/// The game's motion types, read once and written to the log: each with the stances it lists for the player's
/// kind of ped (`s` standing only, `x` not one of this ped's).
fn note_types(s: &mut State) {
    if !s.types.is_empty() {
        return;
    }
    let types = match crate::prone_probe::motion_types() {
        Ok(types) if !types.is_empty() => types,
        other => {
            if !s.types_said {
                s.types_said = true;
                crate::note!(
                    "prone-lab: types lab=9 unread: {}",
                    other.err().unwrap_or_else(|| "the table is empty".into())
                );
            }
            return;
        }
    };
    let words = types
        .iter()
        .map(|t| {
            let stances = match (t.at, t.stances.is_empty()) {
                (None, _) => "x".to_string(),
                (Some(_), true) => "s".to_string(),
                (Some(_), false) => t
                    .stances
                    .iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(""),
            };
            format!("{}={stances}", set_name(t.hash))
        })
        .collect::<Vec<_>>();
    let own = types.iter().filter(|t| t.at.is_some()).count();
    crate::note!(
        "prone-lab: types lab=9 n={} of_this_ped={own} named={}",
        types.len(),
        types
            .iter()
            .filter(|t| SET_NAMES.iter().any(|n| crate::garage::joaat(n) == t.hash))
            .count()
    );
    // Every type of this ped's, and of the others only those with a name that is known. At most 60 lines.
    let shown = types
        .iter()
        .zip(&words)
        .filter(|(t, _)| {
            t.at.is_some() || SET_NAMES.iter().any(|n| crate::garage::joaat(n) == t.hash)
        })
        .map(|(_, w)| w.clone())
        .collect::<Vec<_>>();
    for (i, line) in shown.chunks(12).take(60).enumerate() {
        crate::note!("prone-lab: types {i}: {}", line.join(" "));
    }
    s.types = types;
}

/// What might be different after a shot has been fired, written at each ask and each end so that tries before
/// and after a shot can be compared. Two questions put to the game; and read from memory: the ped's task list,
/// its action mode (flags / reasons that hold with the ms left / the latest end), and every place in its motion
/// that names a motion type (offset, then `:` for a name hash or `*` for the type's place, then the type).
fn lab_state(s: &State, ped: [u64; 2], at: &str) {
    let bit = |id: u64| native(id, &ped).map_or("-", |r| if r[0] & 0xff != 0 { "1" } else { "0" });
    let tasks = match crate::prone_probe::task_words() {
        Some(v) => v
            .iter()
            .map(|w| format!("{w:x}"))
            .collect::<Vec<_>>()
            .join("."),
        None => "unread".into(),
    };
    let mode = crate::prone_probe::action_mode().unwrap_or_else(|| "unread".into());
    let sets = match crate::prone_probe::motion_type_marks(&s.types).filter(|_| !s.types.is_empty())
    {
        Some(v) if v.is_empty() => "none".to_string(),
        Some(v) => {
            let shown = v
                .iter()
                .take(32)
                .map(|&(o, h, place)| {
                    format!("{o:x}{}{}", if place { '*' } else { ':' }, set_name(h))
                })
                .collect::<Vec<_>>()
                .join(",");
            if v.len() > 32 {
                format!("{shown},+{}", v.len() - 32)
            } else {
                shown
            }
        }
        None => "unread".into(),
    };
    let motion = crate::prone_probe::motion_words().map_or_else(
        || "unread".to_string(),
        |w| {
            w.iter()
                .map(|n| format!("{n:x}"))
                .collect::<Vec<_>>()
                .join(".")
        },
    );
    crate::note!(
        "prone-lab: state lab=9 at={at} shot_seen={} since_shot_ms={} weapon_ready={} holstered={} tasks={tasks} mode={mode} motion={motion} sets={sets}",
        u8::from(s.shot_seen),
        ago(s.last_shot, Instant::now()),
        bit(IS_PED_WEAPON_READY_TO_SHOOT),
        bit(IS_PED_CURRENT_WEAPON_HOLSTERED),
    );
}

fn lab_ask(s: &State, ped: [u64; 2], stance: Option<u64>, first: u64, sent: bool) {
    lab_state(s, ped, "ask");
    let way = usize::from(s.flags.way);
    let (weapon, kind) = weapon_tag(ped);
    let aiming = native(GET_PLAYER_INDEX, &[]).is_some_and(|r| yes(IS_PLAYER_FREE_AIMING, &[r[0]]));
    let aimcam = yes(IS_AIM_CAM_ACTIVE, &[]);
    let [mode, mode_2, strafing] = [
        IS_PED_USING_ACTION_MODE,
        IS_PED_USING_ACTION_MODE_2,
        IS_PED_STRAFING,
    ]
    .map(|test| u8::from(yes(test, &ped)));
    let since_up = ago(s.last_up, Instant::now());
    crate::note!(
        "prone-lab: ask way={way} id={} auto={} reason={} stance={} since_shot_ms={} since_up_ms={since_up} blend={:.2} weapon={weapon:#010x} kind={kind} aiming={} aimcam={} action={mode}/{mode_2} strafe={strafing} fp={}{} asked={} call={}",
        crate::prone_lab::down_id(way),
        s.flags.branch,
        s.flags.why,
        stance_name(stance),
        ago(s.last_shot, Instant::now()),
        blend_of(ped),
        u8::from(aiming),
        u8::from(aimcam),
        u8::from(crate::toggles::FIRST_PERSON_ON.load(Ordering::Relaxed)),
        motion_fields(),
        stance_name(Some(first)),
        u8::from(sent),
    );
}

fn lab_finish(s: &mut State, ped: [u64; 2], reason: &str, stance: Option<u64>) {
    if !s.lab_open {
        return;
    }
    // The count on this frame is part of the try. A long try used to fill the sample list before the count moved, and the verdict then said none.
    if let (Some(t0), Some(st)) = (s.mark, stance) {
        let ms = t0.elapsed().as_millis() as u64;
        let st = st as u8;
        if s.shots.last().map(|sh| sh.stance) != Some(st) {
            s.shots.push(Shot { ms, stance: st });
        }
    }
    s.lab_open = false;
    lab_state(s, ped, "end");
    let asked = s.prone_at_ms.is_some();
    let origin = s.prone_at_ms.unwrap_or(0);
    let to_sample = |sh: &Shot, zero: u64| crate::prone_lab::Sample {
        ms: sh.ms.saturating_sub(zero),
        stance: sh.stance,
    };
    let (samples, instant) = if asked {
        let samples = s
            .shots
            .iter()
            .filter(|sh| sh.ms >= origin)
            .map(|sh| to_sample(sh, origin))
            .collect::<Vec<_>>();
        (samples, s.instant_ms.map(|t| t.saturating_sub(origin)))
    } else {
        (s.shots.iter().map(|sh| to_sample(sh, 0)).collect(), None)
    };
    let v = crate::prone_lab::judge(&samples, instant);
    let pace = s.entry.and_then(|e| e.pace).unwrap_or(-1.0);
    let (weapon, kind) = weapon_tag(ped);
    let way = usize::from(s.flags.way);
    let prone_ms = v
        .prone_ms
        .map(|n| n.to_string())
        .unwrap_or_else(|| "-".into());
    let instant_at = s
        .instant_ms
        .map(|n| n.to_string())
        .unwrap_or_else(|| "-".into());
    crate::note!(
        "prone-lab: end way={way} id={} auto={} why={} reason={reason} verdict={} followed={} prone_ms={prone_ms} instant_ms={instant_at} crouched={} asks={} pace={pace:.1} weapon={weapon:#010x} kind={kind}",
        crate::prone_lab::down_id(way),
        s.flags.branch,
        s.flags.why,
        v.word,
        u8::from(v.followed),
        u8::from(v.saw_crouch),
        s.prone_asks,
    );
}

fn count_chain(samples: &[(u64, u8)]) -> String {
    let mut out = String::new();
    let mut prev = 255u8;
    for (ms, stance) in samples {
        if *stance == prev {
            continue;
        }
        if !out.is_empty() {
            out.push(',');
        }
        out.push_str(&format!("{ms}:{}", stance_name(Some(u64::from(*stance)))));
        prev = *stance;
    }
    if let Some((ms, stance)) = samples.last()
        && !out.ends_with(&format!("{ms}:{}", stance_name(Some(u64::from(*stance)))))
    {
        if !out.is_empty() {
            out.push(',');
        }
        out.push_str(&format!("{ms}:{}", stance_name(Some(u64::from(*stance)))));
    }
    if out.is_empty() { "-".into() } else { out }
}

fn fire_held() -> bool {
    native(GET_CONTROL_NORMAL, &[0, INPUT_ATTACK])
        .map(|r| f32::from_bits(r[0] as u32))
        .is_some_and(|n| n.is_finite() && n >= TRIGGER_FELT)
}

fn aim_hold_name(kind: u8) -> &'static str {
    match kind {
        1 => "reload",
        2 => "trigger",
        _ => "none",
    }
}

fn lab_up_ask(s: &State, ped: [u64; 2], stance: Option<u64>, now: Instant) {
    let way = crate::prone_lab::up_choice();
    let (weapon, kind) = weapon_tag(ped);
    let aiming = native(GET_PLAYER_INDEX, &[]).is_some_and(|r| yes(IS_PLAYER_FREE_AIMING, &[r[0]]));
    let firing = yes(IS_PED_SHOOTING, &ped);
    let reloading = yes(IS_PED_RELOADING, &ped);
    crate::note!(
        "prone-lab: up ask way={way} id={} stance={} weapon={weapon:#010x} kind={kind} aiming={} firing={} fire_held={} reloading={} since_shot_ms={} since_aim_ms={} aim_hold={} item_check={} use_check={}{}",
        crate::prone_lab::up_id(way),
        stance_name(stance),
        u8::from(aiming),
        u8::from(firing),
        u8::from(fire_held()),
        u8::from(reloading),
        ago(s.last_shot, now),
        ago(s.last_aim, now),
        aim_hold_name(s.aim_hold),
        u8::from(GATED.load(Ordering::Relaxed)),
        u8::from(USE_OPEN.load(Ordering::Relaxed)),
        motion_fields(),
    );
}

fn lab_up_end(s: &State, ped: [u64; 2], stance: Option<u64>, stood: bool, now: Instant) {
    let way = crate::prone_lab::up_choice();
    let ms = s.up_mark.map(|t| t.elapsed().as_millis()).unwrap_or(0);
    let word = crate::prone_lab::up_verdict(stood, s.up_forced);
    let (weapon, kind) = weapon_tag(ped);
    crate::note!(
        "prone-lab: up end way={way} id={} verdict={word} ms={ms} asks={} stance={} count={} weapon={weapon:#010x} kind={kind}{}",
        crate::prone_lab::up_id(way),
        s.up_asks,
        stance_name(stance),
        count_chain(&s.up_samples),
        motion_fields(),
    );
    let _ = now;
}

fn send_stand(s: &mut State, ped: [u64; 2], instant: u64, now: Instant) {
    let sent = native(SET_STANCE, &[ped[0], ped[1], STANDING, instant]).is_some();
    s.up_sent = true;
    s.up_asks = s.up_asks.saturating_add(1);
    s.up_last = Some(now);
    if instant != 0 {
        s.up_forced = true;
    }
    let how = if instant == 0 {
        "to stand"
    } else {
        "to stand at once"
    };
    crate::note!(
        "prone: asked the game {how} from {} (call found: {sent}); {}",
        stance_name(native(GET_STANCE, &ped).map(|r| r[0] & 0xffff_ffff)),
        s.tally.line(now)
    );
}

fn begin_stand(s: &mut State, ped: [u64; 2], stance: Option<u64>, now: Instant) {
    if s.up_open {
        s.phase = Phase::Rising {
            since: s.up_mark.unwrap_or(now),
        };
        return;
    }
    let plan = crate::prone_lab::up_plan(crate::prone_lab::up_choice());
    s.aim_hold = if s.trigger_aim.on.is_some() {
        2
    } else if s.reload_aim.on.is_some() {
        1
    } else {
        0
    };
    reload_aim_off(s);
    crate::prone_probe::hold(false);
    if !plan.keep_use_until_standing {
        use_gate(false);
    }
    s.up_mark = Some(now);
    s.up_asks = 0;
    s.up_forced = false;
    s.up_stuck_said = false;
    s.up_samples.clear();
    s.up_open = true;
    s.up_frames = 0;
    s.up_sent = false;
    s.up_last = None;
    s.up_samples.push((0, stance.unwrap_or(255) as u8));
    s.pending = None;
    s.pending_at = None;
    s.move_at = Some(now);
    s.lie_at = None;
    s.phase = Phase::Rising { since: now };
    lab_up_ask(s, ped, stance, now);
    let blend = blend_of(ped);
    if crate::prone_lab::moves_first(crate::prone_lab::up_choice())
        && !crate::prone_lab::already_moving(blend)
    {
        s.stick_on = true;
        s.stick_at = Some(now);
        s.stick_from = place(ped);
        s.stick_at_last = s.stick_from;
        let why = if blend.is_finite() { "still" } else { "unread" };
        crate::note!(
            "prone-lab: move-first on reason={why} pace={blend:.2} aim_hold={}",
            aim_hold_name(s.aim_hold)
        );
    } else if crate::prone_lab::stand_ask_ready(plan, 0, ago(s.last_shot, now)) {
        if crate::prone_lab::moves_first(crate::prone_lab::up_choice()) {
            crate::note!("prone-lab: move-first on reason=already_moving pace={blend:.2}");
        }
        send_stand(s, ped, 0, now);
    }
}

fn step_rise(
    s: &mut State,
    ped: [u64; 2],
    stance: Option<u64>,
    since: Instant,
    _want: bool,
    now: Instant,
) {
    if blocked(ped).is_some() {
        stick_let_go(s, "blocked");
        end(s, "");
        return;
    }
    if yes(IS_PED_SHOOTING, &ped) {
        s.last_shot = Some(now);
    }
    if native(GET_PLAYER_INDEX, &[]).is_some_and(|r| yes(IS_PLAYER_FREE_AIMING, &[r[0]])) {
        s.last_aim = Some(now);
    }
    let ms = s
        .up_mark
        .map(|t| t.elapsed().as_millis() as u64)
        .unwrap_or(0);
    let st_now = stance.unwrap_or(255) as u8;
    let push = match s.up_samples.last() {
        None => true,
        Some((prev_ms, prev_st)) => *prev_st != st_now || ms.saturating_sub(*prev_ms) >= 400,
    };
    if s.up_samples.len() < 240 && push {
        s.up_samples.push((ms, st_now));
    }
    if s.stick_on && !s.up_sent {
        let blend = blend_of(ped);
        let waited = s
            .stick_at
            .map(|t| now.saturating_duration_since(t).as_millis() as u64)
            .unwrap_or(0);
        if crate::prone_lab::crawl_ready(blend, waited) {
            crate::note!("prone-lab: move-first stand pace={blend:.2} waited_ms={waited}");
            send_stand(s, ped, 0, now);
        }
    }
    if stance != Some(PRONE) {
        lab_up_end(s, ped, stance, true, now);
        crate::note!(
            "prone: up after {} ms, stance now {}",
            since.elapsed().as_millis(),
            stance_name(stance)
        );
        s.phase = Phase::Settle { since: now };
        return;
    }
    let plan = crate::prone_lab::up_plan(crate::prone_lab::up_choice());
    s.up_frames = s.up_frames.saturating_add(1);
    if !s.up_sent && crate::prone_lab::stand_ask_ready(plan, s.up_frames, ago(s.last_shot, now)) {
        send_stand(s, ped, 0, now);
    } else if s.up_sent
        && !s.up_forced
        && plan.reask_ms > 0
        && s.up_last
            .is_some_and(|t| t.elapsed() >= Duration::from_millis(plan.reask_ms))
    {
        send_stand(s, ped, 0, now);
    }
    if !s.up_forced && since.elapsed() >= Duration::from_millis(plan.force_after_ms) {
        send_stand(s, ped, 1, now);
        crate::note!(
            "prone: still prone {} ms after asking to stand; asked again, to switch at once",
            since.elapsed().as_millis()
        );
    }
    if s.up_forced
        && !s.up_stuck_said
        && since.elapsed() >= Duration::from_millis(plan.force_after_ms + 1500)
    {
        s.up_stuck_said = true;
        lab_up_end(s, ped, stance, false, now);
    }
}

fn set(on: bool, how: &str) -> bool {
    if WANT.swap(on, Ordering::Relaxed) != on {
        crate::note!(
            "prone: {how} asks for prone {}",
            if on { "on" } else { "off" }
        );
    }
    on
}

pub fn is_on() -> bool {
    WANT.load(Ordering::Relaxed)
}

pub fn toggle() -> bool {
    set(!is_on(), "the menu")
}

pub fn weapons() -> bool {
    WEAPONS.load(Ordering::Relaxed)
}

pub fn hold_fire() -> bool {
    HOLD_FIRE.load(Ordering::Relaxed)
}

pub fn toggle_hold_fire() -> bool {
    let on = !HOLD_FIRE.fetch_xor(true, Ordering::Relaxed);
    crate::note!(
        "prone-lab: hold fire while moving {}",
        if on { "on" } else { "off" }
    );
    on
}

pub fn toggle_weapons() -> bool {
    let on = !WEAPONS.fetch_xor(true, Ordering::Relaxed);
    crate::note!(
        "prone: weapons while prone {}",
        if on {
            "on (takes effect while prone)"
        } else {
            "off"
        }
    );
    on
}

/// One controller choice watched over time: buttons pressed together, or one button pressed twice. Gives the new
/// prone state once per gesture, a moment after the buttons are let go (see `AFTER_LET_GO`). For a double press
/// that is the opposite of what it was at the first press, whatever the game did with that press itself.
#[derive(Default)]
struct Gesture {
    since: Option<Instant>,
    done: bool,
    first: Option<Instant>,
    was_on: bool,
    /// The gesture was made; this is what it asks for once the buttons are up.
    armed: Option<bool>,
    let_go: Option<Instant>,
    /// Since when any of the buttons has been down, and whether that has been too long to still be a press.
    down: Option<Instant>,
    dead: bool,
}

impl Gesture {
    const fn new() -> Self {
        Gesture {
            since: None,
            done: false,
            first: None,
            was_on: false,
            armed: None,
            let_go: None,
            down: None,
            dead: false,
        }
    }

    /// `held`: every button of the choice is down; `any`: at least one still is; `alone`: none of the buttons that
    /// make it something else is. Buttons pressed together count once they have been down on their own for
    /// `SETTLE`, so that L3 landing a moment before R3 stays the game's focus; a press that was ever not alone
    /// counts for nothing, and neither does one held so long that it is the game's own hold.
    fn step(
        &mut self,
        twice: bool,
        held: bool,
        any: bool,
        alone: bool,
        on: bool,
        now: Instant,
    ) -> Option<bool> {
        if !alone {
            self.first = None;
            self.armed = None;
        }
        if !any {
            (self.since, self.down, self.done, self.dead) = (None, None, false, false);
            let Some(target) = self.armed else {
                self.let_go = None;
                return None;
            };
            if now.duration_since(*self.let_go.get_or_insert(now)) < AFTER_LET_GO {
                return None;
            }
            self.armed = None;
            self.let_go = None;
            return Some(target);
        }
        self.let_go = None;
        if now.duration_since(*self.down.get_or_insert(now)) >= HELD_TOO_LONG {
            self.dead = true;
            self.armed = None;
        }
        if !held {
            self.since = None;
            self.done = false;
            return None;
        }
        let since = *self.since.get_or_insert(now);
        if !alone {
            self.done = true;
        }
        if self.done || self.dead || (!twice && now.duration_since(since) < SETTLE) {
            return None;
        }
        self.done = true;
        if !twice {
            self.armed = Some(!on);
            return None;
        }
        match self.first.take() {
            Some(t) if since.duration_since(t) <= TWICE_WITHIN => self.armed = Some(!self.was_on),
            _ => {
                self.first = Some(since);
                self.was_on = on;
            }
        }
        None
    }
}

/// No line on screen for it: the player sees the character lie down or get up. A press that does nothing still
/// says why (see `end`).
fn flip(on: bool, how: &str) {
    if is_on() != on {
        set(on, how);
    }
}

/// The dive test, once the player has landed: prone from here on, as if the prone buttons had been pressed.
pub(crate) fn from_dive() {
    flip(true, "the dive");
}

/// The prone key, from the worker thread.
pub fn poll() {
    static KEY_DOWN: AtomicBool = AtomicBool::new(false);
    let key = KEY.load(Ordering::Relaxed);
    let down = key != 0 && !crate::menu::is_open() && crate::pressed(key);
    if down && !KEY_DOWN.swap(true, Ordering::Relaxed) {
        flip(!is_on(), "the key");
    } else if !down {
        KEY_DOWN.store(false, Ordering::Relaxed);
    }
}

/// The prone buttons, from the controller thread with the buttons it has just read (every 15 ms, so that a short
/// press is not missed). `buttons` is 0 while the controller drives the menu.
pub fn pad(buttons: u32) {
    static GESTURE: Mutex<Gesture> = Mutex::new(Gesture::new());
    let (mask, twice, ..) = PADS[pad_choice()];
    if mask == 0 || mask == crate::hotkey::PAD_FP.load(Ordering::Relaxed) {
        return;
    }
    if mask & OWN != 0 {
        // Mute and PS: one press as the button goes down. A bounce that returns inside BUTTON_REARM_MS does not count.
        static EDGE: Mutex<(bool, Option<Instant>)> = Mutex::new((false, None));
        let down = buttons & mask == mask;
        let now = Instant::now();
        let mut edge = EDGE.lock().unwrap();
        let up_ms = edge
            .1
            .map(|t| now.saturating_duration_since(t).as_millis() as u64);
        let fire =
            crate::prone_lab::button_rising(edge.0, down, edge.1.map(|_| up_ms.unwrap_or(0)));
        if !down {
            if edge.0 {
                edge.1 = Some(now);
            }
            edge.0 = false;
        } else if !edge.0 {
            edge.0 = true;
            if fire {
                drop(edge);
                flip(!is_on(), "the controller");
            } else {
                crate::note!("prone-lab: press dropped reason=button_rearm");
            }
        }
        return;
    }
    let (held, alone) = (buttons & mask == mask, buttons & NOT_ALONE & !mask == 0);
    if crouch_in_chord(mask, twice) && held && alone {
        crate::prone_probe::chord(CHORD_KEEPS_CROUCH_OUT_MS);
    }
    let new = GESTURE.lock().unwrap().step(
        twice,
        held,
        buttons & mask != 0,
        alone,
        is_on(),
        Instant::now(),
    );
    if let Some(on) = new {
        flip(on, "the controller");
    }
}

/// Buttons pressed together, the crouch button one of them: the game would crouch as it comes up.
fn crouch_in_chord(mask: u32, twice: bool) -> bool {
    !twice && mask & PAD_L3 != 0 && mask != PAD_L3
}

pub fn pad_choice() -> usize {
    PAD.load(Ordering::Relaxed) % PADS.len()
}

pub fn step_pad(fwd: bool) -> String {
    let n = PADS.len();
    let k = (pad_choice() + if fwd { 1 } else { n - 1 }) % n;
    PAD.store(k, Ordering::Relaxed);
    pad_label(k)
}

pub fn pad_label(k: usize) -> String {
    match PADS[k % PADS.len()] {
        (0, ..) => tr("Off").to_string(),
        (_, true, _) => tr("L3 twice").to_string(),
        (_, _, name) => name.to_string(),
    }
}

pub fn way_index() -> usize {
    crate::prone_lab::down_choice()
}

pub fn way_label() -> String {
    crate::prone_lab::down_name(crate::prone_lab::down_choice()).to_string()
}

pub fn step_way(fwd: bool) -> String {
    let k = crate::prone_lab::step_down(fwd);
    // The hidden flag stays off, so putting the released files back is crouch-first again.
    STRAIGHT.store(false, Ordering::Relaxed);
    crate::note!(
        "prone-lab: way down now {k} {}",
        crate::prone_lab::down_id(k)
    );
    crate::prone_lab::down_name(k).to_string()
}

pub fn up_index() -> usize {
    crate::prone_lab::up_choice()
}

pub fn up_label() -> String {
    crate::prone_lab::up_name(crate::prone_lab::up_choice()).to_string()
}

pub fn step_up(fwd: bool) -> String {
    let k = crate::prone_lab::step_up(fwd);
    crate::note!("prone-lab: way up now {k} {}", crate::prone_lab::up_id(k));
    crate::prone_lab::up_name(k).to_string()
}

pub const WAY_COUNT: usize = crate::prone_lab::DOWN_COUNT;
pub const UP_COUNT: usize = crate::prone_lab::UP_COUNT;

pub fn to_settings() -> String {
    format!(
        "key_prone={:x}\npad_prone={}\nprone_weapons={}\nprone_straight=0\nprone_list=9\nprone9_down={}\nprone9_up={}\nhold_fire={}\n",
        KEY.load(Ordering::Relaxed),
        pad_choice(),
        u8::from(weapons()),
        crate::prone_lab::down_choice(),
        crate::prone_lab::up_choice(),
        u8::from(hold_fire())
    )
}

pub fn from_settings(get: &dyn Fn(&str) -> Option<String>) {
    if let Some(k) = get("key_prone")
        .and_then(|v| u16::from_str_radix(&v, 16).ok())
        .filter(|&k| k < 0xff)
    {
        KEY.store(k, Ordering::Relaxed);
    }
    if let Some(k) = get("pad_prone")
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&k| k < PADS.len())
    {
        PAD.store(k, Ordering::Relaxed);
    }
    WEAPONS.store(
        get("prone_weapons").as_deref() == Some("1"),
        Ordering::Relaxed,
    );
    if let Some(v) = get("hold_fire") {
        HOLD_FIRE.store(v == "1", Ordering::Relaxed);
    }
    // Labs 1 to 8 saved their ways under other names and with other lists. This build reads prone9_ only, so an
    // older build's choice is never taken for one of this build's.
    if get("prone_list").as_deref() == Some("9") {
        if let Some(k) = get("prone9_down").and_then(|v| v.parse().ok()) {
            crate::prone_lab::set_down(k);
        }
        if let Some(k) = get("prone9_up").and_then(|v| v.parse().ok()) {
            crate::prone_lab::set_up(k);
        }
    }
    STRAIGHT.store(false, Ordering::Relaxed);
}

/// Reset everything: up, the game's own item check and the way down; the key and the controller choice stay.
pub fn reset() {
    set(false, "reset");
    WEAPONS.store(false, Ordering::Relaxed);
    STRAIGHT.store(false, Ordering::Relaxed);
    // What this build starts with. The way up the owner called good enough in lab 6 was "As it is now".
    crate::prone_lab::set_down(crate::prone_lab::STRAIGHT);
    crate::prone_lab::set_up(crate::prone_lab::UP_AS_NOW);
}

/// A leftover of an earlier copy of this DLL that never got to tidy up: the game's own check is put back.
pub fn start() {
    gate(false);
    use_gate(false);
}

pub fn shutdown() {
    set(false, "unloading");
    let down = STATE.lock().unwrap().phase != Phase::Up;
    if down {
        crate::scriptthread::call(frame);
    }
    gate(false);
    USE_SEEN.store(false, Ordering::Relaxed);
    use_gate(false);
    crate::prone_probe::shutdown();
    STATE.lock().unwrap().phase = Phase::Up;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_check_patch_is_a_whole_aligned_write_that_keeps_the_tail() {
        assert_eq!(ITEM_CHECK % 8, 0, "one atomic 8-byte store");
        assert_eq!(ITEM_CHECK_YES[..3], [0xB0, 0x01, 0xC3], "mov al, 1; ret");
        assert_eq!(
            ITEM_CHECK_YES[5..],
            ITEM_CHECK_GAME[5..8],
            "the second instruction stays whole for a thread already past the first"
        );
        assert_ne!(head(&ITEM_CHECK_YES), head(&ITEM_CHECK_GAME));
        let call_to = ITEM_CHECK_CALLER
            + 5
            + u64::from(u32::from_le_bytes(
                ITEM_CHECK_CALL[1..5].try_into().unwrap(),
            ));
        assert_eq!(
            call_to, ITEM_CHECK,
            "the checked caller is the one that calls this check"
        );
    }

    #[test]
    fn the_aim_is_given_ahead_of_a_reload_and_given_back_after_it() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let hand = |clip: u32, reloading: bool| Hand {
            armed: true,
            aiming: false,
            reloading,
            clip: Some(clip),
            press: false,
        };

        let mut r = ReloadAim::new();
        assert_eq!(r.step(hand(2, false), at(0)), None);
        assert_eq!(
            r.step(hand(1, false), at(100)),
            None,
            "the last rounds are fired as the player fires them"
        );
        assert_eq!(
            r.step(hand(0, false), at(200)),
            Some(true),
            "empty: given at once"
        );
        assert_eq!(r.step(hand(0, false), at(300)), None);
        assert_eq!(
            r.step(hand(0, true), at(400)),
            None,
            "kept through the reload"
        );
        assert!(r.began);
        assert_eq!(r.step(hand(3, true), at(1500)), None);
        assert_eq!(
            r.step(hand(3, false), at(1600)),
            Some(false),
            "given back when the reload is over"
        );
        assert_eq!(r.step(hand(3, false), at(1700)), None);

        let mut r = ReloadAim::new();
        assert_eq!(r.step(hand(0, false), at(5000)), Some(true));
        assert_eq!(r.step(hand(0, false), at(7400)), None);
        assert_eq!(
            r.step(hand(0, false), at(7600)),
            Some(false),
            "no reload came (nothing to reload with)"
        );
        assert_eq!(
            r.step(hand(0, false), at(7700)),
            None,
            "and not given again at that count"
        );
        assert_eq!(r.step(hand(3, false), at(8000)), None);
        assert_eq!(
            r.step(hand(0, false), at(9000)),
            Some(true),
            "given again once the clip has been filled"
        );

        let mut r = ReloadAim::new();
        assert_eq!(
            r.step(
                Hand {
                    aiming: true,
                    ..hand(0, false)
                },
                at(0)
            ),
            None,
            "the player's own aim is left alone"
        );
        assert_eq!(
            r.step(
                Hand {
                    aiming: true,
                    ..hand(0, true)
                },
                at(50)
            ),
            None,
            "and so is a reload under it"
        );
        assert_eq!(
            r.step(
                Hand {
                    clip: None,
                    ..hand(0, false)
                },
                at(200)
            ),
            None,
            "no count, no guess"
        );

        let mut r = ReloadAim::new();
        assert_eq!(r.step(hand(5, false), at(0)), None);
        assert_eq!(
            r.step(hand(5, true), at(100)),
            None,
            "a reload already begun is left alone: the aim would come too late"
        );
        assert!(r.began);
        assert_eq!(r.step(hand(9, false), at(1500)), None);

        let mut r = ReloadAim::new();
        assert_eq!(r.step(hand(0, false), at(0)), Some(true));
        assert_eq!(
            r.step(hand(7, false), at(100)),
            Some(false),
            "another weapon in hand"
        );
        assert_eq!(r.step(hand(0, false), at(200)), Some(true));
        assert_eq!(
            r.step(
                Hand {
                    armed: false,
                    ..hand(0, false)
                },
                at(300)
            ),
            Some(false),
            "weapon put away"
        );
        assert_eq!(r.step(hand(0, false), at(400)), Some(true));
        assert_eq!(r.step(hand(0, true), at(500)), None);
        assert_eq!(
            r.step(hand(0, true), at(8500)),
            Some(false),
            "never kept for good"
        );
        assert_eq!(
            r.step(hand(0, true), at(8516)),
            None,
            "nor given again to the same reload"
        );
    }

    #[test]
    fn a_caught_press_of_the_reload_button_is_passed_on_once_the_game_aims() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let hand = |clip: u32, reloading: bool| Hand {
            armed: true,
            aiming: false,
            reloading,
            clip: Some(clip),
            press: false,
        };

        let mut r = ReloadAim::new();
        assert_eq!(r.step(hand(12, false), at(0)), None);
        assert_eq!(
            r.step(
                Hand {
                    press: true,
                    ..hand(12, false)
                },
                at(16)
            ),
            Some(true),
            "the aim first"
        );
        assert!(
            r.caught && r.holds_press() && !r.asks_reload(at(16)),
            "not before the game aims"
        );
        r.taken_at = Some(at(40));
        assert_eq!(
            r.step(
                Hand {
                    aiming: true,
                    ..hand(12, false)
                },
                at(48)
            ),
            None
        );
        assert!(
            !r.asks_reload(at(100)),
            "the game is left to settle in the aim"
        );
        assert!(r.asks_reload(at(160)), "then the weapon is asked to reload");
        assert!(
            !r.asks_reload(at(176)) && !r.asks_reload(at(300)),
            "not with every frame"
        );
        assert!(
            r.asks_reload(at(360)) && r.holds_press(),
            "but again while no reload has come of it"
        );
        assert_eq!(
            r.step(
                Hand {
                    aiming: true,
                    ..hand(12, true)
                },
                at(400)
            ),
            None,
            "the reload keeps the aim"
        );
        assert!(
            !r.asks_reload(at(600)) && !r.holds_press(),
            "and is not asked for again"
        );
        assert_eq!(
            r.step(hand(30, false), at(2000)),
            Some(false),
            "given back when the reload is over"
        );

        let mut r = ReloadAim::new();
        assert_eq!(
            r.step(
                Hand {
                    press: true,
                    ..hand(12, false)
                },
                at(0)
            ),
            Some(true)
        );
        assert_eq!(
            r.step(hand(12, false), at(900)),
            None,
            "rounds in the clip do not give a caught press back"
        );
        assert_eq!(
            r.step(hand(12, false), at(1100)),
            Some(false),
            "no reload came of it"
        );
        assert_eq!(r.spent, None, "and the next press is caught again");
        assert_eq!(
            r.step(
                Hand {
                    press: true,
                    ..hand(12, false)
                },
                at(1200)
            ),
            Some(true)
        );

        let mut r = ReloadAim::new();
        assert_eq!(
            r.step(
                Hand {
                    press: true,
                    aiming: true,
                    ..hand(12, false)
                },
                at(0)
            ),
            None,
            "the player's own aim needs no help"
        );
        assert_eq!(
            r.step(
                Hand {
                    press: true,
                    armed: false,
                    ..hand(12, false)
                },
                at(16)
            ),
            None
        );
    }

    #[test]
    fn the_reload_button_is_learned_only_from_one_button_going_down_with_the_action() {
        assert_eq!(reload_button(0, true, PAD_B), PAD_B);
        assert_eq!(
            reload_button(0, true, PAD_B | PAD_L3),
            PAD_B,
            "sticks and the like are not candidates"
        );
        assert_eq!(
            reload_button(0, true, PAD_B | PAD_A),
            0,
            "two candidates: nothing learned"
        );
        assert_eq!(reload_button(PAD_B, true, PAD_B | PAD_A), PAD_B);
        assert_eq!(
            reload_button(0, false, PAD_B),
            0,
            "the action did not go down"
        );
        assert_eq!(
            reload_button(PAD_B, true, 0),
            PAD_B,
            "held for the player, no button down: kept"
        );
        assert_eq!(
            reload_button(PAD_B, true, PAD_X),
            PAD_X,
            "seen on another button: learned anew"
        );
    }

    /// Seen in play: given at two rounds left and given back at two rounds or more, the aim went on and off with
    /// every frame. Whatever is in hand, an aim just given is kept while nothing changes.
    #[test]
    fn the_aim_is_never_given_and_given_back_frame_by_frame() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        for clip in [None, Some(0), Some(1), Some(2), Some(3), Some(30)] {
            for reloading in [false, true] {
                for aiming in [false, true] {
                    let h = Hand {
                        armed: true,
                        aiming,
                        reloading,
                        clip,
                        press: false,
                    };
                    let mut r = ReloadAim::new();
                    let mut turns = 0;
                    for frame in 0..120 {
                        turns += u32::from(r.step(h, at(frame * 16)).is_some());
                    }
                    assert!(
                        turns <= 1,
                        "clip {clip:?}, reloading {reloading}, aiming {aiming}: {turns} turns in two seconds"
                    );
                }
            }
        }
    }

    #[test]
    fn a_long_gun_is_aimed_while_its_trigger_is_down_and_a_while_after() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let grip = |trigger: bool, aiming: bool| Grip {
            long: true,
            aiming,
            reloading: false,
            trigger,
        };

        let mut t = TriggerAim::new();
        assert_eq!(t.step(grip(false, false), at(0)), None);
        assert_eq!(
            t.step(grip(true, false), at(16)),
            Some(true),
            "trigger down: the aim"
        );
        assert_eq!(t.taken_at, None);
        assert_eq!(t.step(grip(true, true), at(40)), None);
        assert_eq!(t.taken_at, Some(at(40)), "the game aims");
        assert_eq!(
            t.step(grip(false, true), at(300)),
            None,
            "kept between single shots"
        );
        assert_eq!(t.step(grip(true, true), at(700)), None);
        assert_eq!(t.step(grip(false, true), at(1300)), None);
        assert_eq!(
            t.step(grip(false, true), at(1500)),
            Some(false),
            "given back a while after the trigger is let go"
        );
        assert_eq!(t.step(grip(false, false), at(1516)), None);

        let mut t = TriggerAim::new();
        assert_eq!(
            t.step(grip(true, true), at(0)),
            None,
            "the player's own aim needs no help"
        );
        assert_eq!(
            t.step(
                Grip {
                    long: false,
                    ..grip(true, false)
                },
                at(16)
            ),
            None,
            "nor does a handgun, which turns by itself"
        );

        let mut t = TriggerAim::new();
        assert_eq!(t.step(grip(true, false), at(0)), Some(true));
        assert_eq!(
            t.step(
                Grip {
                    reloading: true,
                    ..grip(false, true)
                },
                at(2000)
            ),
            None,
            "kept through a reload begun under it"
        );
        assert_eq!(t.step(grip(false, true), at(2016)), Some(false));
        assert_eq!(t.step(grip(true, false), at(3000)), Some(true));
        assert_eq!(
            t.step(
                Grip {
                    long: false,
                    ..grip(true, true)
                },
                at(3016)
            ),
            Some(false),
            "another weapon in hand, or none"
        );
    }

    #[test]
    fn the_trigger_aim_is_never_given_and_given_back_frame_by_frame() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        for long in [false, true] {
            for trigger in [false, true] {
                for reloading in [false, true] {
                    for aiming in [false, true] {
                        let mut t = TriggerAim::new();
                        let mut turns = 0;
                        for frame in 0..120 {
                            turns += u32::from(
                                t.step(
                                    Grip {
                                        long,
                                        aiming,
                                        reloading,
                                        trigger,
                                    },
                                    at(frame * 16),
                                )
                                .is_some(),
                            );
                        }
                        assert!(
                            turns <= 1,
                            "long {long}, trigger {trigger}, reloading {reloading}, aiming {aiming}: {turns} turns in two seconds"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_game_is_told_to_switch_at_once_only_when_its_count_does_not_follow_a_straight_way_down()
    {
        let ms = Duration::from_millis;
        assert!(
            !straight_failed(true, Some(STANDING), ms(300)),
            "the game is given time to go down its own way"
        );
        assert!(!straight_failed(true, Some(STANDING), STRAIGHT_WAIT));
        assert!(
            straight_failed(true, Some(STANDING), STRAIGHT_WAIT + ms(1)),
            "nothing came of it"
        );
        assert!(
            !straight_failed(true, Some(CROUCHING), ms(3000)),
            "on the way by a crouch the game began itself"
        );
        assert!(!straight_failed(true, Some(PRONE), ms(3000)));
        assert!(
            !straight_failed(false, Some(STANDING), ms(3000)),
            "not asked straight: the old road, with its own waits"
        );
        assert!(STRAIGHT_WAIT < RETRY_AFTER);
        assert!(
            !STRAIGHT.load(Ordering::Relaxed),
            "from standing it is a crouch first unless the settings file says otherwise"
        );
        assert!(
            CROUCH_WITHIN < RETRY_AFTER && RETRY_AFTER < GIVE_UP_AFTER,
            "a crouch that does not come is not waited for longer than prone itself"
        );
        assert_eq!(
            over_ground([0.0, 0.0, 5.0], [3.0, 4.0, 9.0]),
            5.0,
            "height does not count"
        );
    }

    /// Seen in play: asked for prone straight from standing, the game mostly put the body on the ground with no
    /// animation and went on counting the player as standing; from a crouch it lay down its own way every time.
    #[test]
    fn from_standing_a_crouch_is_asked_for_first_and_prone_from_there() {
        assert_eq!(first_stance(Some(STANDING), false), CROUCHING);
        assert_eq!(
            first_stance(Some(CROUCHING), false),
            PRONE,
            "from a crouch the game lies down its own way"
        );
        assert_eq!(
            first_stance(Some(STANDING), true),
            PRONE,
            "the straight way, where the settings file asks for it"
        );
        assert_eq!(first_stance(Some(CROUCHING), true), PRONE);
        assert_eq!(
            first_stance(Some(PRONE), false),
            PRONE,
            "asked for again while still down"
        );
        assert_eq!(first_stance(None, false), PRONE);
    }

    #[test]
    fn the_crouch_button_is_kept_out_only_for_prone_buttons_pressed_together_with_it() {
        for (mask, twice, name) in PADS {
            let want = name.contains("+ L3");
            assert_eq!(crouch_in_chord(mask, twice), want, "{name}");
        }
        assert!(
            !crouch_in_chord(PAD_L3, true),
            "pressed twice, the first press is the game's own crouch"
        );
        assert!(!crouch_in_chord(PAD_LB | PAD_RB, false));
    }

    #[test]
    fn only_long_guns_are_aimed_by_the_trigger() {
        let kind = |gun, pistol, revolver, rifle, sniper, shotgun, two_handed| {
            long_kind([gun, pistol, revolver, rifle, sniper, shotgun, two_handed])
        };
        assert!(
            kind(true, false, false, true, false, false, true),
            "a rifle"
        );
        assert!(
            kind(true, false, false, false, true, false, false),
            "a sniper rifle, whatever its grip is said to be"
        );
        assert!(
            kind(true, false, false, false, false, false, true),
            "any other gun held in two hands"
        );
        assert!(
            !kind(true, true, false, false, false, false, false),
            "a pistol"
        );
        assert!(
            !kind(true, true, false, false, false, false, true),
            "a pistol, whatever its grip is said to be"
        );
        assert!(
            !kind(true, false, true, false, false, false, false),
            "a revolver"
        );
        assert!(
            !kind(false, false, false, false, false, false, true),
            "a bat"
        );
        assert!(!long_kind([false; 7]), "nothing in hand");
    }

    #[test]
    fn use_test_changes_one_byte_in_one_aligned_store_and_only_over_known_code() {
        assert_eq!((USE_CHECK + 8) % 8, 0, "one atomic 8-byte store");
        assert_eq!(
            USE_CHECK_GAME[USE_JUMP..USE_JUMP + 2],
            [USE_JUMP_GAME, 0x40],
            "jne +40h, right behind test al, al"
        );
        assert_eq!(USE_CHECK_GAME[10..12], [0x84, 0xC0]);
        assert!((8..16).contains(&USE_JUMP), "the byte is inside the store");
        let mut open = USE_CHECK_GAME;
        open[USE_JUMP] = USE_JUMP_ALWAYS;
        assert_eq!(
            use_plan(&USE_CHECK_GAME, true),
            Gate::Write(head(&open[8..])),
            "jmp +40h, everything else as it was"
        );
        assert_eq!(use_plan(&USE_CHECK_GAME, false), Gate::Same);
        assert_eq!(use_plan(&open, true), Gate::Same);
        assert_eq!(
            use_plan(&open, false),
            Gate::Write(head(&USE_CHECK_GAME[8..])),
            "a leftover is put back"
        );
        for i in (0..24).filter(|&i| i != USE_JUMP) {
            let mut other = USE_CHECK_GAME;
            other[i] ^= 1;
            assert_eq!(
                (use_plan(&other, true), use_plan(&other, false)),
                (Gate::Unknown, Gate::Unknown),
                "byte {i} differs: another build"
            );
        }
        let mut other = USE_CHECK_GAME;
        other[USE_JUMP] = 0x74;
        assert_eq!(use_plan(&other, true), Gate::Unknown);
    }

    #[test]
    fn item_check_is_only_written_over_known_code() {
        let caller = Some(ITEM_CHECK_CALL);
        let mut open = ITEM_CHECK_GAME;
        open[..8].copy_from_slice(&ITEM_CHECK_YES);
        assert_eq!(
            gate_plan(&ITEM_CHECK_GAME, caller, true),
            Gate::Write(head(&ITEM_CHECK_YES))
        );
        assert_eq!(gate_plan(&ITEM_CHECK_GAME, caller, false), Gate::Same);
        assert_eq!(gate_plan(&open, caller, true), Gate::Same);
        assert_eq!(
            gate_plan(&open, caller, false),
            Gate::Write(head(&ITEM_CHECK_GAME)),
            "a leftover is put back"
        );
        let mut other = ITEM_CHECK_GAME;
        other[1] = 0x27;
        assert_eq!(
            gate_plan(&other, caller, true),
            Gate::Unknown,
            "another build's check"
        );
        let mut tail = ITEM_CHECK_GAME;
        tail[9] ^= 1;
        assert_eq!(
            gate_plan(&tail, caller, true),
            Gate::Unknown,
            "the jump goes elsewhere"
        );
        assert_eq!(gate_plan(&ITEM_CHECK_GAME, None, true), Gate::Unknown);
        assert_eq!(
            gate_plan(
                &ITEM_CHECK_GAME,
                Some([0xE8, 0x59, 0, 0, 0, 0x84, 0xC0]),
                true
            ),
            Gate::Unknown,
            "the caller calls something else"
        );
        assert_eq!(
            gate_plan(&other, caller, false),
            Gate::Unknown,
            "never written over unknown code, not even to restore"
        );
    }

    #[test]
    fn buttons_pressed_together_flip_once_after_they_are_let_go() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut g = Gesture::new();
        // step(twice, every button down, any button down, alone, prone on, now)
        assert_eq!(
            g.step(false, true, true, true, false, at(0)),
            None,
            "not before the buttons have settled"
        );
        assert_eq!(
            g.step(false, true, true, true, false, at(45)),
            None,
            "and not while they are down: L3 still has its crouch to do"
        );
        assert_eq!(g.step(false, true, true, true, false, at(100)), None);
        assert_eq!(
            g.step(false, false, false, true, false, at(150)),
            None,
            "let go: the game crouches now"
        );
        assert_eq!(g.step(false, false, false, true, false, at(255)), None);
        assert_eq!(
            g.step(false, false, false, true, false, at(270)),
            Some(true),
            "a moment later prone is asked for"
        );
        // L3 lets go while Cross stays down, then comes back. That must not fire a second time.
        assert_eq!(
            g.step(false, false, true, true, true, at(400)),
            None,
            "L3 up, Cross held"
        );
        assert_eq!(
            g.step(false, true, true, true, true, at(450)),
            None,
            "L3 down again"
        );
        assert_eq!(g.step(false, true, true, true, true, at(500)), None);
        assert_eq!(g.step(false, false, false, true, true, at(560)), None);
        assert_eq!(
            g.step(false, false, false, true, true, at(680)),
            Some(false),
            "one flip when the chord is fully up"
        );
        assert_eq!(
            g.step(false, false, false, true, true, at(900)),
            None,
            "once"
        );

        assert_eq!(g.step(false, true, true, true, true, at(1000)), None);
        assert_eq!(g.step(false, true, true, true, true, at(1050)), None);
        assert_eq!(
            g.step(false, false, true, true, true, at(1100)),
            None,
            "Cross up, L3 still down: not yet"
        );
        assert_eq!(g.step(false, false, true, true, true, at(1190)), None);
        assert_eq!(g.step(false, false, false, true, true, at(1200)), None);
        assert_eq!(
            g.step(false, false, false, true, true, at(1320)),
            Some(false),
            "the same buttons get you up"
        );

        assert_eq!(g.step(false, true, true, true, false, at(2000)), None);
        assert_eq!(
            g.step(false, true, true, false, false, at(2015)),
            None,
            "R3 a moment after L3: the game's focus"
        );
        assert_eq!(
            g.step(false, true, true, true, false, at(2100)),
            None,
            "and letting R3 go first does not make it prone"
        );
        assert_eq!(g.step(false, false, false, true, false, at(2200)), None);
        assert_eq!(g.step(false, false, false, true, false, at(2400)), None);

        assert_eq!(g.step(false, true, true, true, false, at(2500)), None);
        assert_eq!(
            g.step(false, true, true, true, false, at(2560)),
            None,
            "made"
        );
        assert_eq!(
            g.step(false, true, true, false, false, at(2600)),
            None,
            "R3 joins after all: focus, not prone"
        );
        assert_eq!(g.step(false, false, false, true, false, at(2700)), None);
        assert_eq!(g.step(false, false, false, true, false, at(2900)), None);

        assert_eq!(g.step(false, true, true, true, false, at(3000)), None);
        assert_eq!(
            g.step(false, false, false, true, false, at(3030)),
            None,
            "let go before settling: nothing"
        );
        assert_eq!(g.step(false, false, false, true, false, at(3200)), None);

        assert_eq!(g.step(false, true, true, true, false, at(4000)), None);
        assert_eq!(g.step(false, true, true, true, false, at(4050)), None);
        assert_eq!(
            g.step(false, true, true, true, false, at(4500)),
            None,
            "held: that is the game's rest"
        );
        assert_eq!(g.step(false, false, false, true, false, at(4700)), None);
        assert_eq!(
            g.step(false, false, false, true, false, at(4900)),
            None,
            "so it is not prone as well"
        );

        assert_eq!(
            g.step(false, false, true, true, false, at(5000)),
            None,
            "L3 alone, held"
        );
        assert_eq!(g.step(false, false, true, true, false, at(5490)), None);
        assert_eq!(
            g.step(false, true, true, true, false, at(5500)),
            None,
            "Cross joining a long hold makes nothing"
        );
        assert_eq!(g.step(false, true, true, true, false, at(5560)), None);
        assert_eq!(g.step(false, false, false, true, false, at(5600)), None);
        assert_eq!(g.step(false, false, false, true, false, at(5800)), None);

        assert_eq!(g.step(false, true, true, true, false, at(6000)), None);
        assert_eq!(g.step(false, true, true, true, false, at(6050)), None);
        assert_eq!(g.step(false, false, false, true, false, at(6100)), None);
        assert_eq!(
            g.step(false, false, true, true, false, at(6150)),
            None,
            "a button down again before the moment has passed"
        );
        assert_eq!(g.step(false, false, false, true, false, at(6200)), None);
        assert_eq!(
            g.step(false, false, false, true, false, at(6310)),
            None,
            "the moment counts from the last let-go"
        );
        assert_eq!(
            g.step(false, false, false, true, false, at(6320)),
            Some(true)
        );
    }

    #[test]
    fn a_button_pressed_twice_flips_once_after_the_second_press() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut g = Gesture::new();
        assert_eq!(
            g.step(true, true, true, true, false, at(0)),
            None,
            "one press stays the game's crouch"
        );
        assert_eq!(g.step(true, true, true, true, false, at(100)), None);
        assert_eq!(g.step(true, false, false, true, false, at(120)), None);
        assert_eq!(g.step(true, false, false, true, false, at(290)), None);
        assert_eq!(
            g.step(true, true, true, true, false, at(300)),
            None,
            "the second press, still down"
        );
        assert_eq!(g.step(true, false, false, true, false, at(400)), None);
        assert_eq!(g.step(true, false, false, true, false, at(520)), Some(true));
        assert_eq!(g.step(true, false, false, true, true, at(535)), None);

        assert_eq!(g.step(true, true, true, true, true, at(2000)), None);
        assert_eq!(
            g.step(true, false, false, true, false, at(2100)),
            None,
            "the game ended prone on the first press"
        );
        assert_eq!(g.step(true, true, true, true, false, at(2300)), None);
        assert_eq!(g.step(true, false, false, true, false, at(2400)), None);
        assert_eq!(
            g.step(true, false, false, true, false, at(2520)),
            Some(false),
            "the second press still means up, not down again"
        );

        assert_eq!(g.step(true, true, true, true, false, at(3000)), None);
        assert_eq!(g.step(true, false, false, true, false, at(3100)), None);
        assert_eq!(
            g.step(true, true, true, true, false, at(3600)),
            None,
            "too slow: a new first press"
        );
        assert_eq!(g.step(true, false, false, true, false, at(3700)), None);
        assert_eq!(
            g.step(true, true, true, false, false, at(3800)),
            None,
            "with R3 it is focus and forgets the first press"
        );
        assert_eq!(g.step(true, false, false, true, false, at(3900)), None);
        assert_eq!(g.step(true, true, true, true, false, at(4000)), None);
        assert_eq!(g.step(true, false, false, true, false, at(4100)), None);
        assert_eq!(g.step(true, false, false, true, false, at(4300)), None);

        assert_eq!(g.step(true, true, true, true, false, at(5000)), None);
        assert_eq!(
            g.step(true, true, true, true, false, at(5600)),
            None,
            "a long first press is the game's rest, not a first press"
        );
        assert_eq!(g.step(true, false, false, true, false, at(5700)), None);
        assert_eq!(g.step(true, true, true, true, false, at(5900)), None);
        assert_eq!(g.step(true, false, false, true, false, at(6000)), None);
        assert_eq!(g.step(true, false, false, true, false, at(6200)), None);
    }

    #[test]
    fn pad_choices_are_distinct_and_settings_round_trip() {
        let masks: Vec<u32> = PADS.iter().map(|c| c.0).collect();
        assert!(
            masks
                .iter()
                .enumerate()
                .all(|(i, m)| !masks[..i].contains(m))
        );
        assert!(
            PADS.iter()
                .all(|c| c.0 & (crate::hotkey::PAD_BACK | PAD_DPAD_DOWN) == 0
                    && (!c.1 || c.0.count_ones() == 1)),
            "never Share, never the first-person button"
        );
        assert_eq!(
            (PADS[1].0, PAD.load(Ordering::Relaxed)),
            (PAD_A | PAD_L3, 1),
            "Cross + L3 is the default"
        );
        // The DualSense's own buttons come after the choices there were (a saved number keeps its meaning), each
        // alone, and only a choice of one of them has the pad read.
        assert_eq!((PADS[5].0, PADS[6].0), (PAD_MUTE, PAD_PS));
        assert!(
            PADS[..5].iter().all(|c| c.0 & OWN == 0)
                && PADS[5..].iter().all(|c| c.0 & !OWN == 0 && !c.1)
        );
        assert_eq!(
            OWN & (NOT_ALONE | 0x3_FFFF),
            0,
            "no button of Larp's page or of XInput"
        );
        assert!(
            crate::toggles::NAMES[FREE_CAMERA]
                .to_lowercase()
                .contains("camera")
        );
        assert_eq!(
            (
                stance_name(Some(PRONE)),
                stance_name(Some(9)),
                stance_name(None)
            ),
            ("prone", "unknown", "unknown")
        );
        let saved = (
            KEY.load(Ordering::Relaxed),
            pad_choice(),
            weapons(),
            crate::prone_lab::down_choice(),
            crate::prone_lab::up_choice(),
        );
        from_settings(&|k| {
            Some(
                match k {
                    "key_prone" => "71",
                    "pad_prone" => "3",
                    "prone_straight" => "0",
                    "prone_list" => "9",
                    "prone9_down" => "0",
                    "prone9_up" => "0",
                    "hold_fire" => "1",
                    "prone_down" => "1",
                    "prone_up" => "1",
                    _ => "1",
                }
                .to_string(),
            )
        });
        assert_eq!(
            to_settings(),
            "key_prone=71\npad_prone=3\nprone_weapons=1\nprone_straight=0\nprone_list=9\nprone9_down=0\nprone9_up=0\nhold_fire=1\n"
        );
        from_settings(&|k| {
            Some(
                match k {
                    "key_prone" => "zz",
                    "pad_prone" => "99",
                    "prone_list" => "8",
                    "prone6_down" => "1",
                    "prone6_up" => "1",
                    "prone_down" => "1",
                    "prone_up" => "1",
                    "prone8_down" => "1",
                    "prone8_up" => "1",
                    "prone9_down" => "1",
                    "prone9_up" => "1",
                    _ => "0",
                }
                .to_string(),
            )
        });
        assert_eq!(
            to_settings(),
            "key_prone=71\npad_prone=3\nprone_weapons=0\nprone_straight=0\nprone_list=9\nprone9_down=0\nprone9_up=0\nhold_fire=0\n",
            "a file an older lab saved is not read for the ways"
        );
        from_settings(&|k| {
            Some(
                match k {
                    "prone_list" => "9",
                    "prone9_down" => "1",
                    "prone9_up" => "9",
                    _ => "0",
                }
                .to_string(),
            )
        });
        assert_eq!(
            (
                crate::prone_lab::down_choice(),
                crate::prone_lab::up_choice()
            ),
            (crate::prone_lab::CROUCH_FIRST, 0),
            "way up 9 is ignored"
        );
        assert!(
            to_settings().contains("prone_straight=0\n"),
            "saving leaves the hidden flag off, so the released files go back to a crouch first"
        );
        KEY.store(saved.0, Ordering::Relaxed);
        PAD.store(saved.1, Ordering::Relaxed);
        WEAPONS.store(saved.2, Ordering::Relaxed);
        crate::prone_lab::set_down(saved.3);
        crate::prone_lab::set_up(saved.4);
    }
}
