# Roadmap — Vidi Vice

## Current checkpoint — 2026-12-21

- **Branch sync:** PR [#7](https://github.com/Neguchads/vidi-vice/pull/7) was squash-merged into `development` as `7fbe8d4`. The three permanent refs remain `main`, `development`, and `tests`; `main` stays on the prior release until packaging is ready.
- **Packaging PR:** [#8](https://github.com/Neguchads/vidi-vice/pull/8) is open from temporary branch `fix/package-catalogue-profiles` to `development`. `tests` is synced to the same file tree for testing; `development` remains unchanged pending integration. CI passed on `0298e2f`; the user asked to leave the PR open without a reviewer for now.
- **Review:** independent static review of PR #7 at code head `06d7f5e` found no actionable issues. Local tests/build/fmt/clippy passed; GitHub Actions produced no run/status on the PR or merge head.
- **Runtime status:** the user confirms that the current installed version is working in game. The assistant did not reproduce gameplay in this session because the surfaced window was Diablo III; treat this as user-confirmed status without a recorded scenario or capture.
- **Release gate:** packaging now derives 12 external catalogues from the core source. Four are present in the installed Vodka data folder and eight are absent. The `installed-runtime` profile builds a local-only incomplete package; build and ZIP inspection passed. Public release remains blocked on complete catalogues and source/license review. See the local package-system verification record; do not publish this local-only profile.
- **Packaging-system change:** PR #8 adds strict profile validation, package manifest/source identity, regression tests, and documentation. Tests/build/format pass; current Clippy exits successfully with existing warnings, while `-D warnings` reports the existing lint backlog. Independent review is the next integration gate; no package data was added to Git.
- **Proof status:** the source/build and unit coverage are documented in the specs. The menu and gameplay features are not yet certified in the live target build. Map reveal/restore is the first high-risk runtime criterion: an earlier grid implementation failed in the user's test, and the guarded replacement still needs the full on/off/transition scenario.
- **Parallel work:** three detached, dirty worktree snapshots were found at `bf8818d` and `42d2d3e`, behind the current review branch. Some edits may duplicate already integrated work. Preserve them; the local verification record inventories paths and diff counts. Do not reset, clean, or merge them wholesale.

## Priority order

1. **Expand and adjust bodyguards.** Audit the current spawn/count/model selection, squad switching, follow/escort and vehicle behavior, combat orders, dismissal and cleanup. Define observable Given/When/Then cases first, including regressions for the script-thread fix, then implement and verify the requested changes in game.
2. **Reconcile detached worktrees safely.** For each snapshot, compare its commit ancestry and dirty/untracked file diff against current `origin/tests`; classify already integrated, unique, conflicting, and local-only content. Preserve the original snapshots until unique behavior is integrated and verified.
3. **Resume upstream parity by source version.** Continue the Kerosene 0.13.5 release delta, then Chiev VI 0.7.6. Record release/tag, feature IDs, license/credit, implementation difference, and proof separately.
4. **Close static coverage gaps.** Add checks for submenu references/reachability and global serialized setting-key uniqueness; continue conflict checks for registered hooks.
5. **Publish the next release when packaging is ready.** Obtain all 12 external data lists, review provenance/licenses, verify a CI run or document why it cannot run, package and validate the installer/checksums, then update the GitHub homepage/About metadata and publish.

## Completion gates

A feature moves to `Runtime verified` only when its own Given/When/Then scenario passes in the target build and evidence identifies the exact commit/DLL hash. A mapped upstream row, passing Rust test, or successful build alone is insufficient. Do not report an aggregate percentage unless the counted acceptance criteria and denominator are explicit.

## Authoritative references

- [Specification index](specs/INDEX.md) — requirements and proof status by domain.
- [Documentation index](docs/INDEX.md) — focused design, crosswalk, audit, and install records.
- [Project system](docs/PROJECT_SYSTEM.md) — worktree, implementation, verification and release rules.
- [Historical roadmap snapshots](docs/history/ROADMAP_HISTORY.md) — chronology only; current status is defined above.
