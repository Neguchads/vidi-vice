# Handoff — Vidi Vice

## Current state — 2026-12-20

- **Repository:** branch `tests` is clean and synced with `origin/tests`; `main` and `development` are both `d445d6b`. The remote has exactly three permanent refs: `main`, `development`, `tests`.
- **PR #7:** open, `tests` → `development`, at the current `tests` head. The PR description includes project-system changes and verification. There are no CI runs/statuses for the current head. Independent static review of code head `06d7f5e` found no actionable issue; subsequent commits update continuity docs only. The review did not cover gameplay.
- **Runtime status:** the user confirms the current installed version is working in game. The assistant could not reproduce it in this session because the surfaced window displayed Diablo III; no gameplay input was sent and no scenario evidence was captured.
- **Merge authorization:** the user authorized merging PR #7 into `development`. Local tests/build/fmt/clippy and the independent static review passed at the code head; no GitHub Actions run/status exists. The PR merge is the next action.
- **Release blocker:** `tools/package.py` requires 11 game-derived list files outside Git. Search found only `vehicles.txt`, `vehicle-names.txt`, and `ped-models.tsv` in the checked roots; eight remain missing. Do not include game-derived data in the repository or release without separate license review.
- **Parallel worktrees:** three dirty detached snapshots at `bf8818d`/`42d2d3e` are behind `tests` and may contain duplicate and unique edits. Inventory is in the local task verification record. Preserve all three; compare per-file against `origin/tests` before integration.
- **New organization:** `specs/INDEX.md` and `docs/PROJECT_SYSTEM.md` are canonical entry points. Use the matching `.agents/skills/` workflow. Historical chronology is retained under `docs/history/` and is not current status.

## First actions on resume

1. Merge PR #7 into `development` using squash; preserve the `tests` branch. Verify the merged SHA and local `development` tree.
2. Start the next feature slice: expand and adjust bodyguards. Audit spawn/model/count, squad switching, follow/escort, vehicle use, combat orders, dismissal and entity cleanup; write scenarios in `specs/SPEC-003-character-people.md` before implementation.
3. Locate and review the eight missing external package lists and check whether Actions will run on the merged branch. Keep release packaging pending until these are resolved.
4. Reconcile detached worktrees one at a time. Do not overwrite or clean them.

## Evidence

- Project organization and detached-worktree inventory: `logs/verification/2026-12-19-project-system/verification.md` (local, ignored by Git).
- Branch/PR/runtime checkpoint: `logs/verification/2026-12-20-release-sync/verification.md` (local, ignored by Git).
- Feature proof and source history: see `specs/INDEX.md`, `docs/INDEX.md`, and the relevant task records under `logs/verification/`.
- Historical handoff snapshots: [docs/history/HANDOFF_HISTORY.md](docs/history/HANDOFF_HISTORY.md); use only to recover chronology, never as current state.
