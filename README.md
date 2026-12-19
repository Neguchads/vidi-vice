# Vidi Vice

<p align="center">
  <img src="docs/assets/readme/hero.svg" width="100%" alt="Vidi Vice — Story-mode mod menu and character editor">
</p>

<p align="center">
  <a href="https://github.com/Neguchads/vidi-vice/actions/workflows/ci.yml"><img src="https://github.com/Neguchads/vidi-vice/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/Rust-2024%20Edition-dea584?style=for-the-badge" alt="Rust 2024">
  <img src="https://img.shields.io/badge/Scope-Story%20Mode%20Only-166534?style=for-the-badge" alt="Story mode only">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-8b2c43?style=for-the-badge" alt="GPL-3.0-or-later"></a>
  <a href="README.pt-BR.md"><img src="docs/assets/readme/language-ptbr.svg" alt="Ler em Português (Brasil)" height="28"></a>
</p>

Independent, open-source story-mode mod menu for build `1.0.2.1` written in Rust 2024. Built on **worldsmith by worldsmithh** and Zyder's **prone &amp; firing while prone** edition, now expanded with a native **Character Editor** ported from **Chiev VI** and **Modmee Character Editor**.

<p align="center"><a href="https://github.com/Neguchads/vidi-vice/releases/tag/v0.1.0-beta.1"><strong>Download preview release: v0.1.0-beta.1</strong></a></p>

> **Preview status:** the release package and local build checks are verified; feature behavior in the game is still awaiting live validation. Read the [release notes](release/v0.1.0-beta.1/RELEASE-NOTES.md) before installing.

