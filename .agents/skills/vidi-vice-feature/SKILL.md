---
name: vidi-vice-feature
description: Implement or repair a Vidi Vice menu/runtime feature with an explicit spec, translation coverage, bounded game interaction, and reproducible checks.
---

# Vidi Vice feature work

Use when adding, repairing, reorganizing, or auditing a feature in this repository.

1. Read root `AGENTS.md`, `docs/PROJECT_SYSTEM.md`, `specs/INDEX.md`, the applicable domain spec, current `ROADMAP.md`, and relevant `docs/DECISIONS.md` entry.
2. Check `git status --short --branch`, `git worktree list --porcelain`, current HEAD, PR base/head, and existing diff. Work only in the assigned worktree; preserve existing modifications.
3. If no spec criterion exists, add an ID and Given/When/Then before changing behavior. State what is out of scope and how the change can be reversed.
4. Trace the normal flow from menu registration through action dispatch to the state/native call. Use bounded and build-guarded access for game memory. Do not move game-native calls onto worker threads.
5. Add/adjust focused tests. Add every new or changed menu string to all language files in the same change; let project tests generate/validate English keys.
6. Run `cargo test --release --locked`, `cargo build --release --locked`, `cargo fmt --all -- --check`, and focused tests. Keep source evidence separate from in-game evidence.
7. Update spec status, changelog and the current roadmap/handoff. Record test outcomes in a local `logs/verification/YYYY-MM-DD-task-slug/verification.md`.
8. Review the complete diff, credits/licenses, forbidden game data, secrets, and save impact. Do not install, publish, or merge without the task's authorization and repository gate.

Report the tested revision, commands, observed outcomes, and remaining runtime proof. Never call a feature complete based only on a successful build.
