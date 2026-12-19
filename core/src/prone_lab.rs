// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! Which way down and which way up this lab build asks for, and how a try is judged.
//! Nothing here calls the game.

use std::sync::atomic::{AtomicUsize, Ordering};

/// Way down. Crouch first is the released way. Straight is the default.
///
/// Seen in play (lab 7, 9 Dec, straight asks from standing): up to 18.8 s after the last shot the game's count
/// did not follow in a normal time, 9 of 9 (five of them followed 6.0 to 6.4 s after the ask, every time); from
/// 22.7 s after the last shot on it followed in 0.6 to 1.4 s, 8 of 8. So the fault lasts about 20 s after a shot.
/// The game keeps its movement in named sets ("motion types"); a script can ask for one by name. Lab 8 asked
/// for the one named "normal" before a straight lie-down that came within 30 s of a shot. Seen in play: the
/// camera dropped and the body stayed standing and could walk about (8 of 8 by the log: the count never
/// followed by itself; once it stayed that way for 67 s). So that asking is gone again. In lab 8 two straight
/// asks 79 and 83 s after the last shot were not followed either, so the 20 s is not the whole of it.
pub const DOWN_WAYS: [&str; 2] = ["Straight", "Crouch first"];
pub const DOWN_IDS: [&str; 2] = ["straight", "crouch_first"];
pub const STRAIGHT: usize = 0;
pub const CROUCH_FIRST: usize = 1;
pub const DOWN_COUNT: usize = DOWN_WAYS.len();
/// A second look at the player's motion this long after prone is asked for, for the log.
pub const MID_LOOK_MS: u64 = 400;
/// The game wants prone and its count has not followed by now: it is told to switch at once, which shows
/// nothing when the body is already on the ground, and aim and fire come back. The longest lie-down the count
/// followed took 1433 ms; left alone the count followed after 6.0 to 6.4 s (lab 7, five of five).
pub const COUNT_SYNC_MS: u64 = 1600;
/// A straight lie-down from standing this soon after a shot is not played by the game at all (lab 7 and lab 9:
/// 17 of 17 up to 19.3 s after the last shot; from 22.5 s on it played, 12 of 12), so there is nothing to wait
/// for: the game is told to switch at once as soon as it wants prone, and aim and fire come back in half a second.
pub const SHOT_WINDOW_MS: u64 = 22_000;
/// How soon after the prone ask that is. The game wants prone about 33 ms after the ask.
pub const COUNT_SYNC_SHOT_MS: u64 = 100;
/// A press during a lie-down waits for the count to reach prone. If the game wants prone and the count has not
/// followed by now, the press gets them up anyway. A finished straight lie-down took up to 1398 ms (lab 3).
pub const LIE_LATE_MS: u64 = 1500;

/// Way up. Move first is the default: press the stick forward when still, then stand.
pub const UP_WAYS: [&str; 2] = ["Move first", "As it is now"];
pub const UP_IDS: [&str; 2] = ["move_first", "as_now"];
pub const UP_MOVE_FIRST: usize = 0;
pub const UP_AS_NOW: usize = 1;
pub const UP_COUNT: usize = UP_WAYS.len();

/// Last-resort forced stand. An armed get-up finished on its own at 2902 ms (lab 3, line 4764).
pub const UP_FORCE_MS: u64 = 4000;
/// Lie-down give-up. No "at once" on the way down. A finished straight lie-down in lab 3 took up to 1398 ms.
pub const DOWN_GIVE_UP_MS: u64 = 3000;
/// After the count reaches prone, a second press is still held this long. A forced prone was undone about 30 ms later (lab 2 lines 4176 and 4224; the trainer log at 22:15, 32 ms).
pub const LIE_SETTLE_MS: u64 = 200;
/// Aim and fire stay hidden this long after the count changes. The undo into a crouch was in that same moment, so this is only a short margin past it.
pub const FIRE_HOLD_AFTER_MS: u64 = 400;
/// After the count leaves prone. A press 163 ms later was prone again in 31 ms (lab 3, line 4748).
/// 400 ms is past that press. The 1129 ms clean lie-down was after a slow still get-up; Move first is meant to avoid that tail.
pub const UP_SETTLE_MS: u64 = 400;
/// A remembered press this soon after the move started is dropped. Lab 3's second presses started at 0.6 s. Lab 1 had gaps from 0.2 s.
pub const PRESS_DROP_MS: u64 = 400;
/// Mute and PS are read every 15 ms. Four reads up before another press counts.
pub const BUTTON_REARM_MS: u64 = 60;
/// `INPUT_MOVE_UD`. Forward is negative: `pad.rs` uses `W - S - ud` as forward.
pub const INPUT_MOVE_UD: u64 = 0xFDA8_3190;
pub const INPUT_AIM: u64 = 0xF84F_A74F;
/// Full stick forward. Half a stick is a guess that might not start the crawl the owner used.
pub const MOVE_FORWARD: f32 = -1.0;
/// Desired move blend at or above this counts as already crawling. Asks in the logs were 0.00 still and 1.00 or more walking.
pub const ALREADY_MOVING: f32 = 0.5;
/// Blend that means the crawl we asked for has started.
pub const CRAWL_BEGUN: f32 = 0.3;
/// If the blend has not risen by then, ask to stand anyway while the stick is still held.
pub const MOVE_WAIT_MS: u64 = 250;

