# Vidi Vice — Master Integration Blueprint (WorldSmith + Chiev VI + Kerosene)

This document defines the exact architecture, safety invariants, background logging system, conflict testing & runtime conflict guard, 4-layer bug-check protocol, and ordered 7-phase roadmap to evolve **Vidi Vice** into a complete, conflict-free integrated mod menu for build `1.0.2.1`.

> [!IMPORTANT]
> **Hard Repository Rules (`AGENTS.md`):**
> - **Rule 1:** Every new `tr("...")` string must be translated into all files in `translations/` in the same change (`every_language_has_every_string` must pass).
> - **Rule 2:** Never commit static game dumps (`vehicles.txt`, `peds.txt`, `wardrobe_catalog.inc`, `zrox_tables.hpp`). All item/ped/vehicle/paint catalogs must be enumerated from live memory at runtime.
> - **Rule 3:** Never write the game's title anywhere in code, comments, docs, SVGs, commit messages, or logs. Always say `"the game"`.
> - **Rule 5:** Preserve `GPL-3.0-or-later` and section 7(b) attributions (`worldsmith by worldsmithh`, `Cavs`, `Zyder`, `Chiev VI`, `Modmee Character Editor`, `KLVS and Z-ROX`, `SixNG / OpenVI`, plus MIT notices for `Kerosene`, `ViceHook`, `VISE`, `openrage`).

---

## 1. Unified Module Architecture & Thread-Ownership Rules

### 1.1 Module Map (`core/src/`)

| Module | Status | Responsibility |
| --- | --- | --- |
| `bg_log.rs` | **Phase 0 (New)** | Lock-free async producer + background writer thread, rotation, privacy redaction |
| `conflict_guard.rs` | **Phase 0 (New)** | Build `1.0.2.1` RVA registry, foreign-hook detection, runner hotkey matrix, fault circuit breaker |
| `selftest.rs` | **Phase 0 (New)** | Opt-in `selftest.run` in-game diagnostic runner (read-only prologue/entity checks) |
| `character_editor.rs` | **Done (v1) / Phase 1 (v2)** | MetaPed DOFs, 4-matrix height, 30-bone face sculpt + Phase 1 *Stand Straight* & *Clothes Fit* |
| `prone.rs`, `prone_lab.rs`, `prone_probe.rs` | **Done (Exclusive)** | Stance hooks, crawl, fire while prone, VISE `prone-firing.asi` conflict detection |
| `menu.rs`, `padmenu.rs`, `dualsense.rs` | **Done / Phase 2** | GDI overlay + Phase 2 WASD pass-through, `WDA_EXCLUDEFROMCAPTURE`, clean mode |
| `visuals_capture.rs` | **Phase 2 (New)** | Ghost Observer (1-click), Hide From Capture, 2D radar, crosshair, info panel |
| `world_extras.rs` | **Phase 3 (New)** | Reveal Map, 6 stars + Wanted lock, Cash/Bank lock, No Key Needed, Infinite Fuel |
| `teleport_landmarks.rs` | **Phase 3 (New)** | Undo Last Teleport, safe ground/water landing, named bookmarks, CC BY 4.0 landmarks |
| `veh_mods.rs`, `garage.rs`, `car.rs` | **Done (Autopilot v2) / Phase 4** | Garage, Solo/Ghost/Partner aggressive autopilot & police evasion (`car.rs`) + Phase 4 live RGB paint, nitrous, smart tracker re-check, stunts, `mph` |
| `weapons_loadout.rs` | **Phase 4 (New)** | Carry-class loadout builder (no drops), teleport/delete/force guns, one-hit kills |
| `npc_inspector.rs`, `people.rs` | **Done / Phase 4** | Bodyguards/saved people + Phase 4 3D marker, Saved NPCs, squad tactics, gang war/waves |
| `wardrobe_runtime.rs`, `animations.rs`, `animals.rs` | **Phase 5 (New)** | Runtime-enumerated wardrobe/tattoos (Rule 2), character looks, 1,424 scenarios, animal flight |
| `themes.rs`, `addons_api.rs`, `workshop.rs` | **Phase 6 (New)** | Validated theme engine/editor; versioned in-process native addon ABI with resource/fault limits (not a sandbox); HUD widgets, addon hotkeys/events/input/services; opt-in signed package client only with a trusted service; `pt-BR`/`es`/`fr` menu translations. Detailed Kerosene 0.13.5 requirements: `docs/KEROSENE_0135_ECOSYSTEM_CROSSWALK.md`. |

