# Handoff — Vidi Vice

## Current state — 2026-12-20

- **Repository:** PR #7 is squash-merged into `development` at `7fbe8d4`. Local `development` is fast-forwarded to `origin/development`; the only remote branches are `main`, `development`, and `tests`. The `tests` and `development` trees matched at merge.
- **PR #7:** merged, `tests` → `development`. Local tests/build/fmt/clippy passed; independent static review at code head `06d7f5e` found no actionable issue. GitHub Actions has no run/status on the PR or merge head.
- **Runtime status:** the user confirms the current installed version is working in game. The assistant could not reproduce it in this session because the surfaced window displayed Diablo III; no gameplay input was sent and no scenario evidence was captured.
- **Package fix verified locally:** `tools/package.py` derives all 12 embedded names from `core/src/props.rs`, including `animations.tsv`. The installed Vodka folder has four inputs (`vehicles.txt`, `vehicle-names.txt`, `ped-models.tsv`, `animations.tsv`); eight remain missing. `complete` refuses incomplete input, while `installed-runtime` builds an explicitly local-only package with empty optional slots. Unit tests, project-system validation, build and ZIP inspection pass. Provenance/license review and in-game install remain open. Evidence and artifact hashes are in `logs/verification/2026-12-20-package-system/verification.md` (local/ignored).
- **Parallel worktrees:** three dirty detached snapshots at `bf8818d`/`42d2d3e` are behind `tests` and may contain duplicate and unique edits. Inventory is in the local task verification record. Preserve all three; compare per-file against `origin/tests` before integration.
- **New organization:** `specs/INDEX.md` and `docs/PROJECT_SYSTEM.md` are canonical entry points. Use the matching `.agents/skills/` workflow. Historical chronology is retained under `docs/history/` and is not current status.

## First actions on resume

1. Start the next feature slice: expand and adjust bodyguards. Audit spawn/model/count, squad switching, follow/escort, vehicle use, combat orders, dismissal and entity cleanup; write scenarios in `specs/SPEC-003-character-people.md` before implementation.
2. Locate authorized sources for the eight missing catalogues, record provenance/licence for every embedded input, then build from a clean reviewed commit. Keep public release blocked until those data and license gates are resolved.
3. Reconcile detached worktrees one at a time. Do not overwrite or clean them.

## Evidence

- Project organization and detached-worktree inventory: `logs/verification/2026-12-19-project-system/verification.md` (local, ignored by Git).
- Branch/PR/runtime checkpoint: `logs/verification/2026-12-20-release-sync/verification.md` (local, ignored by Git).
- Feature proof and source history: see `specs/INDEX.md`, `docs/INDEX.md`, and the relevant task records under `logs/verification/`.
- Historical handoff snapshots: [docs/history/HANDOFF_HISTORY.md](docs/history/HANDOFF_HISTORY.md); use only to recover chronology, never as current state.
