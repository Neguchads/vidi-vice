// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! What ends prone, and holding prone against it. While "weapons while prone" is on and the player is prone, this
//! writes down every request for a stance that reaches the player's motion (which stance, and from which place in
//! the game's code) and what the game's own "may this ped be prone" test answers, with the values that test is made
//! of. That is for the log, to be read after a play session.
//!
//! What a play session showed: the test says yes all along, gun in hand or not. Prone ends because the player's
//! own stance buttons ask for a crouch, and in third person the aim button is one of them. So while prone is held
//! that one request, from that one place, for the player, is not passed on (`hold`); every other request is, and
//! the game's set-stance function is otherwise run exactly as before.
//!
//! Every address is of game build 1.0.2.1 and is used only where the code found there is byte for byte the code
//! this was written against.

use crate::mem::read;
use std::sync::Mutex;

macro_rules! probe_note {
    ($($t:tt)*) => {{
        #[cfg(feature = "experiments")]
        crate::note!($($t)*);
    }};
}
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

/// The game's "set stance" (motion, stance, at once, source): four pushes and `sub rsp, 28h`, eight bytes that run
/// the same from anywhere.
const SET_STANCE: u64 = 0x00A0_0F00;
const SET_STANCE_ENTRY: [u8; 8] = [0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28];
/// (motion, skip the item check) -> may this ped be prone.
const CAN_BE_PRONE: u64 = 0x0077_D050;
const CAN_BE_PRONE_ENTRY: [u8; 9] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x89, 0xD3];
/// (ped as the motion holds it, the motion's flags) -> the first part of that test.
const PRONE_BASICS: u64 = 0x0077_CDC0;
const PRONE_BASICS_ENTRY: [u8; 12] = [
    0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8B, 0x05, 0x24, 0x21, 0x44, 0x0A,
];
/// (ped, 26h, 0) -> nothing the ped holds forbids lying down. The walk behind the item check that "weapons while
/// prone" answers with yes; asked here directly, so the log has the game's own answer even while that is on.
const ITEM_WALK: u64 = 0x0077_CCA0;
const ITEM_WALK_ENTRY: [u8; 16] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x70, 0x89, 0xD6,
];
const ITEM_WALK_KIND: u32 = 0x26;
/// The game's lookup of a ped's motion from the ped's entity id. Never called: the same steps are done here with
/// checked memory reads, and only while the code there is exactly this. Its siblings for a ped's other parts differ
/// in the slot number alone.
const MOTION_LOOKUP: u64 = 0x04D9_F7C0;
const MOTION_LOOKUP_CODE: [u8; 0x48] = [
    0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x3A, 0x81, 0xE1,
    0xFF, 0xFF, 0x01, 0x00, 0x0F, 0xAF, 0x0D, 0xF1, 0xF6, 0xE1, 0x05, 0x48, 0x8B, 0x05, 0xF6, 0xF6,
    0xE1, 0x05, 0x83, 0xC1, 0x2C, 0x0F, 0xB7, 0x04, 0x48, 0x48, 0x3D, 0xFF, 0xFF, 0x00, 0x00, 0x74,
    0x17, 0x48, 0x8B, 0x0D, 0xF0, 0xF6, 0xE1, 0x05, 0x48, 0x0F, 0xAF, 0x81, 0xC8, 0x02, 0x00, 0x00,
    0x48, 0x03, 0x81, 0xC0, 0x02, 0x00, 0x00, 0xC3,
];
const INDEX_STRIDE: u64 = 0x0ABB_EECC;
const INDEX_TABLE: u64 = 0x0ABB_EED8;
const POOLS: u64 = 0x0ABB_EEE8;
const WORLD: u64 = 0x0ABB_EEF0;
const BARRED_MASKS: u64 = 0x092D_D334;
const MOTION_SLOT: u32 = 0x2C;
const STATE_SLOT: u32 = 0x25;
const CONFIG_SLOT: u32 = 0x33;
const TASKS_SLOT: u32 = 0x46;
const BARRING_TASK: u32 = 0x1BD;
const PED_ENTITY_ID: u64 = 0x9C;

static HOOKED_AT: AtomicU64 = AtomicU64::new(0);
static UNUSABLE: AtomicBool = AtomicBool::new(false);
static IN_HOOK: AtomicUsize = AtomicUsize::new(0);
static WATCH: AtomicBool = AtomicBool::new(false);
/// The player's motion, and the thread whose next request names it when the lookup could not.
static MOTION: AtomicU64 = AtomicU64::new(0);
static CLAIM: AtomicU32 = AtomicU32::new(0);
static CALLS: Mutex<Vec<Call>> = Mutex::new(Vec::new());
const MOST_CALLS: usize = 24;
/// The return address of the one request that is kept from the game while prone is held, 0 while it is not; and
/// how many times that has happened.
static HOLD: AtomicU64 = AtomicU64::new(0);
static KEPT_OUT: AtomicU32 = AtomicU32::new(0);
/// The same return address once the game's code there is known to be the code this was written for, prone held
/// or not; until when (milliseconds, `now_ms`) that request is kept out because the prone buttons are being
/// pressed and the crouch button is one of them; and how many times that has happened.
///
/// Seen in play: with the crouch button among the prone buttons, the game asks for a crouch a moment before
/// prone is asked for. Standing still it then drops to the ground at once with none of its own animation and
/// never counts the player as prone; with prone buttons that leave the crouch button alone it lies down as it
/// should, every time.
static CHORD_SITE: AtomicU64 = AtomicU64::new(0);
static CHORD_UNTIL: AtomicU64 = AtomicU64::new(0);
static CHORD_KEPT_OUT: AtomicU32 = AtomicU32::new(0);
static ARM_TRIED: AtomicBool = AtomicBool::new(false);

/// The player's stance buttons end in one small function that asks for "crouch" and notes the time: `call` the
/// crouch form of set-stance, then `mov eax, [clock]`. From prone that is the game's way up to a crouch, and it
/// takes it when the crouch button is pressed, when the player moves fast and, in third person, when the aim
/// button is pressed. Held prone, that one request is not passed on.
const CROUCH_BUTTON: u64 = 0x0283_E6A0;
const CROUCH_BUTTON_CODE: [u8; 23] = [
    0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE, 0x48, 0x89, 0xD1, 0x31, 0xD2, 0x45, 0x31, 0xC0,
    0xE8, 0x9B, 0x3E, 0xA2, 0xFE, 0x8B, 0x05,
];
const CROUCH_BUTTON_RETURN: u64 = CROUCH_BUTTON + 0x15;
/// The crouch form: `mov r9d, r8d; mov r8d, edx; mov edx, 1; jmp set-stance`.
const CROUCH_FORM: u64 = 0x0126_2550;
const CROUCH_FORM_CODE: [u8; 16] = [
    0x45, 0x89, 0xC1, 0x41, 0x89, 0xD0, 0xBA, 0x01, 0x00, 0x00, 0x00, 0xE9, 0xA0, 0xE9, 0x79, 0xFF,
];