### 1.2 Strict Thread-Ownership Rules

Every bug from cross-thread memory corruption is prevented by enforcing one owner per operation:

1. **Worker Thread (`lib.rs::run`, 50 ms tick):** Menu navigation, search, timers, settings persistence debounce, `selftest.rs` orchestration. **Never** writes directly to ped matrices, MetaPed stores, or entity fields.
2. **Game Thread (`gamethread::call` via `0x051F_20F0`):** All ped/entity matrix writes (`frame_set`), MetaPed `SetFloatParam`, skeleton `bone_idx` binding, and `vmhook` install/unhook transitions.
3. **Script Thread (`scriptthread::call`):** All native invocations (vehicles, peds, wanted, fuel, immobilizers, map reveal, blips, teleports).
4. **Pose / Render Threads (`pose_detour`, `jiggle::detour`, `prone_probe`):** **Zero blocking locks, zero heap allocations, zero disk I/O.** Must use `try_lock()` or atomics only, and report diagnostics via `bg_log::try_push(...)`.
5. **Background Log Thread (`bg_log`):** Sole owner of log file handles, rotation, and disk flushes.

---

## 2. Background Logging System (`core/src/bg_log.rs`)

### 2.1 Architecture

```mermaid
flowchart LR
    H["Hooks &amp; Hot Paths (pose / jiggle / prone)"] -->|try_send non-blocking| Q["Bounded Channel (1024 slots)"]
    G["Game &amp; Script Threads"] -->|try_send non-blocking| Q
    W["Worker &amp; SelfTest Threads"] -->|try_send non-blocking| Q
    Q -->|batch every 250ms or urgent flush| L["Background Log Thread"]
    L -->|redact paths &amp; rotate at 2 MiB| F["vidi-vice.log / vidi-vice.prev.log"]
    L -->|urgent crash records| C["vidi-vice-crash.log / vidi-vice-crash.prev.log"]
```

### 2.2 Design Specification

- **Non-blocking Producer (`bg_log!(level, subsystem, ...)`):**
  - Uses `std::sync::mpsc::sync_channel::<LogEvent>(1024)` with `try_send`.
  - If the channel is full (e.g., a hook storms 10,000 events/s), the event is **dropped immediately** (never stalls the game thread) and an `AtomicU64` `DROPPED_COUNT` is incremented and emitted on the next flush.
- **Urgency & Batching:**
  - `Level::Info`, `Level::Warn`, `Level::SelfTest`: buffered and flushed every `250 ms`.
  - `Level::Error`, `Level::Crash`, `Level::Conflict`, `Level::Quarantine`: triggers immediate flush; `Crash` records are written to both the main log and the crash log.
  - `Level::Trace`: compiled/emitted only when `worldsmith.dev` exists beside the DLL.
- **Format & Privacy Redaction:**
  - Line format: `[+001234ms] [LEVEL] [subsystem] message`
  - Redacts Windows user profile paths (`%USERPROFILE%` -> `<USER>`) before writing to disk.
- **Rotation & Clean Shutdown:**
  - Rotates `vidi-vice.log` -> `vidi-vice.prev.log` and `vidi-vice-crash.log` -> `vidi-vice-crash.prev.log` once each exceeds `2 MiB`.
  - `bg_log::shutdown()` runs at the end of `ws_stop()`: stops accepting new events, drains for up to `500 ms`, flushes, and joins the writer thread.
  - Crash logs cover Rust panics caught by mod boundaries; native access violations and GPU device removal remain in the host/runtime logs. No process-global exception filter is installed.