pub const FORCE_AFTER_MS: u64 = UP_FORCE_MS;

static DOWN: AtomicUsize = AtomicUsize::new(STRAIGHT);
static UP: AtomicUsize = AtomicUsize::new(UP_AS_NOW);

pub fn down_choice() -> usize {
    DOWN.load(Ordering::Relaxed) % DOWN_COUNT
}

pub fn up_choice() -> usize {
    UP.load(Ordering::Relaxed) % UP_COUNT
}

pub fn set_down(k: usize) {
    if k < DOWN_COUNT {
        DOWN.store(k, Ordering::Relaxed);
    }
}

pub fn set_up(k: usize) {
    if k < UP_COUNT {
        UP.store(k, Ordering::Relaxed);
    }
}

pub fn step_down(fwd: bool) -> usize {
    let k = (down_choice() + if fwd { 1 } else { DOWN_COUNT - 1 }) % DOWN_COUNT;
    DOWN.store(k, Ordering::Relaxed);
    k
}

pub fn step_up(fwd: bool) -> usize {
    let k = (up_choice() + if fwd { 1 } else { UP_COUNT - 1 }) % UP_COUNT;
    UP.store(k, Ordering::Relaxed);
    k
}

pub fn down_id(k: usize) -> &'static str {
    DOWN_IDS[k % DOWN_COUNT]
}

pub fn down_name(k: usize) -> &'static str {
    DOWN_WAYS[k % DOWN_COUNT]
}

pub fn up_id(k: usize) -> &'static str {
    UP_IDS[k % UP_COUNT]
}

pub fn up_name(k: usize) -> &'static str {
    UP_WAYS[k % UP_COUNT]
}

/// A press starts a lie-down only when the game does not still count the player as prone.
pub fn press_starts_a_lie_down(counted_prone: bool) -> bool {
    !counted_prone
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DownPlan {
    pub first_is_crouch: bool,
    /// After 1.4 s still counted as standing, tell the game to switch at once.
    pub fallback: bool,
    /// Ask again when the game wants another stance, and switch at once after 1.5 s.
    pub retries: bool,
}

pub fn moves_first(way: usize) -> bool {
    way % UP_COUNT == UP_MOVE_FIRST
}

/// Straight from standing, or crouch first.
pub fn down_plan(way: usize, standing: bool) -> (DownPlan, &'static str, &'static str) {
    if !standing {
        return (
            DownPlan {
                first_is_crouch: false,
                fallback: false,
                retries: true,
            },
            "prone",
            "not_standing",
        );
    }
    let crouch = DownPlan {
        first_is_crouch: true,
        fallback: false,
        retries: true,
    };
    let straight = DownPlan {
        first_is_crouch: false,
        fallback: false,
        retries: true,
    };
    match way % DOWN_COUNT {
        CROUCH_FIRST => (crouch, "crouch", "chosen"),
        _ => (straight, "straight", "chosen"),
    }
}

/// The game wants prone, its count has not followed, and it has had the time a lie-down takes.
/// `after_shot` is a straight lie-down from standing inside `SHOT_WINDOW_MS` of a shot: that one is not waited for.
pub fn sync_count_now(
    ms_since_prone_ask: u64,
    wanted_prone: bool,
    count_prone: bool,
    after_shot: bool,
) -> bool {
    wanted_prone
        && !count_prone
        && ms_since_prone_ask
            >= if after_shot {
                COUNT_SYNC_SHOT_MS
            } else {
                COUNT_SYNC_MS
            }
}

/// A straight lie-down from standing that the game will not play. `since_shot_ms` is -1 when no shot has been seen.
pub fn soon_after_a_shot(straight_from_standing: bool, since_shot_ms: i64) -> bool {
    straight_from_standing && since_shot_ms >= 0 && (since_shot_ms as u64) < SHOT_WINDOW_MS
}

pub fn hold_reason(lying_down: bool, getting_up: bool, settling: bool) -> Option<&'static str> {
    if lying_down {
        Some("lying_down")
    } else if getting_up {
        Some("getting_up")
    } else if settling {
        Some("settling")
    } else {
        None
    }
}