#[derive(Clone, Copy, PartialEq, Debug)]
struct Call {
    from: u64,
    stance: u32,
    at_once: bool,
    source: u32,
    times: u32,
}

/// One request for a stance: remembered if it is for the watched motion; the same request again only counts up.
fn record(from: u64, stance: u32, at_once: bool, source: u32, motion: u64) {
    if !WATCH.load(Ordering::Relaxed) {
        return;
    }
    let claim = CLAIM.load(Ordering::Relaxed);
    if claim != 0 && claim == unsafe { GetCurrentThreadId() } {
        CLAIM.store(0, Ordering::Relaxed);
        MOTION.store(motion, Ordering::Relaxed);
    }
    if motion == MOTION.load(Ordering::Relaxed)
        && let Ok(mut v) = CALLS.try_lock()
    {
        match v.iter().position(|c| {
            c.from == from && c.stance == stance && c.at_once == at_once && c.source == source
        }) {
            Some(i) => v[i].times = v[i].times.saturating_add(1),
            None if v.len() < MOST_CALLS => v.push(Call {
                from,
                stance,
                at_once,
                source,
                times: 1,
            }),
            None => {}
        }
    }
}

/// Whether this request is the one that is kept from the game while prone is held: "crouch" for the watched motion,
/// from the player's own stance buttons and nowhere else.
fn kept_out(held_site: u64, watched: u64, from: u64, stance: u32, motion: u64) -> bool {
    held_site != 0 && from == held_site && stance == 1 && motion != 0 && motion == watched
}