---

## 3. Conflict Test & Runtime Conflict Guard (`core/src/conflict_guard.rs`)

### 3.1 Build `1.0.2.1` RVA & Hook Registry (Single Source of Truth)

Every hook or patch in Vidi Vice MUST register a static `HookEntry { id, rva, patch_len, expect_bytes, owner }` in `conflict_guard.rs`:

| RVA (`1.0.2.1`) | Patch Len | Owner in Vidi Vice | Known External Conflict |
| --- | --- | --- | --- |
| `0x051F_20F0` | 8 | `gamethread.rs` | None known |
| `0x0508_9540` | 7 | `jiggle.rs` (`body_node_eval`) | None known |
| `0x04DA_5740` | 6 | `character_editor.rs` (`S_SKEL_POSE`) | **Modmee** (`modmee.asi`) & **Kerosene** (`bodyshape.cpp`) |
| `0x048A_DB00` | 6 | *Phase 1* (`copy_job`, Stand Straight) | **Kerosene** (`bodyshape.cpp`) |
| `0x048A_B3F0` | 6 | *Phase 1* (`pose_job`, Stand Straight) | **Kerosene** (`bodyshape.cpp`) |
| `0x00A0_0F00` | 8 | `prone_probe.rs` (`SET_STANCE`) | **VISE `prone-firing.asi`** |
| `0x0077_D0E0` | 8 | `prone.rs` (`ITEM_CHECK`) | **VISE `prone-firing.asi`** |
| `0x00C7_B0E0` | 8 | `prone.rs` (`USE_CHECK`) | **VISE `prone-firing.asi`** |
| `0x0112_9A48` | 8 | `vmhook.rs` (`SITE`) | Shared hook table |
| `0x0112_7FB0` | 8 | `vmhook.rs` (`ENTRY`) | Shared hook table |

### 3.2 Runner Layer Hotkey Conflict Matrix

Kerosene's issue tracker (#39, #43, #49) proved that `larp` binds `F5` (force on-foot) and `F8` (camera auto-center), breaking driving after menu use. Vidi Vice will detect the host runner executable (`GetModuleFileNameW`) at startup and select conflict-free defaults unless overridden in `settings.txt`:

| Runner Layer | Reserved Runner Keys | Safe Vidi Vice Default Profile (`Menu / Act / Clean / Ghost`) |
| --- | --- | --- |
| **VIctory / foxhound / Ocean Drive** | Standard | `F8 / F6 / F7 / Home` |
| **darner** (`DARNER_MODS=1`) | Standard | `F8 / F6 / F7 / Home` |
| **larp / MiniXS / bandaid** | `F5` (on-foot), `F8` (cam auto-center) | `F4 / F6 / F3 / F1` |
| **Vodka** | `F5`–`F10` | `F4 / F6 / F3 / F1` |
| **Nerr** | Custom trainer keys | `F9 / F6 / F7 / Home` |

### 3.3 Static Conflict Tests (`cargo test`)

Add these automated compile-time / unit tests in `core/src/conflict_guard.rs` and `core/src/menu.rs`:

1. `rva_patch_ranges_do_not_overlap`: sorts all registered `HookEntry` spans `[rva, rva + patch_len)` and fails CI if any two internal hooks overlap.
2. `menu_action_and_section_ids_unique`: verifies every `Action(id)` and `SUB + k` in `SECTIONS` is globally unique (no colliding action IDs).
3. `hotkeys_distinct_per_runner_profile`: verifies that for every runner profile (`VIctory`, `larp`, `Vodka`, `darner`, `Nerr`), none of Vidi Vice's default hotkeys collide with each other or with the runner's reserved keys.
4. `adult_bounds_and_forbidden_ids_invariant`: verifies `SIZE_MIN == 0.942`, `FS_HEAD_MAX == 0.10`, `FS_EYE_MAX == 0.12`, and `FORBIDDEN_IDS` exclusion.
5. `rule2_and_rule3_repository_gate`: scans source and translation files to ensure zero forbidden game-title strings and zero static game dump tables.

