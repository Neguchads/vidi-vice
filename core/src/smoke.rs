// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! The game's own smoking: a recorder, and a first try at a smoke that lasts until the player drops it.
//!
//! A cigarette, cigar or vape in the hand is an item interaction. While the player is in one, every change of the
//! item or of the interaction's state is written to `smoke-record.txt` beside the log, with the time since the
//! interaction began, how long the old state lasted and the pad buttons pressed just before. Its own file, not the
//! log: a release log stops at its size cap, and a test run must not lose these lines.
//!
//! What the recordings showed (2026-12-08): a smoke held and not dragged on never ends. Drags use it up (five
//! short ones for a cigarette, many more for the vape), and the drag that uses the last of it goes to the finish
//! state instead of back to the holding state. The player's own drop (B) goes to that same finish state, but from
//! the holding state. Where the amount left is kept is not known.
//!
//! The try: when the finish state is entered from a drag and B was not pressed, the game is asked for another state
//! of the same interaction with its own script command for that (`SET_ITEM_INTERACTION_STATE`, the float 0.25 its
//! scripts pass). The game obeys within a frame (recorded 2026-12-09), but a used-up cigarette goes to the finish
//! state again when the breath out is over. So that second end is answered with the holding state, where the game
//! was never seen to end a smoke by itself. Whether it holds a used-up one is what the next test run is to show;
//! every request is written to the record.

use crate::hotkey::{
    PAD_A, PAD_B, PAD_BACK, PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP, PAD_LB,
    PAD_LT, PAD_RB, PAD_RT, PAD_START, PAD_X, PAD_Y,
};
use crate::scriptthread::{PLAYER_PED_ID, native};
use std::collections::VecDeque;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// (ped, 0): whether the ped is in an item interaction.
const IS_PED_RUNNING_TASK_ITEM_INTERACTION: u64 = 0x0742_F412_1381_B7F0;
/// (ped, 1): the item in the hand, as the game's own test of "is it a cigarette, a cigar or the vape" asks.
const GET_ITEM_INTERACTION_ITEM_ID: u64 = 0x442F_F77C_7FBB_DA3B;
/// (ped): the interaction's state, a name hash.
const GET_ITEM_INTERACTION_STATE: u64 = 0x390A_1492_955C_235D;
/// (ped, state, float): asks a running interaction for another state; nothing without one (handler `0x044C3680`).
const SET_ITEM_INTERACTION_STATE: u64 = 0xCAC6_6A34_4CAC_8F2A;
/// The float the game's scripts pass with a state.
const STATE_BLEND: f32 = 0.25;

/// The carried smokes, by item hash (the one-at-a-time hash of the item's name).
const SMOKES: [(u32, &str); 4] = [
    (0x3C9C_3511, "cigarette"),
    (0x2C94_35B6, "cigar"),
    (0xDBEC_A8C0, "vape"),
    (0xA1DE_5A95, "joint"),
];

/// The states of one smoke, as recorded in the game: the one it ends in, the one it is held in, the ones a drag is
/// in, and the ones the breath out after a drag is in (the last is the one asked for; none recorded for the cigar).
struct Plan {
    item: u32,
    finish: u32,
    hold: u32,
    drags: &'static [u32],
    breaths: &'static [u32],
    /// A drag this long (seconds) ran to its own end, the hand back down; a shorter one was cut off by letting go
    /// of the button, the smoke still at the mouth. Recorded for the cigarette: about 2.1 s cut off, 4.1 s and up
    /// to its end. The vape's is the last cut in its own data (4.62).
    full: f32,
}

const PLANS: [Plan; 3] = [
    Plan {
        item: 0x3C9C_3511,
        finish: 0xF9D1_E8D1,
        hold: 0xDAB1_9AE6,
        drags: &[0x2FEA_41C9, 0x7676_FC17],
        breaths: &[0x32DD_B5C4, 0x1AC8_29B7],
        full: 3.5,
    },
    Plan {
        item: 0x2C94_35B6,
        finish: 0x6424_3385,
        hold: 0xB2B2_B088,
        drags: &[0x14FA_30D8],
        breaths: &[],
        full: 0.0,
    },
    Plan {
        item: 0xDBEC_A8C0,
        finish: 0x1B4B_F15C,
        hold: 0xC52A_996F,
        drags: &[0xDA31_FED8],
        breaths: &[0x96FB_A14B],
        full: 4.62,
    },
];