/// Whether this request is the crouch button's own, made while the prone buttons are being pressed.
fn chord_out(site: u64, pressing: bool, from: u64, stance: u32) -> bool {
    pressing && site != 0 && from == site && stance == 1
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The prone buttons are down and the crouch button is one of them: for this long from now, the crouch that
/// button asks for is not passed on. Any thread.
pub fn chord(for_ms: u64) {
    CHORD_UNTIL.store(now_ms() + for_ms, Ordering::Relaxed);
}

/// How many times the crouch button's request has been kept out for the prone buttons since this was loaded.
pub fn chord_kept_out_so_far() -> u32 {
    CHORD_KEPT_OUT.load(Ordering::Relaxed)
}

/// Puts the hook in place ahead of the first prone, so that `chord` has something to act through. Script thread;
/// tries once.
pub fn arm() {
    let base = crate::scriptthread::game_base();
    if base == 0 || ARM_TRIED.swap(true, Ordering::Relaxed) {
        return;
    }
    let known = code_is(base + CROUCH_BUTTON, &CROUCH_BUTTON_CODE)
        && code_is(base + CROUCH_FORM, &CROUCH_FORM_CODE);
    if known && hook_in(base) {
        CHORD_SITE.store(base + CROUCH_BUTTON_RETURN, Ordering::Relaxed);
    }
    probe_note!(
        "prone: probe: the crouch button's own request {} kept out while the prone buttons are pressed",
        if CHORD_SITE.load(Ordering::Relaxed) != 0 {
            "is"
        } else {
            "cannot be"
        }
    );
}

/// The hook on the game's set-stance function, put in if it is not there yet.
fn hook_in(base: u64) -> bool {
    if UNUSABLE.load(Ordering::Relaxed) {
        return false;
    }
    if HOOKED_AT.load(Ordering::SeqCst) == 0 {
        let site = base + SET_STANCE;
        if !crate::vmhook::patch(site, u64::from_le_bytes(SET_STANCE_ENTRY), trampoline, 3) {
            UNUSABLE.store(true, Ordering::Relaxed);
            probe_note!(
                "prone: probe: the game's set-stance function is not the code this was written for; nothing is recorded"
            );
            return false;
        }
        HOOKED_AT.store(site, Ordering::SeqCst);
        probe_note!("prone: probe: recording stance requests (game+{SET_STANCE:#x})");
    }
    true
}

/// Runs in the game's threads at the top of its set-stance function, with the registers the trampoline saved:
/// r11, r10, r9, r8, rdx, rcx, rax and, above them, the caller's return address. Must not panic and must not wait.
/// What it returns says whether the game's function is left out this once.
extern "system" fn on_set_stance(saved: *const [u64; 8]) -> u8 {
    IN_HOOK.fetch_add(1, Ordering::SeqCst);
    let [_, _, source, at_once, stance, motion, _, from] = unsafe { *saved };
    record(
        from,
        stance as u32,
        at_once & 0xff != 0,
        source as u32,
        motion,
    );
    let held = kept_out(
        HOLD.load(Ordering::Relaxed),
        MOTION.load(Ordering::Relaxed),
        from,
        stance as u32,
        motion,
    );
    let site = CHORD_SITE.load(Ordering::Relaxed);
    let chord = !held
        && site != 0
        && chord_out(
            site,
            now_ms() < CHORD_UNTIL.load(Ordering::Relaxed),
            from,
            stance as u32,
        );
    if held {
        KEPT_OUT.fetch_add(1, Ordering::Relaxed);
    } else if chord {
        CHORD_KEPT_OUT.fetch_add(1, Ordering::Relaxed);
    }
    let out = held || chord;
    IN_HOOK.fetch_sub(1, Ordering::SeqCst);
    u8::from(out)
}

/// Saves what a call may change, hands the saved block to `on_set_stance` and puts everything back. Then either
/// runs the eight bytes the jump replaced and goes on in the game's function, or, when told to leave the function
/// out, returns to its caller as the function itself would (it gives nothing back and keeps every register).
fn trampoline(back: u64) -> Vec<u8> {
    let mut c = vec![
        0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53,
    ];
    c.extend([0x48, 0x89, 0xe1]);
    c.extend([0x48, 0x83, 0xec, 0x20]);
    c.extend([0x48, 0xb8]);
    c.extend(
        (on_set_stance as extern "system" fn(*const [u64; 8]) -> u8 as usize as u64).to_le_bytes(),
    );
    c.extend([0xff, 0xd0]);
    c.extend([0x48, 0x83, 0xc4, 0x20]);
    c.extend([0x84, 0xc0]);
    c.extend([
        0x41, 0x5b, 0x41, 0x5a, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59, 0x58,
    ]);
    c.extend([0x75, 0x16]);
    c.extend(SET_STANCE_ENTRY);
    c.extend([0xff, 0x25, 0, 0, 0, 0]);
    c.extend(back.to_le_bytes());
    c.push(0xc3);
    c
}

fn code_is<const N: usize>(at: u64, want: &[u8; N]) -> bool {
    read::<[u8; N]>(at).is_some_and(|b| b == *want)
}

/// One part of the ped with this entity id, found the way the game finds it.
fn part(base: u64, id: u32, slot: u32) -> Option<u64> {
    if id & 0x3E_0000 != 0x6_0000 || !code_is(base + MOTION_LOOKUP, &MOTION_LOOKUP_CODE) {
        return None;
    }
    let at = (id & 0x1_FFFF)
        .wrapping_mul(read::<u32>(base + INDEX_STRIDE)?)
        .wrapping_add(slot);
    let index = read::<u16>(read::<u64>(base + INDEX_TABLE)?.wrapping_add(u64::from(at) * 2))?;
    if index == 0xFFFF {
        return None;
    }
    let [storage, size] =
        read::<[u64; 2]>(read::<u64>(base + POOLS)?.wrapping_add(u64::from(slot) * 0x10))?;
    let p = u64::from(index).wrapping_mul(size).wrapping_add(storage);
    crate::mem::ptr_ok(p).then_some(p)
}

/// The ped's motion, and only if that motion points back at a ped with the same id.
fn motion_of(base: u64, id: u32) -> Option<u64> {
    let m = part(base, id, MOTION_SLOT)?;
    let ped = read::<u64>(m + 8)? & !0xF;
    (crate::mem::ptr_ok(ped) && read::<u32>(ped + PED_ENTITY_ID)? == id).then_some(m)
}

/// The motion of this ped with the ped's entity id, or what stood in the way. Read from memory, nothing is called.
/// (A script handle is not that id: looking a motion up by the handle's cells has never found one.)
pub fn motion_of_ped(ped: u64) -> Result<(u64, u32), String> {
    let base = crate::scriptthread::game_base();
    let id = read::<u32>(ped + PED_ENTITY_ID).ok_or("the ped's entity id could not be read")?;
    if let Some(m) = motion_of(base, id) {
        return Ok((m, id));
    }
    // The motion last seen in a prone request, where it still points at a ped whose id leads back to it.
    let last = MOTION.load(Ordering::Relaxed);
    let known = (last != 0)
        .then(|| read::<u64>(last + 8))
        .flatten()
        .map(|p| p & !0xF)
        .filter(|&p| crate::mem::ptr_ok(p))
        .and_then(|p| read::<u32>(p + PED_ENTITY_ID))
        .filter(|&i| motion_of(base, i) == Some(last));
    match known {
        Some(i) => {
            probe_note!(
                "prone: probe: no motion for entity id {id:#x} of ped {ped:#x}; the motion of the last prone request is used (entity id {i:#x})"
            );
            Ok((last, i))
        }
        None => Err(format!(
            "no motion was found for entity id {id:#x} (go prone once and try again)"
        )),
    }
}

/// Whether this is still the motion of the ped with this entity id.
pub fn is_motion_of(motion: u64, id: u32) -> bool {
    motion_of(crate::scriptthread::game_base(), id) == Some(motion)
}

/// The watched motion with its ped and the ped's entity id, while they still belong together.
fn watched(base: u64) -> Option<(u64, u64, u32)> {
    let m = MOTION.load(Ordering::Relaxed);
    if !watching() || m == 0 {
        return None;
    }
    let ped = read::<u64>(m + 8)? & !0xF;
    if !crate::mem::ptr_ok(ped) {
        return None;
    }
    let id = read::<u32>(ped + PED_ENTITY_ID)?;
    (motion_of(base, id) == Some(m)).then_some((m, ped, id))
}

/// Begins watching the player, whose handle this is. Call it right before asking for prone, on the thread that
/// asks: where the lookup does not find the motion, that request names it.
pub fn start(handle: [u64; 2]) {
    let base = crate::scriptthread::game_base();
    if base == 0 || !hook_in(base) {
        return;
    }
    CALLS.lock().map(|mut v| v.clear()).ok();
    let found = handle.iter().find_map(|&cell| motion_of(base, cell as u32));
    MOTION.store(found.unwrap_or(0), Ordering::Relaxed);
    CLAIM.store(
        if found.is_some() {
            0
        } else {
            unsafe { GetCurrentThreadId() }
        },
        Ordering::Relaxed,
    );
    WATCH.store(true, Ordering::Relaxed);
    probe_note!(
        "prone: probe: watching the player's motion ({})",
        if found.is_some() {
            "found by lookup"
        } else {
            "taken from the request that follows"
        }
    );
}

pub fn stop() {
    hold(false);
    WATCH.store(false, Ordering::Relaxed);
    CLAIM.store(0, Ordering::Relaxed);
}

/// Holds prone against the player's own stance buttons, or lets go. Holding needs the watch (it is the watched
/// motion that is held) and the game's code at both ends of that request to be what this was written for.
pub fn hold(on: bool) -> bool {
    let base = crate::scriptthread::game_base();
    let on = on
        && watching()
        && MOTION.load(Ordering::Relaxed) != 0
        && HOOKED_AT.load(Ordering::SeqCst) != 0
        && code_is(base + CROUCH_BUTTON, &CROUCH_BUTTON_CODE)
        && code_is(base + CROUCH_FORM, &CROUCH_FORM_CODE);
    HOLD.store(
        if on { base + CROUCH_BUTTON_RETURN } else { 0 },
        Ordering::Relaxed,
    );
    on
}

pub fn holding() -> bool {
    HOLD.load(Ordering::Relaxed) != 0
}

/// How many times the game's crouch has been kept out since this was loaded.
pub fn kept_out_so_far() -> u32 {
    KEPT_OUT.load(Ordering::Relaxed)
}

pub fn watching() -> bool {
    WATCH.load(Ordering::Relaxed)
}

#[cfg(feature = "experiments")]
fn stance_name(s: u32) -> &'static str {
    crate::prone::STANCES
        .get(s as usize)
        .copied()
        .unwrap_or("?")
}

