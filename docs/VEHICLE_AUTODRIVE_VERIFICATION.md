# Autodrive verification

Date: 2026-12-14

## Automated checks

| Command | Result |
|---|---|
| `cargo test --release --locked` | Passed: loader 2/2; core 133 passed, 2 ignored |
| `cargo test --release --locked --features skills` | Passed: loader 2/2; core 135 passed, 2 ignored |
| `cargo test --release --locked --features experiments` | Passed: loader 2/2; core 157 passed, 2 ignored |
| `cargo build --release --locked` | Passed |
| `cargo clippy --release --locked --all-targets` | Passed with warnings across loader and core: loader 2/3; core 44 library warnings and 54 test warnings |
| `git diff --check` | Passed |
| `cargo fmt --all -- --check` | Failed: rustfmt reports formatting differences across the workspace, including files outside this change. No workspace-wide reformat was applied. |
| `cargo clippy --release --locked --all-targets -- -D warnings` | Failed because the workspace has Clippy warnings across loader and core. The normal Clippy command above exits successfully. |

## Covered in tests

- Cruise-speed presets and the final estimated-maximum choice, including invalid estimates.
- Vehicle-kind classification, plane altitude-aware arrival, and road/air arrival radii.
- Aggressive style flags and the lowered driver-aggressiveness value.
- Autodrive menu section wiring and translation completeness.

These tests do not run native calls inside the game.

## Live checks still required

- Road driving, traffic collisions, red lights, and stuck recovery.
- Police evasion and target changes.
- Partner seating and control while the player is the front passenger.
- Boat, helicopter, and plane routing, speed, altitude, and arrival.

## Local installation

The user authorized installing the source build on 2026-12-14. The previous DLL pair was backed up to:

`C:\Users\Desktop\AppData\Local\Temp\opencode\worldsmith-before-autodrive-20261214-150756`

Installed loader SHA256: `49BDADACEC3529CC17EA07D1ACBE8C310CB33F3E55B7E1275088833B316F9EC7`.

Installed core SHA256: `0769E04D6EF0778F60A481307DCA42347EE22A422A148221B88AC720F85D4D4B`.

The build came from worktree HEAD `42d2d3efec0a4e40c8ff649fd3e0c62a456f0195` plus uncommitted changes. Matching hashes confirm the copy only; no live gameplay result is claimed.