impl Plan {
    /// The state to ask for when the finish state was entered by the game itself from `from`, which had lasted
    /// `lasted` seconds: after a drag that was cut off the breath out, after one that ran to its end the holding
    /// state, and the holding state after the breath out. Nothing from any other state: the holding state is
    /// where the player's own drop is taken, and what else leads to the finish state is the game interrupting.
    ///
    /// The breath out is never asked for twice in a row. The first try did (2026-12-09): a used-up cigarette goes
    /// from the breath out to the finish state too, so it breathed out over and over with no say for the player.
    /// And not after a drag that ran to its end: the hand is down by then, and the breath out begins at the mouth,
    /// so it shot back up (the third try, same day).
    fn after(&self, from: u32, lasted: f32) -> Option<u32> {
        if self.drags.contains(&from) {
            Some(
                self.breaths
                    .last()
                    .copied()
                    .filter(|_| lasted < self.full)
                    .unwrap_or(self.hold),
            )
        } else if self.breaths.contains(&from) {
            Some(self.hold)
        } else {
            None
        }
    }
}

/// A press counts as "just before" a change this long.
const JUST_BEFORE: Duration = Duration::from_millis(1500);
/// The requests one drag can lead to: the breath out, then the holding state. A new drag is the player's doing
/// (the button), so nothing here can run on by itself.
const ASKS_PER_DRAG: u8 = 2;
/// The game's own drag ends this long in (seconds) at the earliest when the button is let go.
const CUT_FROM: f32 = 2.1;

/// How slowly (seconds) the breath out after the game's own end of a long drag is blended in; 0 for none, straight
/// to the holding state. A test value: `smoke-test.txt` beside the log sets it while the game runs.
static SOFT_BITS: AtomicU32 = AtomicU32::new(SOFT_DEFAULT.to_bits());
const SOFT_DEFAULT: f32 = 1.0;
const SOFT_MAX: f32 = 3.0;

fn soft() -> f32 {
    f32::from_bits(SOFT_BITS.load(Ordering::Relaxed))
}

/// The test value in the text of `smoke-test.txt`: its first word, a number of seconds.
fn soft_in(text: &str) -> Option<f32> {
    text.split_whitespace()
        .next()?
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, SOFT_MAX))
}

/// Reads the test value again, once a second at most. The line for the record when it changed.
fn refresh_soft(now: Instant) -> Option<String> {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap();
    if last.is_some_and(|t| now.duration_since(t) < Duration::from_secs(1)) {
        return None;
    }
    *last = Some(now);
    let path = crate::log::beside("smoke-test.txt")?;
    let value = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| soft_in(&t))
        .unwrap_or(SOFT_DEFAULT);
    (SOFT_BITS.swap(value.to_bits(), Ordering::Relaxed) != value.to_bits())
        .then(|| format!("test value: the breath out after the first long drag is blended in over {value:.2} s (0: none)"))
}

const BUTTONS: [(u32, &str); 14] = [
    (PAD_A, "A"),
    (PAD_B, "B"),
    (PAD_X, "X"),
    (PAD_Y, "Y"),
    (PAD_LB, "LB"),
    (PAD_RB, "RB"),
    (PAD_LT, "LT"),
    (PAD_RT, "RT"),
    (PAD_DPAD_UP, "up"),
    (PAD_DPAD_DOWN, "down"),
    (PAD_DPAD_LEFT, "left"),
    (PAD_DPAD_RIGHT, "right"),
    (PAD_START, "Start"),
    (PAD_BACK, "Back"),
];

fn buttons(mask: u32) -> String {
    let named: Vec<&str> = BUTTONS
        .iter()
        .filter(|(b, _)| mask & b != 0)
        .map(|(_, n)| *n)
        .collect();
    let rest = BUTTONS.iter().fold(mask, |m, (b, _)| m & !b);
    match (named.is_empty(), rest) {
        (true, 0) => "none".into(),
        (_, 0) => named.join("+"),
        (true, r) => format!("{r:#x}"),
        (_, r) => format!("{}+{r:#x}", named.join("+")),
    }
}