/// The stance requests seen since the last call (what, how many times), in the order they were first seen.
#[cfg(feature = "experiments")]
pub fn calls() -> Vec<(String, u32)> {
    let base = crate::scriptthread::game_base();
    let seen = CALLS
        .lock()
        .map(|mut v| std::mem::take(&mut *v))
        .unwrap_or_default();
    seen.iter()
        .map(|c| {
            (
                format!(
                    "{} asked for from game+{:#x} (at once {}, source {})",
                    stance_name(c.stance),
                    c.from.wrapping_sub(base),
                    u8::from(c.at_once),
                    c.source
                ),
                c.times,
            )
        })
        .collect()
}

/// The stance the player's motion is heading for, read from memory. Works whether or not anything is watched.
pub fn wanted(handle: [u64; 2]) -> Option<u32> {
    let base = crate::scriptthread::game_base();
    read::<u32>(
        handle
            .iter()
            .find_map(|&cell| motion_of(base, cell as u32))?
            + 0x18,
    )
}

/// Wanted stance and movement-state hash from the motion the last stance request named.
/// Looking them up from a script handle's cells has never found a motion (see `motion_of_ped`).
/// Returns nothing when that request has not been seen yet, or the pointer no longer belongs to its ped.
pub fn motion_reads() -> Option<(u32, u32)> {
    let base = crate::scriptthread::game_base();
    if base == 0 {
        return None;
    }
    let m = MOTION.load(Ordering::Relaxed);
    if m == 0 || !crate::mem::ptr_ok(m) {
        return None;
    }
    let ped = read::<u64>(m + 8).filter(|&p| crate::mem::ptr_ok(p & !0xF))? & !0xF;
    let id = read::<u32>(ped + PED_ENTITY_ID)?;
    if motion_of(base, id) != Some(m) {
        return None;
    }
    Some((read::<u32>(m + 0x18)?, read::<u32>(m + 0x16F0)?))
}

/// The tasks the player's ped is running, as the game lists them: one word each, the task's number in the high
/// half, then its group and its state. For the log, to find what is different after a shot has been fired.
/// Plain memory reads from the motion the last stance request named; nothing is called.
pub fn task_words() -> Option<Vec<u32>> {
    let base = crate::scriptthread::game_base();
    let m = MOTION.load(Ordering::Relaxed);
    if base == 0 || m == 0 || !crate::mem::ptr_ok(m) {
        return None;
    }
    let ped = read::<u64>(m + 8).filter(|&p| crate::mem::ptr_ok(p & !0xF))? & !0xF;
    let id = read::<u32>(ped + PED_ENTITY_ID)?;
    if motion_of(base, id) != Some(m) {
        return None;
    }
    let list = read::<[u8; 0x90]>(part(base, id, TASKS_SLOT)? + 0x120)?;
    Some(task_list(&list))
}

fn task_list(list: &[u8; 0x90]) -> Vec<u32> {
    let u32_at = |o: usize| u32::from_le_bytes(list[o..o + 4].try_into().unwrap());
    let count = (u32_at(0x68) as i32).clamp(0, 26) as usize;
    (0..count).map(|i| u32_at(i * 4)).collect()
}

/// The game keeps a ped's movement in named sets, its "motion types". This is the function that finds one by the
/// hash of its name (game+0x424830): a table of groups of sixteen, each group sixteen marker bytes and then
/// sixteen entries of a name hash and an index; the ped's kind maps that index to a place in the list of the
/// types themselves. A type holds the stances it has movement for: a pointer at +0x70 and how many at +0xF7
/// (none listed means standing only). Read from memory; nothing here is called.
const TYPE_LOOKUP: u64 = 0x0042_4830;
const TYPE_LOOKUP_CODE: [u8; 24] = [
    0x56, 0x57, 0x44, 0x8B, 0x15, 0x2F, 0x5A, 0xBE, 0x07, 0x45, 0x85, 0xD2, 0x0F, 0x84, 0xA6, 0x00,
    0x00, 0x00, 0x89, 0xD0, 0x4C, 0x8B, 0x05, 0x25,
];
const TYPE_LIST: u64 = 0x0800_A260;
const TYPE_GROUPS: u64 = 0x0800_A268;
const TYPE_TABLE: u64 = 0x0800_A270;
const TYPE_GROUP_SIZE: usize = 0x90;
const MOST_TYPE_GROUPS: u32 = 0x4000;
/// The part of the motion that holds its set, and in it the ped's kind, whose +0x50 is the index map.
const LOCO: u64 = 0x1FD0;
const LOCO_KIND: u64 = 0x158;
/// As far into the motion as the game's own stance request reads (its last field is at +0x67C0).
const MOTION_SPAN: usize = 0x67C8;

/// One motion type: the hash of its name, where it is, and the stances it lists. No place: not one of this ped's.
#[derive(Clone, Debug, PartialEq)]
pub struct MotionType {
    pub hash: u32,
    pub at: Option<u64>,
    pub stances: Vec<u32>,
}

/// The filled entries of one group: name hash and index. A marker byte with its top bit set is an empty or a
/// removed entry.
fn type_group(group: &[u8]) -> Vec<(u32, u16)> {
    (0..16)
        .filter(|&i| group[i] & 0x80 == 0)
        .map(|i| {
            let e = 0x10 + i * 8;
            (
                u32::from_le_bytes(group[e..e + 4].try_into().unwrap()),
                u16::from_le_bytes(group[e + 4..e + 6].try_into().unwrap()),
            )
        })
        .collect()
}

/// The player's motion, where it is still the motion of its ped.
fn own_motion(base: u64) -> Option<u64> {
    let m = MOTION.load(Ordering::Relaxed);
    if base == 0 || m == 0 || !crate::mem::ptr_ok(m) {
        return None;
    }
    let ped = read::<u64>(m + 8).filter(|&p| crate::mem::ptr_ok(p & !0xF))? & !0xF;
    (motion_of(base, read::<u32>(ped + PED_ENTITY_ID)?) == Some(m)).then_some(m)
}

