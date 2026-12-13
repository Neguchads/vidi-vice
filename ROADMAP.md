# Roadmap — Vidi Vice

Master integration plan unifying **WorldSmith + Zyder Prone Edition**, **Chiev VI / Modmee Character Editor**, and **Kerosene (MIT)** into one complete, conflict-free Rust 2024 mod menu. See [docs/INTEGRATION_BLUEPRINT.md](docs/INTEGRATION_BLUEPRINT.md) for full architecture, background logging, conflict guard, and acceptance criteria.

## Done

- **WorldSmith + Zyder Prone Edition baseline**: Native Rust 2024 loader (`worldsmith.dll`) and menu core (`worldsmith_core.dll`), prone & firing while prone, standalone VISE plugin (`prone-firing.asi`), DualSense & Larp pad support, 4-language menu (`en`, `ru`, `tr`, `zh-CN`).
- **Feature Gap Maps**:
  - [docs/CHIEV_VI_GAP_MAP.md](docs/CHIEV_VI_GAP_MAP.md) — `Lechefdev/chiev-vi` vs. Vidi Vice
  - [docs/KEROSENE_GAP_MAP.md](docs/KEROSENE_GAP_MAP.md) — `ACDevkit/Kerosene` vs. Chiev VI vs. Vidi Vice
- **Character Editor v1 (`core/src/character_editor.rs`)**: 36 body sliders (55 SixNG controls), 2 macro sliders, 4-matrix height scaling (`0.942`–`1.25`), 30-bone face sculpting via `vmhook`, compare toggle, bounded randomize, 5 persistent presets, and 4-language translations.
- **Aggressive Autodrive & Police Evasion (`core/src/car.rs`)**: Solo, Ghost driver (invisible AI driver so you can shoot solo), and Partner driver modes; `To waypoint`, `Evade police`, and `Wander` modes; `Normal` / `Fast (skip lights)` / `Aggressive (cut traffic)` styles; `72`–`324 km/h` speed; anti-stuck reverse watchdog. Autodrive fix: the drive task is only re-issued when the resolved target changes (no 1.5 s reset in Evade police), `To waypoint` stops cleanly on arrival instead of reversing in a loop, and the anti-stuck recovery only runs in Fast/Aggressive styles after 6 s stopped.
- **Neguchads Landing Page & Governance**: Custom SVG hero & light/dark feature cards (`docs/assets/readme/`), `README.md`, `README.pt-BR.md`, `NOTICE.md` (§7(b)), `HANDOFF.md`, `NOTAS.md`, `docs/DECISIONS.md`, and [docs/INTEGRATION_BLUEPRINT.md](docs/INTEGRATION_BLUEPRINT.md).
- **Easy install and removal**: [docs/INSTALL.md](docs/INSTALL.md), `tools/install.cmd` and `tools/uninstall.cmd`; supports release (single DLL) and source-build layouts, custom launcher paths, and paths with spaces / exclamation marks.
- **Background logs and panic reports**: bounded writer, separate `vidi-vice-crash.log`, 2 MiB rotation, user-profile redaction, and tests for queue saturation, crash routing, and rotation.
- **Phase 0 - Reliability & Telemetry (complete)**: `conflict_guard.rs` (build `1.0.2.1` RVA registry, static overlap/hotkey/ID/Rule 2/Rule 3 tests, runtime foreign-hook preflight & quarantine), 3-in-30s fault circuit breaker in `crate::guard`, opt-in `selftest.run` (`selftest.rs`) with read-only prologue/entity checks. `cargo test --release --locked`, `--features skills`, `--features experiments`: all green.
- **Menu stability & spawn lists (2026-12-12)**: menu actions run on their own thread with a polled status; `scriptspawn` tasks abort when the task type is gone (12 s total, 4 unanswered polls) and honour a cancellation epoch; `Ctrl+Shift+F8` or holding B resets a stuck menu and gives the controller back; `tools/make_spawn_data.py` builds `vehicles.txt` (340 models) and `ped-models.tsv` (863 peds) into the data folder from the public Kerosene/chiev name lists, keyed by MurmurHash3 and verified against chiev's table; `menu::load` accepts names with spaces and a zero/absent size and asks the game for the size at run time.
- **Person spawn diagnosis (2026-12-13)**: a failed spawn printed only its count. It now prints the reason, the row reads `Spawn bodyguards`, and `scriptspawn::dump_types` lists every script task type (hash plus best-effort name) the first time a wanted type is missing, so the log shows whether the game registers a ped spawn type at all. `CREATE_PED` (`0xC3A8_018F_37C8_3A00`) and `CREATE_VEHICLE` (`0xE964_9529_58DE_F7B3`) were confirmed present in build `1.0.2.1`'s native handlers by scanning `game_scarlett_master.exe` offline; the task type hashes live only in the script program at run time and cannot be confirmed offline.