fn item(hash: u32) -> String {
    match SMOKES.iter().find(|(h, _)| *h == hash) {
        Some((_, name)) => format!("{hash:#010x} ({name})"),
        None => format!("{hash:#010x}"),
    }
}

/// One interaction being watched.
struct On {
    began: Instant,
    item: u32,
    state: u32,
    since: Instant,
    held: u32,
    /// The presses (buttons that went down) of the last `JUST_BEFORE`.
    presses: VecDeque<(Instant, u32)>,
    /// The requests made since the last drag began.
    asked: u8,
    /// The game has ended this smoke by itself and was asked back: from here on it starts no drag of its own.
    used_up: bool,
    /// RB went down outside a drag and is still down: the press that is to start one.
    wants_drag: bool,
    /// The drag it is in (or about to be in) was asked for here. Such a drag does not end when RB is let go, as
    /// the game's own does (recorded 2026-12-09: 4.1 to 4.7 s every time), so that is done for it.
    forced: bool,
    /// The float to pass with the state just asked for.
    blend: f32,
}

impl On {
    fn pressed_just_before(&self, now: Instant) -> u32 {
        self.presses
            .iter()
            .filter(|(t, _)| now.duration_since(*t) <= JUST_BEFORE)
            .fold(0, |m, (_, b)| m | b)
    }
}

