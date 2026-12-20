// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! Phase 0 — Build `1.0.2.1` RVA & hook registry, static conflict tests,
//! runtime foreign-hook preflight / quarantine, and runner hotkey profiles.
//!
//! Every hook or patch in Vidi Vice registers a `HookEntry` here (single source
//! of truth). Static tests run under `cargo test`; the runtime preflight runs
//! before any `vmhook::patch` / `patch_with` and quarantines only the colliding
//! subsystem instead of double-hooking or crashing.

use crate::bg_log;
use crate::locate::Game;
use crate::log;
use crate::mem::read;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GetModuleFileNameA, GetModuleHandleExA,
};

/// A single registered hook / patch site.
pub(crate) struct HookEntry {
    /// Stable identifier used in logs and the menu status bar.
    pub(crate) id: &'static str,
    /// Build `1.0.2.1` relative virtual address.
    pub(crate) rva: u64,
    /// Length of the patched span `[rva, rva + patch_len)`.
    pub(crate) patch_len: usize,
    /// Expected prologue bytes at `rva` (None when not yet known).
    pub(crate) expect_bytes: Option<&'static [u8]>,
    /// Owning Vidi Vice module.
    pub(crate) owner: &'static str,
    /// Known external mods that hook the same address.
    pub(crate) conflict_with: &'static [&'static str],
}

/// Single source of truth: every hook / patch in Vidi Vice.
pub(crate) const HOOKS: &[HookEntry] = &[
    HookEntry {
        id: "gamethread.call",
        rva: 0x051F_20F0,
        patch_len: 8,
        expect_bytes: None,
        owner: "gamethread.rs",
        conflict_with: &[],
    },
    HookEntry {
        id: "jiggle.body_node_eval",
        rva: 0x0508_9540,
        patch_len: 7,
        expect_bytes: None,
        owner: "jiggle.rs",
        conflict_with: &[],
    },
    HookEntry {
        id: "character_editor.skel_pose",
        rva: 0x04DA_5740,
        patch_len: 6,
        expect_bytes: Some(&[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54]),
        owner: "character_editor.rs",
        conflict_with: &["modmee_core.dll", "Kerosene.asi"],
    },
    HookEntry {
        id: "character_editor.entity_from_id",
        rva: 0x04D9_FA40,
        patch_len: 16,
        expect_bytes: Some(&[
            0x48, 0x83, 0xec, 0x28, 0xe8, 0x17, 0x00, 0x00, 0x00, 0x48, 0x85, 0xc0, 0x74, 0x09,
            0x48, 0x8b,
        ]),
        owner: "character_editor.rs",
        conflict_with: &[],
    },
    HookEntry {
        id: "character_editor.set_float_param",
        rva: 0x04F9_5310,
        patch_len: 16,
        expect_bytes: Some(&[
            0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83,
            0xec, 0x58,
        ]),
        owner: "character_editor.rs",
        conflict_with: &[],
    },
    HookEntry {
        id: "character_editor.skel_update",
        rva: 0x04DA_4DB0,
        patch_len: 16,
        expect_bytes: Some(&[
            0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x8b, 0x81, 0xd4, 0x01, 0x00, 0x00, 0x85, 0xc0,
            0x7e, 0x4a,
        ]),
        owner: "character_editor.rs",
        conflict_with: &[],
    },
    HookEntry {
        id: "character_editor.bone_id_to_idx",
        rva: 0x0007_46E0,
        patch_len: 16,
        expect_bytes: Some(&[
            0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83,
            0xec, 0x38,
        ]),
        owner: "character_editor.rs",
        conflict_with: &[],
    },
    HookEntry {
        id: "vmhook.site",
        rva: 0x0112_9A48,
        patch_len: 8,
        expect_bytes: Some(&[0x48, 0x89, 0xd9, 0xff, 0x50, 0x28, 0x44, 0x89]),
        owner: "vmhook.rs",
        conflict_with: &[],
    },
    HookEntry {
        id: "vmhook.entry",
        rva: 0x0112_7FB0,
        patch_len: 8,
        expect_bytes: Some(&[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54]),
        owner: "vmhook.rs",
        conflict_with: &[],
    },
    HookEntry {
        id: "phase1.copy_job",
        rva: 0x048A_DB00,
        patch_len: 6,
        expect_bytes: None,
        owner: "phase1 (planned)",
        conflict_with: &["Kerosene.asi"],
    },
    HookEntry {
        id: "phase1.pose_job",
        rva: 0x048A_B3F0,
        patch_len: 6,
        expect_bytes: None,
        owner: "phase1 (planned)",
        conflict_with: &["Kerosene.asi"],
    },
    HookEntry {
        id: "prone_probe.set_stance",
        rva: 0x00A0_0F00,
        patch_len: 8,
        expect_bytes: None,
        owner: "prone_probe.rs",
        conflict_with: &["prone-firing.asi"],
    },
    HookEntry {
        id: "prone.item_check",
        rva: 0x0077_D0E0,
        patch_len: 8,
        expect_bytes: None,
        owner: "prone.rs",
        conflict_with: &["prone-firing.asi"],
    },
    HookEntry {
        id: "prone.use_check",
        rva: 0x00C7_B0E0,
        patch_len: 8,
        expect_bytes: None,
        owner: "prone.rs",
        conflict_with: &["prone-firing.asi"],
    },
];

