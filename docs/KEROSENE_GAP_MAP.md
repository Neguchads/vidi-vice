# Kerosene vs. Chiev VI vs. Vidi Vice — Feature & Gap Map

> **Historical snapshot:** this comparison was recorded against Kerosene `v0.10.2-alpha` and older local code. For the active Kerosene-first parity work, use [KEROSENE_PARITY.md](KEROSENE_PARITY.md); Chiev VI porting is deferred until that plan is complete.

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

## 2. Kerosene-Exclusive Features: Current Status

“Present” below means implemented in source. Runtime behavior still needs live validation.

| Area | Kerosene feature | Current status in Vidi Vice |
| --- | --- | --- |
| **Character Editor** | Stand Straight When Taller, Clothes Fit/Arm Length, Animated DOF Skip | Missing; planned for Character Editor v2 |
| **Appearance** | NPC wardrobe, Dress Like Me/This Ped, saved Character Looks | Missing; requires runtime enumeration, not static catalogs |
| **Vehicles** | Live RGB paint | RGB sliders match to the nearest colour in the runtime paint catalog and apply on every channel change; in-game validation pending |
| **Vehicles** | Nitrous | Partial: unlimited nitrous toggle exists; custom tuning is not implemented |
| **Vehicles** | Smart tracker removal with late re-check | Partial: tracker removal exists, delayed 1.5 s / 5 s re-check is missing |
| **Peds / Gameplay** | Animal controls | Missing |
| **Weapons** | Carry-class loadout builder and Fun Guns | Missing |
| **Visuals / capture** | Hide From Capture, Clean Recording Mode, Ghost Observer | Missing |
| **Visuals** | Radar/crosshair/info panel and vehicle/minimap ESP suite | Partial: ESP and enemy-ped map blips exist; the full visual suite does not |
| **Teleport** | Landmarks, named bookmarks, safe ground/water landing | Missing; coordinate entry and undo already exist |
| **Input / runners** | WASD pass-through while menu is open | Missing; menu input-device selection and runner-aware hotkeys exist |
| **Controllers** | SDL3 multi-controller backend and dynamic glyphs | Partial: current pad and DualSense support exists; SDL3 backend does not |
| **Extensibility** | `.asi` Addon API | Missing; fault circuit breaker exists |
| **UX / QA** | Custom `.ini` themes, offline simulator | Missing; `selftest.run` and local conflict tests exist |

---

## 3. Shared Kerosene + Chiev VI Features: Current Gaps

- **NPCs:** full NPC Inspector/3D marker; 20 saved-person slots are implemented, but freeze/clone and advanced gang-war, zombie and survival modes remain missing. Nearby actions and basic bodyguard orders already exist.
- **Animations:** the 1,424-scenario catalog is generated and included; the full experience still needs live validation.
- **World & Police:** map reveal and six-star lock are implemented. Lock Cash/Bank and persistent Keep Area Clear remain gaps; mission-ped preservation by the one-shot Clear Area action is unverified.
- **Vehicles:** No Key Needed and Infinite Fuel exist. Police siren is implemented by fitting the four shared siren parts; the game horn should activate it, but this build still needs live validation. Vehicle Dash/Side jump now use the build-verified forward-vector and velocity natives; live behavior is unverified. Speedometer currently has `km/h` and `mph`, but not `m/s` or peak speed.
- **Player & Time:** Move Rate, emotes, Ghost mode, teleport undo/coordinates, minute/PC clock, game speed, rain/wind and lightning are implemented. Snow and the complete weather catalog are missing.

### Status note (2026-12-13)

The earlier map listed several features as missing even though rows 241-285 now implement them. Read this section as a source comparison, not proof of runtime behavior. Spawn fix commit `e7f0a87` is on PR #5 but is not installed or live-tested.

---

## 4. Vidi Vice Exclusives to Preserve (Neither Kerosene nor Chiev VI Have)

1. **Prone & Firing While Prone (`core/src/prone.rs`) + standalone VISE plugin (`vise-plugin/prone-firing.asi`)** — unique to Vidi Vice.
2. **Mission Skip Checkpoint / Auto-Skip on Fail / Skip Cutscenes (`core/src/mission.rs`)** — marked `N/A` in Kerosene.
3. **Hide Game HUD (`core/src/toggles.rs`)** — marked `N/A` in Kerosene.
4. **Autopilot to Waypoint & Owned Garage Vehicle Management (`core/src/garage.rs`)**.
5. **4 Complete In-Menu Languages** (`en`, `ru`, `tr`, `zh-CN`, vs. `en-US` + `zh-CN` in Kerosene).
6. **Zero-Runtime-Dependency Static Rust 2024 DLLs** (`worldsmith.dll` + `worldsmith_core.dll`).
