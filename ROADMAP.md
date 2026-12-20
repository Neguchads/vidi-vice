# Roadmap — Vidi Vice

## Current checkpoint — 2026-12-20

- **Branch sync:** `tests` is synced with `origin/tests`; `main` and `development` are both `d445d6b`. The only permanent remote branches are `main`, `development`, and `tests`. PR [#7](https://github.com/Neguchads/vidi-vice/pull/7) is open from `tests` to `development` at the current `tests` head.
- **Review:** independent static review of PR #7 at `06d7f5e` found no actionable issues. It explicitly does not substitute for live runtime evidence; no CI run/status exists for this head.
- **Release gate:** not ready to merge or publish. The live target could not be confirmed: the selected Vodka process/window showed Diablo III rather than GTA VI, so no game interaction was performed. The package script requires 11 external data-list files; only 3 were located in the checked project locations, leaving 8 missing.
- **Proof status:** the source/build and unit coverage are documented in the specs. The menu and gameplay features are not yet certified in the live target build. Map reveal/restore is the first high-risk runtime criterion: an earlier grid implementation failed in the user's test, and the guarded replacement still needs the full on/off/transition scenario.
- **Parallel work:** three detached, dirty worktree snapshots were found at `bf8818d` and `42d2d3e`, behind the current review branch. Some edits may duplicate already integrated work. Preserve them; the local verification record inventories paths and diff counts. Do not reset, clean, or merge them wholesale.

## Priority order

1. **Prove the current PR build in-game.** Identify the installed DLL hashes and target build; select `PLAYER`, enter a disposable free-roam state, open/navigate/close the menu, then test map reveal, disable/restore, and a story transition. Capture initial/on/off/after-transition states and fresh logs. Use the relevant criteria in `specs/SPEC-001-menu-input.md` and `specs/SPEC-002-player-world.md`.
2. **Reconcile detached worktrees safely.** For each snapshot, compare its commit ancestry and dirty/untracked file diff against current `origin/tests`; classify already integrated, unique, conflicting, and local-only content. Assign a separate spec/PR slice to unique behavior. Preserve the original snapshot until each unique file is integrated and verified.
3. **Resume upstream parity by source version.** Continue the current Kerosene 0.13.5 release delta, then Chiev VI 0.7.6. Record release/tag, feature IDs, license/credit, implementation difference, and proof separately. Use `docs/KEROSENE_PARITY.md` and `docs/CHIEV_VI_GAP_MAP.md`; do not infer completion from mapped counts.
4. **Close static coverage gaps.** Add checks for submenu references/reachability and global serialized setting-key uniqueness; continue conflict checks for registered hooks. These checks still cannot identify unknown third-party hooks.
5. **Release only after gates pass.** Obtain an unambiguous GTA VI target window and complete the relevant live scenarios; obtain CI status if the workflow is enabled; locate and license-review all 11 external package data lists. Then merge PR #7, sync `development`/`tests`/`main` through the project branch policy, build and verify the release package, update the homepage/About metadata, and publish the next prerelease.

## Completion gates

A feature moves to `Runtime verified` only when its own Given/When/Then scenario passes in the target build and evidence identifies the exact commit/DLL hash. A mapped upstream row, passing Rust test, or successful build alone is insufficient. Do not report an aggregate percentage unless the counted acceptance criteria and denominator are explicit.

## Authoritative references

- [Specification index](specs/INDEX.md) — requirements and proof status by domain.
- [Documentation index](docs/INDEX.md) — focused design, crosswalk, audit, and install records.
- [Project system](docs/PROJECT_SYSTEM.md) — worktree, implementation, verification and release rules.
- [Historical roadmap snapshots](docs/history/ROADMAP_HISTORY.md) — chronology only; current status is defined above.