/// Subsystems quarantined at runtime because a foreign hook owns their RVA.
static QUARANTINED: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// Whether a subsystem was quarantined at runtime.
pub(crate) fn is_quarantined(subsystem: &'static str) -> bool {
    QUARANTINED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .contains(&subsystem)
}

/// Quarantine a subsystem (disable just that feature) and log a `QUARANTINE`
/// record so the cause is visible in `vidi-vice.log`.
pub(crate) fn quarantine(subsystem: &'static str, reason: String) {
    let mut q = QUARANTINED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if !q.contains(&subsystem) {
        q.push(subsystem);
    }
    drop(q);
    let _ = bg_log::try_push(
        bg_log::Level::Quarantine,
        "conflict_guard",
        format!("quarantined subsystem `{subsystem}`: {reason}"),
    );
    log!("conflict_guard: quarantined `{subsystem}`: {reason}");
}

/// Runner layer hotkey profiles and reserved runner keys.
#[derive(Clone, Copy)]
pub(crate) struct RunnerProfile {
    pub(crate) name: &'static str,
    /// Vidi Vice defaults: (menu, act, clean, ghost) virtual-key codes.
    pub(crate) defaults: (u16, u16, u16, u16),
    /// Keys reserved by the host runner layer (Vidi Vice must not use them).
    pub(crate) reserved: &'static [u16],
}

pub(crate) const RUNNER_PROFILES: &[RunnerProfile] = &[
    RunnerProfile {
        name: "VIctory / foxhound / Ocean Drive",
        defaults: (0x77, 0x75, 0x76, 0x24), // F8 / F6 / F7 / Home
        reserved: &[],
    },
    RunnerProfile {
        name: "darner",
        defaults: (0x77, 0x75, 0x76, 0x24), // F8 / F6 / F7 / Home
        reserved: &[],
    },
    RunnerProfile {
        name: "larp / MiniXS / bandaid",
        defaults: (0x73, 0x75, 0x72, 0x70), // F4 / F6 / F3 / F1
        reserved: &[0x74, 0x77],            // F5 (on-foot), F8 (cam auto-center)
    },
    RunnerProfile {
        name: "Vodka",
        defaults: (0x73, 0x7a, 0x72, 0x70), // F4 / F11 / F3 / F1 (F6..F10 reserved by Vodka)
        reserved: &[0x74, 0x75, 0x76, 0x77, 0x78, 0x79], // F5..F10
    },
    RunnerProfile {
        name: "Nerr",
        defaults: (0x78, 0x75, 0x76, 0x24), // F9 / F6 / F7 / Home
        reserved: &[],
    },
];

