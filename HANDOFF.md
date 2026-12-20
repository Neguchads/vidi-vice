# Handoff — Vidi Vice

## Current state — 2026-12-20

- **Repository:** branch `tests` is clean at `b6e2a3b`, synced with `origin/tests`; `main` and `development` are both `d445d6b`. The remote has exactly three permanent refs: `main`, `development`, `tests`.
- **PR #7:** open, `tests` → `development`, head `b6e2a3b`. The PR description includes project-system changes and verification. There are no CI runs/statuses for the current head. Independent static review of the code head `06d7f5e` found no actionable issue; the intervening commit only updates continuity docs. The review did not cover gameplay.
- **Current blocker:** no verified in-game pass for menu traversal, map reveal/restore, or other gameplay effects. The previous grid reveal attempt failed; the newer guarded map-fog path is unverified.
- **Runtime attempt:** starting the Vodka launcher produced a window/process association that displayed Diablo III. No in-game input was sent. Treat runtime verification as blocked until the actual GTA VI target window is identified unambiguously.
- **Release blocker:** `tools/package.py` requires 11 game-derived list files outside Git. Search found only `vehicles.txt`, `vehicle-names.txt`, and `ped-models.tsv` in the checked roots; eight remain missing. Do not include game-derived data in the repository or release without separate license review.
- **Parallel worktrees:** three dirty detached snapshots at `bf8818d`/`42d2d3e` are behind `tests` and may contain duplicate and unique edits. Inventory is in the local task verification record. Preserve all three; compare per-file against `origin/tests` before integration.
- **New organization:** `specs/INDEX.md` and `docs/PROJECT_SYSTEM.md` are canonical entry points. Use the matching `.agents/skills/` workflow. Historical chronology is retained under `docs/history/` and is not current status.

## First actions on resume

1. Identify the correct GTA VI/Vodka game window and confirm the installed DLL hashes against the running build. Do not use the Diablo III window surfaced by the launcher.
2. In a disposable free-roam state, exercise menu traversal and map reveal → disable/restore → story transition, recording fresh logs and captures against code head `06d7f5e` and the installed DLL SHA-256.
3. Recheck PR #7 CI. If its workflow remains unconfigured for this SHA, keep the PR blocked under the project merge policy; otherwise record the actual run result.
4. Locate and review the required 11 external data lists; confirm their provenance/license before packaging. After gates pass, merge PR #7 and synchronize only `main`, `development`, and `tests` following `docs/BRANCH_AND_PR.md`, then prepare the next prerelease.
5. Reconcile detached worktrees one at a time. Do not overwrite or clean them.

## Evidence

- Project organization and detached-worktree inventory: `logs/verification/2026-12-19-project-system/verification.md` (local, ignored by Git).
- Branch/PR/runtime checkpoint: `logs/verification/2026-12-20-release-sync/verification.md` (local, ignored by Git).
- Feature proof and source history: see `specs/INDEX.md`, `docs/INDEX.md`, and the relevant task records under `logs/verification/`.
- Historical handoff snapshots: [docs/history/HANDOFF_HISTORY.md](docs/history/HANDOFF_HISTORY.md); use only to recover chronology, never as current state.
