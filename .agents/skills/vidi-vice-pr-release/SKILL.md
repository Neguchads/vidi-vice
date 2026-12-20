---
name: vidi-vice-pr-release
description: Prepare a reviewable Vidi Vice commit, pull request, or release with synchronized docs, license review, reproducible checks, and installation/package evidence.
---

# Vidi Vice PR and release

Use when preparing or updating a PR/release. This skill does not itself authorize external publication or merge.

1. Read `AGENTS.md`, `docs/PROJECT_SYSTEM.md`, `docs/BRANCH_AND_PR.md`, `specs/INDEX.md`, `CONTRIBUTING.md`, `ROADMAP.md`, `HANDOFF.md`, and the relevant spec.
2. Fetch remote refs. Confirm assigned branch, base, current PR state, all worktrees, and dirty/untracked files. Do not rewrite history or delete a worktree/branch with exclusive work.
3. Review the full diff and ensure each behavior change maps to a spec and test. Check translations, changelog, README, notices, release notes, package inputs, and ignored data.
4. Run locked release tests/build, formatting, focused checks, and available secret scanning. Record tool/environment limitations rather than calling an unavailable check passed.
5. For packages, rebuild from the reviewed commit with explicit user-supplied external data. Verify file list, DLL hashes, installer/backup/rollback scenarios, license notices, and SHA manifest.
6. Update PR body with scope, verification evidence, and unverified runtime criteria. Leave it open if a required review, CI, or live test is absent.
7. Publish only when the user authorized that external action. Merge only when the repository's explicit branch and verification gates pass; use the tested head SHA.
8. After a push, verify the remote head and PR state. Update `ROADMAP.md`, `HANDOFF.md`, and the local verification record with the final revision and next action.
