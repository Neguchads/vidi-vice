# Menu Order Audit — Vidi Vice, Kerosene and Chiev VI

Status date: 2026-12-17. Source-level only. This records page order and the current mismatch; it is not a runtime screenshot audit.

## Source baselines

- Kerosene official current source: `main` `b18f3ea`; published `v0.13.1-alpha` tag `732dd890`.
- Chiev VI official latest release: `v0.7.6` `76a223a`; its release page marks it Latest.
- Vidi Vice: worktree `codex/menu-reorg-audit`, HEAD `42d2d3e`, existing local source changes preserved.

## Root menu order

| Mod | Root order in source | Conditions / notes |
|---|---|---|
| Kerosene | Search All → Favorites → Player → Weapons → Vehicle → Teleport → Spawner → World → NPC Inspector → Visuals → Creator & Freecam → Spooner → Sandbox → Mission → Addons → Settings | Addons appears only when at least one addon is known. Search and Favorites were promoted to the top in 0.13.0. |
| Chiev VI | Favourites → Search every option → Player → Appearance → Animations → Money → NPCs → Police → Mission → Vehicle → Weapons → Spawn → Teleport → World → Beta test → Settings | Beta is conditional on experimental visibility; unavailable/hidden pages and controls are filtered after refresh. |
| Vidi Vice | Player → Weapons → Vehicles → Character & body → People → World → Police → Teleport → Money & Jason & Lucia → Story → Camera & GUI → Menu | `SECTIONS[0..TOP)` (indices 0–11) are the root groups; Favorites/Search are under Menu rather than root. Sections 12–53 are nested pages/submenus. |

**Finding:** Vidi's current top-level order and grouping differ from both upstream menus. It lacks root-level Search/Favorites, merges/splits categories differently, and has no equivalent root entries for some Kerosene pages (Spooner/Sandbox/conditional Addons). Chiev's Spawn page is present in source but hidden in the v0.7.6 menu per its README.

## Proposed Vidi hierarchy for review

1. Search All
2. Favorites
3. Player — health, focus/abilities, movement, character switching, body/clothes, skills
4. Weapons — grants, ammo, prone behavior; future individual weapon catalog/editor when implemented
5. Vehicles — My Vehicles, Spawn, Tuning/Parts, Looks/Paint, Controls, Autodrive
6. People — NPC Inspector, Ped Spawner, Saved People, Bodyguards/Squads, Animations
7. Police — wanted level, heat, profile-related controls
8. Teleport — waypoint, mission objective, coordinates, saved positions
9. World — map/ESP, weather/time, traffic, ambient actions and clearing
10. Story — mission/checkpoint and Jason/Lucia controls
11. Money & Progress — wallet/bank and character skills/training
12. Camera & Interface — free camera, first person, HUD, menu appearance/input
13. Creator — only implemented world editing tools; keep Spooner/Sandbox out of the visible menu until their workflows exist
14. Settings — language, controls, persistence, reset, diagnostics

This proposal keeps implemented functionality discoverable and groups related actions. Do not add empty upstream pages as if the features exist. When a capability is later ported, place it in the relevant group and keep its availability/experimental state visible.


## Ordered section headings and Vidi locations

Chiev `Trainer::Ordered(Category)::kSections` supplies the heading order below; action rows inside each heading are ordered by the ID lists in that source. Category availability and EXP visibility filter rows at render time. Vidi locations refer to the exact current `SECTIONS` indices (0–53), not proposed replacements.

| Chiev page | Ordered Chiev headings | Current Vidi path(s) |
|---|---|---|
| Player | Health → Abilities → Movement → Visibility and state → Emotes → Fun → Prone → Super powers | Player (0), Movement (42), Movement → Prone (26), Player effects → Player status (43 → 38) |
| Appearance | Outfits → Wardrobe → Basics and undress → Tattoos → Bags → Size → Look like → Clothes in place | Character & body (3), Clothes (19), Body (20), Character editor (27), body pages (28–34), Editor tools (46), face pages (35, 47–49), Character presets (36) |
| Animations | Animations | People (4) → Animations (37) |
| Money | Wallet and bank → Stash | Money & Jason & Lucia (8) → Money (23) |
| NPCs | Become someone → Play as an animal → Spawn people → Bodyguards and squad → Squad orders → People around you → Nearest person | People (4) → Ped spawner (40), Animations (37); World (5) → Spawn (22), Traffic (21) |
| Police | Wanted level | Police (6) |
| Mission | Mission → Cutscenes → Go to a mission start → Relationship and criminal profile → Jason and Lucia → Spawn story characters | Story (9), Money & Jason & Lucia (8), People (4) |
| Vehicle | Condition → Driving → Stunts → Lights and doors → Lights and siren → Auto drive → Speedometer → Personal vehicle → Police and service version → Factory versions | Vehicles (2) → Spawn preferences (51), My vehicles (14) → Autodrive (41), Tuning (15) → Current vehicle parts (52), Looks (16) → Vehicle paint (53), Controls (17) |
| Weapons | Weapons → Ammo → Gun modes → Wear | Weapons (1), Bullets (13) |
| Spawn | Models → Clean up → Spawn people | Vehicles (2), People (4) → Ped spawner (40), Spawn (22). Chiev README says the Spawn page does not appear in v0.7.6. |
| Teleport | Quick → Freecam → Places → Interiors → Saved positions → Waypoint → Coordinates → Undo | Teleport (7) → Coordinates (39) |
| World | Population → Area → Nearby vehicles → Map → Open access → Water → Physics → Scenery | World (5) → Map & ESP (44), Weather & time (45), Traffic (21), Spawn (22) |
| Weather | Weather → Rain, snow and storms → Wind → Sky | World (5) → Weather & time (45) |
| Misc | HUD → Presets → First person → Visuals → Screen and sound → Logging | Camera & GUI (10), Menu (11), World (5), Weather & time (45) |
| Beta | No ordered list confirmed; source `kBeta` page list is empty in v0.7.6 | No Beta page; Vidi experimental rows are distributed among sections. |
| Settings | Settings and its child pages; complete child order not covered in this pass | Menu (11) → Favorites (50), Keys (24); other settings are in Menu rows. |

### Chiev's merged page contents

The table above groups headings by the feature's `Category`. The actual UI merges several categories into one root page with `MenuHost`; `BuildMenu` appends them in the enum/category loop order. Effective source composition is:

| Visible root page | Category sections in append order |
|---|---|
| Player | Player: Health → Abilities → Movement → Visibility and state → Emotes → Fun → Prone → Super powers; then Gym: Skill ranks → Gym levels → Chest → Belly → Hips and waist → Buttocks → Back and shoulders → Neck → Arms → Legs → Body apply method (test) |
| Police | Police: Wanted level |
| Appearance | Appearance: Outfits → Wardrobe → Basics and undress → Tattoos → Bags → Size → Look like → Clothes in place |
| Animations | Animations: Animations |
| Money | Money: Wallet and bank → Stash |
| NPCs | NPCs: Become someone → Play as an animal → Spawn people → Bodyguards and squad → Squad orders → People around you → Nearest person |
| Mission | Mission: Mission → Cutscenes → Go to a mission start → Relationship and criminal profile → Jason and Lucia → Spawn story characters |
| Vehicles | Vehicle: Condition → Driving → Stunts → Lights and doors → Lights and siren → Auto drive → Speedometer → Personal vehicle → Police and service version → Factory versions; then Tuning: Performance → Parts → Paint and neon → Extras → Tyre smoke and lights |
| Weapons | Weapons: Weapons → Ammo → Gun modes → Wear |
| Spawn | Spawn: Models → Clean up. The “Spawn people” IDs are moved to NPCs/Mission and do not remain in this category; v0.7.6 does not show this root page. |
| Teleport | Teleport: Quick → Freecam → Places → Interiors → Saved positions → Waypoint → Coordinates → Undo |
| World | Time: unsectioned “More” rows in registration order — Day cycle speed → Hour → Minute → Forward one hour → Back one hour → Preset → Freeze clock → Game speed → Hold game speed → Bullet time while aiming → Follow system clock; then Weather: Weather → Rain, snow and storms → Wind → Sky; then World: Population → Area → Nearby vehicles → Map → Open access → Water → Physics → Scenery; then Misc: HUD → Presets → First person → Visuals → Screen and sound → Logging |
| Beta test | Beta: no entries in `kBeta` for v0.7.6; page is omitted unless experimental visibility is enabled, and empty pages are not added. |
| Settings | Settings page (built after the category roots). |