/// Detect the host runner executable name (e.g. `vodka.exe`, `larp.exe`).
pub(crate) fn runner_exe_name() -> Option<String> {
    let mut buf = [0u8; 260];
    let n = unsafe { GetModuleFileNameA(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32) };
    if n == 0 {
        return None;
    }
    let bytes = &buf[..n as usize];
    let name = std::str::from_utf8(bytes).ok()?.rsplit('\\').next()?;
    Some(name.to_ascii_lowercase())
}

/// Pick the runner profile matching the detected executable.
pub(crate) fn runner_profile() -> &'static RunnerProfile {
    let exe = runner_exe_name();
    for p in RUNNER_PROFILES {
        if let Some(name) = &exe {
            if name.contains(p.name.split(' ').next().unwrap_or("")) {
                return p;
            }
        }
    }
    &RUNNER_PROFILES[0]
}

/// Runtime preflight: read the bytes at the absolute address `addr` and
/// compare against `expect`. If they differ and look like a foreign hook
/// (`0xE9`, `0xEB`, or `0xFF 0x25`), follow the jump target and identify the
/// foreign DLL via `GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS)`.
/// Returns `Ok(true)` when the site is safe to hook, `Ok(false)` when a foreign
/// hook is present (caller should quarantine), or `Err` on read failure.
pub(crate) fn check_prologue(addr: u64, expected: &[u8]) -> Result<bool, String> {
    let Some(actual) = read_bytes(addr, expected.len()) else {
        return Err(format!("cannot read bytes at {addr:#x}"));
    };
    if actual == expected {
        return Ok(true);
    }
    // Bytes differ: is this a foreign hook?
    let first = actual.first().copied().unwrap_or(0);
    let is_jmp = first == 0xE9 || first == 0xEB || actual.starts_with(&[0xFF, 0x25]);
    if !is_jmp {
        return Ok(false); // modified but not a hook; treat as unsafe
    }
    let target = follow_jump(addr, &actual);
    let foreign = target.and_then(|t| module_containing(t));
    let module = foreign
        .map(|m| m.clone())
        .unwrap_or_else(|| "<unknown module>".to_string());
    let _ = bg_log::try_push(
        bg_log::Level::Conflict,
        "conflict_guard",
        format!(
            "foreign hook at {addr:#x}: expected {:?}, got {:?}; foreign module={module}",
            expected, actual
        ),
    );
    log!(
        "conflict_guard: CONFLICT at {addr:#x} expected={:?} actual={:?} module={module}",
        expected,
        actual
    );
    Ok(false)
}

/// Read `len` bytes at `addr` (read-only, never writes).
fn read_bytes(addr: u64, len: usize) -> Option<Vec<u8>> {
    crate::mem::read_bytes(addr, len)
}

/// Follow a near/short/indirect jump to its target address.
fn follow_jump(from: u64, bytes: &[u8]) -> Option<u64> {
    let first = bytes.first().copied()?;
    match first {
        0xE9 => {
            // near jmp: rel32 at offset 1
            if bytes.len() < 5 {
                return None;
            }
            let rel = i32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
            Some(from.wrapping_add(5).wrapping_add(rel as u64))
        }
        0xEB => {
            // short jmp: rel8 at offset 1
            if bytes.len() < 2 {
                return None;
            }
            let rel = bytes[1] as i8 as i64;
            Some(from.wrapping_add(2).wrapping_add(rel as u64))
        }
        0xFF if bytes.starts_with(&[0xFF, 0x25]) => {
            // indirect jmp: [rip + rel32]
            if bytes.len() < 6 {
                return None;
            }
            let rel = i32::from_le_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]);
            let rip = from.wrapping_add(6);
            let addr = rip.wrapping_add(rel as u64);
            read::<u64>(addr)
        }
        _ => None,
    }
}

