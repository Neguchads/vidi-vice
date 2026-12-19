# VV-SPEC-005 — VISE extension and Spotify host

## Metadata

- **Status:** Source implemented; host runtime pending
- **Updated:** 2026-12-19
- **Owner:** `core/src/spotify_radio.rs`, `vise-plugin/`, `tools/prepare-spotify-radio.ps1`
- **Target:** Windows x64, the documented VISE 1.1 host ABI
- **Supersedes:** none

## Goal

Expose the optional radio bridge through the documented VISE host boundary without bundling a third-party payload or treating an in-process plugin as sandboxed.

## Scope and non-goals

- Includes allowlisted host calls, bounded payload/string handling, capability checks, lifecycle and staging integrity.
- The external VISE/Spotify adapter is optional and is not part of the default release package.
- This API provides compatibility boundaries, not a security sandbox for trusted in-process native code.

## Current source map

| Responsibility | Source entry point | Existing test/evidence |
| --- | --- | --- |
| Host ABI validation and call adapter | `core/src/spotify_radio.rs` | focused validation/allowlist tests |
| Optional plugin/source documentation | `vise-plugin/README.md`, `docs/SPOTIFY_RADIO.md` | documentation review |
| User-provided payload staging | `tools/prepare-spotify-radio.ps1` | hash and destination checks |

## Acceptance criteria

### AC-013 — Reject unsupported or malformed host requests

- **Given:** an unknown ABI/capability, bad pointer/length, unsupported call, or invalid payload hash.
- **When:** the adapter initializes, dispatches, or stages the optional integration.
- **Then:** the request is rejected without dereferencing unvalidated data, writing outside the chosen staging folder, or changing the base mod install.
- **Proof:** `cargo test --release --locked spotify_radio::tests` and sanitized rejection cases in the staging script.
- **Status:** static/automated source checks pass; external host load unverified.

### AC-014 — Lifecycle does not destabilize the menu

- **Given:** a compatible VISE host and a user-supplied supported payload.
- **When:** initialize, play/pause/track control, shutdown, and repeated initialize/shutdown are exercised.
- **Then:** unsupported capability calls fail safely, shutdown releases owned resources, and the menu/game continues if the optional host is absent or fails.
- **Proof:** live ABI load/playback/shutdown run with host/core logs and payload SHA-256.
- **Status:** unverified in a live host.

## Failure and recovery behavior

Default to the integration disabled. Never install or stage a payload automatically. Keep payloads and credentials outside Git, and report a safe error without dumping pointer contents or personal paths.

## Dependencies and references

See `docs/SPOTIFY_RADIO.md`, `docs/CONFLICT_AUDIT.md`, and the user-provided payload license/notice before any redistribution.