Dynamic model rows and category headings are added within these sections; unavailable, hidden, moved, or EXP-gated features may remove rows. `Time` has no `kSections` groups, so its features appear without a named subsection, in registration order. This merged order resolves why Weather/Misc/Time appear in source as categories but are not separate root pages.

Kerosene's Player page child order is explicit in `src/player.cpp::buildMenu`: Wanted Level → Health & Abilities → Movement → Wardrobe → Model Changer → Animations → First Person → Cash & Bank → Jason & Lucia. Spawner's submenu order is in `src/main.cpp::buildMenus`: Vehicle Spawner → Ped Spawner → Bodyguards → Spawn by Hash → Item Spawner. The detailed builders below cover the major roots; remaining child-order work is called out per page rather than inferred from the root map.

## Kerosene page-level order checked (2026-12-17)

The following is source composition order from the current official clone (`main` `b18f3ea`, release tag `v0.13.1-alpha` `732dd890`), not proof of rendered order in a live game. Dynamic catalogs and availability gates can change visible rows.

| Root | Ordered child pages / leading controls checked | Remaining inner-order limits |
|---|---|---|
| Player | God Mode → Heal & Restore Vitals → Wanted Level → Health & Abilities → Movement → Wardrobe → Model Changer → Animations → First Person → Cash & Bank → Jason & Lucia | Main child-page rows are mapped below; wardrobe catalog/outfit item ordering and model-dependent body sliders remain. |
| Weapons | Loadouts → Give Weapons → Customize Weapons → Ammo → Bullets & Gun Modes → Aim Assist → Drop Current Weapon → Current Weapon info | Weapon catalog is runtime/data dependent; loadout/customization internals remain. |
| Vehicle | Instant Repair → Flip Upright → Mod Shop → Wheels & Tires → Saved Vehicles → Auto Drive → Vehicle Modifications → Performance → Vehicle Jump → Protection & Repair → Fuel & Keys → Speedometer → Delete Current Vehicle | Core child action order is mapped below. Dynamic vehicle/model/version/part rows and live native effects remain. |
| Teleport | Waypoint → Undo Last Teleport → Locations → Saved Locations → Go to Coordinates → Current Position → waypoint/undo hotkeys | Builder order is mapped below; place/bookmark rows and runtime distances are dynamic. |
| Spawner | Vehicle Spawner → Ped Spawner → Bodyguards → Spawn by Hash → Item Spawner | Vehicle and ped page flows are mapped below; categories/models/items remain catalog/state-dependent. |
| World | Time & Weather → Clear Area → Freeze Traffic & Peds → Riot Mode → Riot Includes You → Traffic & Peds → Gravity → Reveal Map | World controls are mapped below; exact item rows inside Time & Weather still need a focused pass. Effects remain runtime-unverified. |
| NPC Inspector | Scan/radius/navigation/marker/selection → Actions → Tasks → Clothing. Actions child order is separately listed below. | Selection is stateful; scenario and clothing pages remain partly catalog-dependent. |
| Visuals | Ped ESP → Vehicle ESP → Waypoint Marker → Crosshair → Radar → Info Panel → Colours & Style → Recording & Capture → Turn All Visuals Off | Control order and radar/blip children are mapped below; capture/entity rendering remains unverified. |
| Creator & Freecam | Ghost Observer → Detached Freecam → Flight Speed → FOV → Move Player to Camera → Camera Mode | Clean recording and two hotkeys are appended by `main.cpp`; runtime camera fallback is dynamic. |
| Spooner | Mode/status/controls/hotkey → Spawn → Selected → Attach to Vehicle → Spooner Objects → settings | Stable control order is mapped below; object/category/selection rows are dynamic. |
| Sandbox | 24 controls and 23 settings pages in source order: Shockwave → Force Field → Gravity Inverter → Vehicle Gun → Car Rain → Ped Rain → Meteor Shower → Ejector Seat → Tornado → Black Hole → Telekinesis → Fire Trail → Freeze & Gravity Guns → Super Punch → Chain Explosions → Zombie Mode → Dash → Ignition Touch → Ragdoll Gun → Money Gun → Earthquake → Low-Gravity Cars → Ground Slam | All settings page control orders are transcribed below; effects and affected entities remain runtime-dependent. |
| Mission | Force Mission Fail → Abort Mission Directly → Skip to Next Checkpoint | Force Fail is EXP; other actions are source-marked NA placeholders. |
| Addons | Addons page only when an addon is known; Advanced → Addon Settings | Registry/row order is mapped below; installed addon pages and state vary. |
| Settings | Appearance → Hotkeys → Key Bindings → Language → Remember Options → Forget Remembered Options → Experimental Options → Turn Everything Off → Reset Kerosene → Advanced → About. Advanced: Check Updates → Latest Release → Addon Settings → Diagnostics → Reload Data Files → Unload Kerosene. | Stable child rows are mapped below; hotkey values, diagnostics and addon data are runtime-dependent. |
| Search All / Favorites | Utility pages inserted at the top; both are dynamically rebuilt | Results, sources, saved favorites and per-kind organization depend on current catalogs/state. |

The page-level pass narrows the earlier open item: all Kerosene root-page composition and major second-level order are now mapped, but not every action row inside every child page. A follow-up should enumerate those remaining rows where stable and mark catalog-driven lists as data-dependent rather than inventing a fixed order.

### Kerosene Weapons: nested order checked (0.13.1-alpha source)

The Weapons page's fixed order is: Loadouts → Give Weapons → Customize Weapons → Ammo → Bullets & Gun Modes → Aim Assist → Drop Current Weapon → Current Weapon. The first five links/actions are built in `src/weapons.cpp::buildMenu`; Aim Assist is added in 0.12.1; Give Weapons, Customize Weapons, saved weapons/loadouts, catalog search and favorites were expanded in 0.13.0. The following stable child order is now mapped from the module builders:

| Page | Ordered controls/pages | Dynamic or conditional content |
|---|---|---|
| Loadouts | Four carried-kind status rows → Save Current Loadout → Save Current As → Build a Loadout → Preset Loadouts → occupied saved slots → Free Slots → Add More Slots | Saved rows follow slot index; Add More Slots disappears at 200. |
| Save Current As | Slot rows 1..N | Empty/occupied slot labels and overwrite description depend on saved state; N grows from 10 by 10 to 200. |
| Preset Loadouts | Assault → Close Quarters → Marksman → Heavy | Weapons unavailable in this game build are skipped by the preset constructor. |
| Build a Loadout | Six carry slots in body order → Equip This Loadout → Save As/Save Back to Its Slot → Start From What I Carry → Clear Choices | Each slot's weapon choices come from the detected game weapon catalog and its carry class. |
| Saved Loadout detail | Equip → Overwrite With What I Carry → Edit in Builder → Rename → Delete → weapon/info rows | Weapon list and per-weapon kit descriptions reflect the saved loadout. |
| Give Weapons | Search Weapons → game-derived category pages → Unique Variants → By Manufacturer → Weapons Found | Category order follows the validated game catalog; manufacturer names are sorted; weapon and variant lists are dynamic. Story/Hidden categories carry EXP tags. |
| Weapon category | Weapon entries in validated catalog order | Catalog entries are filtered by `IS_WEAPON_VALID`; count and accepted set can vary by game build. |
| Unique Variants | Distinct base weapons in catalog order → variants for the selected base weapon | Variant set is sorted/grouped by base; if empty, an informational zero row appears. |
| Manufacturer | Weapons in catalog order → variants belonging to those weapons | Manufacturer pages are alphabetized by manufacturer name; matching weapon and variant rows are dynamic. |
| Ammo | Refill All Ammo → Infinite Ammo → No Reload → Remove All Ammo | Remove All Ammo also turns Infinite Ammo/No Reload off. |
| Bullets & Gun Modes | Impact Effect → Explosion Type → Explosion Size → Explosion Sound → One-Hit Kills → No Spread → No Recoil → Spread → Bloom While Firing → Bloom per Shot → Bloom Recovery → Reset Gunplay | The gunplay rows were added in 0.13.0; their shared global effects and availability depend on runtime. |
| Aim Assist | Mode → Aim Part → Target Filter → FOV Radius → Max Distance → Damage → Line-of-Sight Check → Show FOV Circle → Show Lock Indicator → Locked Target | Target and lock status change at runtime; mode/filters are selectable. |
| Customize Weapons | Weapon in Hand (or empty info) → other carried weapons → Every Weapon → Search Weapons → Saved Weapons → shared No Spread/No Recoil/spread/bloom controls → Reset Gunplay | Carried weapons and ownership status depend on current character/inventory; Every Weapon is sorted by displayed name. |
| Individual weapon | If unowned: Not Yours Yet/Only Jason and Lucia → Give It to Me (when applicable); if owned: About This Weapon → Part Stats. Then per-slot part lists → Finishes → Unique Variants → Game Builds → Stock Setup → Best Handling → Best Accuracy → Best Range → Random Setup → Save This Weapon → saved entries for this weapon → gunplay controls | Part slots follow catalog order; optional pages appear only when that weapon has those entries. An unowned weapon's part options are marked N/A; inventory restrictions can prevent customization. |
| Finishes / region | Regions in `kWmRegions` order → finish choices in slot/catalog order | Regions with no finish slot are omitted; palettes are game-derived. |
| Game Builds | Numbered builds for the selected weapon, in source catalog order | Only builds belonging to the selected weapon appear. |
| Saved Weapons | Save Weapon in Hand → Save Weapon in Hand As → occupied slots → Free Slots → Add More Slots | Slots grow 10 at a time to 200. Saved Weapon detail: Put It On → Overwrite With It As It Is Now → Customize It → Rename → Delete → per-slot saved-part info. |

This closes the earlier page-level gap for Kerosene's weapon module at source level. It does not prove weapon validity, catalog completeness, menu rendering, or any give/customize/loadout effect in a live game. Vidi's weapon parity gaps remain those in [KEROSENE_PARITY.md](KEROSENE_PARITY.md): no per-weapon catalog, builds, parts/finishes, saved loadouts or Aim Assist equivalent.

### Kerosene Vehicle pages: nested order checked (0.13.1-alpha source)

The Vehicle root has a fixed order in `src/vehicles.cpp::buildOptions`: Instant Repair → Flip Upright → Mod Shop → Wheels & Tires → Saved Vehicles → Auto Drive → Vehicle Modifications → Performance → Vehicle Jump → Protection & Repair → Fuel & Keys → Speedometer → Delete Current Vehicle. Its children are built in `vehicles.cpp`, `vehshop.cpp`, `vehsaved.cpp`, `autodrive.cpp` and `speedometer.cpp`:

| Page | Ordered controls/pages | Dynamic or conditional content |
|---|---|---|
| Mod Shop | Vehicle info → Full Upgrade → Back to Stock → Random Look → nonempty groups in source order → Show Every Slot | Groups: Performance → Body → Wheels & Tires → Paint & Wraps → Lights → Windows & Interior → Police & Emergency → Plates → Advanced. Only groups with slots appear until Show Every Slot is on. Counts and slots come from the current vehicle/game catalog. |
| Mod Shop group | slot links in source `vehicle_parts.txt` order, with slots listed for this vehicle first and unlisted slots after | Show Every Slot includes game-known slots even if the current model does not list them. Unlisted slots carry EXP and their parts may not render. |
| Wheels & Tires | Vehicle info → wheel/tire slot links → Bulletproof Tires → Fix Tires → Show Every Slot | Slot links follow the same model/game ordering and filter; all wheel/tire slots are included when Show Every Slot is enabled. |
| Mod Shop slot | optional Stock part → Remove → listed parts (named first in game order, then colors, then unnamed) → optional Parts for This Vehicle → Every Part in the Game | Parts for This Vehicle appears when the model has other-kit parts not sold by its current kit. If no listed parts exist, model alternatives are placed inline; otherwise they are in the child page. Every Part reads the runtime catalog and is alphabetical by displayed name, capped at 800 rows on that page. |
| Parts for This Vehicle | alternative model-kit parts, in model-kit/source order | Only appears when those alternatives exist; values are model-specific and catalog-derived. |
| Every Part in the Game | Search → part count → matching part rows sorted by displayed name | Search is case-insensitive substring matching. Catalog must be available; visible rows are capped at 800 and show a remaining count. |
| Saved Vehicles | Save Current Vehicle → Save Current As → occupied slots by ascending slot number → Rename a Slot → Delete a Slot → Slots Used → Add More Slots | Default 10 slots; grows by 10 to 200. Empty state shows an info row instead of occupied slots. Add More Slots is hidden at the cap. Save/Rename/Delete pickers iterate slots ascending; save picker includes empty slots, rename/delete only occupied ones. |
| Auto Drive | Drive to Waypoint → Drive to Saved Location → Drive to a Place → Cruise Around → Stop Auto Drive → Auto Drive Speed → Driving Style → Vehicle Type → Hotkey | Saved locations follow bookmark order and show live distance. Place page: Search → up to 40 nearest matches, default nearest first; results filter names, streets and areas. Target types are not all valid for all vehicles; cruise is cars-only, and aircraft/boat task natives are marked unverified in upstream source. |
| Vehicle Modifications | Paint → Next Preset → Previous Preset → Remove Tracker → Police Siren → Nitrous → Unlimited Nitrous → Refill Nitrous | Status values are attached to Next Preset and Remove Tracker; siren row is 1.0.2.1-specific. Unlimited/Refill Nitrous are EXP rows; effect and native support remain runtime-dependent. |
| Paint | Paint Colour → Live Paint → Primary Red/Green/Blue → Secondary Red/Green/Blue → Apply Paint → Secondary Same As Primary → Restore Original Paint → Paint Catalog | Color controls use a bounded game paint catalog and nearest-color matching; values/palette depend on runtime catalog availability. |
| Performance | Engine Power → Top Speed Boost → Brake Power → Grip → Max Performance → Speed Boost → Stop | Engine/Brake choices and numeric values are fixed configuration lists; vehicle applicability varies (e.g. Grip excludes boats/aircraft and Brake excludes boats/aircraft/trailers). |
| Vehicle Jump | Vehicle Jump → Vehicle Jump Height → Vehicle Jump Key | Hotkey value/clear action is an attached right-side action. |
| Protection & Repair | Indestructible → Auto Repair → Fix Tyres | Indestructible and Auto Repair are persistent toggles; behavior is vehicle/state-dependent. |
| Fuel & Keys | Refuel → current fuel status → Infinite Fuel → Unlock (No Key) | Fuel and no-key actions depend on natives available in this build; source explicitly reports when unsupported. |
| Speedometer | Show Speedometer → Units → Position → Peak Speed → Reset Peak Speed → Speed Check | Peak/check values depend on vehicle movement; display units and position are fixed choices. |

This maps the stable Vehicle page composition and action order from the current official source. It does not establish that the vehicle/mod-part catalogs are complete, that a part fits or renders, or that Auto Drive, saved-vehicle restoration, fuel/key natives and other effects work in a live game. Auto Drive's aircraft and boat code itself says its GTA V task arguments have not been checked in GTA VI. Vidi parity remains separately classified in [KEROSENE_PARITY.md](KEROSENE_PARITY.md); exact saved builds (all slots including empty ones), full friendly catalog parity and live effect proof remain gaps.

