# Vidi Vice code conflict audit

## Scope and result

Static audit of the integrated `tests` source against its `development` base, including menu registration, bindings, persisted settings, executable patch ranges, and script-thread ownership. The audit found **no concrete duplicate action, binding, or registered patch-range conflict**. It is source review plus automated checks; it does not establish that every feature works in the live game or is compatible with unregistered third-party plugins.

At the audit checkpoint, `origin/development` and `origin/main` were both `d445d6b`; both were ancestors of `origin/tests` (`e7299b7`). There was no merge conflict against the PR base.

## What the source checks cover

| Area | Source/test evidence | Result and limit |
| --- | --- | --- |
| Menu actions, sections, and build-specific hooks | `core/src/conflict_guard.rs::menu_action_and_section_ids_unique`, `core/src/menu.rs::sections_nest_and_keep_every_row`, and menu ordering tests | No duplicate action registration was found. The uniqueness test skips IDs at or above `SUB`; it does not prove every submenu reference is in range, reachable, or cycle-free. `Skills & gym` is compiled only with the opt-in `skills` feature, while weather pages contain runtime-generated catalog rows. |
| Keyboard/controller actions | `core/src/hotkey.rs` reservation, duplicate, round-trip, and edge-dispatch tests; `core/src/settings.rs` serialization | Fixed and configurable bindings reject tested reserved/duplicate inputs. A poll dispatches one action edge at a time. There is no live test for competition between the keyboard worker and controller menu input, and no generic assertion that every emitted settings key is globally unique. No concrete settings-key collision was found in the reviewed paths. |
| Executable patches | `core/src/conflict_guard.rs::rva_patch_ranges_do_not_overlap` and preflight; registered hook table | Registered half-open patch spans do not overlap and expected bytes are checked before patching. The registry cannot detect an unregistered third-party hook. Some entries are planned-only; the table is not a claim that every listed hook is active. |
| Script-thread ownership | `core/src/scriptthread.rs::on_tick` and elected-thread gate; worker tick paths in `core/src/lib.rs` | The prior bodyguard issue was fixed in `67b0224`: `people::tick()` now runs under `elected()`. No second concrete ownership defect was found in the reviewed dispatch paths. A single global assertion does not prove every native call in every worker module is marshalled correctly. |
| Map reveal/restore | `core/src/mapfog.rs` build signatures, bounded traversal, guarded reads/writes, saved originals, ownership-aware restoration | Static guards and tests cover planning and bounds. Whether this reveals the complete map and restores fog visually remains an in-game check. |
| Optional Spotify/VISE | `core/src/spotify_radio.rs`, `tools/prepare-spotify-radio.ps1`, `docs/SPOTIFY_RADIO.md` | Adapter calls are allowlisted and length/capability checked; staging verifies the expected SHA and keeps the external payload out of the release. ABI load, shutdown, and playback remain unverified live. |

## Reproduction

Initial state: clean `tests` worktree, synced with `origin/tests`; fetch `origin` before comparing branches.

```powershell
git merge-base --is-ancestor origin/development origin/tests
cargo test --release --locked conflict_guard::tests -- --nocapture
cargo test --release --locked menu::tests::sections_nest_and_keep_every_row
cargo test --release --locked hotkey::tests
```

Expected: the base ancestry command exits zero and the named conflict/menu/hotkey tests pass. Record the tested branch SHA, because the ancestry and source details can change after this checkpoint.

## Remaining proof gaps

- A live session on build `1.0.2.1` must exercise the menu, representative actions, map reveal and restore, and inspect fresh loader/core logs.
- Test every action that mutates the save only with an explicit save backup and a disposable test state.
- Reconcile the submenu-tree and global settings-key coverage gaps before claiming a formal proof of all IDs/configuration keys.
- Review other in-process mods separately; this mod can only fingerprint hooks it knows about.

The full feature/source comparisons are in [Chiev VI crosswalk](CHIEV_VI_STATIC_CROSSWALK.md), [Chiev VI gap map](CHIEV_VI_GAP_MAP.md), and [Kerosene parity map](KEROSENE_PARITY.md).
