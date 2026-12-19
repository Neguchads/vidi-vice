# VV-SPEC-003 — Character editor, wardrobe, people, and spawn

## Metadata

- **Status:** Unit verified in covered paths; live effects pending
- **Updated:** 2026-12-19
- **Owner:** `core/src/character_editor.rs`, `core/src/outfit.rs`, `core/src/people.rs`, `core/src/scriptthread.rs`
- **Target:** Windows x64, build `1.0.2.1`, story mode
- **Supersedes:** none

## Goal

Offer bounded character adjustments and useful nearby-person/spawn controls while preserving valid character state, avoiding unintended save changes, and running game-native work only in the correct script-thread context.

## Scope and non-goals

- Includes body/face controls, adult bounds, presets/compare/reset, arm length, runtime clothing/tattoo browsing, same-model outfit copy/restore, ped catalog, saved people and bodyguards.
- Runtime wardrobe enumeration is read-only until a callback-safe application path is proven. Outfit copy does not change model/face and only accepts the same model.
- Optional Skills & gym is a separate opt-in build feature and changes the save; test it only with a disposable backed-up save.

## Current source map

| Responsibility | Source entry point | Existing test/evidence |
| --- | --- | --- |
| Bounded body/face edits and presets | `core/src/character_editor.rs` | `character_editor::tests` bounds, reset, serialization, and math |
| Runtime clothes/catalog and outfit restore | `core/src/outfit.rs` | outfit/catalog safety tests; live memory access pending |
| Spawn, saved people and bodyguards | `core/src/people.rs` | people/spawn tests |
| Native script-thread ownership | `core/src/scriptthread.rs` | elected-thread gate and dispatch tests |

## Acceptance criteria

### AC-007 — Bounded editor and reversible reset

- **Given:** a supported adult character and a backed-up disposable save.
- **When:** body size, named body/face sliders, arm length, presets and compare/reset are used.
- **Then:** values remain within documented adult bounds, zero/reset restores the baseline, saved presets round-trip, and unrelated body/face values remain unchanged.
- **Proof:** `cargo test --release --locked character_editor::tests`; live before/after/reset captures plus reload/preset check.
- **Status:** logic/bounds/serialization are unit tested; live deformation and restoration pending.

### AC-008 — Safe wardrobe and outfit workflow

- **Given:** a runtime-loaded catalog and two nearby characters.
- **When:** the browser enumerates clothing/tattoo entries or same-model outfit copy/restore runs.
- **Then:** displayed catalog entries come from runtime data; browse/selection does not mutate inventory; copy rejects a different model; restore reapplies the saved same-session outfit.
- **Proof:** catalog and outfit tests; live same-model/different-model/recovery scenarios with logs.
- **Status:** source behavior is partial; catalog visibility and copy/restore live behavior pending.

### AC-009 — Spawn actions use the game script thread

- **Given:** the game script thread is elected and a valid selected ped model exists.
- **When:** normal, enemy, or bodyguard spawn is requested.
- **Then:** native task inspection/spawn runs on the elected script thread, group count is bounded, and invalid/cancelled requests do not spawn partial groups.
- **Proof:** dispatch and spawn tests; live test for normal/enemy/bodyguard with a fresh log confirming thread context.
- **Status:** the bodyguard thread guard exists in source; live spawning pending.

## Failure and recovery behavior

Clamp unsupported values before writes. Do not apply across model types or persist transient restore snapshots. If game state/thread ownership is unavailable, defer or reject the action with a diagnostic rather than calling natives from a worker.

## Dependencies and references

See `docs/CHIEV_VI_GAP_MAP.md`, `docs/DYNAMIC_CATALOG_AUDIT.md`, and `docs/DECISIONS.md` for detailed evidence and design decisions.
