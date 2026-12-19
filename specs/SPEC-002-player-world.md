# VV-SPEC-002 — Player, world, map, time, and teleport

## Metadata

- **Status:** Unit verified in covered paths; live effects pending
- **Updated:** 2026-12-19
- **Owner:** `core/src/player.rs`, `core/src/gaps.rs`, `core/src/mapfog.rs`, `core/src/world.rs`, `core/src/weather_catalog.rs`, `core/src/weatherfix.rs`, `core/src/toggles.rs`, `core/src/heat.rs`
- **Target:** Windows x64, build `1.0.2.1`, story mode
- **Supersedes:** none

## Goal

Provide reversible player/world controls and clear map/time/teleport actions while refusing unsafe or mismatched game-memory writes.

## Scope and non-goals

- Includes player protections/movement/effects, map fog, ESP/blips, traffic/world controls, weather/time, police heat/identity, coordinates, teleport history/undo.
- Includes exact build/signature guards and restoration of values still owned by the mod.
- Does not promise interaction with every mission, third-party hook, or dynamic scene. Save-mutating features require a disposable state and explicit pre-test backup.

## Current source map

| Responsibility | Source entry point | Existing test/evidence |
| --- | --- | --- |
| Map fog planning, patch ownership and restore | `core/src/mapfog.rs` | `mapfog::tests` guards/signature/restore planning |
| Player and world actions | `core/src/gaps.rs`, `core/src/player.rs` | module tests and menu action coverage |
| Toggle restoration | `core/src/toggles.rs` | state/restore tests |
| Wanted/identity control | `core/src/heat.rs` | layout, ownership, and restore tests |

## Acceptance criteria

### AC-004 — Reveal and restore map

- **Given:** a fresh supported-build session with default map fog and no competing hook.
- **When:** the user turns `World → Map & ESP → Reveal map` on, then off, then repeats across a story transition.
- **Then:** the complete intended map becomes visible; disabling restores the original fog/render state without overwriting values another system changed; unsupported signatures produce no write and a clear diagnostic.
- **Proof:** focused `cargo test --release --locked mapfog::tests` plus before/on/off/transition live captures and fresh loader logs tied to the tested DLL SHA-256.
- **Status:** guarded source implementation and pure tests exist. A prior grid-based implementation failed to reveal the map in a user test; the current replacement has no live proof and is not accepted as working yet.

### AC-005 — Reversible player/world toggles

- **Given:** a supported free-roam state with each feature initially off.
- **When:** representative protections, movement/effects, weather/time, police, ESP and world controls are toggled and disabled.
- **Then:** each action affects the intended player/world property and returns owned state on disable/close; failed preconditions leave state unchanged and log the reason.
- **Proof:** focused Rust module tests plus one live scenario per effect family; capture initial/changed/restored state.
- **Status:** covered logic has automated tests; runtime effects pending.

### AC-006 — Teleport and undo

- **Given:** a saved location or waypoint in a disposable free-roam session.
- **When:** the player teleports and selects undo.
- **Then:** the player reaches the requested target and undo returns to the pre-teleport position without changing unrelated save data.
- **Proof:** teleport unit tests and live coordinate/waypoint/undo scenario with save backup.
- **Status:** source tests exist; runtime unverified.

## Failure and recovery behavior

On unknown build signatures, missing memory, invalid coordinates, or unavailable natives, do not write partial state. Restore only bytes/fields that still match the value written by this mod. Record expected and observed values without logging personal data.

## Dependencies and references

See `docs/CONFLICT_AUDIT.md`, `docs/CHIEV_VI_GAP_MAP.md`, and the `world.revealmap`/`world.revealfog` rows there. Upstream mapping is not runtime proof.