### 3.4 Runtime Conflict Preflight & Quarantine

Before patching any RVA in `vmhook::patch` / `patch_with`:
1. Read the target bytes and compare against `expect_bytes`.
2. If bytes do **not** match AND start with `0xE9` (near `jmp`), `0xEB`, or `0xFF 0x25` (indirect `jmp`), follow the jump target and call `GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS)` to identify the foreign DLL (e.g., `Kerosene.asi`, `modmee_core.dll`, `prone-firing.asi`).
3. Log `CONFLICT` with the RVA, expected vs. actual bytes, and foreign module name.
4. **Quarantine only that subsystem** (e.g., disable face sculpt or prone) instead of double-hooking or crashing, and display a one-line warning in the menu status bar.

---

## 4. 4-Layer Bug-Check & Verification Protocol

| Layer | Trigger | What It Checks | Pass Criterion |
| --- | --- | --- | --- |
| **Layer 1: Mandatory Local/CI Gate** | Every PR & commit | `cargo test --release --locked`, `--features skills`, `--features experiments`, `cargo build --release --locked`, `every_language_has_every_string`, SVG XML, Rule 3 scan | 0 failures, 0 warnings, 0 missing translations |
| **Layer 2: Offline Deterministic Harness** | `cargo test` | Pure-Rust state machines (`EditorState`, `BgLog` channel saturation/drop counter, `ConflictGuard` overlap/foreign-jmp detection, `ProneLab` state transitions, corrupted `.txt` recovery) | 100% deterministic pass without game exe |
| **Layer 3: Opt-In In-Game Self-Test (`selftest.run`)** | In-game (`~8s` after steady player) when `selftest.run` exists | Verifies PE build `1.0.2.1`, runs read-only prologue checks on **all** registered RVAs, verifies player ped, MetaPed store, and skeleton getter readability, logs `SELFTEST: PASS/FAIL/CONFLICT` per subsystem, deletes `selftest.run` | Zero `FAIL` lines in `vidi-vice.log` |
| **Layer 4: Runtime Fault Circuit Breaker** | Continuous (`crate::guard`) | Tracks per-subsystem panics/faults in a 30 s sliding window; **3 faults in 30 s** auto-disables only that subsystem and logs `QUARANTINE` | Game stays alive; faulty feature isolated |

---

## 5. Ordered 7-Phase Implementation Roadmap

### Phase 0 — Foundation: Background Log, Conflict Guard, Circuit Breaker & Self-Test
- **Scope:** Implement `bg_log.rs`, `conflict_guard.rs`, extend `crate::guard` with 3-in-30s circuit breaker, add `selftest.rs` (`selftest.run`).
- **Acceptance (Given / When / Then):**
  - *Given* two overlapping RVA entries or duplicate `Action` IDs, *When* `cargo test --release --locked` runs, *Then* `conflict_guard` tests fail immediately with the exact collision.
  - *Given* 2,000 log events pushed from a tight loop while the writer sleeps, *When* `try_push` runs, *Then* the producer never blocks and `DROPPED_COUNT` accurately reports dropped messages on flush.

### Phase 1 — Character Editor v2 (Full Kerosene / Modmee Parity)
- **Scope:** Port *Stand Straight When Taller* (`0x048ADB00`, `0x048AB3F0`, `0x048AB43B`), *Clothes Fit + Arm Length* (`gm_*` bone offsets), animated-DOF echo skip, and `tr(...)` localization of action status toasts.
- **Acceptance:**
  - *Given* `Body size > 1.0` with Stand Straight enabled, *When* `pose_detour` runs on a standing ped, *Then* leg straighten/root lift applies cleanly without affecting seated/car/swimming poses.
  - *Given* `Kerosene.asi` or `modmee_core.dll` already hooked `0x04DA_5740`, *When* `conflict_guard` checks the prologue, *Then* face sculpt/fit quarantines cleanly with a `CONFLICT` log naming the foreign module.

