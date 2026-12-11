# Engineering Decisions — Vidi Vice

## 1. Native GDI Menu Integration vs. Separate Win32 Editor Window

- **Decision:** Integrate the Character Editor directly into `core/src/menu.rs` using the existing GDI menu, slider bars, search index, and controller navigation (`Character & body -> Character editor`), rather than spawning a separate Win32 panel window like Modmee's `F5` overlay.
- **Why:** Keeps input handling unified across keyboard, Numpad, D-pad, and DualSense/Larp pad pages, avoids window-focus conflicts with the game, and inherits the 4-language translation and search pipeline for free.
- **Reversal:** If mouse drag-on-body dots or multi-column sliders become a hard requirement, extract a dedicated Win32 window thread while keeping `EditorState` in `core/src/character_editor.rs` unchanged.

## 2. Runtime-Only Design vs. Static Game Tables (Rule 2)

- **Decision:** Port only open-source SixNG named control hashes, standard rig bone names, and byte-checked build `1.0.2.1` RVAs into `core/src/character_editor.rs`; omit `zrox_tables.hpp` / `zrox_appear.hpp` static item lists.
- **Why:** `AGENTS.md` Rule 2 forbids committing game asset tables or item/model lists. Querying `dofs_of(store)` at runtime discovers available controls on the active ped safely.
- **Reversal:** None; Rule 2 is a hard repository policy. Future wardrobe/tattoo browsing must enumerate items from live memory at runtime.

## 3. `vmhook` Pose Detour vs. Permanent Allocated Stub

- **Decision:** Hook `S_SKEL_POSE` (`0x04DA_5740`) using `crate::vmhook::patch_with` (`nops = 1`, `EXPECT_SKEL_POSE`) and restore original bytes in `character_editor::shutdown()` instead of allocating a permanent `MODMEE_POSE_HOOK` environment-variable stub.
- **Why:** Matches `core/src/jiggle.rs`, keeps `worldsmith_core.dll` cleanly unloadable/reloadable via `ws_stop()`, and avoids leaking executable pages across reloads.
- **Reversal:** If hot-reloading while threads stay inside `S_SKEL_POSE` causes unload timeouts, move the 19-byte trampoline into `worldsmith.dll` (loader) instead of `worldsmith_core.dll`.

## 4. Fixed Adult-Only Safety Bounds

- **Decision:** Hardcode `SIZE_MIN = 0.942`, `FS_HEAD_MAX = 0.10`, `FS_EYE_MAX = 0.12`, and exclude `FORBIDDEN_IDS` (`0x9c97_8205`, `0x5ebe_bbe7`) as compile-time constants with unit tests, never exposed in `character_editor.txt` or menu toggles.
- **Why:** Preserves Modmee's adults-only invariant and prevents corrupted preset files from bypassing bounds.
- **Reversal:** None; safety invariants remain non-configurable.

## 5. GPL-3.0-or-Later & Section 7(b) Attribution Preservation

- **Decision:** Retain GPL-3.0-or-later, keep `UPSTREAM-README.md` untouched, keep opening attribution comments in all Rust files, and visibly credit **worldsmith by worldsmithh**, **Cavs**, **Zyder**, **Chiev VI**, **Modmee Character Editor**, **KLVS and Z-ROX**, and **SixNG / OpenVI** in `NOTICE.md`, `README.md`, `README.pt-BR.md`, and in-menu `Action(309)`.
- **Why:** Complies with `NOTICE.md` and `third_party/modmee/NOTICE-Z-ROX.md` section 7(b) preservation terms.
- **Reversal:** None; license and attribution obligations are binding.

## 6. Non-Blocking Background Logger (`bg_log.rs`) vs. Synchronous File Writes

- **Decision:** Route all runtime logging through a bounded `sync_channel(1024)` with `try_send` to a dedicated low-priority background writer thread (batching every `250 ms`, immediate flush on `ERROR`/`CONFLICT`/`QUARANTINE`, `2 MiB` rotation, and user-path redaction).
- **Why:** Real-time pose and stance hooks (`pose_detour`, `jiggle::detour`, `prone_probe`) must never block on disk I/O or mutex contention.
- **Reversal:** Fall back to direct `Mutex<File>` writes only in offline unit tests (`#[cfg(test)]`).

## 7. Static + Runtime Conflict Guard & Fault Circuit Breaker (`conflict_guard.rs`)

- **Decision:** Maintain a single RVA & Hook Registry in `conflict_guard.rs` checked both at `cargo test` time (non-overlapping RVA spans, unique menu/section IDs, runner-safe hotkeys) and at runtime before patching (resolving foreign modules on `0xE9`/`0xFF 0x25` mismatches and quarantining only the colliding subsystem), paired with a 3-faults-in-30s circuit breaker.
- **Why:** Integrating features from WorldSmith, Chiev VI, Modmee, and Kerosene touches overlapping engine hooks (`0x04DA_5740`, `0x048A_DB00`, `0x00A0_0F00`) and runner hotkeys (`larp` `F5`/`F8`); failing closed per subsystem prevents double-hooking crashes.
- **Reversal:** None; conflict isolation is mandatory for multi-mod compatibility.

## 8. Runner-Aware Hotkey Profiles & MIT-to-GPL Attribution Policy

- **Decision:** Auto-detect the host runner (`larp`, `Vodka`, `darner`, `MiniXS`, `Nerr`, `VIctory`) to select non-conflicting default hotkeys, and port Kerosene (MIT) techniques in clean Rust while retaining MIT copyright/third-party notices alongside GPL-3.0-or-later §7(b) attributions.
- **Why:** Prevents `F5`/`F8` driving lockouts on `larp`/`Vodka` and keeps licensing clean under both MIT and GPL-3.0-or-later.
- **Reversal:** Allow explicit `settings.txt` overrides to take precedence over runner auto-detection.
