# Chiev VI vs. Vidi Vice — Feature Gap Map

Comprehensive feature mapping between **[Lechefdev/chiev-vi](https://github.com/Lechefdev/chiev-vi)** (including its bundled **Modmee Character Editor** `0.22.8`, GPL-3.0-or-later) and **[Neguchads/vidi-vice](https://github.com/Neguchads/vidi-vice)** (WorldSmith-based mod menu for build `1.0.2.1`, GPL-3.0-or-later).

> [!NOTE]
> Per repository policy (`AGENTS.md` Rules 2 & 3), this document never names the game title and never includes static game dumps or asset tables. Features that rely on static data tables in Chiev VI / Modmee must be enumerated from live memory at runtime when ported here.

---

## 1. Character Editor & Appearance (Priority 1 — Ported in this PR)

| Feature | Chiev VI / Modmee | Vidi Vice (Before) | Vidi Vice (After this PR) | Notes |
| --- | --- | --- | --- | --- |
| Lead switch & Play as nearest / Vicki / Mandy | Yes | Yes (`swap.rs`) | Yes (`swap.rs`) | Kept intact |
| Save-grid Body shape (`Weight`, `Muscle`, `Body type`) | Yes (`Gym` page) | Yes (`body.rs`) | Yes (`body.rs`) | Kept intact |
| Skills & gym levels (1–5 / 0–100) | Yes (`Gym` page) | Behind `skills` feature | Behind `skills` feature | Kept intact |
| Chest & butt physics (jiggle) | Yes (`jiggle.inc` spring) | Yes (`jiggle.rs` node scale) | Yes (`jiggle.rs`) | Kept intact |
| Granular MetaPed body sliders (55 named SixNG controls) | Yes (`creator.inc` via `SetFloatParam`) | No | **Yes (`character_editor.rs`)** | 36 sliders (19 paired + 17 single) across 7 body regions |
| Whole-body macro sliders (`Overall body fat`, `Overall muscle`) | Yes (`creator.inc`) | No | **Yes (`character_editor.rs`)** | Moves 12 fat / 14 muscle controls together |
| Body height / size scale (`0.942`–`1.25` adult floor) | Yes (`frame_set`, 4 matrices) | No | **Yes (`character_editor.rs`)** | Flicker-free 4-matrix write; adult floor `0.942` enforced |
| Face sculpt (30 bone controls across 7 face groups) | Yes (`sculpt.inc` + `posehook.inc`) | No | **Yes (`character_editor.rs`)** | Byte-checked `vmhook` pose detour; adult head/eye caps |
| Compare before / after toggle | Yes | No | **Yes (`character_editor.rs`)** | Temporarily restores baseline without losing edits |
| Randomize body / Randomize face | Yes | No | **Yes (`character_editor.rs`)** | Bounded aesthetic randomization |
| Reset body / face / all | Yes | No | **Yes (`character_editor.rs`)** | Restores game defaults cleanly |
| Save & load character presets (5 slots + active) | Yes (`modmee_character.txt`) | No | **Yes (`character_editor.txt`)** | Persisted beside `settings.txt` with strict clamping |
| Wardrobe & tattoo browser (~10,000 items) | Yes (`zrox_tables.hpp`) | Outfit next / remove piece | Not yet | Requires runtime enumeration (Rule 2 forbids static lists) |
| Collect nearby ped looks & "Head from" swap | Yes (`other_look.inc`) | No | Not yet | Future Phase 2 (runtime ped sampling only) |
| Clothes fit garment bone offsets | Yes (`fit.inc`) | No | Not yet | Future Phase 2 |
| Mouse "drag on body" overlay dots | Yes (`creator.inc`) | No | Not yet | Deferred (menu uses keyboard + controller) |
| Stay undressed toggle | Yes | One-shot undress (`outfit.rs`) | One-shot undress (`outfit.rs`) | Future Phase 2 |

---

## 2. Player

| Feature | Chiev VI | Vidi Vice | Status |
| --- | --- | --- | --- |
| Invincible / God mode, Damage proofs, Heal, Armor | Yes | Yes (`player.rs`, `toggles.rs`) | Parity |
| Infinite stamina, Focus / Special ability, Noclip, Fly | Yes | Yes (`focus.rs`, `toggles.rs`) | Parity |
| Prone & Firing while prone (custom stance + controller) | No | **Yes (`prone.rs`)** | Vidi Vice exclusive |
| Continuous Move Rate float slider (`0.2x`–`5.0x`) | Yes | Discrete move-rate choices | **Partial** |
| Super punch / strength, Shockwave, Force field | Yes | Super strength and Shockwave | **Partial** (force field missing) |
| Skydive, Launch upwards | Yes | Yes (`gaps.rs`, rows 243 and 271) | Ported |
| Emotes (`Hands up`, `Cower`, `Nearest scenario`, `Stop emote`) | Yes | Hands up, Cower, Stop; scenario catalog in Animations | **Partial** (check equivalent scenario selection) |
| Opacity, Ghost, Drunk, Sweat, Accuracy | Yes | Yes (`gaps.rs`, rows 246, 272-274, 255) | Ported |
| No gravity, No collision | Yes | Yes (`gaps.rs`, rows 247 and 276) | Ported |
| Clean blood & water, Extinguish fire, Suicide | Yes | Yes (`gaps.rs`, rows 250, 275, 251, 245) | Ported |
| Minute, follow PC clock, lightning | Yes | Yes (`gaps.rs`, rows 278-280) | Ported |

---

## 3. Police & Wanted

| Feature | Chiev VI | Vidi Vice | Status |
| --- | --- | --- | --- |
| Clear wanted, Wanted +1, Never wanted, Max wanted, Suspect stars | Yes | Yes (`wanted.rs`) | Parity |
| Six-star wanted level | Yes | Yes, with lock (`gaps.rs`, row 256) | Ported |
| Police ignore player, Everyone ignores player, Disable wanted system | Yes | Ignore-player toggles plus disable wanted (`toggles.rs`, `gaps.rs`, row 257) | Ported |

---

## 4. Weapons & Combat

| Feature | Chiev VI | Vidi Vice | Status |
| --- | --- | --- | --- |
| Give all weapons, Infinite ammo / reserve ammo, No reload | Yes | Yes (`toggles.rs`, `player.rs`) | Parity |
| Fire bullets, Explosive bullets, Weapons anywhere | Yes | Yes (`toggles.rs`) | Parity |
| Single-weapon spawner by category | Yes | Give-weapons action only | **Gap** |
| Empty weapon slots, Refill single ammo type | Yes | Refill/empty ammo actions (`gaps.rs`, rows 283-284) | **Partial** (not per slot/type) |
| Fun guns (gravity gun, launch gun) | Yes | No | **Gap** |
| Save & load weapon loadout | Yes | No | **Gap** |

---

## 5. Vehicles & Tuning

| Feature | Chiev VI | Vidi Vice | Status |
| --- | --- | --- | --- |
| Spawn by class, Search, Bring, Claim, Garage, Repair, Flip, Boost, Max upgrades, Lock, Clean/Filthy, Autopilot to waypoint | Yes | Yes (`spawn.rs`, `garage.rs`, `car.rs`, `toggles.rs`) | Parity |
| Speedometer | Yes (`km/h` and `mph`) | Yes (`km/h` and `mph`) | Partial (no `m/s` or peak speed) |
| Live RGB paint matcher | Yes | Yes (`Vehicle looks`, RGB sliders 437-439; nearest runtime-catalog colour applied on every change) | Partial (in-game validation pending) |
| Police / service factory presets | Yes | No | **Gap** |
| Vehicle stunts (`Hop`, `Dash`, `Big jump`, `Side jump`) | Yes | Player Hop/Big jump; vehicle Dash and Side jump added as actions 435/436; live behavior unverified | **Partial** |
| Autopilot speed slider & Wander mode | Yes | Yes (`car.rs`, modes and speed slider) | Ported |
| No key needed (immobilizers off), Uses no fuel toggle | Yes | Yes (`gaps.rs`, row 260; fuel toggle) | Ported |
| Siren, Headlight multiplier, Vehicle gravity | Yes | Police siren parts can be fitted; horn use still needs live validation. Headlight multiplier and vehicle-gravity toggle | **Partial** |

---

## 6. Teleport, Time, Weather, World & NPCs

| Category | Missing in Vidi Vice (Chiev VI has) |
| --- | --- |
| **Teleport** | Named location presets, step nudges, safe ground/water landing |
| **Time & Weather** | Snow and full weather catalog; current menu has minute, PC clock, game speed, rain/wind controls and lightning, but not every weather type |
| **World & Map** | Night/thermal vision, sea-level offset, persistent Keep Area Clear; mission-safe Clear Area behavior still needs verification |
| **NPCs & Squad** | NPC Inspector/3D marker, freeze/clone, gang war / zombie horde / survival waves, remaining advanced squad orders, Freeze Traffic and per-entity no-random-spawn controls. Saved people now have 20 slots. |
| **Story / Misc** | Fast-forward opening scenes (new game) |
| **Localization** | French, Spanish and Arabic menu translations (Vidi Vice currently has EN, PT-BR, RU, TR and ZH-CN) |

### Status note (2026-12-13)

This map now reflects rows 241-285 and the source state on PR #5. The spawn-thread fix in commit `e7f0a87` is not installed or runtime-verified. “Ported” means present in source, not confirmed working in a live session.
