# Handoff — Vidi Vice

## Current State

- **Branch:** `feat/crash-logging` in a separate worktree based on `feat/character-editor-and-landing-page` (PR #2 remains open; this branch is stacked on it).
- **Menu stability (2026-12-12):** `menu::start_job` runs one action at a time on its own thread and `tick` only polls `Menu::status`; `scriptspawn::run_task`/`run_tasks` pre-check `want()`, abort after 4 unanswered 750 ms polls or 12 s, and stop on a cancellation epoch; `menu::reset` (Ctrl+Shift+F8, or holding B while the pad drives the menu) closes the menu, clears queued keys/search, cancels the task and calls `padmenu::unlock` to give the controller back.
- **Spawn lists:** `tools/make_spawn_data.py` writes `vehicles.txt` and `ped-models.tsv` into the data folder from public name lists (Kerosene MIT, chiev-vi nativedb), key = low 64 bits of MurmurHash3 x64 128 (seed 0) of the lower-case name, accepted only when chiev's `mm3_lo64` agrees. Installed in `%LOCALAPPDATA%\worldsmith` and `B:\Jogos\GTA6 Vodka\data\worldsmith`; `menu::load` accepts names with spaces and size `0` (size read from `spawn::model_size` at run time).
- **Implemented:** `core/src/character_editor.rs` (v1) integrated into `core/src/lib.rs` and `core/src/menu.rs` (`Character & body -> Character editor`, action IDs `300..=414`, sections `27..=36`), Aggressive Autodrive & Police Evasion in `core/src/car.rs` (`My vehicles`, action IDs `420..=423`: Solo / Ghost / Partner driver, `Evade police` / `To waypoint` / `Wander`, `Aggressive (cut traffic)` style, anti-stuck watchdog), 4-language translations (`en`, `ru`, `tr`, `zh-CN`), Neguchads landing page (`README.md`, `README.pt-BR.md`, 11 SVGs), and `NOTICE.md` (§7(b)).
- **Background logging/crash reports:** `core/src/bg_log.rs` routes core events through a bounded `try_send` queue to `vidi-vice.log` and caught Rust panics to both `vidi-vice.log` and `vidi-vice-crash.log`; 2 MiB rotation, redaction, urgent flush, and bounded shutdown drain.
- **Phase 0 — Reliability & Telemetry (complete):** `core/src/conflict_guard.rs` (build `1.0.2.1` RVA registry, static overlap/hotkey/ID/Rule 2/Rule 3 tests, runtime foreign-hook preflight & quarantine), 3-in-30s fault circuit breaker in `crate::guard`, and `core/src/selftest.rs` (opt-in `selftest.run` with read-only prologue/entity checks).
- **Install & removal:** [docs/INSTALL.md](docs/INSTALL.md) plus `tools/install.cmd` and `tools/uninstall.cmd` (Vodka, Larp, Darner, VIctory or a folder given as argument). Installer supports release ZIP (one DLL with embedded core) and source build (DLL plus optional core DLL).
- **Mapped & Blueprinted:**
  - [docs/CHIEV_VI_GAP_MAP.md](docs/CHIEV_VI_GAP_MAP.md)
  - [docs/KEROSENE_GAP_MAP.md](docs/KEROSENE_GAP_MAP.md)
  - [docs/INTEGRATION_BLUEPRINT.md](docs/INTEGRATION_BLUEPRINT.md) (unified modules, `bg_log.rs`, `conflict_guard.rs`, 4-layer bug-check protocol, Phases 0–6, plus Palmline, WorldSmith upstream, larp-trainer, VISE, and ScriptHook VI sources).

## Build `1.0.2.1` RVAs & Byte-Checks (`core/src/character_editor.rs`)

All native/engine calls verify prologue bytes via `site_ok()` before execution:

- `RVA_ENTITY_FROM_ID = 0x04D9_FA40`
- `RVA_SET_FLOAT_PARAM = 0x04F9_5310`
- `RVA_TYPE1 = 0x099A_9FE8`, `RVA_TYPE2 = 0x0A95_DF30`, `RVA_TYPE3 = 0x0ABC_3B18`
- `RVA_SKEL_UPDATE = 0x04DA_4DB0`
- `RVA_SKEL_POSE = 0x04DA_5740` (patched via `vmhook::patch_with`, `nops = 1`, cleanly restored in `shutdown()`)
- `RVA_BONE_ID_TO_IDX = 0x0007_46E0`

## What Is Verified vs. Pending

- **Verified locally:**
  - `cargo test --release --locked` (106 core passed, 2 ignored; 2 loader passed) - includes 5 new `conflict_guard` tests, 2 `selftest` tests, and the new `menu::tests::list_lines_keep_names_with_spaces_and_read_a_size` / `reset_closes_the_menu_and_drops_queued_keys`.
  - `cargo test --release --locked --features skills` (108 core passed, 2 ignored; 2 loader passed).
  - `cargo test --release --locked --features experiments` (130 core passed, 2 ignored; 2 loader passed).
  - `cargo build --release --locked` (`worldsmith.dll` + `worldsmith_core.dll`); core DLL `3.430.912` bytes, SHA256 `3CC312558548AC26BB64882B4AE5A959EF9A02E1F69388BCE65C15B4F309136F`, installed in `B:\Jogos\GTA6 Vodka\mods\worldsmith\`.
  - `tools/make_spawn_data.py` produced 340 vehicles and 863 ped models; the hash function reproduces `player_story000_00 -> 0x6b13b6b43f959856` (Kerosene's documented key) and `a_c_alligator_01 -> 0xe16499eb1b7a6734` (chiev's `mm3_lo64`).
  - SVG XML well-formedness (11 SVGs), local link integrity, and Rule 3 compliance.
  - Menu open control matches the code: `F8` on the keyboard or `RB + D-pad left` on a controller (`core/src/padmenu.rs`).
  - Installer tested with source-build layout (two DLLs) and release layout (single self-contained DLL), including a destination path with spaces and `!`; uninstall removed only the mod DLLs.
- **Pending (requires live game environment):**
  - Open the menu, confirm the vehicle list shows (340 models) and spawn one; run `Give weapons` and a tuning action and confirm the menu keeps moving while the action runs and the result appears.
  - Confirm `Ctrl+Shift+F8` and holding B close a menu whose action is stuck, and that movement comes back at once.
  - Runtime injection and visual verification of Character Editor v1, Aggressive Autodrive, and the new log files on build `1.0.2.1`.
  - DLLs rebuilt/installed in `B:\Jogos\GTA6 Vodka\mods\`; run the game and confirm crash-log output in `data\worldsmith\vidi-vice-crash.log`.
  - Live test of `conflict_guard` preflight + `selftest.run` (create `selftest.run` beside the log, run game, confirm `SELFTEST:` lines in `vidi-vice.log`).
  - Verify autopilot: drive in **To waypoint** mode and confirm the car stops cleanly on arrival and does not reverse/ram at every stop; in **Evade police** the task is only re-issued when the target changes, and the anti-stuck recovery only runs in Fast/Aggressive styles after 6 s stopped.

## Next Steps

1. Rebuild `target/release/worldsmith.dll` + `worldsmith_core.dll` (build already green) and reinstall into `B:\Jogos\GTA6 Vodka\mods\`.
2. Test `worldsmith.dll` + `worldsmith_core.dll` in-game on build `1.0.2.1` (see [docs/INSTALL.md](docs/INSTALL.md)); run via `series-s.cmd` with Frame Generation off to isolate GPU crashes.
3. Live-test `selftest.run`: drop `selftest.run` in `data\worldsmith\`, run the game, confirm `SELFTEST: PASS/FAIL/CONFLICT` lines in `vidi-vice.log`, and that `selftest.run` is deleted after the run.
4. Verify autopilot: arrive at a waypoint (no reverse loop), then test Evade police and confirm the drive task is not reset every 1.5 s.
5. Proceed sequentially through **Phase 1** (Character Editor v2: Stand Straight, Clothes Fit).
