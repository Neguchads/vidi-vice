---
name: vidi-vice-parity-audit
description: Audit Vidi Vice against a named release of Kerosene, Chiev VI, WorldSmith, or another approved reference and turn findings into traceable specs without confusing mapping with implementation.
---

# Vidi Vice upstream parity audit

Use when researching upstream features, updates, menu order, native behavior, or implementation gaps.

1. Read `AGENTS.md`, `docs/PROJECT_SYSTEM.md`, `specs/INDEX.md`, `NOTICE.md`, the current parity/crosswalk docs and relevant feature spec.
2. Pin the exact upstream repository, tag/commit, date, license, and source artifact. Research current releases and release deltas as well as the checked-out clone. Do not trust an old README or previous parity percentage.
3. For each upstream feature, record a stable ID, user-visible behavior, source path/registration, Vidi Vice source owner, compatibility difference, license/credit, current status, and evidence needed.
4. Classify separately: `Mapped`, `Source implemented`, `Partial`, `Unit verified`, `Runtime verified`, `Absent`, or `Unknown`. A mapped row is not feature completion.
5. Check all menu roots/submenus, options/order, dynamic catalog behavior, feature flags, and hidden/runtime visibility rules. Reconcile counts against source registrations and name exclusions.
6. Compare only the specific current branch/worktree against candidate commits. Never copy a whole stale detached worktree or duplicate a feature already in `tests`.
7. Preserve required license notices and visibly credit `worldsmith by worldsmithh` when reusing methods or implementation ideas. Do not import game assets/data or upstream code unless its license and task scope allow it.
8. Update the canonical crosswalk/spec, not several competing inventories. Record queries, exact revisions, commands, and limitations in the verification log.

End with a gap list by priority and evidence—not a single completion percentage unless the denominator is explicit and each criterion is counted.
