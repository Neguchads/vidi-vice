# VV-SPEC-001 — Menu, input, appearance, and translations

## Metadata

- **Status:** Unit verified; live UI pending
- **Updated:** 2026-12-19
- **Owner:** `core/src/menu.rs`, `core/src/hotkey.rs`, `core/src/input.rs`, `core/src/padmenu.rs`, `core/src/theme.rs`, `core/src/settings.rs`, `translations/`
- **Target:** Windows x64, build `1.0.2.1`, keyboard/mouse and supported controller
- **Supersedes:** none

## Goal

Let a player open, navigate, search, configure, and close the Vidi Vice menu with predictable keyboard/controller behavior, readable appearance, and complete supported translations.

## Scope and non-goals

- Includes the twelve top-level areas, nested sections, search/catalog selection, favorites, input-device mode, row/menu bindings, theme, transparency, fonts, and unload/reset paths.
- Does not claim every game-populated catalog can be enumerated in every scene. Menu appearance and control behavior require live proof on the target build.
- New/changed menu text must be translated in every language in the same change; English is generated from source/tests, not hand-edited.

## Current source map

| Responsibility | Source entry point | Existing test/evidence |
| --- | --- | --- |
| Menu tree and row registration | `core/src/menu.rs` | menu section, ordering, and translation tests |
| Bindings and edge dispatch | `core/src/hotkey.rs` | reserved/duplicate, round-trip, edge and suppression tests |
| Device/input routing | `core/src/input.rs` | input-device and dispatch tests |
| Saved options | `core/src/settings.rs` | parsing/serialization tests |
| Visible names | `translations/*.toml` | `every_language_has_every_string` |

## Acceptance criteria

### AC-001 — Reachable menu hierarchy

- **Given:** the mod is loaded in the supported build and the player is in a normal story/free-roam state.
- **When:** the user opens the menu and visits each visible root page and submenu using keyboard or the selected controller mode.
- **Then:** all visible rows have a valid destination/action, back/close navigation returns to the expected parent, and no row is permanently unreachable or overlaps another row.
- **Proof:** `cargo test --release --locked menu::tests` plus a live traversal capture covering roots, nested pages, search, and close.
- **Status:** automated structure checks pass on source; full live traversal unverified.

### AC-002 — Non-conflicting input

- **Given:** default or configured bindings contain no reserved/duplicate keys or pad combinations.
- **When:** menu and row hotkeys are pressed, released, or held while menu state changes.
- **Then:** one configured action fires on its intended edge/context; invalid duplicate/reserved combinations are rejected; held input does not fire unexpectedly after closing.
- **Proof:** `cargo test --release --locked hotkey::tests`; then keyboard/controller live cases with menu open/closed.
- **Status:** source tests pass; cross-device race behavior unverified live.

### AC-003 — Appearance and localization persist

- **Given:** a supported language, theme, transparency, font, and menu position are selected.
- **When:** the menu is closed/reopened and the game restarts.
- **Then:** supported choices render legibly and persist; every shown string has a valid localized value.
- **Proof:** translation suite and settings round-trip tests; live screenshot at fixed resolution plus reopen/restart check.
- **Status:** source/serialization verified; game rendering/persistence not yet confirmed.

## Failure and recovery behavior

Reject reserved or duplicate bindings without replacing the last valid choice. An emergency reset must relinquish input and cancel a stuck action. Invalid/unavailable catalog data must not create invalid menu rows.

## Dependencies and references

See `docs/MENU_ORDER_AUDIT.md`, `docs/CONFLICT_AUDIT.md`, and the full feature/submenu table in both README files.
