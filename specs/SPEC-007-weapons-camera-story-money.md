# VV-SPEC-007 — Weapons, economy, story actions, and presentation

## Metadata

- **Status:** Source implemented; feature-level runtime proof pending
- **Updated:** 2026-12-19
- **Owner:** `core/src/menu.rs`, `core/src/gaps.rs`, `core/src/toggles.rs`, `core/src/wallet.rs`, `core/src/prone.rs`
- **Target:** Windows x64, build `1.0.2.1`, story mode
- **Supersedes:** none

## Goal

Keep combat, profile, story, and presentation actions understandable and recoverable, while ensuring high-impact story/profile changes are only tested in a disposable state.

## Scope and non-goals

- Includes weapon/ammunition controls, wallet/bank and character-profile actions, checkpoint/cutscene actions, first-person/free camera, HUD/recording presentation, and reversible visual toggles.
- Does not treat a toast/message as proof that the underlying profile/story state changed correctly.
- Story and economy behavior can affect progress/profile data; use a disposable backed-up save for live testing.

## Current source map

| Responsibility | Source entry point | Existing test/evidence |
| --- | --- | --- |
| Menu rows and action dispatch | `core/src/menu.rs` | menu tree/order and translation checks |
| Weapon, story, and visual toggles | `core/src/toggles.rs`, `core/src/prone.rs` | focused state/dispatch tests where present |
| Wallet/profile handling | `core/src/wallet.rs`, character profile paths in `core/src/menu.rs` | parser/state tests and action registration |

## Acceptance criteria

### AC-018 — Weapon and ammunition actions

- **Given:** a valid player and a known weapon/ammunition state.
- **When:** refill, empty, infinite ammo, no reload, or supported special ammunition is enabled/disabled.
- **Then:** only the intended player inventory/ammunition fields change; disabling restores any state the feature promises to restore; invalid weapon state is rejected safely.
- **Proof:** relevant wallet/toggle/menu tests plus live before/after/disable checks with a disposable profile.
- **Status:** source actions exist; per-action live behavior and restoration coverage remain to be proven.

### AC-019 — Economy and story actions are explicit

- **Given:** a disposable, backed-up save in free roam or a replayable mission/checkpoint.
- **When:** a money/profile or checkpoint/cutscene action runs.
- **Then:** the intended profile/mission value changes once, user-visible status matches the result, cancellation/failure does not report success, and unrelated progress remains intact.
- **Proof:** focused action tests where state is pure; live before/after values and save backup/hash for each high-impact action.
- **Status:** runtime unverified; never test on the user's only save.

### AC-020 — Camera and HUD changes restore cleanly

- **Given:** a reproducible scene with baseline camera/HUD state.
- **When:** first-person/free-camera, HUD, cinematic bars, vignette, transparency, or recording presentation is toggled and reset.
- **Then:** only the selected presentation state changes, menu control remains available, and reset/close returns owned visual state to baseline.
- **Proof:** relevant toggle/input tests and fixed-scene before/on/off captures at the same resolution.
- **Status:** source controls exist; visual and interaction proof pending.

## Failure and recovery behavior

Reject actions when player/profile state is unavailable. Story/economy actions must identify their scope before mutation; reversible camera/HUD changes must have a reset path. If restoration fails, state the limitation instead of reporting success.

## Dependencies and references

See the relevant action rows in both README feature matrices, `docs/CONFLICT_AUDIT.md`, and domain-specific decisions in `docs/DECISIONS.md`.
