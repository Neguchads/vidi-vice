# Vidi Vice project system

This document defines how to navigate, change, verify, and hand off this repository. It is the operating guide; product behavior belongs in the feature specs and implementation.

## Project constraints

- Target: Windows x64, game build `1.0.2.1`, story mode.
- Rust 2024 workspace; `core/` is the main behavior implementation and `loader/` owns host loading.
- Keep all menu strings synchronized across `translations/`; generated English strings come from source/tests.
- Do not commit game files, data tables, dumps, or game-derived screenshots. Use runtime discovery where supported.
- Preserve the GPL-3.0-or-later terms and `NOTICE.md` attribution. This repository is Zyder's modified edition, not the upstream source repository.
- Keep persistent branches to `main`, `development`, and `tests`. Use isolated worktrees for parallel work; never clean or reset a dirty/detached worktree without a specific, approved recovery plan.

## Source-of-truth order

1. **`AGENTS.md`** — non-negotiable repository rules.
2. **`specs/`** — intended behavior, constraints, acceptance criteria, and proof required for completion.
3. **Source and tests** — what the current revision actually implements. A spec does not make unimplemented behavior real.
4. **Focused technical records** in `docs/` — design decisions, upstream crosswalks, audits, installer guidance, and runtime verification details.
5. **`ROADMAP.md`** — current priority and deferred work; never use an old checkpoint as the current state.
6. **`HANDOFF.md`** — the smallest useful next-resume note, updated when work is handed off.
7. **`logs/verification/`** — local evidence tied to a revision/build. Logs are ignored by Git unless a specific artifact is intentionally published.
8. **README files** — user-facing summary, links, and installation instructions; they are not the detailed feature specification.

When two records disagree, prefer current source and tests for observed behavior, then reconcile the relevant spec/docs. Record the disagreement instead of silently choosing a convenient claim.

## Feature status vocabulary

Use one of these labels in specs and status tables:

| Status | Meaning |
| --- | --- |
| `Planned` | Accepted scope, no implementation in the current source. |
| `In progress` | Work exists but the acceptance criteria are not all met. |
| `Source implemented` | Source wiring exists; no claim about passing tests or game behavior. |
| `Unit verified` | Relevant automated checks pass on the named revision. Runtime behavior may still be unknown. |
| `Runtime verified` | The actual target build was exercised using the spec's scenario and evidence was recorded. |
| `Partial` | Some specified behavior exists; gaps are named. |
| `Blocked` | A named dependency or environment prevents the next proof step. |
| `Superseded` | Replaced by a newer spec or implementation; retain a link to its replacement. |

Never collapse source implementation, mapping coverage, automated tests, and runtime proof into one completion percentage.

## Normal feature workflow

1. Read `AGENTS.md`, the relevant spec, `ROADMAP.md`, and focused decision/crosswalk docs. Check branch, HEAD, worktree and local changes before editing.
2. Create or update a spec ID before a behavior change. State scope, non-goals, initial state, action, expected result, source owners, and proof method. Ask only when a decision changes compatibility, data safety, or user-visible behavior.
3. Work in one owned branch/worktree. Do not mix unrelated feature slices. Preserve pre-existing modifications and inspect their diff before touching the same files.
4. Implement through the normal menu/runtime path. Update every translation in the same change. Add focused automated coverage for regressions and keep tests independent of unavailable game data.
5. Verify build/tests at the exact revision. For runtime behavior, use a disposable state, capture DLL SHA-256 and fresh logs, and record steps/results in `logs/verification/YYYY-MM-DD-task-slug/verification.md`.
   For edits to specs, skills, or documentation indexes, run `pwsh -NoProfile -File tools/validate-project-system.ps1`; CI runs the same structural check.
6. Update the spec status, `CHANGELOG.md`, and relevant roadmap/handoff. Update README only when the user-facing feature or installation contract changes.
7. Review the complete diff, license/credit changes, and secret/data boundaries. Push and open/update a PR only when authorized. Merge only through the repository GitHub policy and with its required evidence.

## Worktree and handoff rules

- The canonical review branch is `tests`; it must not be confused with a detached source snapshot.
- At task start, record `git worktree list --porcelain`, `git status --short --branch`, each relevant HEAD, and the PR head/base. For dirty or detached worktrees, record changed paths and commit ancestry without copying or discarding files.
- Before integration, compare each candidate file with current `origin/tests`, assign one owner per conflicting file, and preserve a backup/patch when the source is not safely reconstructable. Resolve duplicate changes deliberately; do not merge entire stale worktrees blindly.
- Keep `HANDOFF.md` to current branch/commit, active objective, confirmed checks, blockers, and first next action. Older chronology belongs under an explicitly historical heading or a separate archive.

## Release and installation gate

- Required source checks: `cargo test --release --locked`, `cargo build --release --locked`, `cargo fmt --all -- --check`, and relevant focused checks. Record warnings and environmental limitations.
- Release packaging must use user-supplied external data lists, contain no game files, keep the proper notices, and include checksums/install guidance.
- Before replacing an installed DLL, verify the actual target path, confirm game/launcher state, create a recoverable backup, and verify installed hashes. Save-mutating features require an explicit disposable save/state and a pre-test backup.
- Keep a PR open when a required live test or CI/review gate is missing. A local green build does not prove the game loaded the DLL or that a native/hook worked.

## Documentation map

- Start at [`specs/INDEX.md`](../specs/INDEX.md) for behavior/spec IDs and evidence status.
- Use [`BRANCH_AND_PR.md`](BRANCH_AND_PR.md) for branch, worktree, review, merge, and release gates.
- Use [`docs/DECISIONS.md`](DECISIONS.md) for accepted architecture choices and reversal conditions.
- Use [`docs/INTEGRATION_BLUEPRINT.md`](INTEGRATION_BLUEPRINT.md), Kerosene/Chiev crosswalks, and `docs/*_AUDIT.md` for detailed research; these are inventories, not proof of parity.
- Use [`CONTRIBUTING.md`](../CONTRIBUTING.md) for contribution and translation mechanics.