/// Every motion type the game has, with what the player's kind of ped has for it; or what stood in the way.
/// Nothing is read unless the game's lookup is the code this was written for.
pub fn motion_types() -> Result<Vec<MotionType>, String> {
    let base = crate::scriptthread::game_base();
    let m = own_motion(base).ok_or("the player's motion is not known")?;
    if !code_is(base + TYPE_LOOKUP, &TYPE_LOOKUP_CODE) {
        return Err(format!(
            "the lookup is not the code this was written for: {:02x?}",
            read::<[u8; 24]>(base + TYPE_LOOKUP)
        ));
    }
    let (groups, table, list) = (
        read::<u32>(base + TYPE_GROUPS),
        read::<u64>(base + TYPE_TABLE),
        read::<u64>(base + TYPE_LIST),
    );
    let kind = read::<u64>(m + LOCO + LOCO_KIND);
    let map = kind
        .filter(|&p| crate::mem::ptr_ok(p))
        .and_then(|kind| read::<u64>(kind + 0x50));
    let said = format!(
        "groups {groups:x?}, table {table:x?}, list {list:x?}, kind {kind:x?}, map {map:x?}"
    );
    let groups = groups
        .filter(|&n| n != 0 && n <= MOST_TYPE_GROUPS)
        .ok_or_else(|| format!("the number of groups is not usable ({said})"))?;
    let table = table
        .filter(|&p| crate::mem::ptr_ok(p))
        .ok_or_else(|| format!("the table is not at a usable place ({said})"))?;
    let list = list.filter(|&p| crate::mem::ptr_ok(p));
    let map = map.filter(|&p| crate::mem::ptr_ok(p));
    let bytes = crate::mem::read_bytes(table, groups as usize * TYPE_GROUP_SIZE)
        .ok_or_else(|| format!("the table could not be read ({said})"))?;
    let mut out = Vec::new();
    for (hash, index) in bytes.chunks_exact(TYPE_GROUP_SIZE).flat_map(type_group) {
        let at = map
            .zip(list)
            .and_then(|(map, list)| {
                let place = read::<u16>(map + u64::from(index) * 2).filter(|&p| p != 0xFFFF)?;
                read::<u64>(list + u64::from(place) * 8)
            })
            .filter(|&p| crate::mem::ptr_ok(p));
        let stances = at
            .and_then(|t| {
                let n = u64::from(read::<u8>(t + 0xF7)?.min(8));
                let p = read::<u64>(t + 0x70).filter(|&p| n == 0 || crate::mem::ptr_ok(p))?;
                (0..n)
                    .map(|i| read::<u32>(p + i * 4))
                    .collect::<Option<Vec<u32>>>()
            })
            .unwrap_or_default();
        out.push(MotionType { hash, at, stances });
    }
    if out.is_empty() {
        return Err(format!("no entry in the table is filled ({said})"));
    }
    Ok(out)
}

/// What the player's motion holds right now, of the things the game's stance request reads and writes: the
/// stance it is in (+0x14), the one wanted (+0x18), the byte at +0x41 that "at once" sets, who asked (+0x54),
/// its flags (+0x174), and the word the two calls that ask for a motion type set to nought (+0x1FD0+0x4290).
pub fn motion_words() -> Option<[u32; 6]> {
    let m = own_motion(crate::scriptthread::game_base())?;
    Some([
        read::<u32>(m + 0x14)?,
        read::<u32>(m + 0x18)?,
        u32::from(read::<u8>(m + 0x41)?),
        read::<u32>(m + 0x54)?,
        read::<u32>(m + 0x174)?,
        read::<u32>(m + LOCO + 0x4290)?,
    ])
}

/// Where in these bytes a motion type is named: by the hash of its name (every fourth byte) or by its place in
/// memory (every eighth). Offset, the hash of the type, and whether it was a place.
fn type_marks(bytes: &[u8], types: &[MotionType]) -> Vec<(u32, u32, bool)> {
    let mut out = Vec::new();
    for o in (0..bytes.len().saturating_sub(3)).step_by(4) {
        let word = u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
        if word != 0 && types.iter().any(|t| t.hash == word) {
            out.push((o as u32, word, false));
        }
        if o % 8 == 0 && o + 8 <= bytes.len() {
            let place = u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
            if let Some(t) = types.iter().find(|t| place != 0 && t.at == Some(place)) {
                out.push((o as u32, t.hash, true));
            }
        }
    }
    out
}

/// Every place in the player's motion that names a motion type right now, for telling the set it is in before
/// a shot from the one after. Read a page at a time, as far as it can be read.
pub fn motion_type_marks(types: &[MotionType]) -> Option<Vec<(u32, u32, bool)>> {
    let m = own_motion(crate::scriptthread::game_base())?;
    let mut bytes = Vec::with_capacity(MOTION_SPAN);
    while bytes.len() < MOTION_SPAN {
        let Some(page) = crate::mem::read_bytes(
            m + bytes.len() as u64,
            0x1000.min(MOTION_SPAN - bytes.len()),
        ) else {
            break;
        };
        bytes.extend(page);
    }
    Some(type_marks(&bytes, types))
}

/// The part of a ped that holds its action mode (the game finds it in slot 0x20): which of sixteen reasons are
/// flagged (+0x70), until when each holds (+0x74, sixteen clock times: 0 off, all ones for good), and the game's
/// clock (game+0xABBEF40). Written as the flags and, for each reason that holds, how many ms it has left.
pub fn action_mode() -> Option<String> {
    let base = crate::scriptthread::game_base();
    let m = own_motion(base)?;
    let ped = read::<u64>(m + 8)? & !0xF;
    let part = part(base, read::<u32>(ped + PED_ENTITY_ID)?, 0x20)?;
    let clock = read::<u32>(base + 0x0ABB_EF40)?;
    let flags = read::<u16>(part + 0x70)?;
    let ends = read::<[u32; 16]>(part + 0x74)?;
    // +0xC8: the latest of those times, which the game's own "is in action mode" test compares with the clock.
    let last = read::<u32>(part + 0xC8)?;
    Some(action_mode_line(flags, &ends, last, clock))
}

fn action_mode_line(flags: u16, ends: &[u32; 16], last: u32, clock: u32) -> String {
    let left = |end: u32| {
        if end == u32::MAX {
            "ever".to_string()
        } else {
            (i64::from(end) - i64::from(clock)).to_string()
        }
    };
    let held = ends
        .iter()
        .enumerate()
        .filter(|&(_, &end)| end != 0)
        .map(|(i, &end)| format!("{i}:{}", left(end)))
        .collect::<Vec<_>>();
    format!(
        "{flags:x}/{}/{}",
        if held.is_empty() {
            "-".into()
        } else {
            held.join(",")
        },
        if last == 0 { "-".into() } else { left(last) }
    )
}