### Phase 2 — UX, Input Pass-Through & Capture Safety
- **Scope:** WASD open-menu pass-through (block only menu nav keys), runner-aware hotkey profiles (`larp`/`Vodka`/`darner`/`MiniXS`), *Hide From Capture* (`WDA_EXCLUDEFROMCAPTURE`), *Clean Recording Mode*, *Ghost Observer (1-click)*, plus **Palmline** Rust UX modules (`Q/E` & `LB/RB` tabs, `favs.rs` Favorites, `profiles.rs` Profiles, `presets.rs` one-key Drive/Chaos/Calm, `perf.rs` live FPS/RAM footer).
- **Acceptance:**
  - *Given* the menu is open on `larp`, *When* the user presses `W`/`A`/`S`/`D`, *Then* keystrokes pass through to the game while `Up`/`Down`/`Left`/`Right` control the menu.
  - *Given* *Hide From Capture* is toggled on, *When* `SetWindowDisplayAffinity` is called on the overlay HWND, *Then* the GDI overlay is excluded from screen capture while remaining visible on monitor.

### Phase 3 — World, Police & Teleport Parity
- **Scope:** *Reveal Map* (FOW), *6 Stars + Lock Wanted*, *Clear police attention* (even at 0 stars, from `larp-trainer`), *Lock Cash / Bank* + *Maintain minimum balance* (wallet/bank/stash), *Stealth* (ignore while visible), *Hunger & Fatigue* (0–100) + *Live gym sets*, *No Key Needed* (lock state + immobilizers), *Infinite Fuel*, *Undo Last Teleport*, *Safe Ground/Water Landing*, *Named Bookmarks*, optional CC BY 4.0 community landmarks dataset (credit the dataset maintainers if bundled).
- **Acceptance:**
  - *Given* a teleport to coordinates `(x, y)` or a bookmark, *When* *Undo Last Teleport* is triggered, *Then* the player returns to the exact pre-teleport position stack entry.

### Phase 4 — Vehicles, Weapons & NPCs
- **Scope:** Live runtime RGB paint matcher + nitrous, smart tracker removal (1.5 s / 5 s re-check), *Flying car* & *Into the nearest train* (WorldSmith upstream), vehicle stunts (`Hop`, `Dash`, `Big jump`, `Side jump`), speedometer (`mph`/`km/h`/`m/s` + peak), carry-class Loadout Builder (no drops), *Teleport gun* (WorldSmith upstream) & `aim.rs` (Palmline), NPC Inspector + 3D marker, Saved NPCs, Squad tactical commands.
- **Acceptance:**
  - *Given* a spawned vehicle with a late-applied tracker, *When* the 1.5 s / 5.0 s tracker re-check runs, *Then* `0xBAF45734DD937C4E` removes it and logs the removal count.

### Phase 5 — Runtime Appearance, Scenario Animations & Animal Controls
- **Scope:** Runtime-enumerated Wardrobe & Tattoo browser (strictly Rule 2 compliant — zero static tables), *Character Looks*, *Stay Undressed*, 1,424 scenario animations, *Animal Controls* (attack/jump/call/fly).
- **Acceptance:**
  - *Given* any ped in memory, *When* the Wardrobe browser opens, *Then* available items are queried from live game memory with zero static catalog files in the repo.

