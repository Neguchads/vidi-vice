# Handoff — Vidi Vice

## Current state — 2026-12-19

- **Repository:** `tests`, reviewed baseline `45ce4e5`; local project-system commit `5b32326` is one commit ahead of `origin/tests` and not pushed. `main` and `development` remain at `d445d6b`. Confirm `git status --short --branch` before resuming.
- **PR #7:** open, `tests` → `development`. Last GitHub state before this local commit: open, clean merge state, no reported checks/runs. Recheck after any push; do not merge until CI and required live proof are available.
- **Current blocker:** no verified in-game pass for menu traversal, map reveal/restore, or other gameplay effects. The previous grid reveal attempt failed; the newer guarded map-fog path is unverified.
- **Parallel worktrees:** three dirty detached snapshots at `bf8818d`/`42d2d3e` are behind `tests` and may contain duplicate and unique edits. Inventory is in the local task verification record. Preserve all three; compare per-file against `origin/tests` before integration.
- **New organization:** `specs/INDEX.md` and `docs/PROJECT_SYSTEM.md` are canonical entry points. Use the matching `.agents/skills/` workflow. Historical chronology is retained under `docs/history/` and is not current status.

## First actions on resume

1. Run `git status --short --branch` and `pwsh -NoProfile -File tools/validate-project-system.ps1`; both were clean/passing after commit `5b32326`.
2. Check PR #7 head/CI. The project-system commit has not been pushed; push only when the active task authorizes updating the PR. Continue the live test with the exact DLL hash, starting with map on/off/transition and fresh logs.
3. Once runtime status is recorded, reconcile the detached worktrees one at a time. Do not overwrite or clean them.
4. Update the domain spec and this handoff with the observed result, commit SHA, DLL SHA-256, and next action.

## Evidence

- Project organization and detached-worktree inventory: `logs/verification/2026-12-19-project-system/verification.md` (local, ignored by Git).
- Feature proof and source history: see `specs/INDEX.md`, `docs/INDEX.md`, and the relevant task records under `logs/verification/`.
- Historical handoff snapshots: [docs/history/HANDOFF_HISTORY.md](docs/history/HANDOFF_HISTORY.md); use only to recover chronology, never as current state.