### Kerosene Teleport and World: nested order checked (0.13.1-alpha source)

| Page | Ordered controls/pages | Dynamic or conditional content |
|---|---|---|
| Teleport | Teleport to Waypoint → Undo Last Teleport → Locations → Saved Locations → Go to Coordinates → Current Position → Waypoint Hotkey → Undo Teleport Hotkey | Undo value reports distance to the previous spot; saved count and bookmark page depend on user data. Hotkey clear actions are attached on the right. |
| Saved Locations | Save Current Location → Save Camera Location → empty-state info when none → saved bookmark links in file/insertion order | Bookmark rows include a live distance value. Camera save requires freecam. |
| Bookmark detail | Teleport Here → Rename → Overwrite With Current Position → Delete (two-press confirmation) → Coordinates | Detail page points to the selected bookmark; delete confirmation is time-limited. |
| Locations | Search All Locations → Nearest to You → Recent → By Region → By Category → Interiors → Fix Last Location → Clear Fix for Last Location → Accuracy → Reload Locations → Total | Regions/subregions/categories come from `locations.txt`; nearest is capped at 40; recent is session state. Fix actions remain visible but need a prior location and a nearby corrected position to succeed. Region/category results follow loaded dataset order; search matches name/street/area and sorts by display name. |
| World | Time & Weather → Clear Area → Freeze Traffic & Peds → Riot Mode → Riot Includes You → Traffic & Peds → Gravity → Reveal Map | Gravity is EXP. Freeze/Riot do not auto-start from remembered settings. Reveal is now a build-guarded toggle with a recorded restore path; live map result remains unverified. |
| Clear Area | Clear Area → Clear Radius → Clear What → Keep Area Clear → Spare Story Missions | Spare Story Missions is EXP; Keep Area Clear is explicitly no-save because it repeatedly removes nearby entities. |
| Traffic & Peds | Traffic Density → Pedestrian Density → Peds Flee From You → No Random Police | All four are EXP controls; densities affect newly created entities, and `None` also periodically removes nearby ambient entities. |
| Time & Weather | Slow Motion Preset → Game Speed → Time of Day → Minute → Morning 07:00 → Noon 12:00 → Sunset 19:00 → Midnight 00:00 → Freeze Clock → weather controls → Fix Game Weather | Time/game-speed controls are no-save-on-start. Weather rows are appended by `weather::addItems`, then `weatherfix::addItems`. |
| Weather | Weather → More Weather Types → Keep This Weather → Rain → Wind → Snow → Snow extras when built → Lightning Strike → Back to Normal Weather → Current Weather | Release build has Snow and Snow Day; ground snow/White Christmas/Snow Cover Settings are compiled only with `KEROSENE_LAB`. EXP tags remain upstream visibility gates. |
| More Weather Types | Classic → Winter → Spring → Summer → Autumn → Mission Weather | Each child retains the source weather table's order; its entries depend on the catalog/build. |
| Fix Game Weather — Kerosene upstream and Vidi | Fix Game Weather → Season → Let Go of Stuck Weather → Timed Weather Ends Properly → Let Go of Stuck Weather Now → Status → Season Now → Story Season → Weather Lock → Fixed This Session | Vidi now exposes this same row order under `Weather & time → Fix Game Weather`. The feature is guarded to build 1.0.2.1 and off by default; live runtime behavior is still unverified. |

Evidence is from `src/bookmarks.cpp::buildMenu`, `src/locations.cpp::buildMenu/rebuildList`, `src/world.cpp::buildWorld/buildTime`, `src/weather.cpp::addItems`, and `src/weatherfix.cpp::addItems`. This is builder order, not proof that map reveal, weather repair, teleport placement, or density changes work in a live session.

### Kerosene Player, NPC Inspector, Visuals, and utility pages (source order)

| Page | Ordered controls/pages | Dynamic or conditional content |
|---|---|---|
| Player | God Mode → Heal & Restore Vitals → Wanted Level → Health & Abilities → Movement → Wardrobe → Model Changer → Animations → First Person → Cash & Bank → Jason & Lucia | This is the current `src/player.cpp::buildMenu` root order; child pages and state-sensitive actions expand below. |
| Model Changer | Current Model → Mode → Wear Their Look → Restore Original Character → Restore Character (Failsafe) → Choose a Model → Story Characters → Play as Nearest NPC → Copy Nearest NPC → Saved NPCs → Saved Character Looks → While You're a Model | Model choice and story availability are dynamic. Mode page: Now → Pick a Character → Next Outfit → Previous Outfit → Match Body → Keep It On → Wear Again → Revert to Yourself → Good to Know. |
| Ped Spawner | Despawn Previous → Clothing → Delete Last Spawned → Delete All Spawned → Spawn by Model Name → model categories | Model rows are filtered by game acceptance; search, rejected-model switch and animal class/habitat groupings are dynamic. |
| Wardrobe | Character → Wearing Now → Take Off Everything → Stay Undressed → Put Clothes Back → Clothing → Hair & Body → Body Layers → Character Looks → Body Shape → Outfits → Restore Story Outfit → Restore Character (Failsafe) → Wardrobe Items Only → Both Genders → Items Owned → Note → Catalog | EXP gates some rows. Clothing/outfit/catalog child pages contain large game-derived lists; full per-category action order is still open. |
| NPC Inspector | Scan Nearby Peds → Scan Radius → Next Ped → Previous Ped → Select Aimed Ped → 3D Selection Marker → Selected → Actions → Tasks → Clothing | Scan selection is stateful; aimed selection expires, and task/clothing data depends on the selected ped and scenario catalog. Actions and Tasks are their own child pages. |
| NPC Inspector → Actions | Selected → Freeze → Unfreeze → Clone → Delete → Bring to Me → Go to Ped → Play As Selected Ped → Weapon Set → Give Weapons → Next Outfit → Previous Outfit | Commands require a valid selected ped; model/outfit results depend on target state. |
| NPC Inspector → Tasks | Selected → Lock Tasks → Flee From You → Attack You → Attack Nearest Ped → Hands Up → Cower → Jump → Wander → Stand Still → Clear Tasks → Scenario → Play Scenario → Play Animation | Cower/Jump/Wander/Stand Still/Clear Tasks/Play Scenario are EXP; Play Animation is NA. Scenario choices come from `scenarios.txt`. Every action requires a valid selected ped; Attack Nearest searches at most 16 candidates within 60 m. |
| NPC Inspector → Clothing | Ped info → Select Nearest Ped → Clothing availability → Wear Their Clothes (EXP, added 0.13.1) → Wearing Now → Take Off Everything → Stay Undressed (EXP) → Put Clothes Back → Character Looks → Clothing → Hair & Body → Outfits → Dress Like Me (EXP) → Dress Me Like This Ped (EXP) → Both Genders → Note | Live target mode uses the selected ped. Nearest selection prefers an eligible living human in front within 10 m, else the nearest within 40 m. Wear Their Clothes copies the selected ped's current pieces to the player-controlled character without changing model; Put Clothes Back is the restore path. Clothing actions depend on MetaPed support and compatible items. |
| Creator & Freecam | Ghost Observer → Detached Freecam → Flight Speed → FOV → Move Player to Camera → Camera Mode → Clean Recording Mode → Clean Recording Hotkey → Ghost Observer Hotkey | Last three are appended by `main.cpp`; script-camera support is probed dynamically, with a noclip fallback. |
| Visuals | Ped ESP → Vehicle ESP → Waypoint Marker → Crosshair → Radar → Info Panel → Colours & Style → Recording & Capture → Turn All Visuals Off | Ped/vehicle filter controls are transcribed below; displayed entities depend on runtime state. Radar/capture have nested pages and runtime gates. |
| Radar | Game Minimap Blips → Game Minimap Settings → Overlay Radar → Overlay Radar Settings | Game minimap rows are EXP; overlay styles/settings are configurable. Blip Look creates one child per kind, each Style → Icon → Pulse (Pulse EXP), then global Blip Size (EXP). |
| Recording & Capture | Hide From Capture → Show In Clean Mode → Clean Recording Mode status | Hide-from-capture is EXP and reports Hidden/Refused/Waiting at runtime. |
| Search All | Type to Search → Look In → recent searches / blank-query tip; with a query: menu option/page results then eligible source groups | Look In order: Everything → Menu Options → Vehicles → Peds → Weapons → Locations → Animations. Results/index freshness and source row lists depend on query/runtime. |
| Favorites | saved row/page favorites in user order → nonempty thing-kind links in registration order → conditional All Switches On/Off → Add Favorite → Organize Favorites → Favorites/Favorite Row/Search hotkeys | All Switches appears only when multiple eligible boolean switches exist. Kind pages keep user order and append Remove All; organization/detail pages depend on stored entries. |

