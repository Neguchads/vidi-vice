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
  <a href="docs/DECISIONS.md"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/feature-architecture-qa-dark.svg"><img src="docs/assets/readme/feature-architecture-qa.svg" alt="Rust Architecture and QA — byte-checked RVAs, 4 languages, locked tests" width="49%"></picture></a>
</p>

<details>
<summary>Full feature reference (text)</summary>

| Area | Highlights |
| --- | --- |
| **Character & body** | Native Character Editor (55 body controls, 30 face sculpt bones, height scale, compare toggle, 5 presets), lead switch, playable characters (Vicki, Mandy, nearest), outfit controls, chest & butt jiggle physics |
| **Player & combat** | Prone & firing while prone, invincible, damage proofs, infinite stamina, focus slow-mo, fast run, strength, no ragdoll, noclip, fly, heal, armor |
| **Weapons** | Give all weapons, infinite ammo / reserve ammo, no reload, fire & explosive bullets, weapons anywhere |
| **Vehicles** | Spawn by class & search, claim & garage management, repair, flip, max upgrades, boost, autopilot to waypoint (with Evade police & anti-stuck), liveries, clean/filthy |
| **World & people** | ESP, enemy map blips, weather, time of day, slow motion, traffic/ped controls, riot, bodyguards, saved people, prop & building spawner, go to last saved position |
| **Police & story** | Clear wanted, wanted +1, never wanted, suspect stars, skip checkpoint, auto-skip on fail, skip cutscenes |
| **Menu & languages** | Built-in search with synonyms, controller support (including DualSense extra buttons), English, Russian, Turkish, Simplified Chinese (+ PT-BR in PR #4) |

</details>

---

## Character Editor

Open **Character & body -> Character editor** in the menu (`F8`, or hold `RB` + press `D-pad left` on a controller).

- **Body size (`0.94`–`1.25`):** Flicker-free 4-matrix height scaling with a fixed adult floor (`0.942`).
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
| Character Editor (body controls, size, face sculpt, presets) | **Ported** in `core/src/character_editor.rs` |
| Prone & firing while prone + VISE plugin | **Exclusive** to Vidi Vice (`core/src/prone.rs`, `vise-plugin/`) |
| Runtime wardrobe/tattoo browser, ped look collection | Planned (requires runtime memory enumeration per Rule 2) |
| Player emotes, scenario animations, hop/jump, player-status editor, world controls | **Ported** in `core/src/gaps.rs` and the Animations section (see the PR #5 note below) |
| Vehicle stunts, squad tactics, WCUT gameplay | Mapped in [docs/CHIEV_VI_GAP_MAP.md](docs/CHIEV_VI_GAP_MAP.md) |

> **On PR #5 (built, pending a live in-game test):** menu input-device selection (Auto / keyboard-mouse / controller, with the open key always working on both), player stunts and emotes, a player-status editor (health, armour, move rate, accuracy), police rows (six stars held, disable wanted level), vehicle rows (hop, big jump, no key needed), undo last teleport and manual coordinates, and world rows (reveal map, game speed, rain, wind). Hash-checked against the game's native table; runtime behaviour still needs the user's in-game check.

---

## Install

See the full [Easy Install & Uninstall Guide](docs/INSTALL.md) (Vodka, Larp, Darner, VIctory) or follow the quick steps:

1. Close the game.
2. Run the installer for the package you have: `tools\install.cmd "<launcher-folder>"` from this repository, or `Install.cmd "<launcher-folder>"` from the release folder. Manual copy: release package has only `worldsmith.dll` (the core is embedded); a source build also has `worldsmith_core.dll` for `<launcher>\mods\worldsmith\`.
3. Start the game. To remove, run `tools\uninstall.cmd "<launcher-folder>"` from this repository or `Uninstall.cmd` from the release folder, or delete the installed mod DLL(s).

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

- [docs/INTEGRATION_BLUEPRINT.md](docs/INTEGRATION_BLUEPRINT.md) — Unified architecture, background logger, conflict guard & 7-phase roadmap
- [docs/CHIEV_VI_GAP_MAP.md](docs/CHIEV_VI_GAP_MAP.md) — Feature comparison with Chiev VI
- [docs/KEROSENE_GAP_MAP.md](docs/KEROSENE_GAP_MAP.md) — Feature comparison with Kerosene (MIT)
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