/// The movement state the player's motion is in, by the game's hash for it. The offset is the one the
/// dive test reads. Works whether or not anything is watched. Nothing is called.
pub fn motion_state(handle: [u64; 2]) -> Option<u32> {
    let base = crate::scriptthread::game_base();
    read::<u32>(
        handle
            .iter()
            .find_map(|&cell| motion_of(base, cell as u32))?
            + 0x16F0,
    )
}

/// What the motion and the ped's other parts hold right now, of the things the game's prone test looks at.
#[cfg(feature = "experiments")]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Reads {
    stance: u32,
    wanted: u32,
    mode: u32,
    flags: u32,
    ped_byte: u8,
    world: Option<u32>,
    state_byte: Option<u8>,
    barred: Option<[u32; 3]>,
    /// 0: not running, 1: listed, 2: listed and active.
    task: u8,
}

#[cfg(feature = "experiments")]
impl std::fmt::Display for Reads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "stance {}, wanted {}, mode {}, motion flags {:#x} (4h {}, 20h {}), ped byte {:#04x} (1h {}), world {:?}, state byte {:02x?} (18h {}), barred words {:x?}, task {BARRING_TASK:#x} {}",
            stance_name(self.stance),
            stance_name(self.wanted),
            self.mode,
            self.flags,
            u8::from(self.flags & 4 != 0),
            u8::from(self.flags & 0x20 != 0),
            self.ped_byte,
            self.ped_byte & 1,
            self.world,
            self.state_byte,
            u8::from(self.state_byte.is_some_and(|b| b & 0x18 != 0)),
            self.barred,
            ["not running", "listed", "running"][usize::from(self.task.min(2))]
        )
    }
}

/// Whether the task list (its first 90h bytes) holds the task: 0 no, 1 listed, 2 listed and active.
#[cfg(any(feature = "experiments", test))]
fn task_in(list: &[u8; 0x90], task: u32) -> u8 {
    let u32_at = |o: usize| u32::from_le_bytes(list[o..o + 4].try_into().unwrap());
    let bits = u64::from_le_bytes(list[0x70..0x78].try_into().unwrap());
    if bits >> (task & 63) & 1 == 0 {
        return 0;
    }
    let count = (u32_at(0x68) as i32).clamp(0, 26) as usize;
    let mut found = 0;
    for v in (0..count)
        .map(|i| u32_at(i * 4))
        .filter(|v| v >> 16 == task)
    {
        let (group, state) = ((v >> 12 & 0xF) as usize, (v >> 8 & 0xF) as u8);
        found = if list[0x78 + group] == state {
            2
        } else {
            found.max(1)
        };
    }
    found
}

/// Plain memory reads, nothing of the game is run.
#[cfg(feature = "experiments")]
pub fn reads() -> Option<Reads> {
    let base = crate::scriptthread::game_base();
    let (m, ped, id) = watched(base)?;
    let [stance, wanted] = read::<[u32; 2]>(m + 0x14)?;
    let barred = (|| {
        let words = read::<[u32; 3]>(
            read::<u64>(part(base, id, CONFIG_SLOT)? + 0x1080)
                .filter(|&p| crate::mem::ptr_ok(p))?
                + 0x18,
        )?;
        let masks = read::<[u32; 3]>(base + BARRED_MASKS)?;
        Some([
            words[0] & masks[0],
            words[1] & masks[1],
            words[2] & masks[2],
        ])
    })();
    Some(Reads {
        stance,
        wanted,
        mode: read::<u32>(m + 0x54)?,
        flags: read::<u32>(m + 0x174)?,
        ped_byte: read::<u8>(ped + 0xED)?,
        world: read::<u64>(base + WORLD)
            .and_then(|w| read::<u64>(w.wrapping_add(0x20)))
            .and_then(|w| read::<u32>(w.wrapping_add(0x500))),
        state_byte: part(base, id, STATE_SLOT).and_then(|x| read::<u8>(x + 0xE40)),
        barred,
        task: part(base, id, TASKS_SLOT)
            .and_then(|t| read::<[u8; 0x90]>(t + 0x120))
            .map_or(0, |l| task_in(&l, BARRING_TASK)),
    })
}

/// What the game's own tests answer right now.
#[cfg(feature = "experiments")]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Asked {
    may: bool,
    may_without_item_check: bool,
    basics: bool,
    items: bool,
}

#[cfg(feature = "experiments")]
impl std::fmt::Display for Asked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let say = |b: bool| if b { "yes" } else { "NO" };
        write!(
            f,
            "may be prone: {} (leaving the item check out: {}); first part of the test: {}; the game's own item check: {}",
            say(self.may),
            say(self.may_without_item_check),
            say(self.basics),
            say(self.items)
        )
    }
}

/// Asks the game's own tests. Only on the game's script thread, and nothing unless every piece of code involved is
/// what this was written for and the motion still belongs to its ped.
#[cfg(feature = "experiments")]
pub fn asked() -> Option<Asked> {
    let base = crate::scriptthread::game_base();
    let (m, ped, _) = watched(base)?;
    if !code_is(base + CAN_BE_PRONE, &CAN_BE_PRONE_ENTRY)
        || !code_is(base + PRONE_BASICS, &PRONE_BASICS_ENTRY)
        || !code_is(base + ITEM_WALK, &ITEM_WALK_ENTRY)
    {
        return None;
    }
    let (holder, flags) = (read::<u64>(m + 8)?, read::<u32>(m + 0x174)?);
    let may: unsafe extern "system" fn(u64, u32) -> u8 =
        unsafe { std::mem::transmute(base + CAN_BE_PRONE) };
    let basics: unsafe extern "system" fn(u64, u32) -> u8 =
        unsafe { std::mem::transmute(base + PRONE_BASICS) };
    let items: unsafe extern "system" fn(u64, u32, u32) -> u8 =
        unsafe { std::mem::transmute(base + ITEM_WALK) };
    unsafe {
        Some(Asked {
            may: may(m, 0) != 0,
            may_without_item_check: may(m, 1) != 0,
            basics: basics(holder, flags) != 0,
            items: items(ped, ITEM_WALK_KIND, 0) != 0,
        })
    }
}

