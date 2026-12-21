# VV-SPEC-006 — Build, package, install, and update

## Metadata

- **Status:** Source/build verified; actual target install is a separate runtime scenario
- **Updated:** 2026-12-20
- **Owner:** `Cargo.toml`, `loader/`, `core/`, `tools/install.*`, `tools/uninstall.cmd`, `tools/package.py`
- **Target:** Windows x64, build `1.0.2.1`, supported launchers
- **Supersedes:** none

## Goal

Build a reproducible development pair and a self-contained release package, then install or update the selected launcher safely with a recoverable backup and exact artifact verification.

## Scope and non-goals

- Includes Rust tests/build, source pair versus embedded release, PowerShell installer wrapper, launcher detection/custom path, backup, SHA-256 verification, package contents and uninstall guidance.
- Does not include game binaries/static data in source or release. Packaging data lists remain external, user-provided inputs.
- The isolated installer fixture proves file operations in a temporary directory, not successful loading by the actual launcher/game.

## Current source map

| Responsibility | Source entry point | Existing test/evidence |
| --- | --- | --- |
| Workspace test/build | `Cargo.toml`, `.github/workflows/ci.yml` | locked release tests and build |
| Source/release package | `tools/package.py` | requires external data lists; inspect package manifest/hashes |
| Install and rollback | `tools/install.cmd`, `tools/install.ps1` | isolated PowerShell fixture and no-write preview |
| Remove mod files | `tools/uninstall.cmd` | isolated path inspection; settings/save preservation |

## Acceptance criteria

### AC-015 — Build and package are identifiable

- **Given:** current source and valid external data lists.
- **When:** the locked release test/build and packaging flow runs.
- **Then:** tests/build pass, package contains the matching DLL and installer/docs/notices, and the emitted artifact has a recorded SHA-256; no game data is copied into Git.
- **Proof:** `cargo test --release --locked`, `cargo build --release --locked`, package manifest and hashes.
- **Status:** source build checked at the PR #7 baseline; a fresh package and its SHA-256 must be regenerated and inspected for each release.

### AC-016 — Installation preserves prior state

- **Given:** a stopped selected launcher and a temporary fixture or explicit approved test installation.
- **When:** source/release install runs, including update from a previous DLL pair.
- **Then:** existing DLLs are backed up with a manifest, copied files match source SHA-256, embedded releases remove only a backed-up stale external core, and `-WhatIf` writes nothing.
- **Proof:** isolated source/one-DLL release/preview scenarios; actual target install only with explicit authorization and prior backup.
- **Status:** isolated scenarios pass; actual launcher/game load must be recorded separately.

### AC-017 — Failed update has a clear recovery path

- **Given:** a copy or verification failure after a prior install exists.
- **When:** the installer exits with an error.
- **Then:** it attempts to restore prior bytes and reports any rollback failure plus the retained backup directory; it must not claim success.
- **Proof:** controlled failure injection in an isolated fixture; verify restored hashes or explicit rollback-error output.
- **Status:** rollback path is implemented; failure-injection proof remains unverified.

### AC-021 — Package profiles match the embedded catalogues

- **Given:** the runtime input folder has `vehicles.txt`, `vehicle-names.txt`, `ped-models.tsv`, and `animations.tsv`, while other catalogues may be unavailable.
- **When:** packaging runs in `installed-runtime` mode.
- **Then:** a one-DLL local package builds from those four inputs, any absent optional compile-time tables are empty, and `DATA-MANIFEST.txt` lists every embedded input by hash and every absent catalogue by name. The artifact must say it is local-only until data provenance and distribution rights are reviewed.
- **And:** `complete` mode rejects any missing or empty file from the exact embedded catalogue set, including `animations.tsv`, before invoking Cargo.
- **Proof:** `python -m unittest tools.test_package`; `python tools/package.py --data <external-data> --profile installed-runtime`; inspect the ZIP manifest and DLL hash.
- **Status:** implementation and local artifact inspection pass; in-game install and public-release provenance/license gates remain open.

## Failure and recovery behavior

Refuse a missing/incomplete source build or active target process. Never remove a previous DLL before its backup has been created. Preserve settings and saves. Keep package/test artifacts under ignored `target/` or the project's designated release location.

## Dependencies and references

See `docs/INSTALL.md`, `README.md`, `README.pt-BR.md`, and the release notes. Verify the actual package script against a fresh artifact before publishing a release.
