# Branch, worktree, and pull request flow

This repository uses three permanent branches. Feature work is isolated in worktrees, reviewed through pull requests, and merged only against a tested revision.

## Branch roles

| Branch | Role | Direct commits |
| --- | --- | --- |
| `main` | Stable published source and releases | Never |
| `development` | Integration base for accepted work | Only through reviewed PRs |
| `tests` | Consolidated development/testing branch and current long-running PR head | Only in coherent reviewable blocks |

Do not create a second permanent branch for the same role. Use a temporary feature branch only when work cannot safely live on the active `tests` PR; remove it after integration only after confirming no exclusive commits or dirty work remain.

## Worktree preflight

Before editing, record:

```powershell
git fetch origin
git worktree list --porcelain
git status --short --branch
git rev-parse HEAD
gh pr view <number> --json headRefOid,baseRefName,state
```

Use the worktree assigned to the task. If it is detached or dirty, inspect it as an independent snapshot. Record its HEAD/base, changed and untracked paths, and whether each change already exists in `origin/tests`. Never `reset --hard`, `clean`, delete, or whole-tree merge a dirty/stale worktree to make it look current. Preserve unique work and reconcile one file/slice at a time.

## PR checklist

1. One coherent scope with spec IDs and acceptance criteria; no unrelated file churn.
2. Local tests, lint/format, build, focused regression checks and available secret scan pass on the PR branch. Tests must exercise changed behavior; do not weaken, skip, or delete coverage just to pass.
3. User-visible/interface changes are checked in the real runtime or an approved representative environment. Source tests do not prove game behavior.
4. License/credit, translation, package, save, secrets, and game-data boundaries are reviewed.
5. PR description records scope, exact commands/results, tested commit/artifact, and unverified behavior.
6. Obtain the required independent code review. If review is unavailable or unresolved findings remain, keep the PR open and document them.
7. If GitHub Actions runs for the repository, require the applicable checks to pass. A missing run is unknown, not green.

## Merge and release gate

Before merge, fetch the current base, update the PR branch without rewriting shared history, rerun affected checks, and verify the exact PR head SHA. Merge with squash only when all required local/review/runtime gates are complete and the user has authorized publication/merge. Never merge a SHA different from the one tested. Leave the PR open when any required proof is unavailable. After merge, verify the resulting branch and run the relevant checks again; retain release tags and artifacts separately from ordinary feature PRs.

For this project, the target build is `1.0.2.1` on Windows x64. See [`PROJECT_SYSTEM.md`](PROJECT_SYSTEM.md), [`specs/INDEX.md`](../specs/INDEX.md), and the GitHub workflow at [`.github/workflows/ci.yml`](../.github/workflows/ci.yml).