/// Takes the hook out and waits until no thread is inside it, before this DLL goes.
pub fn shutdown() {
    stop();
    CHORD_SITE.store(0, Ordering::Relaxed);
    let site = HOOKED_AT.swap(0, Ordering::SeqCst);
    if site == 0 {
        return;
    }
    let back = read::<u8>(site) == Some(0xe9)
        && unsafe { crate::vmhook::store_code(site, u64::from_le_bytes(SET_STANCE_ENTRY)) };
    #[cfg(not(feature = "experiments"))]
    let _ = back;
    std::thread::sleep(std::time::Duration::from_millis(200));
    let t = std::time::Instant::now();
    while IN_HOOK.load(Ordering::SeqCst) != 0 && t.elapsed() < std::time::Duration::from_secs(3) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    probe_note!("prone: probe removed (the game's code put back: {back})");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trampoline_saves_passes_restores_and_returns() {
        let t = trampoline(0x7ff0_1234_5678);
        assert_eq!(
            t[..11],
            [
                0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53
            ],
            "push rax, rcx, rdx, r8, r9, r10, r11: 56 bytes, so the stack is aligned for the call"
        );
        assert_eq!(
            t[11..18],
            [0x48, 0x89, 0xe1, 0x48, 0x83, 0xec, 0x20],
            "rcx = the saved block, then room for the callee"
        );
        assert_eq!(t[18..20], [0x48, 0xb8]);
        assert_eq!(
            t[28..36],
            [0xff, 0xd0, 0x48, 0x83, 0xc4, 0x20, 0x84, 0xc0],
            "call, give the room back, test al: pops leave the flags alone"
        );
        assert_eq!(
            t[36..47],
            [
                0x41, 0x5b, 0x41, 0x5a, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59, 0x58
            ],
            "popped in the reverse order"
        );
        assert_eq!(t[47], 0x75, "jnz: leave the function out");
        assert_eq!(
            49 + usize::from(t[48]),
            t.len() - 1,
            "to the ret at the very end"
        );
        assert_eq!(
            t[49..57],
            SET_STANCE_ENTRY,
            "otherwise the replaced bytes run next"
        );
        assert_eq!(t[57..63], [0xff, 0x25, 0, 0, 0, 0]);
        assert_eq!(
            u64::from_le_bytes(t[63..71].try_into().unwrap()),
            0x7ff0_1234_5678
        );
        assert_eq!(
            (t[71], t.len(), SET_STANCE % 8),
            (0xc3, 72, 0),
            "one aligned eight-byte store puts the jump in"
        );
    }

    #[test]
    fn only_the_crouch_button_is_kept_out_and_only_for_the_held_motion() {
        let call = u64::from(u32::from_le_bytes(
            CROUCH_BUTTON_CODE[17..21].try_into().unwrap(),
        ));
        assert_eq!(CROUCH_BUTTON_CODE[16], 0xE8);
        assert_eq!(
            (CROUCH_BUTTON + 21 + call) & 0xffff_ffff,
            CROUCH_FORM,
            "the button's call goes to the crouch form"
        );
        assert_eq!(
            CROUCH_BUTTON_RETURN,
            CROUCH_BUTTON + 21,
            "and comes back right behind it"
        );
        let jump = u64::from(u32::from_le_bytes(
            CROUCH_FORM_CODE[12..16].try_into().unwrap(),
        ));
        assert_eq!(
            (CROUCH_FORM + 16 + jump) & 0xffff_ffff,
            SET_STANCE,
            "the crouch form ends in set-stance"
        );
        assert_eq!(CROUCH_FORM_CODE[6..11], [0xBA, 1, 0, 0, 0], "with stance 1");
        let (site, m) = (0x7ff0_0000_0000 + CROUCH_BUTTON_RETURN, 0x4000);
        assert!(kept_out(site, m, site, 1, m));
        assert!(!kept_out(0, m, site, 1, m), "nothing is held");
        assert!(!kept_out(0, m, 0, 1, m));
        assert!(!kept_out(site, 0, site, 1, 0), "no motion is watched");
        assert!(
            !kept_out(site, m, site, 0, m),
            "standing up is never kept out"
        );
        assert!(!kept_out(site, m, site, 2, m));
        assert!(
            !kept_out(site, m, site + 1, 1, m),
            "a crouch from anywhere else goes through: a script, a cutscene, cover"
        );
        assert!(!kept_out(site, m, site, 1, m + 0x100), "another ped's");
    }

    /// Seen in play: the crouch button's own crouch, a moment ahead of prone, is what kept the game from lying
    /// down its own way.
    #[test]
    fn the_crouch_buttons_own_crouch_is_kept_out_only_while_the_prone_buttons_are_pressed() {
        let site = 0x7ff0_0000_0000 + CROUCH_BUTTON_RETURN;
        assert!(chord_out(site, true, site, 1));
        assert!(
            !chord_out(site, false, site, 1),
            "the crouch button on its own crouches as ever"
        );
        assert!(
            !chord_out(0, true, site, 1),
            "the game's code is not the code this was written for"
        );
        assert!(
            !chord_out(site, true, site + 1, 1),
            "a crouch from anywhere else goes through"
        );
        assert!(
            !chord_out(site, true, site, 0) && !chord_out(site, true, site, 2),
            "only a crouch"
        );
    }

    #[test]
    fn requests_for_the_watched_motion_are_counted_once_each() {
        WATCH.store(true, Ordering::Relaxed);
        MOTION.store(0x1000, Ordering::Relaxed);
        CALLS.lock().unwrap().clear();
        // r11, r10, r9 (source), r8 (at once), rdx (stance), rcx (motion), rax, return address
        let call = |from: u64, stance: u64, at_once: u64, source: u64, motion: u64| {
            on_set_stance(&[0, 0, source, at_once, stance, motion, 0, from])
        };
        for _ in 0..3 {
            call(0x10, 0xdead_0000_0001, 0, 0, 0x1000);
        }
        call(0x10, 1, 0, 0, 0x2000);
        call(0x20, 2, 0x5501, 7, 0x1000);
        call(0x10, 1, 0, 0, 0x1000);
        for k in 0..200 {
            call(0x100 + k, 0, 0, 0, 0x1000);
        }
        let v = CALLS.lock().unwrap().clone();
        assert_eq!(
            v[0],
            Call {
                from: 0x10,
                stance: 1,
                at_once: false,
                source: 0,
                times: 4
            },
            "only the low half is the stance; another ped's request is not counted"
        );
        assert_eq!(
            v[1],
            Call {
                from: 0x20,
                stance: 2,
                at_once: true,
                source: 7,
                times: 1
            },
            "only the low byte says at once"
        );
        assert_eq!(v.len(), MOST_CALLS);
        stop();
        call(0x30, 1, 0, 0, 0x1000);
        assert_eq!(
            CALLS.lock().unwrap().len(),
            MOST_CALLS,
            "nothing while not watching"
        );
        MOTION.store(0, Ordering::Relaxed);
        CALLS.lock().unwrap().clear();
        assert_eq!(IN_HOOK.load(Ordering::SeqCst), 0);
        assert!(
            part(0, 0x12345, MOTION_SLOT).is_none(),
            "an id that is not a ped's"
        );
        assert!(
            motion_of_ped(0).is_err(),
            "a ped that cannot be read has no motion, and says so"
        );
        assert!(
            !is_motion_of(0x1000, 0x6_0001),
            "nothing is taken for a motion where the game's lookup code cannot be read"
        );
    }

    #[test]
    fn the_lookup_code_names_the_tables_this_reads() {
        let rel = |o: usize| {
            u64::from(u32::from_le_bytes(
                MOTION_LOOKUP_CODE[o..o + 4].try_into().unwrap(),
            ))
        };
        assert_eq!(
            MOTION_LOOKUP + 0x1B + rel(0x17),
            INDEX_STRIDE,
            "imul ecx, [stride]"
        );
        assert_eq!(
            MOTION_LOOKUP + 0x22 + rel(0x1E),
            INDEX_TABLE,
            "mov rax, [table]"
        );
        assert_eq!(MOTION_LOOKUP + 0x38 + rel(0x34), POOLS, "mov rcx, [pools]");
        assert_eq!(
            u32::from(MOTION_LOOKUP_CODE[0x24]),
            MOTION_SLOT,
            "add ecx, slot"
        );
        let at = |o: usize| {
            u64::from(u32::from_le_bytes(
                MOTION_LOOKUP_CODE[o..o + 4].try_into().unwrap(),
            ))
        };
        assert_eq!(
            (at(0x43), at(0x3C)),
            (
                u64::from(MOTION_SLOT) * 0x10,
                u64::from(MOTION_SLOT) * 0x10 + 8
            ),
            "storage and element size sit at slot * 10h"
        );
    }

    #[test]
    fn the_task_words_are_the_listed_ones_and_a_nonsense_count_reads_none() {
        let mut l = [0u8; 0x90];
        assert!(task_list(&l).is_empty());
        l[0..4].copy_from_slice(&0x01BD_3500u32.to_le_bytes());
        l[4..8].copy_from_slice(&0x0042_1200u32.to_le_bytes());
        l[0x68] = 2;
        assert_eq!(task_list(&l), [0x01BD_3500, 0x0042_1200]);
        l[0x68..0x6C].copy_from_slice(&(-1i32).to_le_bytes());
        assert!(task_list(&l).is_empty());
        l[0x68..0x6C].copy_from_slice(&1000i32.to_le_bytes());
        assert_eq!(task_list(&l).len(), 26, "never past the list");
    }

    #[test]
    fn motion_types_are_read_from_filled_entries_and_found_by_hash_or_by_place() {
        let mut g = [0u8; TYPE_GROUP_SIZE];
        g[..16].fill(0x80);
        assert!(type_group(&g).is_empty(), "every entry empty");
        g[3] = 0x02;
        g[0x10 + 3 * 8..0x10 + 3 * 8 + 4].copy_from_slice(&0x4F48_5502u32.to_le_bytes());
        g[0x10 + 3 * 8 + 4..0x10 + 3 * 8 + 6].copy_from_slice(&7u16.to_le_bytes());
        g[5] = 0xFE;
        g[0x10 + 5 * 8..0x10 + 5 * 8 + 4].copy_from_slice(&0x1111_1111u32.to_le_bytes());
        assert_eq!(
            type_group(&g),
            [(0x4F48_5502, 7)],
            "a removed entry is not a type"
        );
        assert_eq!(crate::garage::joaat("normal"), 0x4F48_5502);

        let types = [
            MotionType {
                hash: 0x4F48_5502,
                at: Some(0x1_2345_6780),
                stances: vec![0, 1, 2],
            },
            MotionType {
                hash: 0x5777_9727,
                at: None,
                stances: vec![],
            },
        ];
        let mut bytes = [0u8; 0x40];
        bytes[0x0C..0x10].copy_from_slice(&0x5777_9727u32.to_le_bytes());
        bytes[0x20..0x28].copy_from_slice(&0x1_2345_6780u64.to_le_bytes());
        bytes[0x31..0x35].copy_from_slice(&0x4F48_5502u32.to_le_bytes());
        assert_eq!(
            type_marks(&bytes, &types),
            [(0x0C, 0x5777_9727, false), (0x20, 0x4F48_5502, true)],
            "whole words only, and nothing for zeroes"
        );
    }

    #[test]
    fn the_action_mode_line_names_the_reasons_that_hold_and_what_is_left_of_them() {
        let mut ends = [0u32; 16];
        assert_eq!(action_mode_line(0, &ends, 0, 5_000), "0/-/-");
        ends[2] = 25_000;
        ends[9] = u32::MAX;
        ends[4] = 4_000;
        assert_eq!(
            action_mode_line(0x204, &ends, 25_000, 5_000),
            "204/2:20000,4:-1000,9:ever/20000"
        );
    }

    #[test]
    fn a_task_is_found_only_when_flagged_and_listed() {
        let mut l = [0u8; 0x90];
        assert_eq!(task_in(&l, BARRING_TASK), 0);
        l[0x70..0x78].copy_from_slice(&(1u64 << (BARRING_TASK & 63)).to_le_bytes());
        assert_eq!(
            task_in(&l, BARRING_TASK),
            0,
            "flagged but the list is empty"
        );
        l[0x68] = 2;
        l[4..8].copy_from_slice(&(BARRING_TASK << 16 | 3 << 12 | 5 << 8).to_le_bytes());
        assert_eq!(
            task_in(&l, BARRING_TASK),
            1,
            "listed, its group is in another state"
        );
        l[0x78 + 3] = 5;
        assert_eq!(task_in(&l, BARRING_TASK), 2);
        l[0x70..0x78].fill(0);
        assert_eq!(task_in(&l, BARRING_TASK), 0);
        l[0x68..0x6C].copy_from_slice(&(-1i32).to_le_bytes());
        l[0x70..0x78].fill(0xff);
        assert_eq!(
            task_in(&l, BARRING_TASK),
            0,
            "a nonsense count reads nothing"
        );
    }
}