/// Identify the module (DLL/exe) whose image contains `address`, using
/// `GetModuleHandleExA` with the from-address flag.
fn module_containing(address: u64) -> Option<String> {
    let mut hmod: HMODULE = std::ptr::null_mut();
    let ok = unsafe {
        GetModuleHandleExA(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
            address as *const _,
            &mut hmod,
        )
    };
    if ok == 0 || hmod.is_null() {
        return None;
    }
    let mut buf = [0u8; 260];
    let n = unsafe { GetModuleFileNameA(hmod, buf.as_mut_ptr(), buf.len() as u32) };
    if n == 0 {
        return None;
    }
    let bytes = &buf[..n as usize];
    std::str::from_utf8(bytes)
        .ok()
        .map(|s| s.rsplit('\\').next().unwrap_or(s).to_string())
}

/// Run the runtime preflight against every registered hook entry.
/// `game.base` is added to each RVA to get the absolute address in the process.
pub(crate) fn preflight_all(game: &Game) -> Vec<(&'static str, bool)> {
    let base = game.base;
    let mut results = Vec::with_capacity(HOOKS.len());
    for entry in HOOKS {
        let addr = base.wrapping_add(entry.rva);
        let Some(expected) = entry.expect_bytes else {
            results.push((entry.id, true));
            continue;
        };
        match check_prologue(addr, expected) {
            Ok(safe) => {
                if !safe {
                    quarantine(
                        entry.owner,
                        format!("foreign hook at {addr:#x} ({})", entry.id),
                    );
                }
                results.push((entry.id, safe));
            }
            Err(e) => {
                log!("conflict_guard: preflight error for {}: {e}", entry.id);
                results.push((entry.id, false));
            }
        }
    }
    results
}

/// Fault tracker: 3 faults in a 30 s sliding window auto-quarantines the
/// subsystem (4-Layer Bug-Check, Layer 4).
struct FaultWindow {
    faults: Vec<std::time::Instant>,
}

