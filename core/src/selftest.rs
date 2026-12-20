// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! Phase 0 — Opt-in in-game self-test runner (`selftest.run`).
//!
//! When the file `selftest.run` exists beside `vidi-vice.log`, the core runs a
//! read-only diagnostic ~8 s after a steady player ped is found:
//!   * verifies the PE build is `1.0.2.1`,
//!   * runs read-only prologue checks on every registered conflict-guard RVA,
//!   * verifies player ped, MetaPed store and skeleton getter readability,
//!   * logs `SELFTEST: PASS/FAIL/CONFLICT` per subsystem,
//!   * deletes `selftest.run` when done.
//!
//! Nothing is patched or written to game memory. All reads are read-only.

use crate::bg_log;
use crate::conflict_guard::preflight_all;
use crate::game::{player_ped, world_position};
use crate::locate::find_game;
use crate::log;
use crate::mem::read;

const STEADY_TICKS: u32 = 8;
const STEADY_INTERVAL_MS: u64 = 1000;

/// Run the self-test if `selftest.run` exists beside the main log.
///
/// Returns `true` when a self-test was performed (and `selftest.run` removed),
/// `false` when there is nothing to do.
pub(crate) fn run_if_requested() -> bool {
    let Some(selftest_path) = crate::log::beside("selftest.run") else {
        return false;
    };
    if !selftest_path.exists() {
        return false;
    }
    let _log_path = crate::log::beside("vidi-vice.log");
    let _ = std::fs::remove_file(&selftest_path);

    let Some(game) = find_game() else {
        let _ = bg_log::try_push(
            crate::bg_log::Level::SelfTest,
            "selftest",
            "SELFTEST: FAIL — could not locate the game process (build 1.0.2.1)".to_string(),
        );
        log!("selftest: FAIL — could not locate the game process");
        return true;
    };

    let build_name = game.build.name;
    let build_ok = build_name == "1.0.2.1";
    let _ = bg_log::try_push(
        crate::bg_log::Level::SelfTest,
        "selftest",
        format!(
            "SELFTEST: build {build_name} (expect 1.0.2.1): {}",
            if build_ok { "PASS" } else { "FAIL" }
        ),
    );

    // Wait for a steady player ped.
    let mut steady = 0u32;
    let mut ped_ok = false;
    while steady < STEADY_TICKS {
        let pos = player_ped(&game)
            .ok()
            .and_then(|p| world_position(p))
            .is_some_and(|p| p[0] != 0.0);
        if pos {
            steady += 1;
            ped_ok = true;
        } else {
            steady = 0;
            ped_ok = false;
        }
        if steady < STEADY_TICKS {
            std::thread::sleep(std::time::Duration::from_millis(STEADY_INTERVAL_MS));
        }
    }
    let _ = bg_log::try_push(
        crate::bg_log::Level::SelfTest,
        "selftest",
        format!(
            "SELFTEST: player ped steady: {}",
            if ped_ok { "PASS" } else { "FAIL" }
        ),
    );

    // Read-only prologue checks on every registered RVA.
    let mut rva_pass = 0usize;
    let mut rva_fail = 0usize;
    for (id, safe) in preflight_all(&game) {
        if safe {
            rva_pass += 1;
            let _ = bg_log::try_push(
                crate::bg_log::Level::SelfTest,
                "selftest",
                format!("SELFTEST: RVA {id}: PASS (prologue matches)"),
            );
        } else {
            rva_fail += 1;
            let _ = bg_log::try_push(
                crate::bg_log::Level::SelfTest,
                "selftest",
                format!("SELFTEST: RVA {id}: CONFLICT (foreign hook or mismatched prologue)"),
            );
        }
    }

    // MetaPed store / skeleton getter readability (character editor deps).
    let metaped_ok = character_editor_self_test_reads(&game);
    let _ = bg_log::try_push(
        crate::bg_log::Level::SelfTest,
        "selftest",
        format!(
            "SELFTEST: MetaPed store reads: {}",
            if metaped_ok { "PASS" } else { "FAIL" }
        ),
    );

    let overall = build_ok && ped_ok && rva_fail == 0 && metaped_ok;
    let _ = bg_log::try_push(
        crate::bg_log::Level::SelfTest,
        "selftest",
        format!(
            "SELFTEST: overall {} (rvas {rva_pass} pass / {rva_fail} conflict; build {build_ok}; ped {ped_ok}; metaped {metaped_ok})",
            if overall { "PASS" } else { "FAIL" }
        ),
    );
    log!(
        "selftest: overall {}",
        if overall { "PASS" } else { "FAIL" }
    );
    overall
}

/// Read-only checks that the MetaPed-related addresses the character editor
/// depends on are reachable. Returns `true` when all reads succeed.
fn character_editor_self_test_reads(game: &crate::locate::Game) -> bool {
    // RVA_ENTITY_FROM_ID, RVA_SET_FLOAT_PARAM, RVA_SKEL_UPDATE, RVA_SKEL_POSE,
    // RVA_BONE_ID_TO_IDX are registered in conflict_guard; here we just verify
    // the prologue bytes are readable (not necessarily matching) so the
    // subsystems can at least probe safely at runtime.
    let rvas = [
        0x04D9_FA40u64,
        0x04F9_5310,
        0x04DA_4DB0,
        0x04DA_5740,
        0x0007_46E0,
    ];
    let base = game.base;
    let mut ok = true;
    for &rva in &rvas {
        let addr = base.wrapping_add(rva);
        if read::<u64>(addr).is_none() {
            ok = false;
            let _ = bg_log::try_push(
                crate::bg_log::Level::SelfTest,
                "selftest",
                format!("SELFTEST: RVA {rva:#x}: unreadable prologue"),
            );
        }
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steady_ticks_and_interval_are_nonzero() {
        assert!(STEADY_TICKS > 0);
        assert!(STEADY_INTERVAL_MS > 0);
    }

    #[test]
    fn run_if_requested_returns_false_without_selftest_file() {
        // `log::beside` returns None unless `log::init` was called, so there is
        // no file to detect and the function returns false without panicking.
        assert!(!run_if_requested());
    }
}
