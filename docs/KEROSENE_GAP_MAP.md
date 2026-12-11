# Kerosene vs. Chiev VI vs. Vidi Vice — Feature & Gap Map

Complete comparison between **[ACDevkit/Kerosene](https://github.com/ACDevkit/Kerosene)** (`v0.10.2-alpha`, MIT), **[Lechefdev/chiev-vi](https://github.com/Lechefdev/chiev-vi)** (`v0.6.0` + bundled Modmee Character Editor `0.22.8`, GPL-3.0-or-later), and **[Neguchads/vidi-vice](https://github.com/Neguchads/vidi-vice)** (Rust 2024, build `1.0.2.1`, GPL-3.0-or-later).

> [!NOTE]
> Per `AGENTS.md` Rules 2 & 3, this document never names the game title and never imports static game asset/item/model lists (`vehicles.txt`, `peds.txt`, `wardrobe_catalog.inc`, `zrox_tables.hpp`). Every catalog feature must be enumerated from live memory at runtime when ported to Vidi Vice.

---

## 1. License & Attribution Compatibility

| Source | License | Compatibility with Vidi Vice (`GPL-3.0-or-later`) | Required Attribution |
| --- | --- | --- | --- |
| **Kerosene** (`ACDevkit/Kerosene`) | **MIT** | Compatible (code/methods can be ported into GPL-3.0-or-later) | Retain MIT copyright notice (`Copyright (c) 2026 ACDevkit and the Kerosene contributors`) + upstream credits in `release/THIRD-PARTY.txt` |
| **ViceHook / VISE / openrage / oakboat** | **MIT** | Compatible | Credit author/repo in `NOTICE.md` |
| **Chiev VI & Modmee Character Editor** | **GPL-3.0-or-later** | Compatible | Credit `Chiev VI` and `Modmee Character Editor` |
| **KLVS & Z-ROX** | **GPL-3.0-or-later §7(b)** | Compatible | Mandatory visible credit `"KLVS and Z-ROX"` in docs & in-menu credits |
| **SixNG (`holdmysocks`) / OpenVI (`TheoBIET`)** | **GPL-3.0** | Compatible | Credit `SixNG by holdmysocks / OpenVI by TheoBIET` |
| **Community landmarks dataset** | **CC BY 4.0** | Compatible for community position data (not game files) | Credit the dataset maintainers and contributors (CC BY 4.0) if bundled |

---

## 2. Kerosene-Exclusive Features (Neither Vidi Vice nor Chiev VI Have)

| Area | Feature in Kerosene | Technical Mechanism (`1.0.2.1`) | Port Strategy for Vidi Vice |
| --- | --- | --- | --- |
| **Character Editor** | **Stand Straight When Taller** (`bodyshape.cpp`) | Hooks `0x048ADB00` (copy job), `0x048AB3F0` (pose job), `0x048AB43B` (return) to lift root & straighten legs when `size > 1.0` and standing | Phase 1: port to `character_editor.rs` behind `conflict_guard` |
| **Character Editor** | **Clothes Fit + Arm Length** (`bodyshape.cpp` / Modmee `fit.inc`) | Offsets garment `gm_*` bones outward/inward in 5 regions + bust + shoulder width + axial arm length | Phase 1: integrate into `apply_face_pose` skeleton pass |
| **Character Editor** | **Animated DOF Skip** (`bodyshape.cpp`) | Skips MetaPed DOFs continuously overwritten by game animations | Phase 1: add per-DOF echo check in `character_editor.rs` |
| **Appearance** | **NPC Wardrobe, Dress Like Me / Like This Ped, Character Looks** | In-place equip/remove, `outfit:<model>#look=N`, 10 slots/model, 150 saved looks | Phase 5: runtime memory enumeration only (Rule 2) |
| **Vehicles** | **Live Custom RGB Paint + Nitrous** (`vehcustom.cpp`) | Matches RGB to nearest game paint item and fits via 4-cell mod-item slot | Phase 4: runtime paint catalog lookup (no static table) |
| **Vehicles** | **Smart Tracker Removal** (`trackers.cpp`) | Native `0xBAF45734DD937C4E` + late re-check at 1.5 s and 5.0 s | Phase 4: add late re-check job queue to `garage.rs` |
| **Peds / Gameplay** | **Animal Controls** (`animals.cpp`) | Attack, jump, call, and fly as bird on animal ped models | Phase 5: task wrappers for animal ped types |
| **Weapons** | **Loadout Builder (No Drops) + Fun Guns** (`carry.cpp`, `weapons.cpp`) | Reads carry class via `0x0081790` (2 long guns, 2 handguns, melee); Teleport/Delete/Force guns, One-Hit Kills | Phase 4: `weapons_loadout.rs` |
| **Visuals / OBS** | **Hide From Capture** (`ui.cpp`) | `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` (`0x11`) keeps menu/ESP off OBS/screenshots | Phase 2: apply to Vidi Vice GDI overlay & ESP window |
| **Visuals / OBS** | **Clean Recording Mode + Ghost Observer (1-click)** | Single-key hide all overlay/toasts; single-key freeze + invisible + ignore + freecam | Phase 2: `visuals_capture.rs` |
| **Visuals** | **2D Radar, Crosshair, Info Panel, Vehicle ESP + Minimap Blips** | Renders 2D radar/crosshair and pins game blips to nearby peds & vehicles | Phase 2/4: extend `esp.rs` & `blips.rs` |
| **Teleport** | **1,414 Landmarks + Named Bookmarks + Safe Ground/Water Landing** | Community dataset coordinates, wait ~0.5 s for collision/water load | Phase 3: `teleport_landmarks.rs` |
| **Input / Runners** | **WASD Open-Menu Pass-Through + Runner Auto-Detection** | Blocks only menu nav keys so WASD walks/drives; adapts hotkeys for `larp` (`F4`), `Vodka`, `darner`, `MiniXS`, `bandaid`, `Nerr`, `VIctory` | Phase 2: update `menu.rs` keyboard hook + `conflict_guard.rs` |
| **Controllers** | **Native Multi-Controller (Xbox / DS4 / DualSense / Switch Pro)** | SDL3 gamepad input with dynamic button glyphs, no DS4Windows needed | Phase 2: evaluate SDL3 optional backend alongside `dualsense.rs` / `padmenu.rs` |
| **Extensibility** | **Addons `.asi` API + Fault Circuit Breaker** (`addons.cpp`) | 3-faults-in-30s auto-disable + >5 ms slow callback warning | Phase 0 (circuit breaker in `guard`) + Phase 6 (Addon API) |
| **UX / QA** | **Custom `.ini` Themes, In-Game `selftest.run`, Offline Simulator** | Themeable colors/sizes/fonts; automated in-game entity/hook verification | Phase 0 (`selftest.run` + conflict tests) + Phase 6 (`.ini` themes) |

---

## 3. Shared Kerosene + Chiev VI Gaps (Missing in Vidi Vice)

- **NPC Inspector + 3D Marker**, `Saved NPCs` (20 slots), `Freeze / Clone / Flee / Attack / Hands up` on selected/nearby NPCs, **Squad tactical commands** & **Gang war / Zombie horde / Survival waves**.
- **Scenario Animations** (1,424 named scenarios on self / nearest / nearby).
- **World & Police**: `Reveal Map` (fog of war), `6 Stars + Lock Wanted Level`, `Lock Cash / Bank`, `Clear Area` sparing mission peds, `Keep Area Clear`.
- **Vehicles**: `No Key Needed` (lock state + immobilizers `0x40522ACF0F6C96B9`), `Infinite Fuel` (`0x27AF2B2CB362AC7B`, `0x6B5AE56CDDA2D72A`, `0x9D3825FF88C2ACF0`), `Speedometer` in `mph` / `km/h` / `m/s` + peak speed, `Hop / Dash / Big jump / Side jump`.
- **Player & Time**: Continuous `Move Rate` (`0.2x`–`5.0x` ground-only), `Emotes`, `Ghost mode`, `Undo Last Teleport`, fine `Game Speed` slider, `Rain / Snow / Wind / Lightning`, all `165` weather types.

---

## 4. Vidi Vice Exclusives to Preserve (Neither Kerosene nor Chiev VI Have)

1. **Prone & Firing While Prone (`core/src/prone.rs`) + standalone VISE plugin (`vise-plugin/prone-firing.asi`)** — unique to Vidi Vice.
2. **Mission Skip Checkpoint / Auto-Skip on Fail / Skip Cutscenes (`core/src/mission.rs`)** — marked `N/A` in Kerosene.
3. **Hide Game HUD (`core/src/toggles.rs`)** — marked `N/A` in Kerosene.
4. **Autopilot to Waypoint & Owned Garage Vehicle Management (`core/src/garage.rs`)**.
5. **4 Complete In-Menu Languages** (`en`, `ru`, `tr`, `zh-CN`, vs. `en-US` + `zh-CN` in Kerosene).
6. **Zero-Runtime-Dependency Static Rust 2024 DLLs** (`worldsmith.dll` + `worldsmith_core.dll`).
