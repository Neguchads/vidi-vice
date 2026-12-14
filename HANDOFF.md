# Handoff — Vidi Vice

## Current State

- **Gap rows 271-285 implemented in source (2026-12-13):** player/world actions, nearby-person commands and bodyguard orders are in `core/src/gaps.rs`, `core/src/people.rs` and `core/src/menu.rs`, with all five translations. The installed core predates these changes; live tests remain pending. Broader parity work is tracked in `ROADMAP.md` and both gap maps.
- **PT-BR translation review (2026-12-13):** `translations/pt-BR.toml` contains every current English key; corrected four untranslated descriptions and several visible grammar errors. TOML parses and `menu::tests::every_language_has_every_string` passes. This does not change the installed DLL.
- **Branch:** `fix/bodyguard-ped-spawn`, stacked on `feat/pt-br-full-translation` (PR #4, open against `development`). PR #5 remains open; current source includes Police Siren and vehicle Dash/Side jump. Base (119 passed), `skills` (121 passed), `experiments` (143 passed), and `cargo build --release --locked` pass; 2 tests are ignored in each configuration. The installed core is unchanged at SHA256 `ADFC39A29326F0F7752EC41B1216C0697267392E44552148D044DA9DD7C0CC55`; these changes and the spawn fix/20-slot change are not installed. Do not install or merge before the required live tests.
- **Gap ports done (2026-12-13, same branch):** (a) **Menu input device switch**: `core/src/input.rs` (mode Auto / Keyboard-mouse / Controller, `keyboard_nav()` / `pad_nav()`), row 240 in the `Menu` section, keyboard hook and `padmenu::run` gated, saved as `menu_input=`; F8 and `RB + D-pad left` still open/close in every mode. (b) Row 241-270 ported in `core/src/gaps.rs` (see the row map below) plus two appended sub-sections (`SECTIONS` is now 40 entries): index 38 `Player status` (health, armour, move rate, accuracy) linked as `SUB+38` from `Player`, index 39 `Coordinates` (X, Y, Z, Go) linked as `SUB+39` from `Teleport`. `gaps::tick` re-applies ghost, no gravity, move rate, no-key, six stars, locked wanted and the incremental map reveal; `gaps::remember` runs before every teleport (waypoint, saved slot, coordinates) so `Undo last teleport` goes back. Confirmed native hashes from chiev's nativedb (build `1794606036`): TASK_HANDS_UP `0x8658_06EF_0D15_4CE6`, TASK_COWER `0x716F_71EA_C14E_0161`, TASK_SKY_DIVE `0x1AC9_4F5F_9FE8_C930`, CLEAR_PED_TASKS `0xE950_0D32_1E10_C3ED`, SET_ENTITY_HEALTH `0x7420_54EA_53D8_9812`, SET_PED_MOVE_RATE_OVERRIDE `0x5AF5_C62E_F7A4_07F0`, SET_PED_ACCURACY `0xE2B6_2149_8510_47A3`, SET_PED_GRAVITY `0x4952_69F5_600B_B849`, CLEAR_PED_BLOOD_DAMAGE `0x5A5B_A7E8_701D_D98A`, STOP_FIRE_IN_RANGE `0x42BD_E8F7_24C7_0DB8`, APPLY_FORCE_TO_ENTITY_CENTER_OF_MASS `0xACCB_24C8_CE25_8313`, SET_TIME_SCALE `0xAF7A_B7A9_697D_509F`, SET_RAIN `0xD97C_F029_E6C2_03FA`, SET_WIND_SPEED `0x23FB_5660_2FF3_D27D`, SET_WIND_DIRECTION `0xA0A8_2DD5_D52B_BF6E`, SET_MINIMAP_FOW_REVEAL_COORDINATE `0xA991_3491_8CCB_7BFD`, _SET_MINIMAP_FOW_SHOULD_UPDATE `0x0815_AC2C_9CD5_5EF4` (FOW hash `0x36548962`), _SET_DISABLE_PLAYER_WANTED_LEVEL `0xC6E0_04E4_798B_2EC7`, SET_MAX_WANTED_LEVEL `0x11DC_91E6_D75B_42D3`, SET_VEHICLE_DOORS_LOCKED `0xF8A2_AA26_6908_7595`, no-key immobilizers `0xE0EF_4FFB_6A7C_23C7` / `0xEF71_85CF_3B34_C7C6` (Kerosene `nokey.cpp`). Map reveal grid matches the other menu's extents (-10,500..3,800 x, -8,700..9,600 y, 25 m steps, 420,009 points, ~2,500 points per 50 ms tick). New strings are in `en`, `pt-BR`, `ru`, `tr`, `zh-CN`.
  - Row map: 240 Menu input; 241 Hands up; 242 Cower; 243 Skydive; 244 Stop emote; 245 Suicide; 246 Ghost mode; 247 No gravity; 250 Clean blood; 251 Extinguish fire; 252 Health; 253 Armor; 254 Move rate; 255 Accuracy; 256 Six stars, locked; 257 Disable wanted level; 258 Hop; 259 Big jump; 260 No key needed; 261 Undo last teleport; 262-264 X/Y/Z; 265 Go to coordinates; 266 Reveal map; 267 Game speed; 268 Rain; 269 Wind speed; 270 Wind direction.
- **Person & bodyguard spawn diagnosis (2026-12-13):** log evidence showed the task-type check ran on the menu worker thread, where `scriptspawn::block()` cannot see a script program in thread-local state; this produced the false “no script program is open” result before any spawn attempt. `scriptspawn::run_task` and `run_tasks` now perform availability checks, diagnostics, and polling from the script thread. `people::create_detailed` no longer performs the invalid worker-thread pre-check. The ped catalog selector (`Person`) still chooses the model used by both `Spawn person` and `Spawn bodyguards`. Source tests/build pass; the fix is not installed, and live spawn confirmation remains pending.
- **Nearby people & play as nearest (2026-12-13):** `peds_near` assumed `entity_pools[3]` is the ped pool; it now picks whichever known pool global (`entity_pools[3]`, `ped_pool`) actually contains the player ped and filters slots by entity type 3, so "nobody within 10 m" only appears when nobody is really there.
- **Teleport (2026-12-13):** row 8 was a retired placeholder; it is now `Go to last saved position` (teleports to the slot saved last, or the highest filled slot). The 10-slot vehicle-position submenu remains unchanged: Right on a slot saves, Enter goes.
- **Saved people expanded to 20 slots (2026-12-13):** `people::SAVED_COUNT` is now 20; the existing `personN=` settings format preserves slots 1-10 and also reads/writes 11-20. A regression test round-trips slot 20. Local tests/build pass; not installed or live-tested.
- **Police Siren (2026-12-13):** `Controls -> Police siren` installs the four shared siren parts from the runtime item catalog; use the vehicle horn to activate the siren. Repeat presses check installed parts and do not duplicate them. The build's native database has no `SET_VEHICLE_SIREN`; the parts-based behavior is credited in `NOTICE.md` to Gamen0ut's #70 and Kerosene's documented port. Automated tests/build pass, but no in-game validation or DLL install occurred.
- **Vehicle Dash and Side jump (2026-12-13):** `Controls -> Dash forward` applies a strong forward velocity and small lift; `Side jump` combines forward, rightward and upward velocity relative to the vehicle's facing. Actions 435/436 use NativeDB-confirmed direction and velocity hashes, matching the local Chiev VI trainer method; the planar vector calculation is tested. Build/tests pass, but in-game physics remain unverified and the DLL is unchanged.
- **Make this vehicle mine (2026-12-13):** `garage::model_name` needs `vehicle-names.txt` beside the data, which was never installed; `tools/make_spawn_data.py` now writes it and it is installed in both data dirs (340 names), so "unknown model" only appears for a car outside the list.
- **Menu stability (2026-12-12):** `menu::start_job` runs one action at a time on its own thread and `tick` only polls `Menu::status`; `scriptspawn::run_task`/`run_tasks` check task availability and poll on a script thread, abort after 4 unanswered 750 ms polls or 12 s, and stop on a cancellation epoch; `menu::reset` (Ctrl+Shift+F8, or holding B while the pad drives the menu) closes the menu, clears queued keys/search, cancels the task and calls `padmenu::unlock` to give the controller back.
- **Spawn lists:** `tools/make_spawn_data.py` writes `vehicles.txt` and `ped-models.tsv` into the data folder from public name lists (Kerosene MIT, chiev-vi nativedb), key = low 64 bits of MurmurHash3 x64 128 (seed 0) of the lower-case name, accepted only when chiev's `mm3_lo64` agrees. Installed in `%LOCALAPPDATA%\worldsmith` and `B:\Jogos\GTA6 Vodka\data\worldsmith`; `menu::load` accepts names with spaces and size `0` (size read from `spawn::model_size` at run time).
- **Implemented:** `core/src/character_editor.rs` (v1) integrated into `core/src/lib.rs` and `core/src/menu.rs` (`Character & body -> Character editor`, action IDs `300..=414`, sections `27..=36`), Aggressive Autodrive & Police Evasion in `core/src/car.rs` (`My vehicles`, action IDs `420..=423`: Solo / Ghost / Partner driver, `Evade police` / `To waypoint` / `Wander`, `Aggressive (cut traffic)` style, anti-stuck watchdog), translations in all five menu languages, Neguchads landing page (`README.md`, `README.pt-BR.md`, 11 SVGs), and `NOTICE.md` (§7(b)).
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
  - `cargo test --release --locked` (116 core passed, 2 ignored; 2 loader passed), including menu reset, gap rows, coordinate grid and reveal grid tests.
  - `cargo test --release --locked --features skills` (118 core passed, 2 ignored; 2 loader passed).
  - `cargo test --release --locked --features experiments` (140 core passed, 2 ignored; 2 loader passed).
  - Current installed core SHA256: `ADFC39A29326F0F7752EC41B1216C0697267392E44552148D044DA9DD7C0CC55`; this is the prior build without commit `e7f0a87`. Old core backup: `C:\Users\Desktop\AppData\Local\Temp\opencode\worldsmith_core_before_271_285.dll`. Five translations are copied to both data dirs.
  - `tools/make_spawn_data.py` produced 340 vehicles and 863 ped models.
  - `tools/make_anim_data.py` produced 1,424 scenario animations; data installed in both data dirs.
  - SVG XML well-formedness (11 SVGs), local link integrity, and Rule 3 compliance.
  - Menu open control matches the code: `F8` on the keyboard or `RB + D-pad left` on a controller (`core/src/padmenu.rs`).
  - Installer tested with source-build layout (two DLLs) and release layout (single self-contained DLL), including a destination path with spaces and `!`; uninstall removed only the mod DLLs.
- **Pending (requires live game environment):**
  - Record evidence for spawning one of the 340 vehicles and run `Give weapons` plus tuning while observing that the menu stays responsive.
  - Install the current branch build, then confirm `Spawn person` and `Spawn bodyguards`: choose a model in `Person`, press each spawn action once, and read `vidi-vice.log` for `people:` / `scriptspawn:` lines.
  - Confirm `Spawn a copy of the nearest person` / `Play as nearest person` near someone, `Spawn enemies`, `Go to last saved position`, and `Make this vehicle mine` in a car from the list.
  - Confirm `Ctrl+Shift+F8` and holding B close a stuck action and restore game movement.
  - Confirm an animation: open `Character & body -> Animations`, choose Dance, Stop and Replay; verify the scenario is visible and no crash log appears.
  - Runtime injection and visual verification of Character Editor v1 and Aggressive Autodrive on build `1.0.2.1`.
  - Confirm new crash-log output in `data\worldsmith\vidi-vice-crash.log`; no native exception or GPU removal is claimed covered by Rust panic capture.
  - Live test of `conflict_guard` preflight + `selftest.run` (create `selftest.run` beside the log, run game, confirm `SELFTEST:` lines in `vidi-vice.log`).
  - Verify autopilot: drive in **To waypoint** mode and confirm the car stops cleanly on arrival and does not reverse/ram at every stop; in **Evade police** the task is only re-issued when the target changes, and the anti-stuck recovery only runs in Fast/Aggressive styles after 6 s stopped.

## Next Steps

1. Live-test rows 271-285 and nearby-person actions (Series S, Frame Generation OFF, one action at a time); inspect `C:\Users\Desktop\AppData\Local\worldsmith\vidi-vice.log`.
2. Install commit `e7f0a87` and live-test `Person` selection, `Spawn person`, and `Spawn bodyguards`; confirm the spawned models and inspect `scriptspawn:` / `people:` log lines. Test one action at a time with Frame Generation off.
3. Live-test spawn, Police Siren, Dash and Side jump on Series S with Frame Generation off, one action at a time. Siren: fit once, test horn lights/audio, repeat and check no duplicate parts. Stunts: test Dash and Side jump in a safe open area, verify direction/lift, and check the car remains controllable.
4. Do not install or merge PR #5 before live-test evidence; keep the installed DLL unchanged.
5. Continue parity work in tested slices: RGB paint, appearance, NPC/animal modes, weapon/loadout tools, weather/teleport/world controls, capture/UX, and addon/simulator work.
6. Live-test `selftest.run` and autopilot (arrival without reverse loop; Evade police without repeated task reset).
7. Proceed sequentially through the remaining roadmap phases.
