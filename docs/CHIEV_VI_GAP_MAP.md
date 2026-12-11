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
| Continuous Move Rate float slider (`0.2x`–`5.0x`) | Yes | Only fixed fast-run toggle | **Gap** |
| Super punch, Shockwave, Force field | Yes | No | **Gap** |
| Skydive (180 m up), Launch upwards | Yes | No | **Gap** |
| Emotes (`Hands up`, `Cower`, `Nearest scenario`, `Stop emote`) | Yes | No | **Gap** |
| Opacity slider, Ghost mode, Drunk toggle, Sweat slider, Accuracy slider | Yes | Only see-through self toggle | **Gap** |
| No gravity (ped/entity), No collision | Yes | No | **Gap** |
| Clean blood & water, Extinguish fire, Suicide | Yes | No | **Gap** |

---

## 3. Police & Wanted

| Feature | Chiev VI | Vidi Vice | Status |
| --- | --- | --- | --- |
| Clear wanted, Wanted +1, Never wanted, Max wanted, Suspect stars | Yes | Yes (`wanted.rs`) | Parity |
| Six-star wanted level | Yes | No | **Gap** |
| Police ignore player, Everyone ignores player, Disable wanted system | Yes | No | **Gap** |

---

## 4. Weapons & Combat

| Feature | Chiev VI | Vidi Vice | Status |
| --- | --- | --- | --- |
| Give all weapons, Infinite ammo / reserve ammo, No reload | Yes | Yes (`toggles.rs`, `player.rs`) | Parity |
| Fire bullets, Explosive bullets, Weapons anywhere | Yes | Yes (`toggles.rs`) | Parity |
| Single-weapon spawner by category | Yes | No | **Gap** |
| Empty weapon slots, Refill single ammo type | Yes | No | **Gap** |
| Fun guns (gravity gun, launch gun) | Yes | No | **Gap** |
| Save & load weapon loadout | Yes | No | **Gap** |

---

## 5. Vehicles & Tuning

| Feature | Chiev VI | Vidi Vice | Status |
| --- | --- | --- | --- |
| Spawn by class, Search, Bring, Claim, Garage, Repair, Flip, Boost, Max upgrades, Lock, Clean/Filthy, Autopilot to waypoint | Yes | Yes (`spawn.rs`, `garage.rs`, `car.rs`, `toggles.rs`) | Parity |
| Speedometer | Yes (`km/h` and `mph`) | Yes (`km/h` only) | Partial (`mph` gap) |
| Police / service factory presets | Yes | No | **Gap** |
| Vehicle stunts (`Hop`, `Dash`, `Big jump`, `Side jump`) | Yes | No | **Gap** |
| Autopilot speed slider & Wander mode | Yes | Fixed waypoint autopilot | **Gap** |
| No key needed (immobilizers off), Uses no fuel toggle | Yes | Refuel action & fuel toggle | **Gap** |
| Siren toggle, Headlight multiplier, Vehicle gravity slider | Yes | Lights on/off, Hazards | **Gap** |

---

## 6. Teleport, Time, Weather, World & NPCs

| Category | Missing in Vidi Vice (Chiev VI has) |
| --- | --- |
| **Teleport** | Named location presets, Coordinate entry, Step nudges, Undo last teleport |
| **Time & Weather** | Minute control, Follow PC clock, Freeze clock, Game speed up to `2x`, Rain/snow/wind sliders, Lightning strike, Full 166 weather types |
| **World & Map** | Reveal full map (FOW), Night/thermal vision, Sea level offset, Clear area sparing mission peds |
| **NPCs & Squad** | Full 1,424-animation player (self/nearest/nearby), Handcuff/release/surrender/launch/freeze NPCs, Gang war / Zombie horde / Survival waves, Squad tactical commands (follow/hold/bring/ride/defend/keep up/loadout), Freeze traffic, No random police/trains/boats |
| **Story / Misc** | Fast-forward opening scenes (new game) |
| **Localization** | Chiev VI has EN, FR, ES, PT, ZH, AR; Vidi Vice has EN, RU, TR, ZH-CN (PT-BR, FR, ES, AR missing in-menu) |