This maps stable root and major child order. Selected NPC action/task/clothing order is source-mapped; dynamic model/item membership and live behavior are separate checks.

### Kerosene Settings, Mission, Spooner, Search and addon controls (source order)

| Page | Ordered controls/pages | Dynamic or conditional content |
|---|---|---|
| Settings | Appearance → Hotkeys → Key Bindings → Language → Remember Options → Forget Remembered Options → Experimental Options → Turn Everything Off → Reset Kerosene → Advanced → About | This is the 0.13.0 reordered root; Remember/Experimental values persist, while several controls deliberately start off. |
| Appearance | Accent Color → Reload Themes → Position X → Position Y → Menu Width → Picture Previews → Show Logo Banner → Pricedown Headings → Snow → Footer Key Hints → Warning & Error Notifications → NEW Tags → Mark All as Seen → Text Vertical Nudge → Reset UI | Themes are loaded from files and current version tags/seen state vary. |
| Hotkeys | Menu → Search → Favorites → Favorite Row → Noclip → First Person → Spooner → Ghost → Clean Mode → Waypoint → Undo Teleport → Auto Drive → Vehicle Jump → Restore Character → ViceHook Reload → Pad Combo Window → Reset Hotkeys → Pad info → Emulator info | Hotkey value rows each have an attached clear action; pad/emulator values depend on detected input layer. |
| Key Bindings | Add Binding → saved bindings in creation order → empty-state info when none → How They Run. Detail: Runs → Key → Modifier → Pad Combo → When → Keep From Game → Try It → Delete Binding | User-defined bindings, maximum 64. Modifier/combo/right-clear actions and the page's rows depend on current saved entries. |
| Advanced | Check for Updates → Latest Release → Addon Settings → Diagnostics → Reload Data Files → Unload Kerosene | Release and diagnostics values are live; Addon Settings reflects installed addons. |
| Diagnostics | ten general build/state/data/class info rows → native checks in declaration order | Native checks show availability for this game build. |
| Reset Kerosene | Reset Everything → Reset Settings to Defaults → Reset Characters to Original → What Stays | Each reset action uses a two-press confirmation window; saved libraries/progress are retained. |
| Addons | One row per known addon in registry order; active addon with a visible first page is a link, other states render status info | Addons root is hidden when none are known; installed plugins and their own pages/actions are runtime-dependent. |
| Addon Settings | Addons Enabled → Save Addon Values → Rescan Addons → Limits → Fault Limit → Fault Window → Slow Callback Warning → per-addon toggle → Status → conditional Last error | One group per addon; last error appears only when present. Limits page order: Max Pending Jobs → Max Items Per Page → Max Pages Per Addon → Max Event Subscriptions → Max Queued Events → Notification Interval → Max Data Entries → Max Spawned Entities → Log Lines Per 10 s. |
| Mission | Force Mission Fail (Wasted) → Abort Mission Directly → Skip to Next Checkpoint | Force Fail is EXP and double-confirmed; the other rows are source-marked NA placeholders. |
| Jason & Lucia | Jason Now → Jason's Profile → Jason's Score → Lock Jason's Profile → Lucia Now → Lucia's Profile → Lucia's Score → Lock Lucia's Profile | Every row is marked NA when the current story state/build does not support it. |
| Spooner | Spooner Mode → Status → Controls → Spooner Hotkey → Spawn → Selected → Attach to Vehicle → Spooner Objects → settings divider → Flight Speed → Camera FOV → Move Step → Turn Step → Freeze When Placed → Freeze Vehicles & Peds When Placed → Spawn on Ground → Attach Solid → Solid Style → Delete All Spawned | Root flow is fixed; status and placed objects vary. Spawn page is Spawn by Model Name → Spawn Last Again → Objects → Vehicles → Peds; selection/database rows depend on loaded game catalogs. |
| Spooner Selected | entity info → position X/Y/Z and Pitch/Roll/Yaw only when unattached → Frozen → Collision → Visible → Opacity → Place on Ground → Level → Duplicate → Delete → Deselect → Attach to Vehicle | Attach child has status rows and conditional attach controls; attached entity exposes Detach → Collision While Attached → Solid → Offset X/Y/Z → Pitch/Roll/Yaw. |
| Spooner Objects | Delete All Spawned → Forget Taken Over → count → up to 300 current records | Object list follows live Spooner state. Controls child shows device info → dynamically grouped/remappable controls → Reset. |
| Search All | Type to Search → Look In → recent searches and blank-query tip; with query: menu results then source groups | Search source group order: Everything → Menu Options → Vehicles → Peds → Weapons → Locations → Animations. Results are query/index/catalog-dependent. |
| Favorites | saved rows/pages in user order → nonempty kind links in registration order → conditional All Switches On/Off → Add Favorite → Organize Favorites → Favorites/Favorite Row/Search hotkeys | All Switches appears only with more than one eligible switch. Kind page keeps stored order then Remove All; detail page is Where → Go To → Move Up/Down/Top → Rename → conditional Use Its Own Name → Remove. Missing source items are shown as unavailable/not found. |

### Kerosene Visuals and Sandbox coverage

Visuals root order is Ped ESP → Vehicle ESP → Waypoint Marker → Crosshair → Radar → Info Panel → Colours & Style → Recording & Capture → Turn All Visuals Off. Ped ESP controls: Show Peds → Max Distance → Max Peds Drawn → Police & Law → Gangs → Civilians & Workers → Animals → Story Characters → Other Peds → Your Bodyguards → Only Hostile → Include Dead → Include Peds In Vehicles → Box → Type → Model Name → Distance → Health Bar → Tracer → Head Dot → Off-Screen Threat Arrows. Vehicle ESP: Show Vehicles → Max Distance → Max Vehicles Drawn → Cars/SUVs/Trucks → Motorcycles/Bicycles → Helicopters/Planes → Boats → Emergency/Military → Trailers/Trains → Box → Name → Distance → Health Bar → Tracer.

| Visual child page | Ordered controls |
|---|---|
| Waypoint Marker | Show Waypoint → Distance → Off-Screen Arrow |
| Crosshair | Show Crosshair → Style → Size → Thickness → Gap → Outline → Only When Aiming (EXP) |
| Game Minimap Settings | Show On Game Minimap (EXP) → Peds → Vehicles → Dead Peds → Wrecked Vehicles → Only Hostile Peds → Range → Max Ped Blips → Max Vehicle Blips → Blip Look → Blips On The Map → Refresh Blips |
| Overlay Radar Settings | Show Overlay Radar → Position → Size → Range → Turn With Camera → Peds → Vehicles → Waypoint |
| Info Panel | Show Info Panel → Position → Coordinates → Heading → Speed → Speed Units → Game Time → FPS → Wanted Level (EXP) → Nearby Counts |
| Colours & Style | Text Size → Line Thickness → Opacity → Outline → Fade With Distance → Tracer Origin → Police → Gangs → Civilians → Animals → Story Characters → Other Peds → Bodyguards → Hostile → Vehicles → Waypoint → Crosshair → Radar Frame |
| Recording & Capture | Hide From Capture (EXP) → Show In Clean Mode → Clean Recording Mode status |

