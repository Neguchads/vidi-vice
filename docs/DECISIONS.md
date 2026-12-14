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

## 6. Non-Blocking Background and Crash Logs (`bg_log.rs`)

- **Decision:** Route core log records through a bounded `sync_channel(1024)` and `try_send`; a background writer batches to `vidi-vice.log` and writes caught Rust panics to both that file and `vidi-vice-crash.log`. Errors/crashes flush immediately; both files rotate at `2 MiB` and redact the user-profile path. Shutdown stops new events, drains for at most `500 ms`, flushes, and joins the writer.
- **Why:** Runtime hooks must not wait for disk I/O or queue capacity. A process-global Windows exception filter could replace the host's handler, while native access violations and GPU device removal belong to host/runtime diagnostics.
- **Reversal:** Add native exception observation only if live evidence requires it and a safe chain-and-restore design is verified.

## 7. Static + Runtime Conflict Guard & Fault Circuit Breaker (`conflict_guard.rs`)

- **Decision:** Maintain a single RVA & Hook Registry in `conflict_guard.rs` checked both at `cargo test` time (non-overlapping RVA spans, unique menu/section IDs, runner-safe hotkeys) and at runtime before patching (resolving foreign modules on `0xE9`/`0xFF 0x25` mismatches and quarantining only the colliding subsystem), paired with a 3-faults-in-30s circuit breaker.
- **Why:** Integrating features from WorldSmith, Chiev VI, Modmee, and Kerosene touches overlapping engine hooks (`0x04DA_5740`, `0x048A_DB00`, `0x00A0_0F00`) and runner hotkeys (`larp` `F5`/`F8`); failing closed per subsystem prevents double-hooking crashes.
- **Reversal:** None; conflict isolation is mandatory for multi-mod compatibility.

## 8. Runner-Aware Hotkey Profiles & MIT-to-GPL Attribution Policy

- **Decision:** Auto-detect the host runner (`larp`, `Vodka`, `darner`, `MiniXS`, `Nerr`, `VIctory`) to select non-conflicting default hotkeys, and port Kerosene (MIT) techniques in clean Rust while retaining MIT copyright/third-party notices alongside GPL-3.0-or-later §7(b) attributions.
- **Why:** Prevents `F5`/`F8` driving lockouts on `larp`/`Vodka` and keeps licensing clean under both MIT and GPL-3.0-or-later.
- **Reversal:** Allow explicit `settings.txt` overrides to take precedence over runner auto-detection.

## 9. Menu Actions Off the Worker Loop, With a Hard Reset

- **Decision:** Menu actions run on their own thread (`menu::start_job`), one at a time, and `tick` only polls the status. `scriptspawn::run_task`/`run_tasks` abort when the task type is gone, give up after four unanswered polls or 12 s, and honour a cancellation epoch. `Ctrl+Shift+F8` (or holding B while the controller drives the menu) calls `menu::reset`: closes the menu, clears queued keys/search, cancels the game task and gives the controller back.
- **Why:** Actions ran synchronously inside the 50 ms worker loop; a task that no script thread picked up waited 300 × 5 s, so the menu, overlay and controller gate froze ("working..." forever, player unable to move). A thread cannot be killed in Rust, so the reset is cooperative: short deadlines plus a cancellable task, and the menu stays usable meanwhile.
- **Reversal:** If a single action must be atomic with the game tick, move that action back into the game-thread queue instead of the job thread.

## 10. Spawn Lists Built Outside the Repository, Keyed by MurmurHash3

- **Decision:** `tools/make_spawn_data.py` converts public name lists (Kerosene `data/vehicles.txt`, chiev-vi `nativedb/names/*.tsv`) into `vehicles.txt` and `ped-models.tsv` in the player's data folder. The key is the low 64 bits of MurmurHash3 x64 128 (seed 0) of the lower-case model name; a row is written only when chiev's `mm3_lo64` table confirms that key. `menu::load` accepts names with spaces and a missing/zero size, asking `spawn::model_size` at run time.
- **Why:** Both the upstream and this core ship no catalogue, so the spawn sections were empty. `AGENTS.md` rule 2 forbids committing game catalogues, so the generated files stay in the data folder beside the log. Confirmed keys avoid spawning arbitrary models from guessed hashes.
- **Reversal:** If a build ever exposes a runtime model-pool enumeration, drop the files and read the pool instead.

## 11. Menu Input Device Setting Gates Navigation, Not the Open Key

- **Decision:** `core/src/input.rs` stores one of three modes (Auto / Keyboard-mouse / Controller). The keyboard hook only queues menu keys while `keyboard_nav()` is true, and `padmenu::run` only drives the menu (and only takes the pad away from the game) while `pad_nav()` is true. F8 and `RB + D-pad left` still open and close the menu in every mode. The setting is saved as `menu_input=` in `settings.txt`.
- **Why:** A controller resting on the table moved the selection while the user typed in the search box. Gating only the open key would let the wrong device trap the player or leave the menu unopenable for the device in hand; gating only navigation keeps an escape hatch always available.
- **Reversal:** If a future device (e.g. a wheel or a second pad) needs its own gate, extend `CHOICES` and the two predicates instead of adding another boolean.

## 12. All Ported Gaps Live in `gaps.rs`, Re-Applied From One Tick

