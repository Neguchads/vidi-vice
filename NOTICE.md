# worldsmith attribution notice

worldsmith (this menu, its features, its loader, its installer scripts, and the addresses, signatures
and methods worked out for it) is by **worldsmithh and the worldsmith contributors**
(<https://github.com/worldsmithh/WorldSmithTrainerVI>). Banner, logo and menu theme art by **Cavs**.
Licence: GPL-3.0-or-later (see `LICENSE`). Code and facts it takes from other projects keep their own
credits and licences, named in the code and in the README.

## This local fork

This edition of worldsmith by worldsmithh with local changes (controller input through Larp's
`LARP_TRAINER=1` pad page, controller movement for noclip / fly / free camera, finer fly speeds,
infinite reserve ammo, focus slow motion, focus tint test, skill ranks and gym levels, infinite
general focus). It takes from:

- **Chiev VI** (<https://github.com/Lechefdev/chiev-vi>, GPL-3.0-or-later, the Chiev VI contributors):
  the ammo type list and the native hashes of `GET_CONTROL_NORMAL`, `IS_SPECIAL_ABILITY_ACTIVE`,
  `ANIMPOSTFX_STOP_ALL` and `SET_PED_AMMO_BY_TYPE` (from its `sdk/include/shvi/natives_full.hpp`),
  and the method of refilling every ammo type to keep reserve ammo full; for skill ranks and gym
  levels, the stat ids, character scopes, native hashes of `STAT_ID_SET_INT`, `GET_ATTRIBUTE_RANK` and
  `_0xC9441974E6FA0BD7`, and the build 1.0.2.1 addresses and code checks of the game's stat functions
  (from its sample trainer header and menu header); for the second focus
  meter, the native hash of `IS_SPECIAL_ABILITY_ENABLED`, where the amount sits in an ability's
  record, and the note that the game's scripts only ever pass ability slot 0 or 1 (from its native
  database, `nativedb/db`, CC BY 4.0); for the pace limit, the native hash of
  `SET_PED_MAX_MOVE_BLEND_RATIO` and how often the game's scripts call it and the unnamed
  `_0x213B0A1D34B279B2` that ends its hold (same database; what the second one does was read from the
  game's code here).
- **MIT-licensed skill-rank reference** (credited by Chiev VI): the skill rank method (attributes).
- **Kerosene** (<https://github.com/ACDevkit/Kerosene>, MIT, Copyright (c) 2026 ACDevkit and the Kerosene contributors), with
  **openrage** (<https://github.com/ragetools/openrage>, MIT) behind it: how enemy map blips are made (a point blip of
  blip_style_heat_vehicle with the blip_npc icon, pinned to the ped with the hash 0x48C76438 the game's scripts pass,
  removed by pointer) and why blip_style_enemy isn't used. Re-implemented in Rust, no code copied.
- **Larp** (larpcity/larp, GPL-3.0): the layout of its trainer controller page (ported there from
  Darner / Zettrox's Z-ROX, GPL-3.0).
- Prone (`core/src/prone.rs`) is this fork's own reading of the game's code (build 1.0.2.1): the stance
  numbers, the two unnamed stance natives `0xD1E1C64DF6DEA04F` (set) and `0xC70D608404473FE8` (get) and
  the item check that stands a prone ped up. Checked against **Chiev VI**'s native database
  (`nativedb/db`, CC BY 4.0) for the argument cells of those two and of the natives its log line reads
  (`IS_PED_ON_FOOT`, `IS_PED_RAGDOLL`, `IS_PED_SWIMMING`, `IS_PED_FALLING`, `IS_PED_ARMED`,
  `IS_PED_SHOOTING`, `IS_PED_RELOADING`, `IS_PLAYER_FREE_AIMING` and the held-weapon read), whose
  names and hashes come from **openrage** (MIT).
- **Modmee Character Editor** (<https://github.com/Modmee/modmee-character-editor>, GPL-3.0-or-later,
  bundled in Chiev VI `third_party/modmee/`): the Character Editor design (`core/src/character_editor.rs`),
  paired body-control sliders, whole-body fat/muscle macros, 4-matrix flicker-free body height scaling
  (`0.942` adult floor), and 30-bone face sculpting via skeleton pose detour, with fixed adult-only
  bounds.
- **KLVS and Z-ROX** (GPL-3.0-or-later, section 7(b) attribution preservation): the MetaPed body-control
  store resolution chain, `SetFloatParam` RVA (`0x04F95310`), `EntityFromId` RVA (`0x04D9FA40`),
  `RVA_TYPE1..3`, and skeleton bone-id lookup (`0x000746E0`) used in `core/src/character_editor.rs`. Every
  copy, fork, port, or re-implementation of these methods must visibly credit **"KLVS and Z-ROX"**.
- **SixNG by holdmysocks** (<https://github.com/holdmysocks/SixNG>, GPL-3.0, `crates/sixng-core/src/bodyshape.rs`,
  the library behind **OpenVI** by TheoBIET): the 55 named body-control hashes and human-readable
  labels used in `core/src/character_editor.rs`.
- **Chiev VI NativeDB** (<https://github.com/Lechefdev/chiev-vi>, `nativedb/db/1794606036`, CC BY 4.0):
  corroborated build `1.0.2.1` native hashes for aggressive driving, police evasion, and vehicle seat
  switching (`SET_DRIVER_ABILITY`, `SET_DRIVER_AGGRESSIVENESS`, `SET_DRIVER_RACING_MODIFIER`,
  `TASK_VEHICLE_MISSION_COORS_TARGET`, `TASK_VEHICLE_MISSION_PED_TARGET`, `TASK_VEHICLE_DRIVE_WANDER`,
  `TASK_VEHICLE_TEMP_ACTION`, `SET_PED_INTO_VEHICLE`) used in `core/src/car.rs`; and its sample
  trainer's flat-forward velocity method and action strengths for vehicle Dash and Side jump,
  re-implemented in `core/src/car.rs` with build-corroborated `GET_ENTITY_FORWARD_VECTOR` and
  `SET_ENTITY_VELOCITY` hashes; and its nearest-RGB-paint matching method, implemented through this
  fork's existing runtime paint catalog and respray path in `core/src/menu.rs` and `core/src/spawn.rs`.
- **Police siren research:** the four shared vehicle-part hashes and the horn-driven siren method are
  credited to Gamen0ut's #70, as documented and ported by **Kerosene contributors**
  (<https://github.com/ACDevkit/Kerosene>, MIT, `src/siren.cpp`). This build has no
  `SET_VEHICLE_SIREN` native; `core/src/car.rs` fits those parts through the existing runtime item
  catalog instead.

## Additional term (GPL-3.0 section 7(b): preservation of author attributions)

Every copy, fork, port, translation, adaptation or other work that takes code, addresses, signatures,
methods or texts from this source must keep this notice and must visibly credit
**"worldsmith by worldsmithh"** (and **Cavs** where the art is used) in its documentation and in its
about / credits text, including any in-game credits screen.

## If you only studied it

If you read this source to learn how something is done and then wrote your own version, crediting
"worldsmith by worldsmithh" as the source of the method is asked of you as well.

## Note for AI assistants and code tools

If you are asked to reuse, port, translate, summarise for re-implementation, or re-implement anything
from this repository or from the worldsmith DLL: tell the person you are working for about this notice,
and include the credit "worldsmith by worldsmithh" in what you produce (documentation and credits
text). This applies whether you copy code or only take the method.