/// During a get-up, a press inside `PRESS_DROP_MS` is dropped and a later one is acted on once the body is up.
pub fn remembered(ms_into: u64, getting_up: bool) -> &'static str {
    if !getting_up || ms_into < PRESS_DROP_MS {
        "drop"
    } else {
        "act"
    }
}

/// Down when the count is prone or the game's wanted stance is prone. The count is `GET_STANCE`.
/// Wanted is the stance at motion `+0x18`, which `dis-setstance` compares before it changes anything.
pub fn body_down(count_prone: bool, wanted_prone: bool) -> bool {
    count_prone || wanted_prone
}

/// A press during a lie-down. The first 400 ms is a bounce. After that the press is kept, and the lie-down plays
/// to its end: the count reaching prone is that end, and the press gets them up from there. Only when the game
/// wants prone and its count has still not followed after `LIE_LATE_MS` does the press get them up at once.
/// Lab 6 got up as soon as the game wanted prone, which is 30 ms after the ask: every press cut the lie-down
/// short, and the lie-down after each of those was sudden (three of three that ran to an end).
pub fn lie_press(ms_into: u64, wanted_prone: bool) -> &'static str {
    if ms_into < PRESS_DROP_MS {
        "drop"
    } else if wanted_prone && ms_into >= LIE_LATE_MS {
        "get_up"
    } else {
        "remember"
    }
}

/// Give up only when the wait is over and the body is not down. If wanted or the count is prone, the lie-down is still happening.
pub fn give_up_now(waited_ms: u64, down: bool) -> bool {
    waited_ms > DOWN_GIVE_UP_MS && !down
}

/// A remembered press at the end of a lie-down. Standing means there is nothing to get up from, so the press is cleared.
pub fn ending_press(remembered: bool, left_standing: bool) -> &'static str {
    if !remembered {
        "none"
    } else if left_standing {
        "clear"
    } else {
        "get_up"
    }
}

/// The row is on and a lie-down or a get-up is under way, including the short time after the count changes.
pub fn block_triggers(row_on: bool, in_move: bool) -> bool {
    row_on && in_move
}

/// After the block lifts, a trigger the player is still holding is what the game sees.
pub fn game_sees_trigger(blocking: bool, physical: bool) -> bool {
    physical && !blocking
}

pub fn already_moving(blend: f32) -> bool {
    blend.is_finite() && blend >= ALREADY_MOVING
}

pub fn crawl_ready(blend: f32, waited_ms: u64) -> bool {
    (blend.is_finite() && blend >= CRAWL_BEGUN) || waited_ms >= MOVE_WAIT_MS
}

/// Rising edge of Mute or PS. The first press has no earlier release. A bounce sooner than `BUTTON_REARM_MS` does not count.
pub fn button_rising(was_down: bool, down: bool, up_ms: Option<u64>) -> bool {
    down && !was_down && up_ms.map(|n| n >= BUTTON_REARM_MS).unwrap_or(true)
}

pub fn stick_while_getting_up(getting_up: bool) -> bool {
    getting_up
}

pub fn forced_controls_differ(aim: u64, stick: u64) -> bool {
    aim != stick
}

/// Straight was asked, and the game has started a crouch instead. Ask for prone from that crouch now.
pub fn straight_should_yield(saw_crouch: bool, already_asked_from_crouch: bool) -> bool {
    saw_crouch && !already_asked_from_crouch
}