- **Decision:** Rows 241-270 are labelled, slid, helped, dispatched, saved and reset from `core/src/gaps.rs`; `menu.rs` only routes the row to it. Anything the game resets between frames (ghost, no gravity, move rate, no-key immobilizer bits, a locked wanted level, the incremental map reveal) is re-applied from `gaps::tick` on the worker loop. Every teleport path calls `gaps::remember` before moving.
- **Why:** The alternative was ~30 more match arms spread through `menu.rs::row_label`, `slider`, `slide_back`, `run_action`, `help_en` and `english_keys`, where it is easy to update five of six. One module keeps the state next to the code that reads it, and one tick keeps the game and the menu agreeing.
- **Reversal:** If the port count grows enough to need categories, split `gaps.rs` by area (player, world), keeping the same `label`/`slider`/`dispatch` surface.

## 13. Map Reveal Grid Matches the Other Menu's Extents

- **Decision:** The reveal map row sends `SET_MINIMAP_FOW_REVEAL_COORDINATE` over the extents -10,500..3,800 (x) and -8,700..9,600 (y) in 25 m steps (573 × 733 = 420,009 points, about 2,500 points per 50 ms tick, ~8 s), with fog map `0x36548962` and a second press as confirmation.
- **Why:** The other menu measured those extents from the game's own location list and a coarser or narrower grid leaves fog at the edges; a hash the fog manager does not know does nothing at all. The game can only restore fog for the whole map, so a confirmation press protects the player's exploration.
- **Reversal:** If a future build exposes the real map bounds, compute the grid from them instead of constants.

## 14. Keep Gap Rows in One Module and Reapply Persistent Effects

- **Decision:** Extend the `gaps.rs` row range instead of scattering the new player, clock, vehicle and nearby-person actions across `menu.rs`. Persist only reversible state (opacity, drunk, sweat, collision, clock-follow, headlight level and vehicle gravity); reapply effects that the game clears from `gaps::tick`.
- **Why:** The menu has one routing surface for labels, sliders, help, actions and translations. Centralizing new state avoids mismatched row handling; keeping each effect reversible lets reset/unload return the player and current vehicle to normal.
- **Reversal:** Split `gaps.rs` by feature area only if later parity work makes the single module hard to maintain; keep the same menu-facing routing contract.

## 15. Inspect Script Task Types Only on a Script Thread

- **Decision:** `scriptspawn::run_task` and `run_tasks` dispatch task-availability checks, task-type diagnostics, and polling through `scriptthread::call_in`; worker threads must not read the script program from thread-local state.
- **Why:** The spawn log showed a false “no script program is open” result because menu actions run on a worker thread, not a game script thread. Checking in the correct context allows ped and bodyguard creation to reach the registered task.
- **Reversal:** Use a thread-independent task registry only if the runtime exposes one with equivalent validity guarantees.

## 16. Expand Saved-Person Slots Without Changing the Settings Format

- **Decision:** Increase `people::SAVED_COUNT` from 10 to 20 while retaining the existing `personN=<model>,<outfit>` settings keys.
- **Why:** The menu already generates slots and labels from the constant, and settings load/save iterates that same array. Keeping the key shape preserves existing `person1` through `person10` data while adding `person11` through `person20`.
- **Reversal:** If the settings file later needs versioned collections or unbounded slots, migrate through an explicit backward-compatible parser rather than changing the key format in place.

## 17. Police Siren Uses Runtime Vehicle Parts, Not a Missing Native

- **Decision:** Add the four shared police-siren parts through the existing vehicle item registry and `install_item`; the horn then controls the siren. Do not call the siren hash from another game's native database.
- **Why:** The build `1.0.2.1` NativeDB has no `SET_VEHICLE_SIREN`; local vehicle research reports the horn-driven siren comes from the vehicle parts. The action checks for already-installed parts, so repeating it does not add duplicates.
- **Reversal:** Replace the part-based action only if a native or safer game-supported toggle is confirmed for this exact build. Live behavior remains unverified.

## 18. Vehicle Stunts Use Flat Facing and Direct Velocity

- **Decision:** Implement vehicle Dash and Side jump with the build-verified `GET_ENTITY_FORWARD_VECTOR` and `SET_ENTITY_VELOCITY` natives. Flatten and normalize the vehicle's XY facing, derive its right vector, and apply the reference forward/side/up speeds; keep the pure vector calculation unit-tested.
- **Why:** The local Chiev VI trainer documents these actions using this exact movement model, and the NativeDB corroborates both hashes for build `1794606036`. No vehicle stunt native is needed. The source method and native-database attribution are recorded in `NOTICE.md`.
- **Reversal:** Change the speeds or movement model only after live evidence on this build; automated tests verify vector composition, not the in-game feel or vehicle physics.

## 19. RGB Paint Sliders Match the Runtime Vehicle Catalog

- **Decision:** Add red, green, and blue sliders that repaint the nearest vehicle on every channel change. Match the requested RGB value to the nearest paint entry enumerated from the current runtime catalog, then use the existing `set_paint`/respray path; do not write raw RGB values into renderer offsets.
- **Why:** The runtime paint catalog and respray path already handle this build's vehicle item records and refresh. The source research warns that direct extension writes may not appear until a vehicle streams again. Catalog matching is immediately testable as pure RGB distance math without adding engine hooks or static game data.
- **Reversal:** Use exact arbitrary RGB only if a build-verified setter and live evidence prove the renderer updates safely. Current output is limited to the nearest catalog colour, and live behavior remains unverified.
