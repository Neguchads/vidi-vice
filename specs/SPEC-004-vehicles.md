# VV-SPEC-004 — Vehicles, garage, tuning, and autodrive

## Metadata

- **Status:** Unit verified in covered paths; live effects pending
- **Updated:** 2026-12-19
- **Owner:** `core/src/car.rs`, `core/src/garage.rs`, `core/src/spawn.rs`, vehicle menu paths in `core/src/menu.rs`
- **Target:** Windows x64, build `1.0.2.1`, story mode
- **Supersedes:** none

## Goal

Let players find, spawn, store, customize, and drive vehicles with bounded settings, correct vehicle-class routing, and reversible changes where the feature offers restore.

## Scope and non-goals

- Includes runtime vehicle catalog/quick-pick, spawn preferences, garage ownership/call/copy, tuning, RGB nearest-catalog paint, variants, controls, and autodrive modes.
- Do not add static game vehicle/item tables. Catalog membership and labels must come from runtime or explicitly external user-supplied data.
- A source test for vector/speed/task selection does not prove vehicle physics, collision avoidance, or mission compatibility.

## Current source map

| Responsibility | Source entry point | Existing test/evidence |
| --- | --- | --- |
| Autodrive, speed, route and class decisions | `core/src/car.rs` | `car::tests` for mode, speed, target, class and stuck recovery |
| Runtime vehicle catalog, parts, paint and spawn | `core/src/spawn.rs`, `core/src/menu.rs` | catalog, fit, paint and bounds tests |
| Stored/called vehicle records | `core/src/garage.rs` | garage ownership/selection tests |

## Acceptance criteria

### AC-010 — Correct vehicle selection and reversible garage actions

- **Given:** runtime catalog entries and a disposable free-roam garage state.
- **When:** quick-pick/spawn, claim, call, copy-to-free-slot and remove actions are used.
- **Then:** the selected runtime model is used; occupied slots are not overwritten; failed actions leave existing records intact; removal targets only the intended spawned/owned vehicle.
- **Proof:** `cargo test --release --locked garage::tests` and spawn/catalog tests; live action sequence with garage state recorded before and after.
- **Status:** automated logic exists; actual game persistence pending.

### AC-011 — Tuning and paint controls

- **Given:** a supported current vehicle and known initial settings.
- **When:** a bounded tuning control or RGB paint channel is changed and restored.
- **Then:** the selected vehicle receives the intended upgrade/nearest runtime paint; restore returns to the captured original; invalid or missing catalog data does not write a guessed index.
- **Proof:** relevant `spawn::tests`/`car::tests`; live channel-change/apply/restore scenario per family.
- **Status:** covered source tests pass; runtime effect pending.

### AC-012 — Autodrive routes by class and mode

- **Given:** a road vehicle, boat, helicopter, or plane in free roam and a valid waypoint/partner where required.
- **When:** waypoint, police-evasion, or wander mode starts in Solo, Ghost, or Partner mode.
- **Then:** an appropriate task is selected for the vehicle class; speed/style match configured bounds; Partner requires the partner ped and seats the player as specified; stop/cancel relinquishes tasks; stuck recovery obeys its timeout/cooldown.
- **Proof:** `cargo test --release --locked car::tests` plus live scenario for each vehicle class/mode and fresh logs.
- **Status:** decision logic is unit tested; all driving behavior remains unverified in-game.

## Failure and recovery behavior

Reject a missing model, invalid garage slot, unavailable partner, invalid route, or unsupported class without replacing unrelated state. Keep native parameter assumptions tied to the supported build and documented source.

## Dependencies and references

See `docs/VEHICLE_AUTODRIVE_VERIFICATION.md`, `docs/KEROSENE_PARITY.md`, `docs/CHIEV_VI_GAP_MAP.md`, and vehicle decisions in `docs/DECISIONS.md`.