### Phase 6 — Ecosystem, Localization & Themes
- **Scope:** Add `pl.toml` (from Palmline), `pt-BR.toml`, `es.toml`, `fr.toml` (all passing `every_language_has_every_string`); Kerosene 0.13.5 theme parsing, inheritance, live update, editor, preview, undo/redo and export; and a versioned in-process native addon ABI with menu pages, settings, jobs, resource limits, per-addon fault reporting/disable, HUD widgets, addon hotkeys, input capture, game/named events, services and dependencies. **Native `.asi` code is not sandboxed**: it runs inside the game process and can access process memory. Fault isolation limits fallout from crashes, but does not prevent malicious behavior. The Kerosene docs explicitly warn players to install only addons they trust.
- A Workshop client is a separate part of this phase, gated on a trusted catalog/review service. It must be opt-in, verify a signed monotonic catalog and every file hash/size, enforce path/type/size allowlists, protect files it does not own, stage and roll back failed installs, honor revocations, preserve user settings, and send no player identifiers. Do not publish a new service or install third-party code without the appropriate authorization.
- ViceHook 0.15.0 compatibility and VISE/ScriptHook VI plugin loading/crash reporting are separate host-integration gates. Do not claim compatibility from menu-level tests.
- **Acceptance:**
  - *Given* a valid local theme, *When* its supported values change while selected, *Then* every mapped menu surface updates live; a malformed theme falls back without hiding or breaking the menu. Theme Studio clone/edit/undo/redo/export and preview must round-trip without modifying the source theme.
  - *Given* an addon manifest with a supported API version, *When* the plugin starts, reloads, stops, or waits for a dependency, *Then* its pages, settings and services follow deterministic lifecycle rules and reload preserves its settings.
  - *Given* an addon callback exceeds resource limits or faults three times within 30 seconds, *When* the limit is crossed, *Then* the offending operation fails safely, the addon is disabled, its reason is reported and unrelated menu/game behavior continues. This is fault containment, not a security sandbox.
  - *Given* an addon hotkey conflicts with a menu, emulator, row binding or another addon, *When* it registers, *Then* the conflicting default remains unassigned and the user can choose a unique persisted input. HUD widgets must support placement, size, opacity, visibility, resolution scaling and clean-recording hide behavior.
  - *Given* an untrusted or tampered Workshop response/package, *When* signature, sequence, hash, path, size or ownership checks fail, *Then* nothing is installed, existing owned/user files remain intact and any staged update is rolled back. When Workshop is off, it makes no network request.
  - *Given* `pl.toml`, `pt-BR.toml`, `es.toml`, `fr.toml` added to `translations/`, *When* `cargo test --release --locked` runs, *Then* `every_language_has_every_string` passes across all 8 languages.

---

## 6. Secondary Ecosystem Sources & Exclusions

| Source | License | Reusable Components | Target Phase |
| --- | --- | --- | --- |
| **Palmline** (`Raxu14/palmline`) | `GPL-3.0-or-later` | Same Rust WorldSmith base: tabbed menu (`Q/E`, `LB/RB`), `favs.rs`, `profiles.rs`, `presets.rs` (Drive/Chaos/Calm via `F6 + 1/2/3`), `perf.rs` (FPS/RAM footer), `aim.rs`, `translations/pl.toml` | Phases 2, 4, 6 |
| **WorldSmith upstream** (`WorldSmithVI/WorldSmithTrainerVI`) | `GPL-3.0-or-later` | Rust features added after base `ef4f3ca`: Flying car, Teleport gun, Into the nearest train | Phase 4 |
| **larp-trainer** (`Yoshi-233/larp-trainer`) | `GPL-3.0` | Hunger & Fatigue (`0–100`), live gym sets (bench press / treadmill), Clear police attention (even at 0 stars), Maintain minimum balance (wallet/bank/stash), Stealth (ignore while visible), Stamina drain lock | Phase 3 |
| **VISE** (`letilav0/VISE`) | `MIT` | `adapters/xinput1_4/pad_merge.hpp` (controller merging without DS4Windows) + build `1.0.2.1` technical docs | Phase 2 |
| **ScriptHook VI** (`modpapi/scripthook-vi`) | `GPL-3.0` | Typed NativeDB reference for build `1.0.2.1` | Phases 3–5 |

**Excluded / Restricted:**
- `fraustiz/fro-trainer`: repository unavailable on GitHub.
- Static catalogs from **Menyoo DX12** (`wardrobe`/`tattoos`/`bags`/`places`): **excluded** under `AGENTS.md` Rule 2 (no static game dumps; use runtime enumeration only).
- Runners (**larp**, **LarpCity Neo**, **VODKA**, **VIctory**): host layers only, handled via `conflict_guard.rs` hotkey detection.