## In Progress

- **PR #2 review and merge**: includes the autopilot feature plus install guide/scripts; run local tests and CI, then address review findings.
- **Live in-game QA on build `1.0.2.1`** for Character Editor v1, Aggressive Autodrive, 340 vehicle spawns, 1,424 scenario animations, menu/weapon/tuning responsiveness and both emergency resets; the automated tests do not verify runtime hooks or visuals.
- **Live log verification:** The final core is installed in `B:\Jogos\GTA6 Vodka\mods\`. Confirm post-install evidence in `data\worldsmith\vidi-vice.log` and `vidi-vice-crash.log`, including each observable action result. Native exceptions and GPU device removal remain host/runtime diagnostics.

## Planned (7-Phase Integration Roadmap)

- **Phase 1 — Character Editor v2**: *Stand Straight When Taller* (`0x048ADB00`, `0x048AB3F0`, `0x048AB43B`), *Clothes Fit + Arm Length* (`gm_*`), animated-DOF echo skip, localized status toasts.
- **Phase 1 — Character Editor v2**: *Stand Straight When Taller* (`0x048ADB00`, `0x048AB3F0`), *Clothes Fit + Arm Length* (`gm_*`), animated-DOF echo skip, localized status toasts.
- **Phase 2 — UX, Input & Capture Safety**: WASD pass-through with menu open, runner-aware hotkeys (`larp`/`Vodka`/`darner`/`MiniXS`), *Hide From Capture* (`WDA_EXCLUDEFROMCAPTURE`), *Clean Recording Mode*, *Ghost Observer (1-click)*, plus **Palmline** Rust tabs (`Q/E`, `LB/RB`), Favorites, Profiles, 1-key presets (`Drive`/`Chaos`/`Calm`), and live FPS/RAM footer.
- **Phase 3 — World, Police & Teleport Parity**: *Reveal Map*, *6 Stars + Lock Wanted*, *Clear police attention* (`larp-trainer`), *Lock Cash/Bank* + *Maintain minimum balance*, *Stealth*, *Hunger & Fatigue* + *Live gym sets*, *No Key Needed*, *Infinite Fuel*, *Undo Last Teleport*, *Safe Ground Landing*, *Named Bookmarks*, optional CC BY 4.0 landmarks.
- **Phase 4 — Vehicles, Weapons & NPCs**: Live RGB paint + nitrous, smart tracker removal (1.5 s / 5 s re-check), *Flying car* & *Into nearest train* (WorldSmith upstream), vehicle stunts, speedometer (`mph`/`km/h`/`m/s` + peak), carry-class Loadout Builder (no drops), *Teleport gun* & `aim.rs`, NPC Inspector + 3D marker, Saved NPCs, Squad tactics.
- **Phase 5 — Runtime Appearance, Animations & Animals**: Runtime-enumerated Wardrobe & Tattoos (Rule 2 compliant), *Character Looks*, *Stay Undressed*, 1,424 scenario animations, *Animal Controls* (including bird flight).
- **Phase 6 — Ecosystem & Polish**: `pl.toml` (Palmline), `pt-BR.toml`, `es.toml`, `fr.toml` menu translations, custom `.ini` themes, sandboxed `.asi` Addon API, SHA-256 updater script.