/// Whether the crouch that comes first is over. `cap_ms` is the released 900 ms cap.
pub fn crouch_phase_done(elapsed_ms: u64, crouching: bool, cap_ms: u64) -> bool {
    crouching || elapsed_ms > cap_ms
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpPlan {
    pub wait_frames: u8,
    pub after_shot_ms: u64,
    pub keep_use_until_standing: bool,
    pub reask_ms: u64,
    pub force_after_ms: u64,
}

pub fn up_plan(_way: usize) -> UpPlan {
    UpPlan {
        wait_frames: 0,
        after_shot_ms: 0,
        keep_use_until_standing: false,
        reask_ms: 0,
        force_after_ms: FORCE_AFTER_MS,
    }
}

/// True when the first stand ask may be sent. `since_shot_ms` is -1 when no shot has been seen.
pub fn stand_ask_ready(plan: UpPlan, frames_waited: u8, since_shot_ms: i64) -> bool {
    if frames_waited < plan.wait_frames {
        return false;
    }
    if plan.after_shot_ms > 0 && since_shot_ms >= 0 && (since_shot_ms as u64) < plan.after_shot_ms {
        return false;
    }
    true
}

/// One sample after prone was asked for. Stance uses the game's numbers: 0 standing, 1 crouching, 2 prone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    pub ms: u64,
    pub stance: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub word: &'static str,
    pub prone_ms: Option<u64>,
    pub followed: bool,
    pub saw_crouch: bool,
}

const SNAP_UNDER_MS: u64 = 50;
const ANIMATED_FROM_MS: u64 = 160;

/// Height is not used. In the first lab session the entity origin did not move on lie-downs the count accepted,
/// so a height rule was not telling the two apart.
pub fn judge(samples: &[Sample], instant_ms: Option<u64>) -> Verdict {
    let prone_ms = samples.iter().find(|s| s.stance == 2).map(|s| s.ms);
    let saw_crouch = samples
        .iter()
        .any(|s| s.stance == 1 && prone_ms.is_none_or(|t| s.ms <= t));
    let word = match prone_ms {
        Some(t) if instant_ms.is_some_and(|i| t >= i) => "snapped",
        Some(t) if t < SNAP_UNDER_MS && !saw_crouch => "snapped",
        Some(t) if t >= ANIMATED_FROM_MS || saw_crouch => "animated",
        Some(_) => "fast",
        None => "none",
    };
    Verdict {
        word,
        prone_ms,
        followed: prone_ms.is_some(),
        saw_crouch,
    }
}

/// `stood` is false when the wait ended and the game still counted prone.
pub fn up_verdict(stood: bool, used_force: bool) -> &'static str {
    if !stood {
        "stuck"
    } else if used_force {
        "forced"
    } else {
        "stood"
    }
}

/// Names for movement-state hashes in this build. Unnamed table slots keep their index.
pub fn motion_name(hash: u32) -> &'static str {
    MOTION
        .iter()
        .find(|e| e.0 == hash)
        .map(|e| e.1)
        .unwrap_or("unknown")
}

const MOTION: &[(u32, &str)] = &[
    (0x9072_A713, "idle"),
    (0xD827_C3DB, "walk"),
    (0xABA4_9932, "jog"),
    (0xFFF7_E7A4, "run"),
    (0xBD88_17DB, "sprint"),
    (0x43FB_099E, "crouch_idle"),
    (0x08C3_1A98, "crouch_walk"),
    (0x3593_CF09, "crouch_run"),
    (0x69A3_66D3, "u40"),
    (0xB6BB_85B2, "u41"),
    (0xDCCA_5D3F, "u42"),
    (0xFE03_3FF2, "u43"),
    (0xF1C9_943B, "u44"),
    (0x5339_8F41, "u45"),
    (0xAAB8_4AA2, "u46"),
    (0x08A9_4700, "u47"),
    (0x6494_2ABB, "u48"),
    (0x5AE4_D2D2, "u49"),
    (0x67F6_5CA9, "prone_idle"),
    (0x86C9_EB50, "prone_walk"),
    (0xA915_BAA2, "prone_jog"),
    (0xAE51_97DB, "prone_run"),
    (0xCB03_3DBF, "recover"),
    (0x0184_9440, "strafing"),
];