/// One frame: `seen` is the item and the state while the player is in an item interaction, `held` the pad buttons
/// down now. Returns the lines to write and, when the smoke just ended by itself, the state to ask the game for.
fn step(
    on: &mut Option<On>,
    seen: Option<(u32, u32)>,
    held: u32,
    now: Instant,
) -> (Vec<String>, Option<u32>) {
    let mut lines = Vec::new();
    let mut ask = None;
    match (on.as_mut(), seen) {
        (None, None) => {}
        (None, Some((i, s))) => {
            lines.push(format!(
                "began: item {}, state {s:#010x}; buttons held: {}",
                item(i),
                buttons(held)
            ));
            *on = Some(On {
                began: now,
                item: i,
                state: s,
                since: now,
                held,
                presses: VecDeque::new(),
                asked: 0,
                used_up: false,
                wants_drag: false,
                forced: false,
                blend: STATE_BLEND,
            });
        }
        (Some(o), Some((i, s))) => {
            let down = held & !o.held;
            o.held = held;
            if down != 0 {
                o.presses.push_back((now, down));
            }
            while o
                .presses
                .front()
                .is_some_and(|(t, _)| now.duration_since(*t) > JUST_BEFORE)
            {
                o.presses.pop_front();
            }
            let t = now.duration_since(o.began).as_secs_f32();
            if i != o.item {
                lines.push(format!("{t:6.1} s: item {} -> {}", item(o.item), item(i)));
                o.item = i;
            }
            if s != o.state {
                let pressed = o.pressed_just_before(now);
                let lasted = now.duration_since(o.since).as_secs_f32();
                lines.push(format!(
                    "{t:6.1} s: state {:#010x} -> {s:#010x} after {lasted:.1} s in it; pressed just before: {}; held: {}",
                    o.state,
                    buttons(pressed),
                    buttons(held),
                ));
                if let Some(p) = PLANS.iter().find(|p| p.item == i) {
                    if p.drags.contains(&s) {
                        o.asked = 0;
                    } else {
                        o.forced = false;
                    }
                    if s == p.finish
                        && pressed & PAD_B == 0
                        && o.asked < ASKS_PER_DRAG
                        && let Some(mut want) = p.after(o.state, lasted)
                    {
                        o.blend = STATE_BLEND;
                        // The game's own end of a long drag leaves the hand in front of the body, and the holding
                        // state keeps it there (seen 2026-12-09). The breath out brings it to the side, but begins
                        // at the mouth: blended in slowly, the hand is to go down with it and not up first.
                        let soft = soft();
                        if want == p.hold
                            && p.drags.contains(&o.state)
                            && !o.used_up
                            && soft > 0.0
                            && let Some(&breath) = p.breaths.last()
                        {
                            want = breath;
                            o.blend = soft;
                        }
                        o.asked += 1;
                        o.used_up = true;
                        ask = Some(want);
                        let what = if want == p.hold {
                            "the holding state"
                        } else {
                            "the breath out"
                        };
                        let how = if o.blend == STATE_BLEND {
                            String::new()
                        } else {
                            format!(", blended in over {:.2} s", o.blend)
                        };
                        lines.push(format!("{t:6.1} s: it ended by itself: asked the game for {what} {want:#010x} instead{how}"));
                    }
                }
                o.state = s;
                o.since = now;
            }
            // A drag asked for here goes on to its end with RB let go. The game's own ends about 2.1 s in at the
            // earliest and goes to the breath out; the same is asked for, while the smoke is still at the mouth.
            if let Some(p) = PLANS.iter().find(|p| p.item == i)
                && o.forced
                && p.drags.contains(&o.state)
                && held & PAD_RB == 0
                && ask.is_none()
                && o.asked < ASKS_PER_DRAG
                && (CUT_FROM..p.full).contains(&now.duration_since(o.since).as_secs_f32())
                && let Some(&breath) = p.breaths.last()
            {
                o.forced = false;
                o.asked += 1;
                o.blend = STATE_BLEND;
                ask = Some(breath);
                lines.push(format!(
                    "{t:6.1} s: RB let go: asked the game for the breath out {breath:#010x}"
                ));
            }
            // A used-up smoke in the hand: the game starts no drag on RB any more (recorded 2026-12-09), so the
            // drag is asked for. One request for one press; how it ends is the game's, and is answered above.
            if let Some(p) = PLANS.iter().find(|p| p.item == i) {
                let dragging = p.drags.contains(&o.state);
                if held & PAD_RB == 0 || dragging {
                    o.wants_drag = false;
                } else if down & PAD_RB != 0 {
                    o.wants_drag = true;
                }
                if o.used_up
                    && o.wants_drag
                    && o.state == p.hold
                    && ask.is_none()
                    && let Some(&drag) = p.drags.last()
                {
                    o.wants_drag = false;
                    o.forced = true;
                    o.blend = STATE_BLEND;
                    ask = Some(drag);
                    lines.push(format!(
                        "{t:6.1} s: RB on a used-up one: asked the game for the drag {drag:#010x}"
                    ));
                }
            }
        }
        (Some(o), None) => {
            lines.push(format!(
                "{:6.1} s: ended; item {}, last state {:#010x} for {:.1} s; pressed just before: {}",
                now.duration_since(o.began).as_secs_f32(),
                item(o.item),
                o.state,
                now.duration_since(o.since).as_secs_f32(),
                buttons(o.pressed_just_before(now)),
            ));
            *on = None;
        }
    }
    (lines, ask)
}

fn write(lines: &[String]) {
    let Some(path) = crate::log::beside("smoke-record.txt") else {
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
        for l in lines {
            let _ = writeln!(f, "[{secs:.3}] {l}");
        }
    }
}

