# Vidi Vice behavior specifications

This directory is the acceptance index for the current codebase. The seven specs cover all twelve root menu areas and the build/integration boundaries. Detailed upstream inventories remain in `docs/`; do not duplicate their hundreds of rows here. Each spec states intended behavior and the evidence still required.

## Current specs

| ID | Domain | Status at source checkpoint | Spec | Detailed references |
| --- | --- | --- | --- | --- |
| `VV-SPEC-001` | Menu, navigation, input, appearance, translations | Unit verified; live UI pending | [Menu and input](SPEC-001-menu-input.md) | `docs/MENU_ORDER_AUDIT.md`, `docs/CONFLICT_AUDIT.md` |
| `VV-SPEC-002` | Player, world, map, time, police, teleport | Unit verified in covered paths; live effects pending | [Player and world](SPEC-002-player-world.md) | `docs/CHIEV_VI_GAP_MAP.md`, `docs/CONFLICT_AUDIT.md` |
| `VV-SPEC-003` | Character editor, wardrobe, people and spawn | Unit verified in covered paths; live effects pending | [Character and people](SPEC-003-character-people.md) | `docs/CHIEV_VI_GAP_MAP.md`, `docs/DYNAMIC_CATALOG_AUDIT.md` |
| `VV-SPEC-004` | Vehicle catalog, garage, tuning and autodrive | Unit verified in covered paths; live effects pending | [Vehicles](SPEC-004-vehicles.md) | `docs/VEHICLE_AUTODRIVE_VERIFICATION.md`, `docs/KEROSENE_PARITY.md` |
| `VV-SPEC-005` | Optional VISE/Spotify integration | Source implemented; host runtime pending | [Extension and Spotify](SPEC-005-extension-spotify.md) | `docs/SPOTIFY_RADIO.md` |
| `VV-SPEC-006` | Build, package, install, update and uninstall | Source/build verified; actual launcher install is separate | [Build and install](SPEC-006-build-install.md) | `docs/INSTALL.md`, `docs/CONFLICT_AUDIT.md` |
| `VV-SPEC-007` | Weapons, economy, story actions, camera and HUD | Source/unit coverage varies by feature; runtime pending | [Weapons and presentation](SPEC-007-weapons-camera-story-money.md) | `README.md`, `core/src/menu.rs`, `core/src/toggles.rs` |

Statuses are checkpoints, not guarantees for later commits. Check current source, matching test output, and the newest verification record before relying on them. `Runtime verified` requires an actual target build/game run with captured evidence.

## Source-of-truth and change protocol

- `AGENTS.md` defines repository-wide constraints; [`docs/PROJECT_SYSTEM.md`](../docs/PROJECT_SYSTEM.md) defines the workflow.
- A feature spec owns acceptance criteria. `ROADMAP.md` owns priority, not detailed behavior. `HANDOFF.md` owns only the next resume point.
- Update the relevant spec and its status in the same change as implementation. Update the index when adding, replacing, or completing a spec.
- Trace each criterion to an automated test, a manual/runtime scenario, or explicitly mark it unverified. Never infer runtime completion from compilation or upstream parity counts.
- Specs use English canonical identifiers and prose to match repository docs. User-facing summaries remain available in both README languages.

## Authoring template

Start from [`TEMPLATE.md`](TEMPLATE.md). Use one spec per cohesive user-visible domain or integration boundary. Split a spec when different owners or proof environments would otherwise make its status ambiguous.