Entity filters and capture results depend on runtime state; the menu lists themselves are source-mapped.

Sandbox root contains 24 action/toggle controls in source order, each followed by its settings page link. There are 23 settings pages because Freeze Gun and Gravity Gun share one:

| Settings page | Ordered controls |
|---|---|
| Shockwave | Shockwave → Radius → Strength → Affects → Blast Effect |
| Force Field | Force Field → Radius → Strength → Affects |
| Gravity Inverter | Gravity Inverter → Radius → Ceiling → Lift → Affects → Drop Everything |
| Vehicle Gun | Vehicle Gun → Launch Vehicle → Vehicle Class → Launch Speed → Magazine → Keep Launched → Keep All Launched → Remove Launched Vehicles |
| Car Rain | Car Rain → Vehicle Class → Radius → Height → Rate → Keep → Remove Rained Vehicles |
| Ped Rain | Ped Rain → Who Falls → Radius → Height → Rate → Keep → Remove Rained Peds |
| Meteor Shower | Meteor Shower → Radius → Safe Radius → Rate → Size → Explosion Type |
| Ejector Seat | Ejector Seat → Launch Speed → Safe Landing → Blow Up Vehicle |
| Tornado | Tornado → Put It Where I Look → Movement → Radius → Height → Spin → Lift → Speed → Wander Range → Affects → Look |
| Black Hole | Black Hole → Put It Where I Look → Collapse → Reach → Pull → Swirl → Height → Core → Swallow → Affects → Look |
| Telekinesis | Grab / Throw → Drop → Hold Distance → Throw Speed → Grab Range |
| Fire Trail | Fire Trail → Spacing → Burn Time → Flame Size → Most Fires → Put Out All |
| Freeze & Gravity Guns | Freeze Gun → Unfreeze All → Gravity Gun → Lift → Float Time → Drop All |
| Super Punch | Super Punch → Throw Speed → Upward → Punch Shockwave |
| Chain Explosions | Chain Explosions → Chain Radius → Delay |
| Zombie Mode | Zombie Mode → Infected Share → Includes You → Range → Start Over |
| Dash | Dash → Distance |
| Ignition Touch | Ignition Touch → Touch Distance → Flame Time → Fireproof You |
| Ragdoll Gun | Ragdoll Gun → Knock Speed → Down Time → Keep Them Alive |
| Money Gun | Money Gun → Cash kind → Per Shot → Keep → Remove Dropped Cash |
| Earthquake | Earthquake → Strength → Radius → Shakes Your Vehicle |
| Low-Gravity Cars | Low-Gravity Cars → Gravity share → Which Vehicles → Radius |
| Ground Slam | Ground Slam → Fall Speed → Radius → Strength → Blast |

This records source builder order; EXP/native gates, selected entities, vehicle/model catalog rows and effect behavior remain runtime-dependent. No test or live game validation was run for this order audit.

### Kerosene Player, Vehicle Spawner and Wardrobe child pages

| Page | Ordered controls/pages | Dynamic or conditional content |
|---|---|---|
| Health & Abilities | Fast Health Regeneration → Armour Vest → Armour → No Ragdoll → No Vehicle Ejection → Unlimited Stamina → Unlimited Focus → Refill Focus → Invisible → Everyone Ignores You | Native-dependent rows show N/A if unsupported; live values/status rows depend on player state. |
| Movement | Noclip → Run Speed → Super Jump → Jump Height → Jump Forward → Explosive Landing → Freeze Player | Noclip helper and key actions may be appended; experimental/availability conditions apply. |
| Wanted Level | Wanted status → Never Wanted → Police Ignore You → Clear Wanted Level → Stars → Set Wanted Level → Lock Wanted Level → Heat | Heat opens its own submenu. |
| Heat | Heat Level → Clear Heat → Clear Identification → Clothing Icon → Appearance Icon → Vehicle Icon | Profile options are conditional on game support/story state. |
| Cash & Bank | Cash status → Cash Amount → Add Cash → Set Cash → Lock Cash → (conditional EXP bank section) BuckMe status → BuckMe Amount → Add BuckMe → Lock BuckMe → Set BuckMe | Bank rows depend on character/native availability and are EXP-gated. |
| First Person | First Person (or N/A) → First Person In Vehicles (or N/A) → First Person View status → Hotkey | Hotkey clear action is attached to the row. |
| Animations | Stop Animation → Play On → Method → Enter Animation → Replay Last → Random Animation → Search All Animations → groups in source order → count info | Group and animation rows come from the 1,424-entry catalog. Group page: Stop → Search in Group → Clear Search when filtered → animation rows. Search page: Search → Stop → matching rows for a nonempty query. |
| Vehicle Spawner | Spawn Inside → Despawn Previous → Placement → No Trackers → No Key Needed → Spawn Limit → Delete Last Spawned → Delete All Spawned → Search All Vehicles → Spawn by Model Name → Add Current Vehicle to List → visible vehicle categories → Vehicle Pictures → Show Rejected Models → Models Checked | Placement's On the Road option is EXP; categories/models appear from current catalogs and accepted/rejected state. Search child: Search → matching rows when query nonempty. Category child: category search → Clear Search when filtered → model rows. Right on a model opens Versions: base model → kits/presets in source data order; kits without presets are skipped. See the detailed row-generation trace below. |
| Wardrobe | Character → Wearing Now → Take Off Everything → Stay Undressed (EXP) → Put Clothes Back → Clothing → Hair & Body → Body Layers → Character Looks → Body Shape (EXP) → Outfits → Restore Story Outfit → Restore Character (Failsafe) → Wardrobe Items Only → Both Genders → Items Owned → Note → Catalog | Jason/Lucia use the story wardrobe; a model-changed player uses the live-ped path. Category pages order catalog pieces by `kItems[]`, filter by current category/group, body fit, gender, ownership and search. Clothing adds Extra Pieces → Wear by Hash. |
| Wearing Now | Ped info → Wearing count → empty-state info if no pieces → removable equipped pieces in current `piecesOn` order → body-integrated item info → Body count note | Rows reflect the live target ped's MetaPed kit; removability and Put On/Own state depend on the current snapshot. |
| Live Clothing / Hair & Body | category links in `kCats[]` order, filtered/merged by category name, clothing/hair group and body compatibility. Category: Search in Category → Clear Search when filtered → matching items in `kItems[]` order | Both Genders includes opposite-gender items that may not fit. Entry actions toggle wear/remove for items already present. Dynamic catalog and MetaPed support determine the visible rows. |
| Character Looks | Ped info → unavailable/empty info OR Next Look → Look 0..N−1 → Note | Model/look registry is runtime-dependent; Right marks a look as favorite/status. |
| Outfits | Original Outfit → occupied saved outfit slots for current character → saved looks for other models (EXP) → Save Current As → Delete an Outfit → slot count | Save picker lists slots in numeric order; delete picker includes occupied slots only, or an empty-state info row. |
| Body Layers | Character → available MetaPed layers → Put All Back when anything was removed → Note | Jason/Lucia only; missing catalog/permission reports N/A. |
| Body Shape | Character/status → Body Fat → Body Muscle → Body Size → Stand Straight When Taller → Chest → Belly & Waist → Hips & Butt → Legs → Arms & Shoulders → Back & Neck → Face Shape → Clothes Fit → Bounce → Random Body (EXP) → Reset Body → Reset Everything | Jason/Lucia keep separate settings in `bodyshape.ini`. Body/Fat/Muscle/Size and per-slider controls are EXP; body groups filter sliders by live native availability. Each group ends with Reset This Page. |
| Face Shape | Character header → Head → Jaw & Chin → Cheeks → Eyes → Ears → Teeth & Neck → Random Face (EXP) → Reset Face | Every region page shows matching sliders in `kFace[]` order. Random Face is EXP; the root Face page includes Reset Face. |
| Clothes Fit | Clothes at the Chest → Clothes at the Waist → Clothes at the Hips → Clothes at the Legs → Clothes at the Shoulders → Bust of the Clothes → Shoulder Width → Arm Length → Reset Clothes Fit | Eight source-ordered controls; values are clamped to live fit/model limits. |
| Bounce | Breast Bounce → Butt Bounce → Bounce Softness → Bounce Settling → Bounce Off | First two controls max at 200%; softness and settling max at 100%; zero returns motion to game default. |