/// Every frame, on the game's script thread.
pub fn frame() {
    static ON: Mutex<Option<On>> = Mutex::new(None);
    let Some(me) = native(PLAYER_PED_ID, &[]).filter(|p| p[0] != 0 || p[1] != 0) else {
        return;
    };
    let running = native(IS_PED_RUNNING_TASK_ITEM_INTERACTION, &[me[0], me[1], 0])
        .is_some_and(|r| r[0] & 0xff != 0);
    let seen = running.then(|| {
        let i = native(GET_ITEM_INTERACTION_ITEM_ID, &[me[0], me[1], 1]).map_or(0, |r| r[0] as u32);
        let s = native(GET_ITEM_INTERACTION_STATE, &[me[0], me[1]]).map_or(0, |r| r[0] as u32);
        (i, s)
    });
    let now = Instant::now();
    let mut lines = Vec::new();
    if running {
        lines.extend(refresh_soft(now));
    }
    let mut on = ON.lock().unwrap();
    let (more, ask) = step(&mut on, seen, crate::pad::buttons(), now);
    lines.extend(more);
    if let Some(state) = ask {
        let blend = on.as_ref().map_or(STATE_BLEND, |o| o.blend);
        native(
            SET_ITEM_INTERACTION_STATE,
            &[me[0], me[1], u64::from(state), u64::from(blend.to_bits())],
        );
    }
    drop(on);
    if !lines.is_empty() {
        write(&lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CIGARETTE: u32 = 0x3C9C_3511;

    #[test]
    fn a_smoke_is_recorded_from_its_start_to_its_end_with_the_button_that_ended_it() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut on = None;
        assert!(
            step(&mut on, None, 0, at(0)).0.is_empty(),
            "nothing while there is no interaction"
        );
        let began = step(&mut on, Some((CIGARETTE, 0x11)), 0, at(100)).0;
        assert_eq!(
            began,
            ["began: item 0x3c9c3511 (cigarette), state 0x00000011; buttons held: none"]
        );
        assert!(
            step(&mut on, Some((CIGARETTE, 0x11)), PAD_A, at(1000))
                .0
                .is_empty(),
            "a press alone is not a line"
        );
        // The state changes by itself: the A press is 4 s old, so nothing was pressed just before.
        let changed = step(&mut on, Some((CIGARETTE, 0x22)), 0, at(5100));
        assert_eq!(
            changed.0,
            [
                "   5.0 s: state 0x00000011 -> 0x00000022 after 5.0 s in it; pressed just before: none; held: none"
            ]
        );
        assert_eq!(
            changed.1, None,
            "not a finish state: nothing is asked of the game"
        );
        // B goes down, and half a second later the interaction is over.
        assert!(
            step(&mut on, Some((CIGARETTE, 0x22)), PAD_B, at(30_100))
                .0
                .is_empty()
        );
        let ended = step(&mut on, None, 0, at(30_600)).0;
        assert_eq!(
            ended,
            [
                "  30.5 s: ended; item 0x3c9c3511 (cigarette), last state 0x00000022 for 25.5 s; pressed just before: B"
            ]
        );
        assert!(on.is_none());
        // An item that is not a smoke is recorded by its hash alone.
        assert_eq!(
            step(&mut on, Some((0xABCD, 1)), PAD_LB | PAD_RT, at(40_000)).0,
            ["began: item 0x0000abcd, state 0x00000001; buttons held: LB+RT"]
        );
    }

    #[test]
    fn a_smoke_that_ends_by_itself_is_asked_back_and_the_players_own_drop_is_not() {
        let (hold, drag, finish, breathe_out) =
            (0xDAB1_9AE6, 0x7676_FC17, 0xF9D1_E8D1, 0x1AC8_29B7);
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        // The last drag: RB, two seconds of it, then the finish state with nothing pressed.
        let mut on = None;
        step(&mut on, Some((CIGARETTE, hold)), 0, at(0));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, drag)), PAD_RB, at(1000)).1,
            None
        );
        let (lines, ask) = step(&mut on, Some((CIGARETTE, finish)), PAD_RB, at(3000));
        assert_eq!(ask, Some(breathe_out));
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(
            lines[1],
            "   3.0 s: it ended by itself: asked the game for the breath out 0x1ac829b7 instead"
        );
        // Asked once, not every frame it is still in the finish state.
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), PAD_RB, at(3020)).1,
            None
        );
        // The game obeys, and a used-up cigarette ends again after the breath out (recorded 2026-12-09). Now the
        // holding state is asked for, not the breath out again: that was the loop of the first try.
        assert_eq!(
            step(&mut on, Some((CIGARETTE, breathe_out)), 0, at(3040)).1,
            None
        );
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), 0, at(4540)).1,
            Some(hold)
        );
        assert_eq!(step(&mut on, Some((CIGARETTE, hold)), 0, at(4560)).1, None);
        // The game ends it from the holding state all the same: it is let go, nothing is asked.
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), 0, at(4600)).1,
            None
        );

        // Should the game ever answer a request for the holding state with a breath out, that is the end of it:
        // two requests for one drag, and the next drag is the player's.
        let mut on = None;
        step(&mut on, Some((CIGARETTE, drag)), PAD_RB, at(0));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), 0, at(2000)).1,
            Some(breathe_out)
        );
        step(&mut on, Some((CIGARETTE, breathe_out)), 0, at(2020));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), 0, at(3500)).1,
            Some(hold)
        );
        step(&mut on, Some((CIGARETTE, breathe_out)), 0, at(3520));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), 0, at(5000)).1,
            None
        );
        // A new drag, and it is kept alive again.
        step(&mut on, Some((CIGARETTE, hold)), 0, at(6000));
        step(&mut on, Some((CIGARETTE, drag)), PAD_RB, at(7000));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), 0, at(9000)).1,
            Some(breathe_out)
        );

        // A used-up one in the hand: RB starts a drag, once for a press, and not while B drops it.
        let mut on = None;
        step(&mut on, Some((CIGARETTE, hold)), 0, at(0));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, hold)), PAD_RB, at(100)).1,
            None,
            "not used up: the game's own drag"
        );
        step(&mut on, Some((CIGARETTE, drag)), PAD_RB, at(120));
        // The game's own long drag runs to its end: the hand is in front of the body by then. The breath out, which
        // begins at the mouth, is blended in slowly (at once, the hand shot back up: the third try; with the
        // holding state alone, it stayed in front of the body: the fourth).
        let (lines, ask) = step(&mut on, Some((CIGARETTE, finish)), PAD_RB, at(4500));
        assert_eq!(ask, Some(breathe_out));
        assert_eq!(
            lines[1],
            "   4.5 s: it ended by itself: asked the game for the breath out 0x1ac829b7 instead, blended in over 1.00 s"
        );
        assert_eq!(on.as_ref().unwrap().blend, SOFT_DEFAULT);
        step(&mut on, Some((CIGARETTE, breathe_out)), PAD_RB, at(4520));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), PAD_RB, at(6000)).1,
            Some(hold)
        );
        assert_eq!(on.as_ref().unwrap().blend, STATE_BLEND);
        // RB is still down from the drag that used it up: that is not a new press.
        assert_eq!(
            step(&mut on, Some((CIGARETTE, hold)), PAD_RB, at(6020)).1,
            None
        );
        assert_eq!(step(&mut on, Some((CIGARETTE, hold)), 0, at(6500)).1, None);
        let (lines, ask) = step(&mut on, Some((CIGARETTE, hold)), PAD_RB, at(7000));
        assert_eq!(ask, Some(drag));
        assert_eq!(
            lines,
            ["   7.0 s: RB on a used-up one: asked the game for the drag 0x7676fc17"]
        );
        assert_eq!(
            step(&mut on, Some((CIGARETTE, hold)), PAD_RB, at(7020)).1,
            None,
            "one request for one press"
        );
        // The game obeys. RB kept down, the drag runs to its end, and from there the holding state looked right.
        step(&mut on, Some((CIGARETTE, drag)), PAD_RB, at(7040));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, drag)), PAD_RB, at(10_000)).1,
            None
        );
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), PAD_RB, at(11_640)).1,
            Some(hold)
        );
        step(&mut on, Some((CIGARETTE, hold)), PAD_RB, at(11_660));
        step(&mut on, Some((CIGARETTE, hold)), 0, at(12_000));
        // A tap: such a drag would run on to its end, so 2.1 s in, as the game's own, it is asked to the breath out.
        assert_eq!(
            step(&mut on, Some((CIGARETTE, hold)), PAD_RB, at(13_000)).1,
            Some(drag)
        );
        step(&mut on, Some((CIGARETTE, drag)), PAD_RB, at(13_020));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, drag)), 0, at(13_300)).1,
            None
        );
        assert_eq!(
            step(&mut on, Some((CIGARETTE, drag)), 0, at(15_000)).1,
            None
        );
        let (lines, ask) = step(&mut on, Some((CIGARETTE, drag)), 0, at(15_200));
        assert_eq!(ask, Some(breathe_out));
        assert_eq!(
            lines,
            ["  15.2 s: RB let go: asked the game for the breath out 0x1ac829b7"]
        );
        assert_eq!(
            step(&mut on, Some((CIGARETTE, drag)), 0, at(15_220)).1,
            None,
            "once"
        );
        step(&mut on, Some((CIGARETTE, breathe_out)), 0, at(15_240));
        // A press during the breath out, kept down, starts the drag as soon as it is held again.
        step(&mut on, Some((CIGARETTE, breathe_out)), PAD_RB, at(15_800));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), PAD_RB, at(16_700)).1,
            Some(hold)
        );
        assert_eq!(
            step(&mut on, Some((CIGARETTE, hold)), PAD_RB, at(16_720)).1,
            Some(drag)
        );
        // Let go late, with the hand on its way down: left to run to its end.
        step(&mut on, Some((CIGARETTE, drag)), PAD_RB, at(16_740));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, drag)), 0, at(20_400)).1,
            None
        );
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), 0, at(21_300)).1,
            Some(hold)
        );
        // The game's own drag is never cut here: it does that itself.
        let mut on = None;
        step(&mut on, Some((CIGARETTE, hold)), PAD_RB, at(0));
        step(&mut on, Some((CIGARETTE, drag)), PAD_RB, at(20));
        assert_eq!(step(&mut on, Some((CIGARETTE, drag)), 0, at(2500)).1, None);
        // B alone starts no drag on a used-up one.
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), 0, at(2600)).1,
            Some(breathe_out)
        );
        step(&mut on, Some((CIGARETTE, breathe_out)), 0, at(2620));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), 0, at(4100)).1,
            Some(hold)
        );
        step(&mut on, Some((CIGARETTE, hold)), 0, at(4120));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, hold)), PAD_B, at(13_000)).1,
            None
        );
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), PAD_B, at(13_050)).1,
            None
        );

        // The test value is the first word of its file, a number of seconds, kept within bounds.
        assert_eq!(soft_in("0.6 tried after 1.0\n"), Some(0.6));
        assert_eq!(soft_in("0"), Some(0.0));
        assert_eq!(soft_in("9"), Some(SOFT_MAX));
        assert_eq!(soft_in("-1"), Some(0.0));
        assert_eq!(soft_in(""), None);
        assert_eq!(soft_in("slow"), None);

        // The game interrupting the smoke (states that are neither a drag nor a breath out) is left alone.
        let mut on = None;
        step(&mut on, Some((CIGARETTE, 0xB4B6_6760)), 0, at(0));
        assert_eq!(step(&mut on, Some((CIGARETTE, finish)), 0, at(100)).1, None);

        // The player's drop: B while holding it.
        let mut on = None;
        step(&mut on, Some((CIGARETTE, hold)), 0, at(0));
        step(&mut on, Some((CIGARETTE, hold)), PAD_B, at(900));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), PAD_B, at(1000)).1,
            None
        );
        // B during a drag is the player's too.
        let mut on = None;
        step(&mut on, Some((CIGARETTE, drag)), PAD_RB, at(0));
        step(&mut on, Some((CIGARETTE, drag)), PAD_RB | PAD_B, at(900));
        assert_eq!(
            step(&mut on, Some((CIGARETTE, finish)), PAD_RB, at(1000)).1,
            None
        );
        // The cigar has one state to ask for, so one request.
        let (cigar, cigar_hold, cigar_drag, cigar_finish) =
            (0x2C94_35B6, 0xB2B2_B088, 0x14FA_30D8, 0x6424_3385);
        let mut on = None;
        step(&mut on, Some((cigar, cigar_drag)), PAD_RB, at(0));
        assert_eq!(
            step(&mut on, Some((cigar, cigar_finish)), PAD_RB, at(9000)).1,
            Some(cigar_hold)
        );
        assert_eq!(
            step(&mut on, Some((cigar, cigar_finish)), PAD_RB, at(9400)).1,
            None
        );
        // Another item in a state of the same number is left alone.
        let mut on = None;
        step(&mut on, Some((0xABCD, drag)), 0, at(0));
        assert_eq!(step(&mut on, Some((0xABCD, finish)), 0, at(1000)).1, None);
    }

    #[test]
    fn buttons_are_named_and_what_has_no_name_is_shown_as_bits() {
        assert_eq!(buttons(0), "none");
        assert_eq!(buttons(PAD_B | PAD_DPAD_DOWN), "B+down");
        assert_eq!(buttons(0x40_0000), "0x400000");
        assert_eq!(buttons(PAD_X | 0x40_0000), "X+0x400000");
    }
}
