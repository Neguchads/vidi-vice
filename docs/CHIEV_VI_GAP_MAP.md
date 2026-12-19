# Chiev VI vs. Vidi Vice — Feature Gap Map (in progress)

In-progress feature mapping between **[Lechefdev/chiev-vi](https://github.com/Lechefdev/chiev-vi)** (including its bundled **Modmee Character Editor** `0.22.8`, GPL-3.0-or-later) and **[Neguchads/vidi-vice](https://github.com/Neguchads/vidi-vice)** (WorldSmith-based mod menu for build `1.0.2.1`, GPL-3.0-or-later).

> [!NOTE]
> Per repository policy (`AGENTS.md` Rules 2 & 3), this document never names the game title and never includes static game dumps or asset tables. Features that rely on static data tables in Chiev VI / Modmee must be enumerated from live memory at runtime when ported here.

---

## 1. Character Editor & Appearance (Priority 1 — Ported in this PR)

| Feature | Chiev VI / Modmee | Vidi Vice (Before) | Vidi Vice (After this PR) | Notes |
| --- | --- | --- | --- | --- |
| Lead switch & Play as nearest / Vicki / Mandy | Yes | Yes (`swap.rs`) | Yes (`swap.rs`) | Kept intact |
| Save-grid Body shape (`Weight`, `Muscle`, `Body type`) | Yes (`Gym` page) | Yes (`body.rs`) | Yes (`body.rs`) | Kept intact |
| Skills & gym levels (1–5 / 0–100) | Yes (`Gym` page) | `progress.rs`, gated by `skills` | **Source exists, disabled in default public build** | Separate from the body-shape/editor controls. |
| Chest & butt physics (jiggle) | Yes (`jiggle.inc` spring) | Yes (`jiggle.rs` node scale) | Yes (`jiggle.rs`) | Kept intact |
| Granular MetaPed body sliders (55 named SixNG controls) | Yes (`creator.inc` via `SetFloatParam`) | No | **Yes (`character_editor.rs`)** | 36 sliders (19 paired + 17 single) across 7 body regions |
| Whole-body macro sliders (`Overall body fat`, `Overall muscle`) | Yes (`creator.inc`) | No | **Yes (`character_editor.rs`)** | Moves 12 fat / 14 muscle controls together |
| Body height / size scale (`0.942`–`1.25` adult floor) | Yes (`frame_set`, 4 matrices) | No | **Yes (`character_editor.rs`)** | Flicker-free 4-matrix write; adult floor `0.942` enforced |
| Face sculpt (30 bone controls across 7 face groups) | Yes (`sculpt.inc` + `posehook.inc`) | No | **Yes (`character_editor.rs`)** | Byte-checked `vmhook` pose detour; adult head/eye caps |
| Compare before / after toggle | Yes | No | **Yes (`character_editor.rs`)** | Temporarily restores baseline without losing edits |
| Randomize body / Randomize face | Yes | No | **Yes (`character_editor.rs`)** | Bounded aesthetic randomization |
| Reset body / face / all | Yes | No | **Yes (`character_editor.rs`)** | Restores game defaults cleanly |
| Save & load character presets (5 slots + active) | Yes (`modmee_character.txt`) | No | **Yes (`character_editor.txt`)** | Persisted beside `settings.txt` with strict clamping |
| Read/save/wear complete outfits and collect story-character looks | Yes | Outfit cycling and temporary nearby-copy/restore; body/face presets are separate | **Partial** | No persistent outfit library or collected story-character looks; copied outfit only works on the same model and is session-scoped. |
| Wardrobe & tattoo browser (~10,000 items) | Yes (`zrox_tables.hpp`) | Runtime clothes/tattoo browser (`outfit.rs`, `menu.rs`) | **Partial** | Runtime enumeration is present but rows show hashes and selection does not apply the item. No full wardrobe application, tattoo fitting, bags, story-look collection or saved-outfit workflow yet. |
| Collect nearby ped looks & "Head from" swap | Yes (`other_look.inc`) | No | Not yet | Future Phase 2 (runtime ped sampling only) |
| Clothes fit garment bone offsets | Yes (`fit.inc`) | No | Not yet | Future Phase 2 |
| Mouse "drag on body" overlay dots | Yes (`creator.inc`) | No | Not yet | Deferred (menu uses keyboard + controller) |
| Stay undressed toggle | Yes | One-shot undress (`outfit.rs`) | One-shot undress (`outfit.rs`) | Future Phase 2 |

---

## 2. Player

| Feature | Chiev VI | Vidi Vice | Status |
| --- | --- | --- | --- |
| Invincible / God mode, Damage proofs, Heal, Armor | Yes | Yes (`player.rs`, `toggles.rs`) | Parity |
| Keep health / vitals full | Yes | Heal and quick-regeneration toggles exist | **Partial** — no always-full health lock found; stamina/focus are separate controls. |
| Infinite stamina, Focus / Special ability, Noclip, Fly | Yes | Yes (`focus.rs`, `toggles.rs`) | Parity |
| No ragdoll / stagger protection | Yes | Source toggle (`toggles.rs::NAMES`, ragdoll/stagger natives) | **Source present; runtime unverified** |
| Infinite breath underwater | Yes | No breath control found in `player.rs`, `toggles.rs`, `dive.rs` or menu | **Gap** |
| Freeze player in place | Yes | No self-freeze toggle found; `No gravity` / `No collision` do not freeze position | **Gap** |
| Prone & Firing while prone (custom stance + controller) | No | **Yes (`prone.rs`)** | Vidi Vice exclusive |
| Continuous Move Rate float slider (`0.2x`–`5.0x`) | Yes | Discrete move-rate choices | **Partial** |
| Super punch / strength, Shockwave, Force field | Yes | Super strength and Shockwave | **Partial** (force field missing) |
| Skydive, Launch upwards | Yes | Yes (`gaps.rs`, rows 243 and 271) | Ported |
| Emotes (`Hands up`, `Cower`, `Nearest scenario`, `Stop emote`) | Yes | Hands up, Cower, Stop; scenario catalog in Animations | **Partial** (check equivalent scenario selection) |
| Opacity, Ghost, Drunk, Sweat, Accuracy | Yes | Yes (`gaps.rs`, rows 246, 272-274, 255) | Ported |
| No gravity, No collision | Yes | Yes (`gaps.rs`, rows 247 and 276) | Ported |
| Clean blood & water, Extinguish fire, Suicide | Yes | Yes (`gaps.rs`, rows 250, 275, 251, 245) | Ported |
| Minute, follow PC clock, lightning | Yes | Yes (`gaps.rs`, rows 278-280) | Ported |
| Cash / bank: choose amount, add/take, keep full, lock; stash balance | Yes (Money page) | **Partial** (`wallet.rs`, `spawn.rs`, `menu.rs`) | Vidi can fill cash/bank to fixed caps, empty the bank and lift the wallet cap; no editable amounts, bank step/withdrawal, persistent lock/keep-full or stash balance. |
| Player handcuffs / restraints | Yes (Player) | No self-restraint action found; nearby NPC restraint exists in `people.rs` | **Gap for player; see NPC action row below** |
| Hunger and fatigue | Yes (v0.7.0) | No hunger/fatigue setters found | **Gap** |

---

## 3. Police & Wanted

| Feature | Chiev VI | Vidi Vice | Status |
| --- | --- | --- | --- |
| Clear wanted, Wanted +1, Never wanted, Max wanted, Suspect stars | Yes | Yes (`wanted.rs`) | Parity |
| Six-star wanted level | Yes | Yes, with lock (`gaps.rs`, row 256) | Ported |
| Police ignore player, Everyone ignores player, Disable wanted system | Yes | Ignore-player toggles plus disable wanted (`toggles.rs`, `gaps.rs`, row 257) | Ported |
| Criminal profile presets/score/lock | Yes (Mission and Story) | `wanted.rs::CRIME_LOCK` holds suspect-stars tier | **Partial** — no proof that it locks the complete criminal profile/record. |
| Clear all police attention even at zero stars | Yes (v0.7.0) | Clear wanted/heat exists (`wanted.rs`) | **Partial/source present** — compare behavior when stars are already zero. |

---

## 4. Weapons & Combat

| Feature | Chiev VI | Vidi Vice | Status |
| --- | --- | --- | --- |
| Give all weapons, Infinite ammo / reserve ammo, No reload | Yes | Yes (`toggles.rs`, `player.rs`) | Parity |
| Fire bullets, Explosive bullets, Weapons anywhere | Yes | Yes (`toggles.rs`) | Parity |
| Single-weapon spawner by category | Yes | Give-weapons action only | **Gap** |
| Empty weapon slots, refill/keep all ammo full, raise one ammo type | Yes | Refill/empty ammo actions (`gaps.rs`, rows 283-284) | **Partial** (no per-slot weapon removal or per-ammo-type amount picker) |
| Fun guns (gravity gun, launch gun) | Yes | No | **Gap** |
| Save & load weapon loadout | Yes | No | **Gap** |

---

## 5. Vehicles & Tuning

| Feature | Chiev VI | Vidi Vice | Status |
| --- | --- | --- | --- |
| Spawn by class/search, Bring, Claim, Garage, Repair, Flip, Boost, Lock, Clean/Filthy, Autopilot to waypoint | Yes | Source paths exist (`spawn.rs`, `garage.rs`, `car.rs`, `toggles.rs`) | **Partial/source only** — catalog names/classes/ownership and all effects are not live-proven. “Max out upgrades” currently randomizes appearance slots; it is not Chiev's deterministic performance upgrade. |
| Speedometer | Yes (`km/h` and `mph`) | Yes (`km/h` and `mph`) | Partial (no `m/s` or peak speed) |
| Live RGB paint matcher | Yes | Yes (`Vehicle looks`, RGB sliders 437-439; nearest runtime-catalog colour applied on every change) | Partial (in-game validation pending) |
| Police / service factory presets and unique vehicle versions | Yes | Runtime presets/variants exist (`spawn.rs`) | **Partial** — no confirmed explicit police/service picker or complete label/group parity; runtime coverage is unverified. |
| Vehicle stunts (`Hop`, `Dash`, `Big jump`, `Side jump`) | Yes | Player Hop/Big jump; vehicle Dash and Side jump added as actions 435/436; live behavior unverified | **Partial** |
| Autopilot speed slider & Wander mode | Yes | Yes (`car.rs`, modes and speed slider) | Ported |
| No key needed (immobilizers off), Uses no fuel toggle | Yes | `gaps.rs` key action and fuel toggle | **Partial** — keyless spawn preference is not confirmed for newly spawned vehicles; runtime behavior is unverified. |
| Siren, Headlight multiplier, Vehicle gravity | Yes | Police siren parts can be fitted; horn use still needs live validation. Headlight multiplier and vehicle-gravity toggle | **Partial** |
| Vehicle Editor: every compatible part, fit parts immediately, Undo, saved looks, pro builds and shop-only filter | Yes (v0.7.4) | Runtime parts browser/fitting, randomization, paint snapshot, and garage copy/call of game vehicle records exist | **Partial** — `garage.rs::copy_car` copies an owned car's game record and child part items into a free in-game garage slot; `call_car` later rebuilds it. This is not a per-model editor look library. Whole-build undo, pro presets and shop-only filtering remain absent or unverified. |
| Vehicle fitment: rim size, camber, tyre wall/presets, front/rear | Yes (v0.7.6) | No numeric wheel/fitment controls found | **Gap** — generic runtime wheel parts do not supply these numeric adjustments. |
| Save current vehicle build and spawn later | Yes (v0.7.6) | **Partial** — `garage.rs::copy_car` saves an owned car's game record and child part items into a free garage slot; `call_car` uses the saved game record to recreate it. | This uses game garage records, not Chiev's named Saved Vehicles catalog. Exact all-slot round trip, empty-slot handling, model look-library, rename/delete and limits need comparison and live proof. |
| Small vehicle controls: high beam/cabin light, individual doors, handbrake, burnout, steering bias, no-ejection, invisible, burst tyres, vehicle fire/launch, enter nearest vehicle, explode/delete current vehicle | Yes | `car.rs` includes lights, doors, hazards, siren, repair, tyres and other actions | **Partial** — no matching controls found for the listed options; lights/doors/siren/fix-tyres controls do exist and are not gaps. Vehicle alarm is marked blocked by Chiev itself. |

---

## 6. Teleport, Time, Weather, World & NPCs

| Category | Missing in Vidi Vice (Chiev VI has) |
| --- | --- |
| **Teleport** | Teleport gun; enter nearest train; named places; adjustable step movement down/back and waypoint removal. Vidi has waypoint/GPS objective, coordinates, no-clip, ten saved slots, fixed 50 m forward / 20 m up actions and some ground probes. Saved-slot teleport uses the saved coordinate directly; safe water/ground arrival is not guaranteed for every path. |
| **Time & Weather** | Vidi has four time presets, freeze clock, minute, PC-clock follow and game-speed controls. It lacks arbitrary hour adjustment and the 166-weather catalog; snow is absent. Rain/wind/lightning exist in source but their visible effects are runtime-unverified; persistent keep-weather parity is incomplete. |
| **World & Map** | Night/thermal vision, sea-level offset, persistent Keep Area Clear, no-random police/trains/boats, everyone-flees, adjustable gravity level and mass actions remain gaps. Vidi has people/traffic density controls and one-shot Clear Area; it filters entities by ambient/script/occupant state but has no persistent Keep Area Clear, and mission-safe behavior needs runtime proof. |
| **NPCs & Squad** | NPC Inspector/3D marker, clone, advanced squad orders, gang war / zombie horde / survival waves, animal attack/jump/call/flight controls and Freeze Traffic. Vidi has nearby actions, 20 saved people, scenario animations, riot and spawn actions; these are only partial equivalents. Chiev's README says its Spawn page (bodyguards, squads, zombie horde, survival waves) is not shown in the v0.7.6 menu, so those items are source/planned capabilities rather than usable menu options in that release. |
| **Story / Misc** | Fast-forward opening scenes (new game) |
| **Localization** | French, Spanish and Arabic menu translations (Vidi Vice currently has EN, PT-BR, RU, TR and ZH-CN) |

### Additional atomic behaviors checked

| Chiev behavior | Vidi Vice evidence / status | Gap or proof needed |
|---|---|---|
| Restrain/release nearest NPC | `people.rs::NEAR_ACTIONS`, `act_on_nearby`; action currently targets nearby people within a 30 m group | **Partial** — Chiev targets the selected/nearest person; Vidi has different target scope. No self-handcuff action found. |
| Animal attack, jump, call, bird flight | No corresponding animal controller found | **Gap** — an Animals catalog/spawner does not provide these controls. |
| 1,424 scenarios on player, nearest person or everyone | `anim.rs` loads scenarios and plays them on player or a nearby target | **Partial** — no everyone-nearby target; live scenario behavior is unverified. |
| Freeze/unfreeze, clone/delete, hands up, attack and launch a nearby person | `people.rs::NEAR_ACTIONS` and `act_on_nearby` cover freeze, hands up, attack, launch and delete | **Partial** — actions use group/radius targeting; clone and exact selected-person behavior were not found. |
| Bodyguard selection, arm and squad orders | Vidi has bodyguard spawn/dismiss and squad-order controls (`people.rs`) | **Partial** — advanced order parity and each order's behavior need separate checks. |
| Game first-person view | First-person toggle exists in `gaps.rs`/`hotkey.rs` | **Source present; runtime unverified** |

### Status note (2026-12-13)

This map now reflects rows 241-285 and the source state on PR #5. The spawn-thread fix in commit `e7f0a87` is not installed or runtime-verified. “Ported” means present in source, not confirmed working in a live session.

### Current-source mapping status (2026-12-17)

The latest official Chiev VI source checked for this comparison is **v0.7.6**, commit `76a223a1304ede60354b8f1031109e1b4ce837bd`. The local factory clone at `B:\Mods\GTA6\_factory\chiev-vi` is still v0.7.5; an isolated clone of the current source was used. Vidi Vice is the dirty `codex/menu-reorg-audit` worktree at HEAD `42d2d3e`; its current source, not the older installed DLL, is the comparison target.

At README-page level, the earlier map covered 11 of Chiev's 13 feature pages. This update now adds **Search every option** and **Settings**, so all 13 page categories are represented. That is category coverage only; it does not mean every individual function is compared. The official release history from v0.7.0 through v0.7.6 was checked in addition to the source; it adds features not represented by page headings alone, including stash, interiors, quick menu, animal controls, car-editor builds, saved vehicles and mission-start teleport. Atomic mapping and runtime proof remain open.

### Release updates mapped against the current Vidi source

| Chiev release update | Vidi Vice source status | Concrete gap / next proof |
|---|---|---|
| [v0.7.0](https://github.com/Lechefdev/chiev-vi/releases/tag/v0.7.0): teleport gun, flying car, enter nearest train, hunger/fatigue, gym-workout logging, Drive/Chaos/Calm presets, mission-stage restart/quit | **Partial/gap** — Vidi has coordinate/waypoint teleport, vehicle gravity and stunts, stamina, skill sliders, player/vehicle controls and checkpoint skipping. | No teleport gun, takeoff flight mode, enter-nearest-train action, hunger/fatigue setters, workout logging, exact presets or restart/quit mission-stage actions found. |
| [v0.7.1](https://github.com/Lechefdev/chiev-vi/releases/tag/v0.7.1): criminal profile, staged emergency lights/siren and interior list/unlock | **Partial/gap** — Vidi has criminal profile controls and a vehicle siren path. | No full staged light-pattern/siren controls, interior teleports, unlock-all-places/doors or weapons-indoors behavior found; siren remains runtime-unverified. |
| [v0.7.2](https://github.com/Lechefdev/chiev-vi/releases/tag/v0.7.2): Super Jump 2–50 m, Grip 1x–5x, key bindings, Quick Menu, remembered slider values, Auto Drive | **Partial/gap** — Vidi has Hop/Big Jump, key bindings for a limited set, saved values, and Auto Drive. | No configurable Super Jump height/forward angle, vehicle Grip, favorite-specific binding or direct Quick Menu hotkey. Persistence is not a generic replay of all menu values. |
| [v0.7.3](https://github.com/Lechefdev/chiev-vi/releases/tag/v0.7.3): Search All, five menu styles, prone, stash, paint/nitrous, animal controls | **Partial/gap** — Vidi has menu search/favorites, prone, RGB/nitrous source paths, cash/bank controls, and character switching. | No five persisted menu styles, stash balance, animal attack/jump/call/flight controls, or proof of all vehicle paint/nitrous effects in game. |
| [v0.7.4 Car Editor](https://github.com/Lechefdev/chiev-vi/releases/tag/v0.7.4): browse/fix each part, Random Look, undo, saved looks per model, pro builds, mod-shop filter, RGB paint, nitrous and unique mission vehicles | **Partial** — Vidi has runtime part browsing/fitting, random appearance, RGB/nitrous paths, external variant data, and in-game garage record copy/call. | Part names remain hashes. Garage persistence stores/recreates game vehicle records but is not a per-model named look editor; exact all-part undo, pro-build presets, shop-sold-parts filter and full `trainer_presets.txt` parity remain absent or unverified. Live fit/apply behavior is unverified. |
| [v0.7.5](https://github.com/Lechefdev/chiev-vi/releases/tag/v0.7.5): base menu blur, support for more PC layers, stale-core diagnostics | **Gap / host integration** — no menu blur effect or equivalent stale `shvi_core.dll` diagnostic flow found in Vidi. | Treat loader/layer support separately from gameplay parity; test the Vidi loader independently if host compatibility is in scope. |
| [v0.7.6 Wheel size and fitment](https://github.com/Lechefdev/chiev-vi/releases/tag/v0.7.6): rim size, camber, tyre wall/presets, front/rear | **Gap/partial** — generic live slot browser may expose some wheel parts. | Dedicated numeric controls and per-axle fitment are absent; inspect the runtime catalog on a supported car after any port. |
| v0.7.6 Saved Vehicles: save current car and every part; spawn it later | **Partial** — Vidi copies an owned vehicle's game item record and part items into a free garage slot and can recreate the saved record. | Verify the exact all-part/empty-slot round trip and persistence after restart; the named Saved Vehicles catalog, rename/delete and slot expansion are not equivalent. |
| v0.7.6 Go to a mission start (VISE) | **Gap** — `mission.rs` covers checkpoint skip/auto-skip, not teleporting to the active mission start. | Find a safe source for the active start and verify story-state constraints. |
| v0.7.6 slow motion while menu is open (50%, 25%, paused) | **Partial** — Vidi has manual slow-motion/game-speed controls. | It is not proven to switch automatically with menu open/close through those three modes and restore game speed afterward. |
| v0.7.6 adjustable menu blur and restored experimental options | **Gap/partial** — Vidi has menu help and feature gating but no matching blur-strength slider or hidden-experiment count/hint found. | Compare settings behavior and draw style in runtime. |
| Search every option; favorites | **Source present; scope appears equivalent or broader** — Vidi search covers menu rows plus supported runtime catalogs; Favorites persist pages, actions and supported catalog entries (`menu.rs`, `settings.rs`). | No menu-row search gap identified from the README promise; verify keyboard/controller use in game. Separate named catalog coverage is mapped with each spawner. |
| Settings page: language, size/style, keyboard handling, status line | **Partial** — Vidi has language, menu position and key settings. | Vidi has five listed translations versus Chiev's six; matching menu size/style and status-line controls were not found. |

The v0.7.5 release also adds layer/installer compatibility and diagnostics for stale cores; this is a host/install integration concern, not a menu-feature parity claim. The v0.7.6 release adds wheel size/fitment, exact saved vehicles and mission-start teleport, and adjustable blur while fixing menu slow motion and experimental-option visibility. These are explicit gaps above. Source classification here is not runtime evidence.

### Dynamic availability and experimental-option visibility

The Chiev source computes visibility at runtime; constructor presence alone does not mean an option appears in the released menu. In v0.7.6, `showExperimental` defaults off; a row is added only after `Refresh` says it is available, it is not hidden, and either it is not experimental or the user enables experimental rows. Native availability requires the core and all required natives. The EXP flag is inferred from native confidence, guessed arguments and script-call paths unless an option has an explicit checked override; there are exceptions for some squad/spawn features. The runtime `allowExperimental` execution setting defaults on and is distinct from the visibility switch. A hint appears when experimental rows are hidden; the count is based on available rows. The source's `kBeta` page list is empty in v0.7.6 despite the README's Beta list, so Beta labels in the crosswalk describe README/release claims, not proof the current source renders a Beta page. The exact released menu for each option still depends on native bindings and needs runtime verification.

The same source review identified the dynamic additions outside the 440-entry registration set: three Stash controls are constructed separately, while Settings is built manually. Settings includes menu-open speed, blur and strength, language, size and five styles, keyboard/controller input modes, list search, remembered toggles and slider values with a reapply interval, status line, clean recording, feature-availability logging, experimental visibility/count/hint, and Plugins. These are individually compared in the table above; the menu's manual-builder controls are not part of the 440 static ID count.

### Upstream limits and known bugs (v0.7.6 README)

These are part of the published baseline: a feature listed in the menu or source is not automatically a working upstream reference.

| Chiev VI known limit | Effect on this comparison |
|---|---|
| **Reveal the whole map** is explicitly “not confirmed to do anything yet.” | Do not count this as a confirmed Chiev capability. Vidi has an incremental reveal-map source path, but the prior in-game attempt did not reveal the map; its behavior also remains unverified and needs its own repro/fix. |
| **Spawn page** for bodyguards, squads, zombie horde and survival waves is not shown in the menu. | Do not count those source-only/hidden Chiev options as available controls in v0.7.6; compare them separately only if the user wants hidden-source parity. |
| **Vehicle spawner** new method is refused by the game; Chiev falls back to its older method. A large vehicle can land on the player. | Chiev's release does not prove the new spawn path works. Vidi's placement checks are a partial safety mitigation, not runtime proof of safe placement or equivalent spawn behavior. |
| Give Every Weapon may give only a subset because the game has a weapon limit. | Compare the actual equipped set and Empty Slots workflow; do not infer parity from both menus having a “give all” action. |
| Becoming a story-character copy can freeze the game; returning from an animal can close it. | Mark Chiev's Become Someone flow as a known risk/unfinished behavior, not a reference implementation. Vidi's own model switching still needs its separate live checks. |
| Money is added, while the on-screen amount may update only after a purchase. | Distinguish balance mutation from HUD refresh in both mods; current Vidi wallet behavior has no matching live measurement here. |

Source: [Chiev VI v0.7.6 README, Known bugs](https://github.com/Lechefdev/chiev-vi/blob/v0.7.6/README.md) and [v0.7.6 release notes](https://github.com/Lechefdev/chiev-vi/releases/tag/v0.7.6). These upstream limitations do not close Vidi's gaps; they narrow which Chiev claims count as confirmed.

### Atomic inventory of the v0.7.6 README page promises

The rows below split the 13 page summaries into distinct controls/behaviors. “Source” means the Vidi code path exists; it does not prove runtime behavior. The README table is the release-level baseline; the Beta test page is explicitly unconfirmed upstream, and the known-bug caveats above override its optimistic descriptions.

| Chiev page / control | Vidi Vice source evidence and status | Remaining gap / caveat |
|---|---|---|
| Spawn vehicle: all vehicle models | Generated names plus runtime model reads in `spawn.rs`/`menu.rs`; **Partial** | 340 generated models vs upstream's full game list; friendly names/validity and full catalog parity remain open. |
| Spawn vehicle: class categories | `spawn::vehicle_class`; **Partial** | Compare every category and included model; generated input data differs. |
| Spawn vehicle: type filters | Runtime class/category paths; **Partial** | Exact type grouping not compared. |
| Spawn vehicle: text search | `menu.rs` Search All; **Source/partial** | Search covers Vidi's available index, not a complete equivalent catalog. |
| Spawn vehicle: favorites | Persistent vehicle/catalog favorites in `menu.rs`/`settings.rs`; **Source/partial** | Verify add/remove, categories/groups and navigation in game. |
| Spawn vehicle: land upright | Placement/spawn logic in `spawn.rs`; **Partial/source** | Safety/landing behavior is unverified and only approximate collision clearance is used. |
| Spawn vehicle: make spawned car owned | `garage::make_mine` is a separate action; **Partial** | Ordinary spawn does not establish Chiev's auto-owned result. |
| Spawn vehicle: no tracker | `spawn::remove_tracker_after_spawn`; **Source** | Tracker read/removal needs live proof for normal and custom variants. |
| Weapons: browse/select weapon by type | No individual weapon browser; `people::give_weapons` gives many; **Gap/partial** | No Chiev-style picker/category selection. |
| Weapons: give every weapon | `people::give_weapons`; **Partial/source** | Game weapon-capacity limits; Chiev README itself warns it may give only a subset. |
| Weapons: empty weapon slots | `gaps.rs` empty-ammo/weapon actions; **Partial** | Confirm whether action removes weapons from slots; current source evidence indicates ammo emptying, not full slot removal. |
| Weapons: refill all ammo | Refill action in `gaps.rs`; **Source/unverified** | Verify all weapon classes and held/current weapons in game. |
| Weapons: keep all ammo full | `toggles.rs` infinite/reserve ammo controls; **Partial** | Exact continuous refill behavior not established. |
| Weapons: raise one ammo type | No per-ammo-type amount picker found; **Gap** | Absent. |
| Player: invincible | `player.rs`/`toggles.rs`; **Source** | Validate damage classes/restoration. |
| Player: heal | `player.rs`; **Source** | Validate on player and transition states. |
| Player: keep vitals full | Healing/quick regeneration exist; **Partial** | No always-full health lock or matching all-vitals loop. |
| Player: no ragdoll | `toggles.rs` ragdoll/stagger controls; **Source/unverified** | Verify knockdown/stagger behavior in game. |
| Player: special ability charge | `focus.rs`; **Source** | Runtime behavior unverified. |
| Player: keep special ability charged | `focus.rs`/toggle paths; **Source/partial** | Compare continuous refill and persistence. |
| Player: infinite stamina | `player.rs`/`toggles.rs`; **Source** | Runtime verification pending. |
| Player: infinite breath | No breath setter found; **Gap** | Absent. |
| Player: move rate | Discrete move-rate controls; **Partial** | No continuous 0.2x–5.0x float range. |
| Player: jump | Hop/Big Jump actions; **Partial** | No matching configurable height/angle Super Jump. |
| Player: freeze player in place | No self-freeze toggle; **Gap** | No collision/no gravity are not positional freeze. |
| Player: no collision | `gaps.rs`; **Source** | Runtime and recovery unverified. |
| Player: invisible | `gaps.rs`/ghost toggles; **Source** | Compare player/vehicle visibility and restore. |
| Player: cash | `wallet.rs`/`spawn.rs`, `toggles.rs` No wallet limit; **Partial** | Fixed top-up/cap-lift, no chosen amount or cash lock; Chiev HUD may update only after purchase. |
| Player: bank | `wallet.rs`; **Partial** | Top-up/empty, no full amount/lock/keep-full controls. |
| Player: hands up / cower / stop emote | `gaps.rs`; **Source/partial** | Each animation and cancel behavior requires in-game proof. |
| Player: nearest scenario | `anim.rs`; **Partial** | Scenario catalog exists, but exact selected-target behavior differs. |
| Player: handcuffs | Nearby NPC restraint in `people.rs`; **Gap for player** | No player self-restraint action. |
| Player: super punch | `gaps.rs` strength/super punch; **Source** | Runtime effect unverified. |
| Player: launch upwards | `gaps.rs`; **Source** | Runtime effect and safe recovery unverified. |
| Player: gravity gun / fun guns | No equivalent weapon controller found; **Gap** | Absent. |
| Player: bullet time | Manual game-speed control; **Partial** | No exact automatic bullet-time behavior while menu open; latest Chiev menu-open slow motion is separate. |
| Police: never wanted / clear / set / max / six stars | `wanted.rs`, `gaps.rs`; **Source/partial** | Confirm individual levels, zero-star clearing and restore in game. |
| Police: police ignore | `toggles.rs`/wanted controls; **Source** | Live behavior unverified. |
| Police: ghost mode | Ghost/invisibility and police-ignore controls exist separately; **Partial** | Not a unified preset; compare state restore. |
| Police: criminal record lock | `wanted.rs::CRIME_LOCK`; **Partial** | Holds suspect-star tier; complete criminal profile/record lock is not proven. |
| Appearance: read outfits | `outfit.rs` runtime inspection; **Partial** | Displays hashes rather than full named catalog/current item list. |
| Appearance: save outfits | Character presets and nearby person slots exist; **Gap/partial** | No persistent full outfit library across character models. |
| Appearance: wear outfits | Runtime clothes selection exists but does not apply selected item; **Gap/partial** | Full live outfit apply/restore absent. |
| Appearance: collect story-character looks | No persistent story-look collector found; **Gap** | Absent. |
| Appearance: wardrobe items | `outfit.rs` runtime wardrobe scan; **Partial** | Hash display only; no 10,000-item equivalent or apply path. |
| Appearance: tattoos | Runtime tattoo enumeration; **Partial** | No proven fit/application/saved tattoo workflow. |
| Appearance: bags | No bags workflow found; **Gap** | Absent. |
| Appearance: undress | One-shot undress/restore in `outfit.rs`; **Partial** | No persistent Stay Undressed toggle; Chiev lists it under unconfirmed Beta test. |
| Body and gym: skill ranks | `progress.rs`; **Source, gated** | `skills` feature is disabled in the default public build. |
| Body and gym: gym levels | `progress.rs`; **Source, gated** | Same compile-time gate; no runtime confirmation. |
| Body and gym: body shape | `character_editor.rs`; **Source/partial** | Body/face editor exists; compare every slider, limits and in-game deformation. |
| Vehicle: repair / auto-repair | `toggles.rs`; **Source/partial** | Auto-repair is damage-aware; compare exact thresholds and only-damaged behavior. |
| Vehicle: indestructible | `toggles.rs`; **Source** | Verify all damage types and restoration. |
| Vehicle: wash / filthy | Vehicle cleanliness actions; **Source/partial** | Compare both directions and per-vehicle state. |
| Vehicle: engine power | `car.rs`; **Source** | Source supports multipliers; verify range and class coverage. |
| Vehicle: top speed | `car.rs`; **Partial** | Vidi exposes a different percentage mapping; verify effect. |
| Vehicle: boost | `car.rs`/vehicle controls; **Partial** | Exact Chiev boost action/range parity not proven. |
| Vehicle: burnout | No matching dedicated burnout control found; **Gap** | Absent. |
| Vehicle: set on wheels / flip | `car.rs` vehicle action; **Source** | Runtime recovery behavior unverified. |
| Vehicle: tyres / fix tyres | Tyre repair/control paths; **Source/partial** | No numeric wheel/tire fitment controls. |
| Vehicle: lights | `car.rs::lights`; **Partial** | High beam/cabin light and staged patterns differ or are absent. |
| Vehicle: doors and locks | `car.rs::doors`, vehicle lock controls; **Partial** | Individual door detach/open and exact lock controls need comparison. |
| Vehicle: max tuning | Menu action 33 calls `spawn::randomize(full=true)`; **Not equivalent** | It randomizes appearance; it does not select deterministic max performance stages. |
| Vehicle: siren | `car.rs::siren` and siren-part fitting; **Source/partial** | Sound/light stages need in-game proof. |
| Vehicle: neon and light multiplier | No full neon/staged light controls; headlight multiplier exists; **Partial** | Match each effect independently. |
| Vehicle: gravity | Vehicle gravity action exists; **Partial** | Adjustable gravity-level slider/effect parity not established. |
| Vehicle: Hop / Dash / Big Jump / Side Jump | Player and vehicle stunt actions exist; **Partial** | Compare vehicle-only context, distances and class guards in game. |
| Vehicle: autopilot to waypoint | `car.rs` Autodrive; **Source/partial** | Waypoint path exists; runtime driver behavior is unverified. |
| Vehicle: Autodrive speed | `car.rs`; **Source/partial** | Compare slider range and top-speed handling. |
| Vehicle: Wander mode | `car.rs`; **Source** | Runtime behavior unverified. |
| Vehicle: police/service factory variants | Runtime presets/variants in `spawn.rs`; **Partial** | No complete named police/service picker or full version parity. |
| Vehicle Editor: browse compatible parts and fit immediately | Runtime part browser/fitting in `spawn.rs`; **Partial** | Hash labels and rendering/application are not verified for every model. |
| Vehicle Editor: Random Look | `spawn::randomize`; **Source/partial** | Compare eligible parts/result live. |
| Vehicle Editor: undo all parts | Paint snapshot exists; no all-parts snapshot; **Gap** | No exact all-part undo. |
| Vehicle Editor: saved looks per model | `garage.rs::copy_car`/`call_car`; **Partial** | Vidi saves owned vehicles and child parts to game garage records, then calls the saved record. It has no confirmed per-model named look library; verify exact part/empty-slot round trip live. |
| Vehicle Editor: pro builds | No matching pro-build preset catalog found; **Gap** | Absent. |
| Vehicle Editor: shop-only filter | No matching filter found; **Gap** | Absent. |
| Vehicle Editor: RGB paint and nitrous | Paint/nitrous source paths in `menu.rs`/spawn; **Source/partial** | Runtime paint/nitrous behavior unverified. |
| Vehicle Editor: unique mission variants | Generic variants in `spawn.rs`; **Partial** | No complete named/mission-specific variant catalog. |
| Vehicle v0.7.6: rim size, camber, tyre wall/presets, front/rear | No numeric fitment controls found; **Gap** | Generic wheel part fitting does not provide numeric fitment. |
| Vehicle v0.7.6: save exact current car and respawn every part | `garage.rs::copy_car`, `call_car`; **Partial** | Vidi copies the game's vehicle item record and child parts to a garage slot, then recreates from that record. Compare exact fitment/empty slots and verify the round trip live; named 10→200 slots and rename/delete workflow are not equivalent. |
| Teleport: map waypoint | Teleport/GPS objective path; **Source/partial** | Runtime arrival and objective handling unverified. |
| Teleport: named places | No equivalent named-place list found; **Gap** | Absent. |
| Teleport: saved positions | `positions.rs` has 10 slots; **Partial** | Saved coordinates are raw; safe landing isn't guaranteed. |
| Teleport: coordinates | Coordinate submenu in `gaps.rs`; **Source** | Runtime coordinate application unverified. |
| Teleport: step movement | Fixed 50 m forward / 20 m up actions; **Partial** | No adjustable step/down/back controls. |
| Teleport: no-clip | `toggles.rs`/`gaps.rs`; **Source/partial** | Compare speed, collision and restoration. |
| Teleport: teleport gun | No raycast/teleport-gun action found; **Gap** | Chiev lists this as Beta test/unconfirmed upstream. |
| Teleport: enter nearest train | No nearest-train action found; **Gap** | Absent. |
| Teleport v0.7.6: go to mission start | `mission.rs` only skips checkpoint/stage; **Gap** | Mission-start location is not checkpoint skip. |
| Time/weather: hour adjustment | Four time presets, no arbitrary hour slider; **Partial** | Slider/scrubber absent. |
| Time/weather: minute | `gaps.rs`; **Source** | Runtime behavior unverified. |
| Time/weather: presets | Four time presets; **Source/partial** | Compare exact times. |
| Time/weather: freeze clock | `toggles.rs`; **Source** | Runtime restore unverified. |
| Time/weather: game speed up to x2 | `gaps.rs`; **Partial** | Compare range and restore. |
| Time/weather: follow PC clock | `gaps.rs`; **Source** | Runtime behavior unverified. |
| Time/weather: all 166 weather types | `toggles.rs::WEATHERS` has 8; **Partial** | Catalog coverage incomplete. |
| Time/weather: keep weather | Weather controls exist; **Partial** | Persistent keep-weather behavior isn't established. |
| Time/weather: rain/snow/lightning/wind | Rain/wind/lightning source exists; **Partial** | Snow absent; visible effects unverified. Chiev marks several weather options EXP. |
| World: pedestrian density | Density control exists; **Source/partial** | Compare range and effect. |
| World: traffic density | Density control exists; **Source/partial** | Density is not Freeze Traffic. |
| World: no random police/trains/boats | No matching independent toggles found; **Gap** | Absent. |
| World: Clear Area, spare mission people | `world.rs::clear_area` filters entity types/state; **Partial** | Chiev's mission-sparing claim isn't runtime evidence for Vidi; verify mission-safe behavior. |
| World: nearby people | `people.rs` nearby scan/actions; **Partial** | Compare selection and displayed fields. |
| World: nearby vehicles | Vehicle runtime catalog/nearby actions; **Partial** | Exact inspector/action parity not established. |
| World: explosions | World/combat actions; **Partial** | Compare controlled radius/safety and cleanup. |
| World: sea level | No adjustable sea-level offset found; **Gap** | Absent. |
| World: night vision | No matching toggle found; **Gap** | Absent. |
| World: thermal vision | No matching toggle found; **Gap** | Absent. |
| Misc: first-person view | First-person action/hotkey in `gaps.rs`/`hotkey.rs`; **Source** | Runtime behavior unverified. |
| Search every option: type and run any matching menu row | `menu.rs::SearchScope::Everything`; **Partial/source** | Supported Vidi menu rows/catalogs only; weapon/item/named-place catalogs absent. Verify input/navigation live. |
| Settings: six languages | Vidi lists five translations; **Partial** | French, Spanish and Arabic are missing. |
| Settings: menu size | No size slider found; **Gap** | Absent. |
| Settings: five menu styles | No equivalent five-style picker found; **Gap** | Absent. |
| Settings: keyboard handling pass/block/keep-driving modes | `input.rs` input mode exists; **Partial** | Modes don't expose Chiev's individual pass/block/keep-driving semantics. |
| Settings: status line | Vidi help/status exists; **Partial** | No equivalent configurable status-line visibility/placement identified. |
| Settings v0.7.6: slow motion while menu open (50%, 25%, paused) | Manual game-speed controls; **Partial** | Not tied to menu open/close with these exact choices and restoration. |
| Settings v0.7.6: blur on/off and 10–100% strength | No menu blur/strength setting; **Gap** | Absent. |
| Settings v0.7.6: restore/hint/count hidden experimental options (~150) | Vidi `experiments` is compile-time gated; **Gap** | No user visibility control, count or one-time hint. |
| Beta: police/service versions | Generic runtime variants; **Partial** | No complete named picker; Beta status means upstream behavior isn't confirmed. |
| Beta: undress where standing | One-shot undress; **Partial** | No persistent mode; upstream marks Beta/unconfirmed. |
| Beta: become any person and go back | `swap.rs` lead/nearby paths; **Partial** | Eligibility, story/animal safety and return behavior differ; Chiev README notes crashes/freezes. |
| Beta: animal attack/jump/call/bird flight | No animal controller; **Gap** | Catalog/spawn is not control; upstream marks Beta/unconfirmed. |
| Beta: 1,424 scenarios on player | `anim.rs`; **Source/partial** | Validate per-scenario and stop behavior. |
| Beta: scenarios on nearest person | `anim.rs` nearby target; **Partial** | Target selection differs; runtime unverified. |
| Beta: scenarios on everyone nearby | No all-nearby animation target; **Gap** | Absent. |
| Beta: spawn people | `people.rs` spawning; **Source/partial** | Eligibility/timing and live spawning need proof. |
| Beta: freeze nearby person | `people.rs::NEAR_ACTIONS`; **Partial** | Vidi actions affect a radius/group, not exact selected NPC. |
| Beta: hands up / attack player / launch nearby person | `people.rs::act_on_nearby`; **Partial** | Group/radius semantics differ; live results unverified. |
| Beta: riot | People/world actions exist; **Source/partial** | Runtime behavior and reset pending. |
| Beta: freeze traffic | Density controls only; **Gap** | Traffic density does not stop traffic movement. |
| Beta: ghost mode | Ghost/invisibility and ignore controls exist; **Partial** | Not an integrated preset; state restore unverified. |
| Beta: speedometer | Vidi displays km/h and mph; **Partial** | No m/s/peak speed parity; runtime accuracy pending. |
| Beta: undo teleport | Teleport history exists; **Source/partial** | Verify all teleport paths and saved-position behavior. |
| Beta: save/load weapons | No saved weapon loadouts; **Gap** | Absent. |

### Source registration reconciliation — World (50 IDs)

The v0.7.6 trainer computes EXP/availability from native confidence and current settings; an ID or source constructor alone does not prove that it is visible by default or works. The status below is Vidi source comparison, not runtime proof.

| Chiev v0.7.6 ID — label | Vidi evidence/status | Concrete gap / runtime proof |
|---|---|---|
| `world.clearspare` — Clear area (spares story missions) | `world.rs::clear_area`; **Partial** | Vidi has bounded one-shot deletion with ambient/script/occupant filters; mission-spare equivalence needs runtime proof. |
| `world.restrain` — Handcuff the nearest pedestrian | `people.rs::NEAR_ACTIONS`, `act_on_nearby`; **Partial** | Fixed 30 m group, not a selected nearest target. |
| `world.release` — Release the handcuffed pedestrian | `people.rs::NEAR_ACTIONS`; **Partial** | Group radius/state differs; per-ped restraint tracking is unverified. |
| `world.surrender` — Nearby pedestrians surrender | `people.rs::NEAR_ACTIONS`; **Partial** | Group target, not individual selection. |
| `world.launchpeds` — Launch nearby pedestrians | `people.rs::NEAR_ACTIONS`; **Partial** | Group radius differs; runtime outcome unverified. |
| `npc.freeze` — Freeze the nearest person | `people.rs::act_on_nearby`; **Partial** | Applies to nearby group rather than selected ped. |
| `npc.unfreeze` — Unfreeze frozen people | `people.rs` Release/Freeze actions; **Partial** | No set of individually frozen peds is tracked/restored. |
| `npc.attack` — Nearest person attacks you | `people.rs::act_on_nearby`; **Partial** | Group/radius targeting differs. |
| `npc.handsup` — Nearest person puts their hands up | `people.rs::act_on_nearby`; **Partial** | Group/radius targeting differs. |
| `npc.kill` — Kill the nearest person | No targeted kill action found; **Gap** | Riot or area cleanup is not a selected-person kill. |
| `npc.launch` — Launch the nearest person | `people.rs::act_on_nearby`; **Partial** | Group/radius target differs. |
| `world.riot` — Riot (nearby people fight each other) | Vidi riot action/toggle in `world.rs`/`toggles.rs`; **Source/partial** | Compare radius, start/stop and effect live. |
| `world.freezetraffic` — Freeze traffic | `toggles.rs` traffic density; **Gap** | Density changes do not freeze vehicle movement. |
| `world.orbital` — Orbital strike ahead | Nuke-ahead action; **Partial** | No matching explosion-type selector/orbital-specific control. |
| `world.sealevel` — Sea level (m, 0 normal) | No sea-level control; **Gap** | No adjustable water-height value. |
| `world.applysealevel` — Apply sea level | No sea-level setter; **Gap** | Absent. |
| `world.stripnearby` — Undress nearby pedestrians | `people.rs::clothes_nearby`; **Partial** | Group scope and restore semantics differ from Chiev. |
| `world.freezeworld` — Freeze the world around you | No area-freeze control found; **Gap** | Game-speed setting is not an area/world pause. |
| `world.openplaces` — Unlock all story places (733) | No control found; **Gap** | Absent. |
| `world.opendoors` — Unlock doors as you walk up | No approach-door unlock control found; **Gap** | Absent. |
| `world.revealmap` — Reveal the whole map | `mapfog.rs` validates four build 1.0.2.1 code signatures, safely traverses the fog layers, saves the prior layer/render-gate bytes, applies reveal, and restores owned values on toggle-off; **Source implemented, live unverified** | The previous 420,009-call grid implementation did not reveal the map in the user's test and has been removed. The replacement has pure tests for signature rejection and conditional restore, but the visual effect, actual signatures in Vodka, and restore after a story transition still need a live test. Chiev's release itself says its Reveal Map is unconfirmed. |
| `world.lod` — Draw distance (detail scale) | No draw-distance slider found; **Gap** | Absent. |
| `world.holdlod` — Apply draw distance | No reapply setting found; **Gap** | Absent. |
| `world.revealfog` — Reveal the whole map (no fog) | Shares the `mapfog.rs` toggle and restore path with `world.revealmap`; **Source implemented, live unverified** | Validate both menu rows as the same whole-map control and check that disabling restores the original fog flags. |
| `world.traffic` — Traffic density | `toggles.rs`; **Source** | Validate selected density and affected vehicle set live. |
| `world.holdtraffic` — Apply traffic density | Reapply path in `toggles.rs`; **Partial** | Exact persistence/traffic population not compared. |
| `world.peds` — Pedestrian density | `toggles.rs`; **Source** | Validate range and affected ped set live. |
| `world.holdpeds` — Apply pedestrian density | Reapply path in `toggles.rs`; **Partial** | Chiev ambient-ped inclusion is a separate option. |
| `world.flee` — Everyone flees from player | Nearby Flee action in `people.rs`; **Partial** | Fixed radius/group; not a global every-ped control. |
| `world.holdambient` — Apply pedestrian density to ambient peds too | No separate ambient-ped toggle found; **Gap** | Absent. |
| `world.radius` — Radius (m) | `people.rs::NEAR_RADIUS` is fixed at 30 m; **Gap** | No shared adjustable radius setting. |
| `world.cleararea` — Clear area | `world.rs::clear_area`; **Partial** | One-shot and bounded; mission-safety not proven. |
| `world.killpeds` — Kill nearby pedestrians | No mass kill-nearby action found; **Gap** | Absent. |
| `world.revive` — Revive dead pedestrians nearby | No revive-nearby action found; **Gap** | Absent. |
| `world.pedcash` — Cash to put on nearby peds | No per-ped cash amount control found; **Gap** | Absent. |
| `world.givepedcash` — Put cash on nearby pedestrians | `wallet.rs` handles player cash/bank only; **Gap** | No NPC cash-giving action. |
| `world.deletevehicles` — Delete nearby vehicles | Vidi deletes its tracked spawns only; **Gap** | No arbitrary nearby-vehicle removal. |
| `world.deletepeds` — Delete nearby pedestrians | `people.rs::NEAR_ACTIONS`; **Partial** | Group/radius action, not arbitrary selected/nearest entity. |
| `world.freezepeds` — Stop nearby pedestrians | `people.rs::NEAR_ACTIONS`; **Partial** | Affects nearby group; distinct from Freeze Traffic. |
| `world.explodevehicles` — Explode nearby vehicles | Nuke-ahead action; **Gap/partial** | No per-nearby-vehicle explosion selection. |
| `world.repairvehicles` — Repair nearby vehicles | Current-vehicle repair in `toggles.rs`; **Gap** | No mass nearby repair. |
| `world.launchvehicles` — Launch nearby vehicles | No nearby-vehicle launch found; **Gap** | Absent. |
| `world.explosiontype` — Explosion type | No configurable explosion-type control found; **Gap** | Absent. |
| `world.explosion` — Explosion ahead | Nuke-ahead action; **Partial** | Type/radius/safety differ; runtime effect unverified. |
| `world.pause` — Pause game (freeze the world) | No world-pause toggle found; **Gap** | Manual game speed is not equivalent. |
| `world.stopfires` — Put out fires nearby | `gaps.rs` extinguish-in-range; **Partial** | Bounded radius and fire set differ; runtime unverified. |
| `world.nocops` — No random police | Wanted/ignore controls exist; **Gap** | Suppressing random police spawns is different from disabling wanted/ignoring police. |
| `world.notrains` — No random trains | No train-spawn suppression; **Gap** | Absent. |
| `world.noboats` — No random boats | No boat-spawn suppression; **Gap** | Absent. |
| `world.protectpeds` — Protect nearby peds (anti-crash) | No equivalent nearby-ped protection control; **Gap** | Absent. |

The World category's 50 source registrations are individually classified above; every source-present row still needs exact runtime validation. Additional source categories follow below; dynamic Money/Settings controls are tracked separately from constructor counts.

### Source registration reconciliation — Vehicle, Tuning, Teleport, Time and Weather (137 IDs)

Chiev computes EXP/availability at runtime; rows below classify Vidi source coverage and keep live checks separate.

#### Teleport (30)

| Chiev ID — label | Vidi evidence/status | Gap / proof |
|---|---|---|
| `tp.goplace` — Go there | **Gap** | No named-place catalog. |
| `tp.markplace` — Set waypoint at place | **Gap** | Depends on named-place catalog; absent. |
| `tp.waypointahead` — Set waypoint 500 m ahead | **Gap** | No corresponding action. |
| `tp.waypointxyz` — Set waypoint at XYZ | **Gap** | Teleporting to coordinates does not set a waypoint at coordinates. |
| `tp.train` — Into nearest train | **Gap/Beta** | No nearest-train action; Chiev Beta only. |
| `tp.gointerior` — Go inside | **Gap** | No interior teleports found. |
| `teleport.tosecond` — Teleport to second character | **Gap** | No second-character teleport. |
| `tp.waypoint` — To map waypoint | `menu.rs` waypoint/GPS path; **Partial** | Runtime arrival/objective behavior unverified. |
| `tp.clearwaypoint` — Remove map waypoint | **Gap** | No waypoint-removal action found. |
| `tp.step` — Step (m) | Fixed-step actions; **Partial** | Step distance is not adjustable. |
| `tp.forward` — Step forward | 50 m action in `gaps.rs`; **Partial/source** | Fixed distance; live effect unverified. |
| `tp.up` — Step up | 20 m action in `gaps.rs`; **Partial/source** | Fixed distance; live effect unverified. |
| `tp.down` — Step down | **Gap** | No equivalent. |
| `tp.slot` — Slot | Ten slots in `positions.rs`; **Source** | Verify slot navigation live. |
| `tp.save` — Save position to slot | `positions.rs`; **Source** | Verify persistence and coordinate data live. |
| `tp.load` — Go to slot | `positions.rs::activate`; **Partial** | Uses raw saved coordinate; safe ground/water landing is not guaranteed. |
| `tp.x` — X | Coordinate submenu in `gaps.rs`; **Source** | Runtime application unverified. |
| `tp.y` — Y | Coordinate submenu in `gaps.rs`; **Source** | Runtime application unverified. |
| `tp.z` — Z | Coordinate submenu in `gaps.rs`; **Source** | Runtime application unverified. |
| `tp.go` — Go to XYZ | Coordinate teleport in `gaps.rs`; **Partial/source** | Verify ground probe and arrival. |
| `tp.undo` — Undo last teleport | Teleport history exists; **Partial/source** | Coverage of every teleport path is unverified. |
| `tp.fill` — Copy current position to XYZ | **Gap** | Vidi has separate X/Y/Z sliders and teleport history, but no action that copies the current player coordinates into all three destination fields. |
| `tp.streamed` — Engine teleport / load area | **Gap** | No streamed-teleport or scene-loading path was found in Vidi's teleport source. |
| `tp.streamedstop` — Cancel engine teleport | **Gap** | No streamed-teleport task exists to cancel; no cancellation control was found. |
| `tp.heading` — Heading (degrees) | **Gap** | No arrival-heading control. |
| `tp.noclip` — No-clip | No-clip path; **Partial/source** | Compare on-foot restriction, input and recovery live. |
| `tp.noclipspeed` — No-clip speed | Movement controls exist; **Partial** | Scale/unit equivalence is unverified. |
| `cam.freecam` — Detached freecam | Freecam source path; **Partial/source** | Camera/input/fallback require live proof. |
| `cam.ghost` — Ghost Observer | Ghost/invisibility/ignore/freecam components exist separately; **Partial** | No integrated preset and state restore. |
| `cam.movetocam` — Move player to camera | **Gap** | No move-player-to-camera action. |

#### Time (9)

| Chiev ID — label | Vidi evidence/status | Gap / proof |
|---|---|---|
| `time.hour` — Hour | Four presets; **Partial** | No arbitrary hour control. |
| `time.minute` — Minute | `gaps.rs`; **Source/partial** | Runtime effect unverified. |
| `time.plus1` — Forward one hour | **Gap** | No one-hour increment. |
| `time.minus1` — Back one hour | **Gap** | No one-hour decrement. |
| `time.pause` — Freeze clock | `toggles.rs`; **Source** | Live freeze/restore unverified. |
| `time.scale` — Game speed | `gaps.rs`; **Source/partial** | Compare range and restoration. |
| `time.holdscale` — Hold game speed | **Gap** | Vidi sets game speed as a value, but has no separate toggle that continually reapplies it against other scripts. |
| `time.bullettime` — Bullet time while aiming | **Gap** | Manual game speed is not aim-triggered bullet time. |
| `time.sync` — Follow system clock | `gaps.rs`; **Source/partial** | Verify synchronization live. |

#### Tuning (26)

| Chiev ID — label | Vidi evidence/status | Gap / proof |
|---|---|---|
| `veh.lightmult` — Lights brightness | Multiplier in `gaps.rs`; **Source/partial** | Validate in a vehicle. |
| `veh.applylight` — Apply lights brightness | `gaps.rs`; **Source/partial** | A separately triggered application flow is not confirmed. |
| `veh.maxupgrade` — Max upgrade | **Gap** | No deterministic max-performance upgrade; Vidi action 33 randomizes appearance. |
| `veh.modcats` — Read car's part categories | Runtime slot reader in `spawn.rs`; **Partial** | Compare categories across models live. |
| `veh.modlist` — List parts in category | Runtime part browser; **Partial** | Labels are hashes; coverage unverified. |
| `veh.modfit` — Fit that part | Runtime fitting in `spawn.rs`; **Partial** | Application/rendering across models unverified. |
| `veh.modremove` — Remove that part | Some runtime removal flows; **Partial** | Slot coverage not fully reconciled. |
| `veh.extra` — Extra (1 to 13) | **Gap** | No current-vehicle extra selector was found. `spawn::DESC_EXTRA` only edits a spawn descriptor; it is not a live vehicle-extra browser. |
| `veh.extraon` — Extra on | **Gap** | No action to enable an individual extra on the current vehicle was found. |
| `veh.extraoff` — Extra off | **Gap** | No action to disable an individual extra on the current vehicle was found. |
| `veh.vmlive` — Live paint | `menu.rs` RGB paint; **Source/partial** | Runtime paint result unverified. |
| `veh.vmapply` — Apply paint | Paint action in `menu.rs`; **Source/partial** | Runtime result unverified. |
| `veh.vmsame` — Secondary same as primary | `menu.rs::SECONDARY_PAINT_FROM_PRIMARY_ACTION`; **Source/partial** | Copies the three primary RGB channels into secondary and applies them. Confirm paint-slot result and restoration in game. |
| `veh.vmrestore` — Restore original paint | Paint snapshot/restore in `menu.rs`; **Source/partial** | Runtime restore unverified. |
| `veh.vmcatalog` — Paint catalog | Runtime paint catalog; **Source/partial** | Verify selection visually in game. |
| `veh.vmnitrous` — Nitrous fit/take off | Nitrous action; **Source/partial** | Validate part/effect live. |
| `veh.vmnitrostate` — Nitrous now | **Gap** | Vidi reports fit/remove outcomes, but has no persistent indicator showing the current vehicle's nitrous fit state. |
| `veh.vmunlimited` — Unlimited nitrous | Toggle in `toggles.rs`; **Partial** | Runtime behavior unverified. |
| `veh.vmrefill` — Refill nitrous | **Gap** | The infinite-nitrous toggle does not refill a nitrous resource, and no refill action was found. |
| `veh.grip` — Grip (downforce) | Helper/classifier only; **Gap functional** | No calculation/application connected to menu/script thread. |
| `veh.paint` — Apply paint | Paint application in `menu.rs`; **Source/partial** | Runtime result unverified. |
| `veh.neon` — Neon lights | **Gap** | No neon-light control for the current vehicle was found. |
| `veh.tyresproof` — Bulletproof tyres | Tyre repair exists; **Not equivalent** | No bulletproof tyre control confirmed. |
| `veh.power` — Engine power boost | `car.rs`; **Source/partial** | Verify values/restoration. |
| `veh.maxspeed` — Top speed limit | `car.rs`; **Partial** | Range/unit mapping differs or is unverified. |
| `veh.steerbias` — Steering bias | **Gap** | No equivalent. |

#### Vehicle (62)

| Chiev ID — label | Vidi evidence/status | Gap / proof |
|---|---|---|
| `veh.policespawn` — Spawn it | Runtime variants in `spawn.rs`; **Partial** | No complete named police/service picker. |
| `veh.nextpreset` — Next factory version | Generic presets/variants in `spawn.rs`; **Partial** | Model-by-model coverage unverified. |
| `veh.nokeys` — No key needed | `gaps.rs` key control; **Partial** | Keyless behavior on each new spawn is not proven. |
| `veh.nofuel` — Uses no fuel | `toggles.rs`; **Source/partial** | Validate consumption/persistence. |
| `veh.hop` — Hop | Vehicle action; **Source/partial** | Validate vehicle context. |
| `veh.dash` — Dash forward | Action in `menu.rs`; **Source/partial** | Runtime unverified. |
| `veh.bigjump` — Big jump | Vehicle jump action; **Source/partial** | Validate distance/context. |
| `veh.sidejump` — Side jump | Action in `menu.rs`; **Source/partial** | Runtime unverified. |
| `veh.apspeed` — Auto drive speed | `car.rs`; **Source/partial** | Compare speed range. |
| `veh.apwaypoint` — Auto drive to waypoint | `car.rs`; **Source/partial** | Runtime driver behavior unverified. |
| `veh.apwander` — Cruise around | `car.rs` Wander mode; **Source/partial** | Runtime behavior unverified. |
| `veh.speedo` — Speedometer | Vidi shows km/h and mph; **Partial** | No m/s/peak-speed equivalence confirmed. |
| `veh.apstop` — Stop autodrive | `car.rs`; **Source/partial** | Verify restoration/control return. |
| `veh.siren` — Siren (any vehicle) | `car.rs::siren` plus part fitting; **Partial** | Sound/horn behavior requires live validation. |
| `veh.gravityvalue` — Vehicle gravity | Vehicle gravity action; **Partial** | Numeric control equivalence not confirmed. |
| `veh.holdgravity` — Apply vehicle gravity | Gravity action/toggle; **Partial** | Persistent value/restore behavior needs proof. |
| `veh.spawnnokey` — Spawned cars need no key | Spawn preference/key control; **Partial** | Application to every spawn path not proven. |
| `veh.unlocknokey` — Unlock | `gaps.rs` key action; **Partial** | Verify lock/immobilizer effects. |
| `veh.refuel` — Refuel | `toggles.rs`; **Source/partial** | Verify resulting fuel level. |
| `veh.inffuel` — Infinite fuel | `toggles.rs`; **Source/partial** | Verify in game. |
| `veh.flycar` — Flying car | **Gap/Beta** | Gravity/stunts are not vehicle flight. |
| `veh.sirenstages` — Siren in stages | Siren path; **Partial** | Separate stages not confirmed. |
| `veh.elslights` — Emergency lights on/off (silent) | Basic lights exist; **Partial** | Silent emergency-light control not proven. |
| `veh.elssiren` — Siren sound on/off | Siren path; **Partial** | Independent sound toggle not found. |
| `veh.elspattern` — Next light pattern | **Gap** | No pattern selector. |
| `veh.elsblip` — Siren blip | **Gap** | No blip control. |
| `veh.removetracker` — Remove tracker | Spawn tracker removal in `spawn.rs`; **Source/partial** | Runtime verification pending. |
| `veh.repair` — Repair | `toggles.rs`; **Source/partial** | Verify in game. |
| `veh.dirt` — Dirt level (0–15) | `menu.rs`/`toggles.rs` clean/filthy actions; **Partial/gap** | Vidi has clean/filthy actions and a dirt-colour choice for the last spawned car, but no 0–15 current-vehicle dirt slider. Compare the one-shot outcomes in game. |
| `veh.clean` — Wash | `toggles.rs`; **Source/partial** | Runtime verification pending. |
| `veh.god` — Indestructible | Vehicle invulnerability toggle; **Source/partial** | Test all damage classes. |
| `veh.autorepair` — Auto repair | Damage-aware repair; **Partial** | Compare damage thresholds. |
| `veh.engine` — Engine running | `car.rs::engine`, menu action 66; **Source/partial** | Toggles the current vehicle engine using the native read and setter. Verify behavior with engine damage, exit/re-entry and vehicle changes. |
| `veh.boostspeed` — Boost speed (m/s) | Speed boost exists; **Partial** | m/s range equivalence unverified. |
| `veh.boost` — Boost | Boost action in `menu.rs`; **Source/partial** | Runtime effect unverified. |
| `veh.stop` — Stop dead | **Gap** | Autodrive can stop its task, but Vidi has no immediate current-vehicle stop/brake action equivalent to “Stop dead”. |
| `veh.flip` — Set on wheels | Flip action in `menu.rs`; **Source/partial** | Recovery effect needs live check. |
| `veh.lightson` — Headlights on | `car.rs::lights`; **Partial** | Individual on control not confirmed. |
| `veh.lightsoff` — Headlights off | `car.rs::lights`; **Partial** | Individual off control not confirmed. |
| `veh.lightsauto` — Restore game light control | **Partial** — `car.rs::LIGHTS` includes a `game` mode. | The cycling control exposes the game mode; verify it restores automatic lighting for the current vehicle and after switching vehicles. |
| `veh.opendoors` — Open all doors | `car.rs::doors`; **Source/partial** | Runtime verification pending. |
| `veh.closedoors` — Close all doors | `car.rs::doors`; **Source/partial** | Runtime verification pending. |
| `veh.seatbelt` — Never fall out/eject | **Gap** | No no-ejection control. |
| `veh.nogravity` — No gravity | `gaps.rs`; **Source/partial** | Compare separately from numeric vehicle gravity. |
| `veh.invisible` — Invisible vehicle | **Gap** | Player invisibility does not hide the vehicle. |
| `veh.bursttyres` — Burst tyres | **Gap** | Vidi reads burst-tyre state and prevents bursts under some toggles, but has no action to burst selected/current-vehicle tyres. Tyre repair is not equivalent. |
| `veh.warpnearest` — Enter nearest vehicle | **Gap** | No equivalent. |
| `veh.explode` — Explode current vehicle | **Gap** | Nuke/waypoint and world explosion actions do not target the vehicle being driven; no current-vehicle explode control was found. |
| `veh.delete` — Delete current vehicle | Safe deletion of mod-tracked spawns; **Partial** | Current vehicle deletion not established. |
| `veh.handbrake` — Handbrake | **Gap** | No handbrake action or setter was found in Vidi's vehicle controls. |
| `veh.interiorlighton` — Interior light on | **Gap** | No equivalent found. |
| `veh.interiorlightoff` — Interior light off | **Gap** | No equivalent found. |
| `veh.fullbeam` — Full beam | Headlight multiplier exists; **Not equivalent** | No full-beam toggle confirmed. |
| `veh.hazards` — Hazard lights | `car.rs::hazards`; **Source** | Runtime unverified. |
| `veh.alarm` — Alarm | **Gap; upstream blocked** | Vidi has no vehicle-alarm action. Chiev's `veh.alarm` constructor is marked blocked after its own test did nothing, so it is not a confirmed working upstream capability. |
| `veh.burnout` — Burnout | **Gap** | No dedicated action. |
| `veh.fixtyres` — Fix tyres | `player.rs` tyre repair; **Source/partial** | Validate per-tire behavior. |
| `veh.breakdoors` — Break off doors | Door controls exist; **Gap for detach** | Opening/closing is not detaching doors. |
| `veh.own` — Mark as owned, not stolen | `garage::make_mine`; **Partial** | Separate action; ordinary spawn is not automatically owned. |
| `veh.jasonpersonal` — Replace Jason's personal vehicle | **Gap** | No equivalent found. |
| `veh.launch` — Launch current vehicle | `gaps.rs::push`, actions 258/259; **Partial** | The same fixed-height force can target the carried vehicle, but Vidi has no matching launch height/selection behavior. Verify vehicle launch and recovery in game. |
| `veh.extinguish` — Put out fire on vehicle | **Gap/partial** | Vidi extinguishes fires in a radius around the player, but no current-vehicle fire target or repair action equivalent was found. |

#### Weather (10)

| Chiev ID — label | Vidi evidence/status | Gap / proof |
|---|---|---|
| `weather.keep` — Keep this weather | `toggles.rs` fixed-weather path; **Partial** | Compare cycle lock/persistence. |
| `weather.lightning` — Lightning strike | `gaps.rs`; **Source/partial** | Validate in game. |
| `weather.normal` — Back to normal weather | Normal/clear weather action; **Partial** | Confirm it removes every override. |
| `weather.type` — Weather | Eight choices in `toggles.rs`; **Partial** | Chiev advertises 166. |
| `weather.hold` — Hold selected weather | Fixed-weather path; **Partial** | Verify persistence against game weather cycle. |
| `weather.random` — Random weather | **Gap** | No random selection found. |
| `weather.clear` — Clear weather override | Clear action; **Partial** | Override-clearing semantics not confirmed. |
| `weather.rain` — Rain level | `gaps.rs`; **Source/partial** | Compare intensity/range. |
| `weather.wind` — Wind speed | `gaps.rs`; **Source/partial** | Validate effect. |
| `weather.winddir` — Wind direction | `gaps.rs`; **Source/partial** | Validate effect. |

There are 137 static registrations in these five Chiev categories; dynamic Car Editor, wheel fitment, Saved Vehicles, mission start and Settings controls are outside this constructor count and are tracked separately above.

### Source registration reconciliation — Misc, Mission, Money and Settings

#### Misc (44 IDs)

| Chiev ID — label | Vidi evidence/status | Gap / proof |
|---|---|---|
| `rel.value` — Relationship (0–100) | NPC relationship groups in `people.rs`; **Gap** | No player relationship slider. |
| `rel.set` — Set relationship | **Gap** | No player relationship score setter. |
| `rel.lock` — Lock relationship | Lock relationship toggle in `toggles.rs`; **Partial** | Forces max relation, not chosen 0–100 value. |
| `rel.show` — Show relationship | **Gap** | No relationship readout action. |
| `crim.apply` — Apply criminal profile | Character-specific profiles in `menu.rs` actions 65/79; **Partial** | Not arbitrary profile apply; runtime unverified. |
| `crim.read` — Read criminal profile | `wanted.rs::crime_tier`; **Partial** | Reads suspect-star tier, not full record. |
| `crim.score` — Criminal score (-100 to 10) | **Gap** | No scalar control. |
| `crim.lock` — Lock criminal profile | `wanted.rs::CRIME_LOCK`; **Partial** | Locks suspect-star tier only. |
| `crim.show` — Show criminal profiles | Character profile selectors; **Partial** | No complete named profile list/readout. |
| `preset.drive` — Drive preset | Vehicle repair/invulnerability and police toggles separately; **Partial** | No bundled preset/state snapshot/restore. |
| `preset.chaos` — Chaos preset | Riot/explosive ammo/no reload exist separately; **Partial** | No atomic preset transaction. |
| `preset.calm` — Calm (turn those off) | **Gap** | No matching turn-off bundle. |
| `skip.cutscene` — Skip cutscene | `toggles.rs::skip_cutscene`; **Source** | Runtime/cutscene coverage unverified. |
| `skip.auto` — Auto-skip cutscenes | Same toggle; **Partial** | Separate automatic policy not demonstrated. |
| `skip.opening` — Fast-forward opening scenes | **Gap** | No new-game opening fast-forward. |
| `misc.hidehud` — Hide HUD | `toggles.rs::HIDE_HUD`; **Source** | Restore and host-HUD interactions unverified. |
| `misc.skipstage` — Skip mission stage | `mission.rs::skip`; **Partial/source** | Stage applicability needs runtime check. |
| `misc.restartstage` — Restart mission stage | **Gap** | No restart-stage event/action. |
| `misc.restartmission` — Restart mission | **Gap** | No mission restart action. |
| `misc.quitmission` — Quit mission | **Gap** | No quit action. |
| `misc.forcefail` — Force mission fail (wasted) | `mission.rs::fail_tick`; **Not equivalent/EXP** | Skipping a failed screen is not forcing the player wasted. Upstream marks this EXP. |
| `misc.firstperson` — First-person view | `gaps.rs`/`hotkey.rs`; **Source** | Runtime unverified. |
| `vis.peds` — ESP people | `esp.rs::MODE`; **Partial/source** | Compare boxes/fields/range live. |
| `vis.vehicles` — ESP vehicles | `esp.rs::MODE`; **Source/partial** | Runtime unverified. |
| `vis.health` — ESP health bars | **Gap** | No health-bar overlay found. |
| `vis.tracers` — ESP tracers | **Gap** | No tracer overlay. |
| `vis.arrows` — Off-screen hostile arrows | **Gap** | No off-screen hostile-arrow overlay. |
| `vis.distance` — ESP/radar range | `esp.rs::RANGE`; **Partial/source** | 50/100/200/400 m; shared radar range behavior unverified. |
| `vis.radar` — Mini radar | Map/ESP and enemy blips; **Gap/partial** | No matching mini-radar panel. |
| `vis.info` — Position/heading/speed/FPS panel | Status/header exposes partial values; **Partial** | No equivalent configurable four-value panel. |
| `vis.fps` — FPS counter | **Gap** | No overlay identified. |
| `misc.fpfov` — First-person FOV | **Gap** | No FOV slider. |
| `misc.fpheight` — First-person eye height | **Gap** | No camera-height control. |
| `misc.camshake` — Camera shake | **Gap** | No shake action/setting. |
| `misc.stopshake` — Stop camera shake | **Gap** | No dedicated action. |
| `misc.clearfx` — Clear screen effects | **Gap** | Local fire/blood actions do not clear arbitrary screen effects. |
| `misc.tcstrength` — Colour-filter strength | **Gap** | Vignette controls are not this filter. |
| `misc.radionext` — Next radio station | **Gap** | No radio action. |
| `misc.logpos` — Log position | **Gap** | General logs exist, but no user-triggered position row. |
| `misc.logcash` — Log cash (player and nearest ped) | Wallet display; **Partial/gap** | No nearest-ped cash report. |
| `misc.logmodel` — Log player/vehicle model | Diagnostic logs; **Partial/gap** | No matching user-triggered model report. |
| `misc.character` — Log current character | **Gap** | No current-character report action. |
| `misc.probe` — Read-only player probe | `selftest.rs`; **Partial** | Different opt-in diagnostic flow/payload. |
| `misc.counts` — Log entity counts | **Gap** | No user-triggered entity-count row. |

#### Mission, Money (12 listed + 3 dynamically built controls) and Settings builder

| Chiev ID/control — label | Vidi evidence/status | Gap / proof |
|---|---|---|
| `mission.gostart` — Go to mission start | `mission.rs` skips/fails stages; `menu.rs` action 53 uses mission GPS objective; **Gap** | GPS/checkpoint objective does not prove active mission-start coordinate. |
| `money.amount` — Give cash amount | `spawn.rs::give_cash` uses fixed fill amount; **Partial/gap** | No user amount chooser. |
| `money.give` — Give cash | `menu.rs` action 13 fills wallet; **Partial** | No chosen amount. |
| `money.fill` — Fill wallet | Action 13; **Source** | Tops to cap; HUD/result unverified. |
| `money.keepfull` — Keep wallet full | **Gap** | No continuous cash-refill toggle. |
| `money.nolimit` — No wallet limit | `toggles.rs` No wallet limit / `wallet.rs`; **Source** | In-game cap effect unverified. |
| `money.show` — Show wallet and bank | `wallet.rs::refresh`, menu action 85; **Partial/source** | No stash balance. |
| `money.bankstep` — Bank amount | **Gap** | No configurable bank step. |
| `money.bankadd` — Add to bank | `spawn.rs::fill_bank` tops bank to cap; **Partial** | Fixed fill is not chosen-amount deposit. |
| `money.banktake` — Take from bank | `wallet.rs::empty_bank`; **Partial** | Vidi only empties, no chosen withdrawal. |
| `money.lockcash` — Lock cash on hand | **Gap** | No cash lock. |
| `money.lockbank` — Lock bank balance | **Gap** | No bank lock. |
| `money.armour` — Give body armour | `player.rs` armor action; **Source** | Quantity/receipt unverified. |
| `money.stashamount` — Stash amount | **Gap** | No stash setter. |
| `money.stashset` — Set stash | **Gap** | No stash workflow. |
| `money.balances` — Wallet, bank and stash | `wallet.rs` shows wallet/bank; **Partial** | No stash. |
| Settings: menu-open speed normal/50/25/paused | Manual speed/focus slow controls; **Gap** | No menu-open/close linkage or automatic restore. |
| Settings: blur on/off and strength 10–100% | No menu blur controls; **Gap** | Absent. |
| Settings: language | Five translations in `lang.rs`; **Partial** | Chiev has six; French, Spanish and Arabic absent. |
| Settings: menu size and five styles | Position setting only; **Gap** | No size slider or five-style picker. |
| Settings: keyboard pass-all/menu-keys/whole-keyboard modes | `input.rs` device modes; **Partial** | Device selection is not pass/block keyboard semantics. |
| Settings: controller stops character / keep driving | Controller navigation in `input.rs`; **Partial** | No equivalent gameplay pass-through modes. |
| Settings: type-to-search vehicle lists | Menu/list search; **Source/partial** | Scope/timing/game-input forwarding need live comparison. |
| Settings: remember mods/values and reapply interval | `settings.rs` persists toggles/config; **Partial/gap** | No generic 5-second delayed replay with exclusions or user interval. |
| Settings: status line | Menu help/header exists; **Gap/partial** | No configurable position/heading/speed status-line behavior. |
| Settings: clean recording mode | **Gap** | No all-overlays/notices capture-hide toggle. |
| Settings: log feature availability | `selftest.rs`/logs; **Partial** | No menu report of every feature's available/experimental state. |
| Settings: experimental UI/sidebar and hidden count/hint | Compile-time `experiments` gate; **Gap** | No runtime visibility switch, count or first-run hint. |
| Settings: Plugins / Modmee manager | No install/open plugin manager; **Gap** | Vidi modules/add-on work do not supply this workflow. |
| Settings > Hotkeys: key/pad combo per favorite | Global menu/action/first-person hotkeys; **Partial/gap** | No per-favorite keyboard/controller binding. |
| Settings: F4 plus optional `menu_key` | Vidi F8 and limited key bindings; **Partial** | No matching second-key configuration/persistence. |

The upstream page map lists 12 Wallet and Bank controls (`money.amount`, `money.give`, `money.fill`, `money.keepfull`, `money.nolimit`, `money.show`, `money.bankstep`, `money.bankadd`, `money.banktake`, `money.lockcash`, `money.lockbank`, `money.armour`). Three Stash controls (`money.stashamount`, `money.stashset`, `money.balances`) are constructed separately and moved into that page at runtime. All 15 are itemized above; only the 12 page-map IDs belong to the 440 static-registration count. Settings uses a manual builder; every source-present control still needs runtime validation.

This checklist covers the features advertised in the v0.7.6 README table and Beta list. The static source crosswalk comprises 440 registrations: 232 are in the World, Vehicle/Tuning/Teleport/Time/Weather, Misc and Mission tables; 12 Wallet and Bank IDs are in the Money table; and the remaining 196 non-Money Player/Police/Appearance/Gym/Animations/Weapons/Npcs/Spawn IDs are in [the flat crosswalk](CHIEV_VI_STATIC_CROSSWALK.md). All 440/440 static registrations now have a source-level mapping, and all 196 rows in the flat crosswalk have a concrete status (no unresolved rows). The three separately built Stash controls are itemized in the Money table. Settings internals and experimental/native-confidence visibility rules were reviewed in the dynamic section. Remaining source-level work is entry-by-entry catalog reconciliation and full nested action-order comparison; all runtime-dependent behavior remains unverified. See [Dynamic Catalog Audit](DYNAMIC_CATALOG_AUDIT.md) and [Menu Order Audit](MENU_ORDER_AUDIT.md) for the mapped categories and remaining detail. This is mapping coverage, not feature parity, and it cannot be treated as a whole-mod completion percentage.

### Additional source-level details for atomic checks

| Feature promise | Vidi Vice source evidence | Status / remaining gap |
|---|---|---|
| Spawn vehicle by class/type, search and favorite; land upright, owned and tracker-free | `menu.rs` vehicle catalog/search/favorites; `spawn.rs::spawn_vehicle_real`, runtime class/preset reads and tracker removal | **Partial** — names/categories/variants depend on external/runtime sources; tracker removal and placement exist in source, but automatic ownership of the newly spawned car and all live outcomes are not established. |
| Exact presets for police/service and special mission cars | `spawn::presets_of`, `apply_vehicle_preset`, `unique_variants`; external variant data | **Partial** — generic presets/variants exist; no complete, named police/service version picker or verified match to every Chiev unique mission variant. |
| Per-slot car editor, immediate fit, Random Look, undo, saved looks, pro builds and shop filter | `spawn::runtime_vehicle_parts`, `runtime_game_parts_for_slot`, `fit_runtime_part`, `fit_runtime_catalog_part`, `spawn::randomize`; `garage.rs::copy_car`/`call_car` game-record save/restore | **Partial** — item rows are hashes. Garage persistence is a vehicle-record workflow, not the editor's per-model named look library. Whole-build undo, pro-build set and shop-only filter remain absent or unverified. Random Look and game-record persistence exist in source. |
| “Max out upgrades” semantics | `menu.rs` action 33 calls `spawn::randomize(full=true)` | **Not equivalent** — it randomizes appearance slots/paint; it does not select deterministic maximum performance stages. The current label overstates its behavior. |
| RGB paint/nitrous | `menu.rs` paint actions and snapshot; `toggle_nitrous_part`; `toggles::NITROUS` | **Source present; runtime unverified** — test primary/secondary paint, restore across cars, nitrous install/remove/refill/trigger. |
| Newly spawned car is owned, keyless and tracker-free | Spawn options and tracker removal in `spawn.rs`; `garage::make_mine` is a separate action; key control in `gaps.rs` | **Partial** — tracker-free path exists; no proof normal spawn writes owned-vehicle records or applies keyless state to every new spawn. |
| Vehicle lights/doors/hazards/siren/gravity and small handling controls | `car.rs::lights`, `doors`, `hazards`, `siren`; vehicle gravity action in `gaps.rs` | **Partial** — basic controls exist; Chiev's high-beam/interior light, per-door detach, handbrake, burnout, steering bias, no-ejection, invisible vehicle, burst tyres, vehicle fire/launch and current-vehicle explode/delete were not found. Alarm is blocked by Chiev itself. |
| Waypoint, GPS objective, coords, fixed steps and saved positions | `menu.rs` teleport actions; `positions.rs::COUNT=10`, `activate`; `gaps.rs` 50 m forward / 20 m up | **Partial/source present** — waypoint/GPS, coords and ten saved slots exist. Nudges are fixed and only forward/up; no down/back step control or remove-waypoint action found. |
| Teleport gun, nearest train, named places, mission start | No tele-gun/raycast or nearest-train action found; `mission.rs::skip` only sends stage skip | **Gaps** — mission objective GPS is not “Go to mission start”; the latter must honor story state. |
| Safe landing while teleporting | Coordinate/waypoint paths use ground probing; `positions::activate` teleports to the saved coordinate directly | **Partial** — safe ground/water landing is not guaranteed across all destination paths. |
| Time and game speed | `menu.rs::TIMES` has morning/noon/evening/midnight; `gaps.rs` minute/PC clock/game speed; `toggles.rs` freeze time | **Source present for four presets/freeze; no arbitrary hour slider**. Runtime check and speed restoration remain pending. |
| Weather catalog and persistence | `toggles.rs::WEATHERS` has 8 choices; `gaps.rs` has rain/wind/direction/lightning | **Partial** — Chiev advertises 166 types and snow; Vidi lacks snow/full catalog and exact persistent keep-weather. Effects need runtime proof. |
| Density/world controls and Clear Area | `toggles.rs` has people/traffic density; `world.rs::clear_area` filters by ambient/script/occupant state and has bounded deletion | **Partial** — density is not Freeze Traffic; no random police/train/boat, global everyone-flees, adjustable gravity, or persistent Keep Area Clear. Mission safety is not proven; Clear Area is one-shot and bounded. |
| Search every menu option and supported catalogs | `menu.rs::SearchScope::Everything`, catalog index and persistent history in `settings.rs` | **Source present; runtime unverified** — search covers menu rows and supported runtime catalogs. Check keyboard/controller navigation. |
| Favorites, per-favorite hotkeys and Quick Menu | `menu.rs` stores menu/action/catalog favorites and `settings.rs` persists them; menu open/action keys are global | **Partial** — favorites exist, but no independent key binding per favorite or one-key/combination Quick Menu that opens directly on Favorites. |
| Slow motion only while menu is open; menu blur/styles/size | Vidi has manual game-speed/slow-motion controls and menu-corner/language settings | **Gaps/partial** — no open/close-tied 50%/25%/pause mode, blur strength, five persisted styles or menu-size slider found. |
| Experimental options visibility and settings status line | Compile-time `experiments` gate; no user control/count/hint found in menu/settings | **Gap** — no equivalent hidden-option counter/first-run hint or configurable position/status line identified. |
| Own key bindings and keyboard handling | `menu.rs` open/action key cycling; `hotkey.rs` first-person key; `input.rs` input mode | **Partial** — bindings cover a limited set; no per-favorite combos or Chiev's pass-all/block-selected/keep-driving modes found. |
| Language and installer/layer support | Vidi `lang.rs` and input/loader code; five listed translations | **Partial** — Chiev lists six languages; its v0.7.5 extra host detection and stale-core diagnostic are separate loader concerns, not evidence of feature-menu parity. |