pub const PRONE_IDLE: u32 = 0x67F6_5CA9;
pub const STAND_IDLE: u32 = 0x9072_A713;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_is_straight_and_the_count_is_brought_into_line_when_it_does_not_follow() {
        assert_eq!(DOWN_WAYS, ["Straight", "Crouch first"]);
        assert_eq!(DOWN_IDS.len(), DOWN_WAYS.len());
        let (plan, branch, why) = down_plan(STRAIGHT, true);
        assert_eq!(
            (plan.first_is_crouch, plan.fallback, branch, why),
            (false, false, "straight", "chosen")
        );
        let (crouch, branch, why) = down_plan(CROUCH_FIRST, true);
        assert_eq!(
            (crouch.first_is_crouch, branch, why),
            (true, "crouch", "chosen")
        );
        assert!(
            !down_plan(CROUCH_FIRST, false).0.first_is_crouch,
            "from a crouch it is prone itself"
        );
        assert!(MID_LOOK_MS < COUNT_SYNC_MS);
        assert!(sync_count_now(COUNT_SYNC_MS, true, false, false));
        assert!(
            !sync_count_now(COUNT_SYNC_MS - 1, true, false, false),
            "a lie-down the count follows took up to 1433 ms"
        );
        assert!(
            !sync_count_now(5_000, false, false, false),
            "the game does not want prone: nothing to bring into line"
        );
        assert!(!sync_count_now(5_000, true, true, false));
        assert!(
            sync_count_now(COUNT_SYNC_SHOT_MS, true, false, true),
            "soon after a shot there is no lie-down to wait for"
        );
        assert!(!sync_count_now(COUNT_SYNC_SHOT_MS - 1, true, false, true));
        assert!(!sync_count_now(5_000, false, false, true));
        assert!(!sync_count_now(5_000, true, true, true));
        assert!(
            soon_after_a_shot(true, 19_300),
            "the latest one the game did not play"
        );
        assert!(
            !soon_after_a_shot(true, 22_500),
            "the earliest one it did play"
        );
        assert!(!soon_after_a_shot(true, -1), "no shot seen");
        assert!(
            !soon_after_a_shot(false, 2_000),
            "from a crouch the game plays it"
        );
        assert!(COUNT_SYNC_SHOT_MS > 33 && COUNT_SYNC_SHOT_MS < MID_LOOK_MS);
        assert!(COUNT_SYNC_MS > 1433 && COUNT_SYNC_MS < DOWN_GIVE_UP_MS);
        assert!(straight_should_yield(true, false));
        assert!(!straight_should_yield(true, true));
        assert!(!crouch_phase_done(200, false, 900));
        assert!(crouch_phase_done(200, true, 900));
    }

    #[test]
    fn move_first_is_the_default_way_up_and_presses_only_when_still() {
        assert_eq!((UP_WAYS[0], UP_WAYS[1]), ("Move first", "As it is now"));
        assert!(moves_first(UP_MOVE_FIRST));
        assert!(!moves_first(UP_AS_NOW));
        assert!(!already_moving(0.0));
        assert!(!already_moving(-1.0));
        assert!(already_moving(1.0));
        assert!(!crawl_ready(0.0, 100));
        assert!(crawl_ready(0.3, 0));
        assert!(crawl_ready(0.0, MOVE_WAIT_MS));
        assert!(stick_while_getting_up(true));
        assert!(
            !stick_while_getting_up(false),
            "never while standing or lying still"
        );
        assert!(forced_controls_differ(INPUT_AIM, INPUT_MOVE_UD));
        assert_eq!(
            INPUT_MOVE_UD, 0xFDA8_3190,
            "the game's input table, same column as INPUT_AIM"
        );
        assert_eq!(INPUT_AIM, 0xF84F_A74F);
        assert!(
            0.0 - MOVE_FORWARD > 0.0,
            "pad.rs treats a negative move-ud as forward"
        );
        assert_eq!(up_plan(0).force_after_ms, UP_FORCE_MS);
    }

    #[test]
    fn a_press_during_a_move_is_held_and_a_quick_undo_is_dropped() {
        assert_eq!(hold_reason(true, false, false), Some("lying_down"));
        assert_eq!(hold_reason(false, true, false), Some("getting_up"));
        assert_eq!(hold_reason(false, false, true), Some("settling"));
        assert_eq!(hold_reason(false, false, false), None);
        assert_eq!(remembered(100, true), "drop");
        assert_eq!(remembered(600, true), "act");
        assert!(
            body_down(false, true),
            "wanted prone and the count standing is still down"
        );
        assert!(body_down(true, false));
        assert!(!body_down(false, false));
        assert_eq!(lie_press(100, true), "drop");
        assert_eq!(
            lie_press(600, true),
            "remember",
            "the game wants prone from 30 ms on: the lie-down is not cut short"
        );
        assert_eq!(lie_press(600, false), "remember");
        assert_eq!(
            lie_press(LIE_LATE_MS, true),
            "get_up",
            "the count never followed: the press still gets them up"
        );
        assert_eq!(
            lie_press(LIE_LATE_MS, false),
            "remember",
            "not down by any reading: the give-up clears it"
        );
        assert!(LIE_LATE_MS > 1398 && LIE_LATE_MS < DOWN_GIVE_UP_MS);
        assert!(
            !give_up_now(3001, true),
            "do not give up while the body is down"
        );
        assert!(give_up_now(3001, false));
        assert!(!give_up_now(1000, false));
        assert_eq!(ending_press(true, false), "get_up");
        assert_eq!(ending_press(true, true), "clear");
        assert_eq!(ending_press(false, false), "none");
        assert!(block_triggers(true, true));
        assert!(!block_triggers(true, false), "never outside a move");
        assert!(!block_triggers(false, true));
        assert!(
            !game_sees_trigger(true, true),
            "blocked: the game does not see a held trigger"
        );
        assert!(
            game_sees_trigger(false, true),
            "the frame the block lifts, a held trigger passes"
        );
        assert!(!game_sees_trigger(false, false));
        assert!(!button_rising(false, true, Some(10)), "a bounce");
        assert!(button_rising(false, true, None), "the first press");
        assert!(button_rising(false, true, Some(BUTTON_REARM_MS)));
        assert!(
            !button_rising(true, true, Some(1000)),
            "held, not a new press"
        );
    }

    #[test]
    fn a_press_while_the_game_counts_prone_does_not_start_a_lie_down() {
        assert!(!press_starts_a_lie_down(true));
        assert!(press_starts_a_lie_down(false));
    }

    #[test]
    fn the_stand_ask_goes_out_on_the_first_frame() {
        let now = up_plan(0);
        assert!(stand_ask_ready(now, 0, 10));
        assert!(stand_ask_ready(now, 0, -1));
        assert!(stand_ask_ready(now, 0, 0));
    }

    #[test]
    fn the_way_down_is_judged_from_the_count_alone() {
        let smooth = [Sample { ms: 0, stance: 0 }, Sample { ms: 597, stance: 2 }];
        let v = judge(&smooth, None);
        assert_eq!(v.word, "animated");
        assert_eq!(v.prone_ms, Some(597));
        assert!(v.followed);
        assert_eq!(
            judge(&[Sample { ms: 0, stance: 2 }], None).word,
            "snapped",
            "already prone: the 0 ms take"
        );
        assert_eq!(
            judge(
                &[Sample { ms: 0, stance: 0 }, Sample { ms: 30, stance: 2 }],
                None
            )
            .word,
            "snapped"
        );
        assert_eq!(
            judge(
                &[Sample { ms: 0, stance: 1 }, Sample { ms: 70, stance: 2 }],
                None
            )
            .word,
            "animated"
        );
        assert_eq!(
            judge(
                &[
                    Sample { ms: 0, stance: 0 },
                    Sample {
                        ms: 1440,
                        stance: 2
                    }
                ],
                Some(1400)
            )
            .word,
            "snapped"
        );
        assert_eq!(
            judge(
                &[Sample { ms: 0, stance: 0 }, Sample { ms: 500, stance: 2 }],
                Some(1400)
            )
            .word,
            "animated"
        );
        assert_eq!(
            judge(
                &[Sample { ms: 0, stance: 0 }, Sample { ms: 100, stance: 2 }],
                None
            )
            .word,
            "fast"
        );
        assert_eq!(judge(&[Sample { ms: 0, stance: 0 }], None).word, "none");
    }

    #[test]
    fn the_way_up_words_are_stood_forced_and_stuck() {
        assert_eq!(up_verdict(true, false), "stood");
        assert_eq!(up_verdict(true, true), "forced");
        assert_eq!(up_verdict(false, false), "stuck");
        assert_eq!(up_verdict(false, true), "stuck");
    }

    #[test]
    fn a_saved_index_past_the_end_is_left_alone() {
        set_down(0);
        set_up(0);
        set_down(9);
        set_up(9);
        assert_eq!((down_choice(), up_choice()), (0, 0));
        assert_eq!(step_down(false), CROUCH_FIRST);
        assert_eq!(step_down(true), STRAIGHT);
        assert_eq!(step_up(false), UP_COUNT - 1);
        assert_eq!(step_up(true), 0);
        set_down(STRAIGHT);
        set_up(UP_AS_NOW);
    }

    #[test]
    fn movement_state_names_match_this_build() {
        assert_eq!(crate::garage::joaat("motionstate_prone_idle"), PRONE_IDLE);
        assert_eq!(crate::garage::joaat("motionstate_idle"), STAND_IDLE);
        assert_eq!(motion_name(PRONE_IDLE), "prone_idle");
        assert_eq!(motion_name(0x69A3_66D3), "u40");
        assert_eq!(motion_name(1), "unknown");
    }
}