> **Current review:** PR [#7](https://github.com/Neguchads/vidi-vice/pull/7) contains the consolidated source. Static review found no concrete collision against `development`; submenu/config coverage gaps and live behavior are documented in the [conflict audit](docs/CONFLICT_AUDIT.md). The PR remains open until the in-game and CI evidence is available.

[Features](#features) · [Character Editor](#character-editor) · [Chiev VI Parity Map](#chiev-vi-parity-map) · [Install](#install) · [How to build](#how-to-build) · [Documentation](#documentation) · [Credits and license](#credits-and-license)

> [!IMPORTANT]
> **Story mode only · No game files.** Per repository policy, zero game files, assets, dumps, or static item tables are stored here. You supply your own legally obtained copy of the game (build `1.0.2.1` on Windows x64).

---

## Features

<p align="center">
  <a href="#character-editor"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/feature-character-editor-dark.svg"><img src="docs/assets/readme/feature-character-editor.svg" alt="Character Editor — 55 body controls, 30 face bones, height scale, presets, adult bounds" width="49%"></picture></a>
  <a href="#prone-and-vise-plugin"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/feature-prone-combat-dark.svg"><img src="docs/assets/readme/feature-prone-combat.svg" alt="Prone and Combat — lie down, crawl, fire while prone, god mode, focus slow-mo" width="49%"></picture></a>
</p>
<p align="center">
  <a href="docs/CHIEV_VI_GAP_MAP.md"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/feature-world-vehicles-dark.svg"><img src="docs/assets/readme/feature-world-vehicles.svg" alt="World and Vehicles — garage, autopilot, tuning, ESP, enemy blips, bodyguards" width="49%"></picture></a>
  <a href="docs/DECISIONS.md"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/feature-architecture-qa-dark.svg"><img src="docs/assets/readme/feature-architecture-qa.svg" alt="Rust Architecture and QA — byte-checked RVAs, 5 languages, locked tests" width="49%"></picture></a>
</p>

<details>
<summary>Complete menu and feature reference</summary>

The table maps the twelve top-level pages and their current source features. The menu is implemented for build `1.0.2.1`; in-game behavior is still pending live validation. Some catalog pages populate from the game at runtime.

| Menu page / submenus | Functions in the current source |
| --- | --- |
| **Player** — Damage proofs, Movement, Player effects, Prone | Invincibility; bullet/fire/explosion/fall/stagger protection; health, armor, fast regeneration, stamina and both focus meters; fast run, super jump, fly/jetpack and noclip; ghost/no gravity; emotes, player-status controls and protection from vehicle ejection; prone and firing while prone. |
| **Weapons** — Bullets | Give the full weapon set; refill or empty ammunition; infinite clip/reserve ammo; no reload; fire and explosive ammunition; weapons anywhere. |
| **Vehicles** — My vehicles, Vehicle tuning, Vehicle looks, Controls, Vehicle spawn preferences | Spawn/search and quick-pick by class; bring, claim, lock, call from garage, copy to a free garage, and remove owned or spawned vehicles; spawn-inside, tracker, replacement and spawn-limit preferences; repair, clean, flip, refuel, upgrades, nitrous, engine power, top speed, brake power, grip/downforce, jump, invincibility, infinite fuel, bulletproof tyres and auto-repair; RGB paint, presets, live apply and restore; random/next vehicle looks and upgrades; siren, engine, lights/doors/hazards, speedometer, no-key and vehicle gravity; autodrive to waypoint, police evasion or wander, solo/ghost/partner driver modes and vehicle-specific routes. |
| **Character & body** — Playable characters, Clothes, Body, Character editor | Switch Jason/Lucia or selected playable characters; browse runtime clothing/tattoo entries; cycle/remove/restore clothes; copy and restore a nearby same-model outfit; 55 named body controls, body-size scale, arm length, 30 face-bone sliders, compare, randomize, reset and five presets; chest/butt physics. Skills & gym is an opt-in build feature and changes the save. |
| **People** — Animations, Ped spawner | Spawn people, enemies, copies and bodyguards; quick-pick characters/animals, choose a model and squad count; dismiss guards and remove their clothes; play as or return from a nearby person; use 20 saved-person slots; browse 1,424 scenario animations; nearby-ped actions, kill/clear-area actions and relationship controls. |
| **World** — Traffic, Spawn, Map & ESP, Weather & time | Traffic/pedestrian population, riot and anyone-can-die controls; spawn props/buildings; ESP and enemy map blips; reveal/restore map fog; nuke a waypoint or clear an area; coordinates and teleport undo; time/weather selection, seasonal groups and guarded stuck-weather recovery. |
| **Police** | Clear wanted/heat; change wanted level and suspect stars; disable wanted level; clear clothing, appearance or vehicle identity and toggle those identity markers. |
| **Teleport** — Coordinates | Teleport to waypoint, mission objective, last saved position or coordinates; move forward/up; save and use ten positions; undo the last teleport. |
| **Money & Jason & Lucia** — Money | Fill wallet/bank, empty bank, give cash; set relationship status and character criminal-profile values. |
| **Story** | Skip checkpoint, auto-skip a failed checkpoint and skip cutscenes. |
| **Camera & GUI** | First-person view and free camera/FOV; hide HUD; see-through player; remove black bars; vignette controls; clean recording display and seasonal banner effects. |
| **Menu** — Keys, Key Bindings, Favorites, Appearance | Search menu and supported runtime catalogs; persistent favorites for pages/actions and supported catalog items, groups and vehicle variants; language and input-device selection; menu position/popups; keyboard/controller menu and row bindings with duplicate/reserved-input checks; theme, opacity and font controls; reset or unload controls. Languages: English, Brazilian Portuguese, Russian, Turkish and Simplified Chinese. |

</details>

The full submenu tree also includes body-region sliders, face-sculpt regions, character presets/editor tools, current vehicle parts, saved vehicle builds, weather-type groups (Main List, Classic, Winter, Spring, Summer, Autumn, Mission), and Fix Game Weather. See the [row-by-row Chiev VI source crosswalk](docs/CHIEV_VI_STATIC_CROSSWALK.md) for action mappings and differences; it distinguishes source wiring from runtime proof.

## Menu screenshots

<p align="center">
  <a href="docs/assets/readme/screenshots/player-menu.png"><img src="docs/assets/readme/screenshots/player-menu.png" width="32%" alt="Vidi Vice player menu with the neon panorama header and dark panel"></a>
  <a href="docs/assets/readme/screenshots/appearance-settings.png"><img src="docs/assets/readme/screenshots/appearance-settings.png" width="32%" alt="Appearance settings for theme, panel opacity and menu font"></a>
  <a href="docs/assets/readme/screenshots/vehicle-menu.png"><img src="docs/assets/readme/screenshots/vehicle-menu.png" width="32%" alt="Vidi Vice vehicle menu sections"></a>
</p>

<p align="center"><sub>Rendered menu previews from the project UI capture harness, not screenshots of live gameplay. In-game appearance is still awaiting validation.</sub></p>

**Autodrive:** `Vehicles -> My vehicles -> Autodrive` groups destination, style, speed, driver and start/stop. The last speed choice uses the vehicle's estimated maximum without adding a mod-imposed cap. Partner mode requires the partner ped and puts the player in the front passenger seat. Boats, helicopters and planes get class-specific waypoint tasks. Aggressive mode does not request deliberate oncoming driving and uses lower driver aggression than the old profile. These behaviors still need in-game verification; see [the verification record](docs/VEHICLE_AUTODRIVE_VERIFICATION.md).

---

## Character Editor

Open **Character & body -> Character editor** in the menu (`F8`, or hold `RB` + press `D-pad left` on a controller).

- **Body size (`0.94`–`1.25`):** Flicker-free 4-matrix height scaling with a fixed adult floor (`0.942`).
- **Arm length (`0`–`10 cm`):** Axial extension across upper-arm, forearm and hand bones, in `0.5 cm` steps. Saved with profiles and cleared by *Reset body sliders*. Runtime deformation and restoration still need in-game verification.
- **Overall macro sliders:** Adjust all 12 body fat controls or all 14 muscle controls together.
- **36 granular body sliders (55 named controls):** Organized into 7 regions (*Chest*, *Belly & waist*, *Hips & butt*, *Legs*, *Arms & shoulders*, *Back*, *Neck & head*). Paired controls map positive values to "more" and negative values to "less".
- **30 face sculpt bone sliders:** Modifies head, jaw, chin, cheeks, eyes, ears, teeth, and neck bones via a byte-checked skeleton pose detour (`vmhook`), with fixed adult head (`<= 0.10`) and eye (`<= 0.12`) caps.
- **Workflow tools:** *Compare: before / after* toggle, *Randomize body*, *Randomize face*, *Reset* actions, and 5 persistent preset slots saved to `character_editor.txt` beside `settings.txt`.

> [!NOTE]
> Live in-game verification of the Character Editor on build `1.0.2.1` is pending; all Rust logic, bounds, serialization, and translation gates pass in automated tests.

---

## Chiev VI Parity Map

We mapped every feature of [Lechefdev/chiev-vi](https://github.com/Lechefdev/chiev-vi) against Vidi Vice in [docs/CHIEV_VI_GAP_MAP.md](docs/CHIEV_VI_GAP_MAP.md):

| Domain | Status in Vidi Vice |
| --- | --- |
| Character Editor (body controls, size, arm length, face sculpt, presets) | **Ported in source** in `core/src/character_editor.rs`; live deformation not yet verified |
| Prone & firing while prone + VISE plugin | **Exclusive** to Vidi Vice (`core/src/prone.rs`, `vise-plugin/`) |
| Runtime wardrobe/tattoo browser | Implemented in source via loaded runtime catalog; live-game verification pending |
| Player emotes/status, world controls, coordinates and teleport undo | **Ported** in `core/src/gaps.rs` |
| Vehicle autopilot modes/speed, no-key, weather and bodyguard orders | **Ported in part**; remaining differences are in [docs/CHIEV_VI_GAP_MAP.md](docs/CHIEV_VI_GAP_MAP.md) |

> **Spawn-thread fix (`e7f0a87`, included in PR #7):** task availability is checked on a game script thread, not the menu worker. The `Person` catalog selection feeds both `Spawn person` and `Spawn bodyguards`. Live spawn validation is pending.

---

## Install

See the full [Easy Install & Uninstall Guide](docs/INSTALL.md) (Vodka, Larp, Darner, VIctory) or follow the quick steps:

1. Close the game and launcher.
2. Run `tools\install.cmd "<launcher-folder>"` from this repository, or `Install.cmd "<launcher-folder>"` from the release folder. The installer checks the game/launcher are closed, backs up existing mod DLLs, copies the release or source-build files, and verifies their SHA-256 hashes. Without an argument, it lists supported launchers and lets you choose or paste a Vodka/custom folder.
3. Release packages contain `worldsmith.dll` with the core embedded; source builds also install `worldsmith_core.dll` under `<launcher>\mods\worldsmith\`.
4. Start the game. To remove, run `tools\uninstall.cmd "<launcher-folder>"` from this repository or `Uninstall.cmd` from the release folder, or delete the installed mod DLL(s). Settings and saves are kept.

### Controls

- **Open menu:** `F8` (controller: hold `RB` + press `D-pad left`)
- **Navigate:** Arrow keys / Numpad (`8/2/4/6/5`) or controller D-pad; `Left / Right` adjusts sliders
- **Act on prompt:** `F6`
- **Emergency reset:** `Ctrl + Shift + F8` (or hold `B` while the controller drives the menu) closes a stuck menu, cancels the running action, and gives controls back
- **Prone:** `F3` (controller: `Cross (A) + L3`, configurable in **Player -> Prone**)

<a id="prone-and-vise-plugin"></a>

### Also as a VISE plugin

Prone and firing while prone is also available standalone for VISE (`prone-firing.asi`) in [`vise-plugin/`](vise-plugin/README.md). Do not load `prone-firing.asi` and this menu at the same time; the second one to load steps aside and logs it.

---

## How to build

Requires **Windows x64** and **Rust stable** (Edition 2024). `.cargo/config.toml` passes `+crt-static` for MSVC.

```powershell
cargo test --release --locked
cargo build --release --locked
```

Outputs:
- `target\release\worldsmith.dll` (loader)
- `target\release\worldsmith_core.dll` (menu core; loaded from `worldsmith\worldsmith_core.dll`)

---

## Documentation

- [docs/INDEX.md](docs/INDEX.md) — Documentation map and evidence boundaries
- [specs/INDEX.md](specs/INDEX.md) — Feature specifications, acceptance criteria, and proof status
- [docs/PROJECT_SYSTEM.md](docs/PROJECT_SYSTEM.md) — Development, worktree, verification, and handoff workflow
- [docs/INTEGRATION_BLUEPRINT.md](docs/INTEGRATION_BLUEPRINT.md) — Unified architecture, background logger, conflict guard & 7-phase roadmap
- [docs/CHIEV_VI_GAP_MAP.md](docs/CHIEV_VI_GAP_MAP.md) — Feature comparison with Chiev VI
- [docs/KEROSENE_PARITY.md](docs/KEROSENE_PARITY.md) — Current Kerosene-first feature inventory and port plan
- [docs/KEROSENE_GAP_MAP.md](docs/KEROSENE_GAP_MAP.md) — Historical comparison with Kerosene (MIT)
- [docs/SPOTIFY_RADIO.md](docs/SPOTIFY_RADIO.md) — Optional VISE host integration status and limits
- [docs/CONFLICT_AUDIT.md](docs/CONFLICT_AUDIT.md) — Code conflict audit, automated guard coverage, and remaining proof gaps
- [docs/CHIEV_VI_STATIC_CROSSWALK.md](docs/CHIEV_VI_STATIC_CROSSWALK.md) — Detailed menu/source mapping
- [ROADMAP.md](ROADMAP.md) — Completed work and next parity phases
- [HANDOFF.md](HANDOFF.md) — Technical state, RVAs, verification scope, and next steps
- [docs/DECISIONS.md](docs/DECISIONS.md) — Architecture decisions and reversal conditions
- [CONTRIBUTING.md](CONTRIBUTING.md) — Translation and contribution workflow
- [NOTICE.md](NOTICE.md) · [UPSTREAM-README.md](UPSTREAM-README.md)

---

## Logs and crash reports

The core writes to `vidi-vice.log`, rotating the prior file to `vidi-vice.prev.log` at 2 MiB. Rust panics caught by the mod's guards, worker, or keyboard hook are also written and urgently flushed to `vidi-vice-crash.log` (rotation: `vidi-vice-crash.prev.log`).

Both files are placed in the mod data directory (normally `%LOCALAPPDATA%/worldsmith`, or the path set by `WORLDSMITH_DATA_DIR`). User-profile paths are redacted. The loader keeps its own `worldsmith.log` for startup/load errors. This logger does not intercept native access violations or GPU device removal; check the host/runtime crash log for those.

## Credits and license

Licensed under **GPL-3.0-or-later** ([LICENSE](LICENSE)), with section 7(b) attribution preservation ([NOTICE.md](NOTICE.md)):

- **worldsmith by worldsmithh** (<https://github.com/worldsmithh/WorldSmithTrainerVI>) — core menu, loader, signatures, and runtime framework
- **Cavs** — banner, logo, and menu theme art
- **Zyder** (<https://github.com/Zyder99/worldsmith-prone-firing>) — prone and firing while prone edition & VISE plugin
- **Chiev VI** (<https://github.com/Lechefdev/chiev-vi>, GPL-3.0-or-later) — trainer reference, stat/ammo methods, and Character Editor integration
- **Modmee Character Editor** (<https://github.com/Modmee/modmee-character-editor>, GPL-3.0-or-later) — body control slider UX, 4-matrix size scaling, and bone face sculpting
- **KLVS and Z-ROX** (GPL-3.0-or-later, section 7(b)) — MetaPed body-control store chain, `SetFloatParam`, and bone-id lookup
- **SixNG by holdmysocks / OpenVI by TheoBIET** (GPL-3.0) — named body-control labels and hashes
- **Kerosene / ACDevkit** (MIT) and **OpenRAGE** (MIT) — research references for vehicle handling, wardrobe, map blips, weather, and related runtime behavior; feature-specific upstream contributors are named in [NOTICE.md](NOTICE.md)
- **VISE / letilav0** (MIT) — native/ABI references for vehicle classes, wardrobe, and the optional VISE 1.1 Spotify host
- **Larp / larpcity** (GPL-3.0) — controller-menu layout reference
- **Chiev VI NativeDB** (CC BY 4.0) — corroborating native-hash reference
- **Gamen0ut, nvianin, akarakalp, Marek-Codex, TRYINGTHINGSYO, and menger288** — upstream feature research/implementation credits, with issue/PR context preserved in [NOTICE.md](NOTICE.md)

The Vidi Vice header panorama is separate artwork; its redistribution in this release was authorized by the project owner. The software license does not relicense the artwork. See [NOTICE.md](NOTICE.md) for the full attribution and license record.
