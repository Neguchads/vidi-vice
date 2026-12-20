---
name: vidi-vice-runtime-proof
description: Plan and record safe in-game verification for a Vidi Vice build, including target-build identity, reversible state changes, live captures, and fresh logs.
---

# Vidi Vice runtime proof

Use when a spec depends on the real game, launcher, native call, memory hook, rendering, input, or external VISE host.

1. Read `AGENTS.md`, `docs/PROJECT_SYSTEM.md`, the criterion in `specs/`, existing verification records, and install instructions.
2. Define the scenario before launch: clean initial state, exact action sequence, expected visible/resulting state, recovery action, and evidence to capture.
3. Identify the exact source commit, package/DLL SHA-256, target build, launcher, OS, feature flags, and active mods. If the artifact cannot be tied to current source, rebuild it.
4. Confirm the game/launcher is stopped before installation. Preserve prior DLLs. Back up saves before any save-mutating scenario; use a disposable state.
5. Capture initial, changed, disabled/restored, and failure-path states as relevant. Collect fresh loader/core logs and timestamps; redact usernames, tokens, and unrelated personal data.
6. On failure, record exact steps and first useful log. Change one hypothesis at a time; after repeated failure, use a smaller scenario that distinguishes remaining causes.
7. Record observed results in English in `logs/verification/YYYY-MM-DD-task-slug/verification.md`. Mark criteria `Passed`, `Failed`, or `Unverified`; do not treat a simulator or source test as a live pass.
8. Restore prior configuration/save state and verify the restoration. Do not publish captures/logs or install on another user's machine without authorization.