#### Kerosene Wardrobe catalog and Body Shape item order (source: `main` b18f3ea)

The fixed Wardrobe root sequence above is now expanded through each stable child page. Clothing's category order is the 31 `group == 0` rows in `wardrobe_catalog.inc`: T-Shirts & Tops → Shirts → Sweatshirts → Hoodies → Jackets & Coats → Vests & Gilets → Bras & Bikini Tops → Bodysuits & Swimsuits → Dresses & Jumpsuits → Coveralls & Unitards → Pants → Shorts → Skirts → Bikini Bottoms & Leggings → Leggings → Shoes → Socks → Hats & Caps → Helmets → Masks → Glasses → Headphones & Earbuds → Necklaces & Chains → Watches → Bracelets → Rings → Gloves → Bags → Body Armor → Outfits & Uniforms → Other. Hair & Body uses the 12 `group == 1` rows: Hairstyles → Hair Color → Facial Hair → Facial Hair & Brow Color → Eyebrows → Makeup → Nails → Tattoos → Piercings & Earrings → Grills → Chest Hair → Other. Categories with no entries after fit/gender/ownership filtering are omitted; duplicate labels merge within their group. Male/female title variants come from the catalog.

| Wardrobe child page | Stable control order and row rule |
|---|---|
| Clothing | Category links in catalog order → Extra Pieces → Wear by Hash. |
| Hair & Body | Category links in catalog order. |
| Category | Search in Category → Clear Search when filtered → matching catalog entries in `kItems[]` order. Story pieces Kerosene added outside the wardrobe are listed first and can be removed; then rows are filtered by gender/fit, ownership (when Wardrobe Items Only is on), and search. An item row toggles put-on/take-off or adds an unowned piece before wearing it. |
| Extra Pieces | Note → available theme links in source theme order → NPC kit-piece groups in their source category order. The selected group opens item rows from its catalog order; search is available for a normal group. Phone cases use the phone inventory path. |
| Wearing Now | Character → Wearing count → empty-state message if needed → removable worn items in live `piecesOn` order → integrated/non-removable pieces → body-part count. |
| Character Looks | Ped/Character → unavailable or no-looks state, otherwise Next Look → Look 0..N−1 → Note. Each Look row has a Right-side Star action and a starred/current status. The model's runtime look registry determines N. |
| Outfits (story character) | Original Outfit → occupied Jason/Lucia outfit slots in numeric order → no-saved-outfits message if empty → occupied other-model slots in numeric order (EXP) → Save Current As → Delete an Outfit → slot count. Save lists every slot; delete lists occupied slots only. |
| Character Looks > Outfits (live ped) | Original Look → saved generic outfit slots in numeric order → conditional Jason/Lucia saved-outfit rows when transformed → Save Current As → Delete an Outfit → slot count. Save lists all slots; delete lists occupied slots or an empty state. |
| Body Layers | Character → model-available layers in runtime order; only if anything was removed, Put All Back → Note. Jason/Lucia and MetaPed support required. |

Body Shape's six anatomy pages contain 36 controls, in this exact order: **Chest:** Chest Fat, Chest Muscle, Breast Size, Breast Height, Breast Spacing, Breast Roundness, Cleavage, Chest Height. **Belly & Waist:** Belly Fat, Belly Muscle, Belly Roundness, Love Handles, Love Handles Muscle. **Hips & Butt:** Hip Fat, Hip Muscle, Hip Width, Hip Height, Butt Fat, Butt Muscle, Butt Size. **Legs:** Thigh Fat, Thigh Muscle, Calf Fat, Calf Muscle. **Arms & Shoulders:** Shoulder Fat, Shoulder Muscle, Upper Arm Fat, Upper Arm Muscle, Biceps, Triceps, Forearm Fat, Forearm Muscle. **Back & Neck:** Back Fat, Back Muscle, Neck Fat, Neck Muscle. Controls unsupported by the current character are omitted while native availability is known; before that is known, all rows are shown.

The 30 Face Shape sliders are grouped as follows, preserving the region table order: **Head:** Head Width, Head Height, Head Depth, Back of the Head. **Jaw & Chin:** Jaw Size, Jaw Width, Jaw Forward, Jaw Height, Chin Size, Chin Width, Chin Forward, Chin Height. **Cheeks:** Cheek Fullness, Cheeks Out, Cheek Height. **Eyes:** Eye Size, Eye Spacing, Eye Height, Eye Depth, Iris Size, Pupil Size. **Ears:** Ear Size, Ears Out, Ear Height, Earlobe Size, Ear Tips Height, Ear Tips Out. **Teeth & Neck:** Teeth Size, Throat, Neck Sides.

The remaining dynamic catalog evidence is intentionally membership-based: `wardrobe_catalog.inc` supplies 6,311 clothing/cosmetic entries across 43 categories, while actual visible item rows still depend on body, gender, current ownership, live worn pieces, filters and game support. This pass closes stable category and body-slider order only; it does not assert in-game visibility/effect parity.

Sources: official Kerosene `main` `b18f3ea`: `src/player.cpp`, `src/vehicles.cpp::buildSpawner`, `src/peds.cpp::buildMenu/clothingCandidate`, `src/npc.cpp::buildMenu`, `src/wardrobe.cpp::buildMenu/buildLiveMenus/liveRows`, `src/wardrobe_catalog.inc`, `src/bodyshape.cpp::buildMenu`, `src/firstperson.cpp::rows`, and `src/animations.cpp::buildMenu`. These orders are source-mapped, not runtime proof. Remaining exact work is dynamic piece/model/version catalog membership, Chiev filtered visible ordering, and live behavior proof.

#### Kerosene selected-NPC pages (source: `main` b18f3ea)

- The NPC Inspector root is **Scan Nearby Peds → Scan Radius → Next Ped → Previous Ped → Select Aimed Ped → 3D Selection Marker → Selected → Actions → Tasks → Clothing**. Actions and Tasks each start with Selected. Their exact ordered controls are in the table above.
- `Select Nearest Ped` on the Clothing page chooses an eligible living human in the facing-first 10 m set, otherwise the nearest eligible human from up to 64 peds within 40 m; it also changes the NPC Inspector selection. Spawner > Clothing instead targets the last spawned ped and updates the NPC selection when that ped still exists.
- The Clothing page adds **Wear Their Clothes** only in NPC mode for a live selected target; it is EXP and marked new in 0.13.1. Source describes copying all current clothes, accessories, and hair to the player-controlled character without a model swap, with **Put Clothes Back** as the undo path. The page also offers **Dress Like Me** and **Dress Me Like This Ped** (both EXP), subject to body/model rules.
- NPC Tasks order: **Selected → Lock Tasks → Flee From You → Attack You → Attack Nearest Ped → Hands Up → Cower → Jump → Wander → Stand Still → Clear Tasks → Scenario → Play Scenario → Play Animation**. Cower, Jump, Wander, Stand Still, Clear Tasks, and Play Scenario are EXP; Play Animation is unavailable (NA). Scenarios come from `scenarios.txt`.
- Clothing category membership and item order still depend on the live model, body, gender filters, ownership, and runtime catalog; this is source-order mapping, not proof that the latest Vidi installation performs the copy/restore successfully in-game.

#### Kerosene Vehicle Spawner row generation (source: `main` b18f3ea)

