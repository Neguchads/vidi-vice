# Roadmap — Vidi Vice

## Current checkpoint — 2026-12-20

- **Branch sync:** `tests` is synced with `origin/tests`; `main` and `development` are both `d445d6b`. The only permanent remote branches are `main`, `development`, and `tests`. PR [#7](https://github.com/Neguchads/vidi-vice/pull/7) is open from `tests` to `development` at the current `tests` head.
- **Review:** independent static review of PR #7 at `06d7f5e` found no actionable issues. It explicitly does not substitute for live runtime evidence; no CI run/status exists for this head.
- **Runtime status:** the user confirms that the current installed version is working in game. The assistant did not reproduce gameplay in this session because the surfaced window was Diablo III; treat this as user-confirmed status without a recorded scenario or capture.
- **Release gate:** the user authorized merging PR #7. The package script requires 11 external data-list files; only 3 were located in the searched roots, leaving 8 missing. CI has no run/status for the PR head. Record both as release follow-ups; do not claim an uploaded release package.
- **Proof status:** the source/build and unit coverage are documented in the specs. The menu and gameplay features are not yet certified in the live target build. Map reveal/restore is the first high-risk runtime criterion: an earlier grid implementation failed in the user's test, and the guarded replacement still needs the full on/off/transition scenario.
- **Parallel work:** three detached, dirty worktree snapshots were found at `bf8818d` and `42d2d3e`, behind the current review branch. Some edits may duplicate already integrated work. Preserve them; the local verification record inventories paths and diff counts. Do not reset, clean, or merge them wholesale.

## Priority order

1. **Expand and adjust bodyguards.** Audit the current spawn/count/model selection, squad switching, follow/escort and vehicle behavior, combat orders, dismissal and cleanup. Define observable Given/When/Then cases first, including regressions for the script-thread fix, then implement and verify the requested changes in game.
2. **Reconcile detached worktrees safely.** For each snapshot, compare its commit ancestry and dirty/untracked file diff against current `origin/tests`; classify already integrated, unique, conflicting, and local-only content. Preserve the original snapshots until unique behavior is integrated and verified.
3. **Resume upstream parity by source version.** Continue the Kerosene 0.13.5 release delta, then Chiev VI 0.7.6. Record release/tag, feature IDs, license/credit, implementation difference, and proof separately.
4. **Close static coverage gaps.** Add checks for submenu references/reachability and global serialized setting-key uniqueness; continue conflict checks for registered hooks.
5. **Publish the next release when packaging is ready.** Obtain all 11 external data lists, review provenance/licenses, verify a CI run or document why it cannot run, package and validate the installer/checksums, then update the GitHub homepage/About metadata and publish.

## Completion gates

A feature moves to `Runtime verified` only when its own Given/When/Then scenario passes in the target build and evidence identifies the exact commit/DLL hash. A mapped upstream row, passing Rust test, or successful build alone is insufficient. Do not report an aggregate percentage unless the counted acceptance criteria and denominator are explicit.

## Authoritative references

- [Specification index](specs/INDEX.md) — requirements and proof status by domain.
- [Documentation index](docs/INDEX.md) — focused design, crosswalk, audit, and install records.
- [Project system](docs/PROJECT_SYSTEM.md) — worktree, implementation, verification and release rules.
- [Historical roadmap snapshots](docs/history/ROADMAP_HISTORY.md) — chronology only; current status is defined above.