static FAULT_TRACKER: Mutex<Vec<(&'static str, FaultWindow)>> = Mutex::new(Vec::new());

const FAULT_WINDOW_SEC: u64 = 30;
const FAULT_LIMIT: usize = 3;

/// Record a fault for `subsystem`. Returns `true` if the subsystem should now
/// be quarantined (3 faults within `FAULT_WINDOW_SEC` seconds).
pub(crate) fn record_fault(subsystem: &'static str) -> bool {
    let should_quarantine = {
        let mut tracker = FAULT_TRACKER
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = std::time::Instant::now();
        // Drop entries older than the window.
        tracker.retain(|entry| {
            let (_, w) = entry;
            w.faults
                .iter()
                .any(|t| now.duration_since(*t).as_secs() <= FAULT_WINDOW_SEC)
        });
        let pos = tracker
            .iter()
            .position(|(s, _)| *s == subsystem)
            .unwrap_or_else(|| {
                tracker.push((subsystem, FaultWindow { faults: Vec::new() }));
                tracker.len() - 1
            });
        let window = &mut tracker[pos].1;
        window.faults.push(now);
        window.faults.len() >= FAULT_LIMIT
    };
    if should_quarantine {
        quarantine(
            subsystem,
            format!("{FAULT_LIMIT} faults in {FAULT_WINDOW_SEC}s; subsystem disabled"),
        );
    }
    should_quarantine
}

static CIRCUIT_ENABLED: AtomicBool = AtomicBool::new(true);

pub(crate) fn circuit_breaker_enabled() -> bool {
    CIRCUIT_ENABLED.load(Ordering::Relaxed)
}

pub(crate) fn set_circuit_breaker(enabled: bool) {
    CIRCUIT_ENABLED.store(enabled, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rva_patch_ranges_do_not_overlap() {
        let mut spans: Vec<(u64, u64, &'static str)> = HOOKS
            .iter()
            .map(|e| (e.rva, e.rva.wrapping_add(e.patch_len as u64), e.id))
            .collect();
        spans.sort_by_key(|(start, _, _)| *start);
        for w in spans.windows(2) {
            let (_, prev_end, prev_id) = w[0];
            let (next_start, _, next_id) = w[1];
            assert!(
                next_start >= prev_end,
                "RVA overlap: {} [{:#x},{:#x}) overlaps {} [{:#x},{:#x})",
                prev_id,
                w[0].0,
                prev_end,
                next_id,
                next_start,
                next_start.wrapping_add(1)
            );
        }
    }

    #[test]
    fn menu_action_and_section_ids_unique() {
        use crate::menu::{SECTIONS, SUB};
        let mut seen = std::collections::HashSet::<usize>::new();
        for (_, _, rows) in SECTIONS.iter() {
            for &i in rows.iter() {
                if i >= SUB {
                    // Section references (SUB + k) are section ids, not action ids.
                    continue;
                }
                assert!(seen.insert(i), "duplicate action id {i} in menu sections");
            }
        }
    }

    #[test]
    fn hotkeys_distinct_per_runner_profile() {
        for profile in RUNNER_PROFILES.iter() {
            let (menu, act, clean, ghost) = profile.defaults;
            let keys = [menu, act, clean, ghost];
            // All four defaults must be distinct within the profile.
            for i in 0..keys.len() {
                for j in (i + 1)..keys.len() {
                    assert_ne!(
                        keys[i], keys[j],
                        "profile {}: default hotkeys collide (0x{:02x} == 0x{:02x})",
                        profile.name, keys[i], keys[j]
                    );
                }
            }
            // None may collide with the runner's reserved keys.
            for &k in &keys {
                for &r in profile.reserved {
                    assert_ne!(
                        k, r,
                        "profile {}: default hotkey 0x{:02x} collides with reserved runner key 0x{:02x}",
                        profile.name, k, r
                    );
                }
            }
        }
    }

    #[test]
    fn adult_bounds_and_forbidden_ids_invariant() {
        use crate::character_editor::{FORBIDDEN_IDS, FS_EYE_MAX, FS_HEAD_MAX, SIZE_MIN};
        assert_eq!(SIZE_MIN, 0.942);
        assert_eq!(FS_HEAD_MAX, 0.10);
        assert_eq!(FS_EYE_MAX, 0.12);
        // Forbidden IDs must not appear among the body slider control IDs
        // (more_id / less_id of each BodySlider).
        let slider_ids: Vec<u32> = crate::character_editor::BODY_SLIDERS
            .iter()
            .flat_map(|s| std::iter::once(s.more_id).chain(s.less_id))
            .collect();
        for &f in FORBIDDEN_IDS.iter() {
            assert!(
                !slider_ids.contains(&f),
                "forbidden control id {f:08x} is exposed in body sliders"
            );
        }
    }

    #[test]
    fn rule2_and_rule3_repository_gate() {
        // Rule 3: no game-title strings in source or translation files.
        let forbidden_titles = ["gta", "grand theft auto", "gta6", "gta vi"];
        let mut files: Vec<std::path::PathBuf> = Vec::new();
        let root = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        let root_path = std::path::Path::new(&root);
        collect_text_files(root_path.join("core"), &mut files);
        collect_text_files(root_path.join("translations"), &mut files);
        collect_text_files(root_path.join("docs"), &mut files);
        for f in &files {
            let Ok(text) = std::fs::read_to_string(f) else {
                continue;
            };
            let lower = text.to_ascii_lowercase();
            for title in &forbidden_titles {
                assert!(
                    !lower.contains(title),
                    "Rule 3 violation: game title `{title}` found in {}",
                    f.display()
                );
            }
        }
        // Rule 2: no static game dump tables committed in the repo.
        let dump_names = [
            "vehicles.txt",
            "peds.txt",
            "wardrobe_catalog.inc",
            "zrox_tables.hpp",
        ];
        for f in &files {
            let name = f.file_name().and_then(|n| n.to_str()).unwrap_or("");
            for dump in &dump_names {
                assert_ne!(
                    name,
                    *dump,
                    "Rule 2 violation: static game dump `{dump}` committed at {}",
                    f.display()
                );
            }
        }
    }
}

fn collect_text_files(dir: std::path::PathBuf, out: &mut Vec<std::path::PathBuf>) {
    let Ok(read_dir) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_text_files(path, out);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if matches!(ext, "rs" | "toml" | "md") {
                out.push(path);
            }
        }
    }
}