- `data/vehicles.txt` is traversed in file order. The checked source snapshot has 361 rows, 327 unique model names, 17 source category groups, and 34 additional rows for duplicate names/versions; 15 are the game vehicle classes and `Police & Service` plus `Special Versions` are curated groups. `Police & Service` has 27 source rows. Duplicate `(key, category, setup)` rows are discarded; the same model may intentionally remain under multiple categories or with different setups.
- Category links appear in first-seen category order, but only while at least one row passes `shown`: unchecked (`state == 0`) and accepted (`state > 0`) entries show by default; rejected entries (`state < 0`) appear only with **Show Rejected Models** and are marked N/A. The game check is incremental, waits for a known-good calibration model, and may add another Boats placement for a game-confirmed boat. Category counts use `visibleCount` before the per-page `(key, setup)` dedupe. Thus static counts do not equal the final visible categories/counts for a runtime state.
- Category pages put **Search in <category>** first, then conditional **Clear Search**, then rows in their list order. **Search Vehicles** puts **Search...** first and adds results only for a non-empty query. Matching checks model name, generated pretty name, and localized/game display name (case-insensitive). **Search All > Vehicles** calls the same filter/row builder over the full catalog. These paths retain source-list order; favorites keep a specific `(key, setup)` result available even when rejected.
- Each model row spawns that model and setup; Right opens **Versions**. That page starts with the plain game-selected model entry, then iterates `data/vehicle_parts.txt` K rows in file order, skipping kits without presets and emitting each remaining kit's presets in listed order. One preset gets the kit name; multiple presets get numbered labels; unnamed kits get a Version fallback. An empty result adds **No presets**. The checked file has 365 K rows, 327 models with kits, 304 models with at least one preset, 34 kits with none, and 3,344 preset rows. These are source-table counts, not a count of separately named kits or runtime-validated spawn successes.
- **Spawn by Model Name** accepts arbitrary typed model names or a 64-bit hash and bypasses catalog membership/visibility filtering. **Add Current Vehicle to List** appends a captured row under `Captured`; captured version data may be absent, in which case the source explicitly reports that it will spawn as the plain car. Neither path is equivalent to selecting a catalog-validated row.

### Chiev effective row ordering and source anomalies

`Trainer::Ordered` lists 92 group declarations containing 506 ID placements (497 unique IDs before category filtering). `ApplyMoves` changes some features' final categories before rendering. `Ordered` then skips IDs that do not exist or whose final category differs from the group category, and appends unplaced features under `More` in registration order. `BuildMenu` applies availability/hidden/experimental filters after that. Therefore the visible row order cannot be inferred from a raw text dump of `kSections` alone.

Two same-category placements survive those rules twice in the builder input:

- `player.launch` is listed in both Player → Movement and Player → Fun; it remains in Category::Player. `BuildMenu` iterates both placements, so source predicts a duplicate Launch row.
- `tp.undo` is listed in Teleport → Quick and again in Teleport → Undo; it remains in Category::Teleport. `BuildMenu` iterates both placements, so source predicts a duplicate Undo row.

Other repeated IDs in the section table are cross-category placements (for example `veh.jasonpersonal` is reassigned to Mission by `ApplyMoves`) and are skipped in the old group, then appear once in their final category. The two duplicates above are source-level findings; live visibility under feature availability still needs a Chiev runtime session.

Evidence: official `samples/trainer/trainer.hpp::ApplyMoves` (around lines 1030–1066), `Ordered` (`4744–4894`), duplicate placements at `4757`, `4762`, `4828`, `4874`, and `BuildMenu`'s per-entry loop (around `5041` onward).

## Vidi's current complete section hierarchy

This is the actual current `SECTIONS[0..54]` tree and sibling order from `core/src/menu.rs`; the indices are source indices. Root items 0–11 follow their order in `SECTIONS`. Child order below follows each parent row's `SUB + ...` references (with macros expanded). Numeric actions interleaved among these links remain in the parent row arrays and are not repeated in this tree.

| Parent path | Child sections in rendered source order |
|---|---|
| Player (0) | Damage proofs (12) → Movement (42) → Player effects (43) |
| Player → Movement (42) | Prone (26) |
| Player → Player effects (43) | Player status (38) |
| Weapons (1) | Bullets (13) |
| Vehicles (2) | Vehicle spawn preferences (51) → My vehicles (14) → Vehicle tuning (15) → Vehicle looks (16) → Controls (17) |
| Vehicles → My vehicles (14) | Autodrive (41) |
| Vehicles → Vehicle tuning (15) | Current vehicle parts (52) |
| Vehicles → Vehicle looks (16) | Vehicle paint (53) |
| Character & body (3) | Playable characters (18) → Clothes (19) → Body (20) → Character editor (27) → Skills & gym (25, only when the `skills` feature is compiled) |
| Character & body → Character editor (27) | Body: Chest (28) → Body: Belly & waist (29) → Body: Hips & butt (30) → Body: Legs (31) → Body: Arms & shoulders (32) → Body: Back (33) → Body: Neck & head (34) → Face sculpt (35) → Character presets (36) → Editor tools (46) |
| Character & body → Character editor → Face sculpt (35) | Head, jaw & chin (47) → Cheeks & eyes (48) → Ears & neck (49) |
| People (4) | Ped spawner (40) → Animations (37) |
| World (5) | Map & ESP (44) → Weather & time (45) → Traffic (21) → Spawn (22) |
| Teleport (7) | Coordinates (39) |
| Money & Jason & Lucia (8) | Money (23) |
| Menu (11) | Favorites (50) → Keys (24) |

The previous Chiev-to-Vidi path table contained several stale section indices/order paths. The paths above replace those values. Sections not listed as a child are root sections or have no submenu. Skills & gym is source-present only in the Skills build; rows are empty in other builds.
## Internal ordering coverage

- Vidi declares 54 sections in `core/src/menu.rs::SECTIONS`; each row array gives the current item order, and `parent()` / `chain()` define hierarchy.
- Chiev orders features using `Trainer::Ordered(Category)::kSections` in `samples/trainer/trainer.hpp`; dynamic pages add model/category/slot rows after availability filters.
- Kerosene builds menus in module-specific builders (`src/main.cpp::buildMenus`, then each feature module's `buildMenu`/rebuild callback); its catalog subpages can depend on runtime catalog contents.
- **Not fully mapped yet:** every action-row sequence for all nested pages of all three mods, plus the visible order for state-dependent Chiev rows. Kerosene's fixed control order is mapped across Weapons, Vehicle, Teleport, World/Time/Weather, Player, Vehicle Spawner, Wardrobe, NPC Inspector Actions/Tasks/Clothing, Settings, Visuals (including Ped/Vehicle ESP filter controls), Search/Favorites, Spooner and all 23 Sandbox settings pages. Still to enumerate: Model Changer story/saved-NPC/animal subpages, exact Weather item rows, and Spooner Selected/Attach conditional controls. Body Shape regional slider order, Vehicle Spawner source row-generation rules, and selected-NPC page order are mapped; entry-level membership remains for clothing/hair, saved looks, models and versions. Chiev's final visible order by row availability, EXP gates, and game state remains open. Runtime-visible ordering remains unverified.

## Evidence references

- Kerosene `src/main.cpp::buildMenus`; official [current feature catalog](https://github.com/ACDevkit/Kerosene/blob/v0.13.1-alpha/docs/FEATURES.md) and [0.13.1 changelog](https://github.com/ACDevkit/Kerosene/blob/v0.13.1-alpha/CHANGELOG.md).
- Chiev `samples/trainer/trainer.hpp::BuildMenu`, `Ordered`, `BuildVehiclePages`, `BuildCarEditor`; official [v0.7.6 release](https://github.com/Lechefdev/chiev-vi/releases/tag/v0.7.6) and [release history](https://github.com/Lechefdev/chiev-vi/releases).
- Vidi `core/src/menu.rs::SECTIONS`, `parent`, `chain`, `SearchScope`.
