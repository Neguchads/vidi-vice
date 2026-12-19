# Chiev VI v0.7.6 — Ordered source crosswalk

Source: `samples/trainer/trainer.hpp`, official tag `v0.7.6` / commit `76a223a`; Vidi worktree `codex/menu-reorg-audit`, HEAD `42d2d3e` (existing changes preserved). Source line numbers refer to the Chiev checkout. Source-predicted placement; this is not live-visible ordering.

## Rules and caveats

`ApplyMoves()` (1043–1090) changes feature categories and sets hidden reasons before menu construction. `Ordered()` (4746–4898) visits every `kSections` group for the requested post-move category in declaration order, preserving each listed ID occurrence. It appends unplaced registered features of that category in `features_` registration order under `More`. Missing IDs are skipped by `Find(id)`. `BuildMenu()` (4941 onward; feature loop around 5041) adds section headings only when a visible row is emitted, then excludes rows that are unavailable, hidden, or experimental while experimental display is off. `MenuHost()` (4929–4936) merges Gym into Player, Tuning into Vehicle, and Time/Weather/Misc into World. Beta is additionally hidden unless the experimental page is enabled. Displayed/live order therefore depends on build availability, hidden flags, story/runtime state and settings.

`player.launch` and `tp.undo` repeat in `kSections` and are retained here; `Ordered()` does not deduplicate entries. The Spawn page has source rows but the v0.7.6 README says the page is not surfaced. BuildMenu also has special catalog builders (vehicle versions, animations, weapon search, bodyguard model picker); these add dynamic rows outside the static crosswalk.

## Table A — parsed `kSections` placements

| Declared category | Section heading | Ordinal in section | Feature ID | Display label | ID source line |
|---|---|---:|---|---|---:|
| Player | Health | 1 | `player.god` | Invincible | 4750 |
| Player | Health | 2 | `player.heal` | Heal | 4750 |
| Player | Health | 3 | `player.autoheal` | Keep health full | 4750 |
| Player | Health | 4 | `player.maxhealth` | Max health | 4750 |
| Player | Health | 5 | `player.regen` | Health recharge multiplier | 4750 |
| Player | Health | 6 | `player.vitals` | Restore all vitals (health, armour, ...) | 4751 |
| Player | Health | 7 | `player.keepvitals` | Keep all vitals full | 4751 |
| Player | Health | 8 | `player.vitalindex` | Vital index | 4751 |
| Player | Health | 9 | `player.vitalvalue` | Set that vital (fraction of max) | 4751 |
| Player | Health | 10 | `player.nodamage` | Cannot be damaged | 4751 |
| Player | Health | 11 | `player.proofs` | All damage proofs | 4752 |
| Player | Health | 12 | `player.onlyplayerdamage` | Only damaged by player | 4752 |
| Player | Health | 13 | `player.noragdoll` | No ragdoll | 4752 |
| Player | Health | 14 | `player.suicide` | Suicide | 4752 |
| Police | Wanted level | 1 | `player.sixstars` | Six-star wanted level | 4753 |
| Police | Wanted level | 2 | `player.clearwanted` | Clear wanted level | 4753 |
| Police | Wanted level | 3 | `player.neverwanted` | Never wanted | 4753 |
| Police | Wanted level | 4 | `player.setwanted` | Set wanted level | 4753 |
| Police | Wanted level | 5 | `player.maxwanted` | Max wanted level | 4753 |
| Police | Wanted level | 6 | `player.lockwanted` | Lock wanted level | 4754 |
| Police | Wanted level | 7 | `player.clearheat` | Clear police attention (even at 0 stars) | 4754 |
| Police | Wanted level | 8 | `player.wantedoff` | Disable wanted system | 4754 |
| Police | Wanted level | 9 | `player.ignored` | Everyone ignores player | 4754 |
| Police | Wanted level | 10 | `player.policeignore` | Police ignore player | 4754 |
| Police | Wanted level | 11 | `player.ghost` | Ghost mode | 4754 |
| Police | Wanted level | 12 | `player.recordlock` | Lock criminal record (keeps its level) | 4754 |
| Player | Abilities | 1 | `player.stamina` | Infinite stamina | 4755 |
| Player | Abilities | 2 | `player.breath` | Unlimited breath underwater | 4755 |
| Player | Abilities | 3 | `player.ability` | Activate special ability | 4755 |
| Player | Abilities | 4 | `player.abilitycharge` | Charge special ability | 4755 |
| Player | Abilities | 5 | `player.abilityfull` | Keep special ability charged | 4756 |
| Player | Abilities | 6 | `player.abilityreset` | Reset special ability | 4756 |
| Player | Abilities | 7 | `player.abilityoff` | Disable special ability | 4756 |
| Player | Abilities | 8 | `player.accuracy` | Accuracy | 4756 |
| Player | Abilities | 9 | `player.focusinf` | Unlimited Focus | 4756 |
| Player | Abilities | 10 | `player.focusrefill` | Refill Focus | 4756 |
| Player | Abilities | 11 | `player.staminalock` | Unlimited stamina (no drain) | 4756 |
| Player | Abilities | 12 | `player.hunger` | Set hunger (0-100) | 4756 |
| Player | Abilities | 13 | `player.fatigue` | Set fatigue (0-100) | 4756 |
| Player | Movement | 1 | `player.runspeed` | Run speed | 4757 |
| Player | Movement | 2 | `player.moverate` | Move rate | 4757 |
| Player | Movement | 3 | `player.fastrun` | Hold move rate | 4757 |
| Player | Movement | 4 | `player.autowalk` | Auto-walk forward | 4757 |
| Player | Movement | 5 | `player.jump` | Jump | 4757 |
| Player | Movement | 6 | `player.launch` | Launch upwards (on foot; the fall can hurt) | 4757 |
| Player | Movement | 7 | `player.freeze` | Freeze position | 4758 |
| Player | Movement | 8 | `player.nogravity` | No gravity | 4758 |
| Player | Movement | 9 | `player.entitygravity` | No gravity (entity) | 4758 |
| Player | Movement | 10 | `player.nocollision` | No collision | 4758 |
| Player | Visibility and state | 1 | `player.invisible` | Invisible | 4759 |
| Player | Visibility and state | 2 | `player.alpha` | Opacity | 4759 |
| Player | Visibility and state | 3 | `player.sweat` | Sweat | 4759 |
| Player | Visibility and state | 4 | `player.wet` | Wet clothes | 4759 |
| Player | Visibility and state | 5 | `player.drunk` | Drunk | 4759 |
| Player | Visibility and state | 6 | `player.clean` | Clean blood and water | 4760 |
| Player | Visibility and state | 7 | `player.extinguish` | Put out fire on player | 4760 |
| Player | Emotes | 1 | `player.handsup` | Hands up (15 s) | 4761 |
| Player | Emotes | 2 | `player.cower` | Cower (10 s) | 4761 |
| Player | Emotes | 3 | `player.scenario` | Use the nearest scenario (sit, lean...) | 4761 |
| Player | Emotes | 4 | `player.stopemote` | Stop the emote | 4761 |
| Player | Fun | 1 | `player.superpunch` | Super punch | 4762 |
| Player | Fun | 2 | `player.launch` | Launch upwards (on foot; the fall can hurt) | 4762 |
| Player | Fun | 3 | `player.skydive` | Skydive (180 m up) | 4762 |
| Player | Fun | 4 | `player.shockwave` | Shockwave (push everything away) | 4762 |
| Player | Fun | 5 | `player.forcefield` | Force field | 4762 |
| Money | Wallet and bank | 1 | `money.amount` | Give cash amount | 4763 |
| Money | Wallet and bank | 2 | `money.give` | Give cash | 4763 |
| Money | Wallet and bank | 3 | `money.fill` | Fill wallet | 4763 |
| Money | Wallet and bank | 4 | `money.keepfull` | Keep wallet full | 4763 |
| Money | Wallet and bank | 5 | `money.nolimit` | No wallet limit | 4763 |
| Money | Wallet and bank | 6 | `money.show` | Show wallet and bank | 4763 |
| Money | Wallet and bank | 7 | `money.bankstep` | Bank amount | 4764 |
| Money | Wallet and bank | 8 | `money.bankadd` | Add to bank | 4764 |
| Money | Wallet and bank | 9 | `money.banktake` | Take from bank | 4764 |
| Money | Wallet and bank | 10 | `money.lockcash` | Lock cash on hand | 4764 |
| Money | Wallet and bank | 11 | `money.lockbank` | Lock bank balance | 4764 |
| Money | Wallet and bank | 12 | `money.armour` | Give body armour | 4764 |
| Money | Stash | 1 | `money.stashamount` | Stash amount | 4765 |
| Money | Stash | 2 | `money.stashset` | Set stash | 4765 |
| Money | Stash | 3 | `money.balances` | Wallet, bank and stash | 4765 |
| Player | Prone | 1 | `player.prone` | Prone key (F3: lie down / get up) | 4766 |
| Player | Prone | 2 | `player.pronenow` | Lie down / get up | 4766 |
| Player | Super powers | 1 | `player.superjump` | Super jump | 4767 |
| Player | Super powers | 2 | `player.jumpheight` | Super jump height (m) | 4767 |
| Player | Super powers | 3 | `player.jumpforward` | Super jump forward (45 degrees) | 4767 |
| Player | Super powers | 4 | `player.strength` | Super strength (fast sprint, high jump) | 4767 |
| Player | Super powers | 5 | `player.fly` | Fly (jetpack) | 4767 |
| Npcs | Become someone | 1 | `player.becomeas` | Become someone (any person or animal) | 4768 |
| Npcs | Become someone | 2 | `player.becomenear` | Become the nearest person | 4768 |
| Npcs | Become someone | 3 | `player.playnpc` | Play as nearest NPC (keeps their clothes) | 4768 |
| Npcs | Become someone | 4 | `player.becomestory` | Back to my story character | 4768 |
| Npcs | Play as an animal | 1 | `anim.controls` | Animal controls | 4769 |
| Npcs | Play as an animal | 2 | `anim.attack` | Animal: attack the one in front (R) | 4769 |
| Npcs | Play as an animal | 3 | `anim.jump` | Animal: jump (Space) | 4769 |
| Npcs | Play as an animal | 4 | `anim.call` | Animal: bark, growl or cry (E) | 4769 |
| Npcs | Play as an animal | 5 | `anim.fly` | Bird: take off / land | 4769 |
| Appearance | Outfits | 1 | `player.outfitread` | Show my current outfit | 4770 |
| Appearance | Outfits | 2 | `player.outfitsave` | Save my current outfit | 4770 |
| Appearance | Outfits | 3 | `player.outfitscan` | Collect outfits of story characters | 4770 |
| Appearance | Outfits | 4 | `player.outfits` | Outfit | 4770 |
| Appearance | Outfits | 5 | `player.outfitwear` | Wear that outfit | 4771 |
| Appearance | Outfits | 6 | `player.outfitnext` | Next outfit | 4771 |
| Appearance | Outfits | 7 | `player.outfitprev` | Previous outfit | 4771 |
| Appearance | Outfits | 8 | `player.outfitjason` | Jason's outfit | 4771 |
| Appearance | Outfits | 9 | `player.outfitjasonwear` | Wear it (as Jason) | 4771 |
| Appearance | Outfits | 10 | `player.outfitlucia` | Lucia's outfit | 4771 |
| Appearance | Outfits | 11 | `player.outfitluciawear` | Wear it (as Lucia) | 4772 |
| Appearance | Outfits | 12 | `player.outfitrandom` | Random outfit (the character you play) | 4772 |
| Appearance | Wardrobe | 1 | `player.wardslot` | Wardrobe slot | 4773 |
| Appearance | Wardrobe | 2 | `player.wardlist` | List this slot's items for the character played | 4773 |
| Appearance | Wardrobe | 3 | `player.warditem` | Item | 4773 |
| Appearance | Wardrobe | 4 | `player.wardwear` | Wear this item | 4773 |
| Appearance | Basics and undress | 1 | `player.underwear` | Underwear | 4774 |
| Appearance | Basics and undress | 2 | `player.defaultoutfit` | Default outfit | 4774 |
| Appearance | Basics and undress | 3 | `player.strip` | Undress | 4774 |
| Appearance | Tattoos | 1 | `player.tatzone` | Tattoo zone | 4775 |
| Appearance | Tattoos | 2 | `player.tatlist` | List this zone's tattoos | 4775 |
| Appearance | Tattoos | 3 | `player.tattoo` | Tattoo | 4775 |
| Appearance | Tattoos | 4 | `player.tatadd` | Add this tattoo | 4775 |
| Appearance | Tattoos | 5 | `player.tatremove` | Remove all tattoos | 4775 |
| Appearance | Bags | 1 | `player.bag` | Bag | 4776 |
| Appearance | Bags | 2 | `player.bagwear` | Wear this bag | 4776 |
| Appearance | Bags | 3 | `player.bagremove` | Take the bags off | 4776 |
| Appearance | Size | 1 | `player.height` | Height (cm) | 4777 |
| Appearance | Size | 2 | `player.scale` | Size (scale, visual only) | 4777 |
| Appearance | Size | 3 | `player.holdscale` | Apply size (on foot) | 4777 |
| Appearance | Look like | 1 | `player.looknear` | Look like the nearest person | 4778 |
| Appearance | Look like | 2 | `player.lookother` | Look like the other character | 4778 |
| Appearance | Look like | 3 | `player.lookown` | Back to my own look | 4778 |
| Appearance | Look like | 4 | `player.lookcollect` | Save looks of people around me | 4778 |
| Appearance | Look like | 5 | `player.looks` | Saved look (shvi\\trainer_looks.txt) | 4779 |
| Appearance | Look like | 6 | `player.lookwear` | Wear the saved look | 4779 |
| Gym | Skill ranks | 1 | `player.attrhealth` | Max health rank | 4780 |
| Gym | Skill ranks | 2 | `player.attrstamina` | Max stamina rank | 4780 |
| Gym | Skill ranks | 3 | `player.attrmelee` | Max melee stamina rank | 4780 |
| Gym | Skill ranks | 4 | `player.attrfocus` | Max focus rank | 4780 |
| Gym | Skill ranks | 5 | `player.attrapply` | Apply skill ranks (changes the save) | 4781 |
| Gym | Gym levels | 1 | `player.gymbench` | Log a bench press set (12 reps) | 4782 |
| Gym | Gym levels | 2 | `player.gymtread` | Log a treadmill set (60 s) | 4782 |
| Gym | Gym levels | 3 | `player.gymread` | Read the gym levels | 4782 |
| Gym | Gym levels | 4 | `player.gymfat` | Gym: body weight level (1 to 5) | 4782 |
| Gym | Gym levels | 5 | `player.gymmuscle` | Gym: muscle level (1 to 5) | 4782 |
| Gym | Gym levels | 6 | `player.gymcardio` | Gym: cardio level (1 to 5) | 4782 |
| Gym | Gym levels | 7 | `player.gymfocus` | Gym: focus level (1 to 5) | 4782 |
| Gym | Gym levels | 8 | `player.gymapply` | Apply gym levels (changes the save) | 4783 |
| Gym | Chest | 1 | `body.0` | Breasts Size | 4784 |
| Gym | Chest | 2 | `body.1` | Cleavage | 4784 |
| Gym | Chest | 3 | `body.11` | Chest Weight | 4784 |
| Gym | Chest | 4 | `body.12` | Chest / Pecs Muscle | 4784 |
| Gym | Belly | 1 | `body.9` | Belly / Stomach Size | 4785 |
| Gym | Belly | 2 | `body.10` | Abs / Core Muscle | 4785 |
| Gym | Hips and waist | 1 | `body.5` | Hips Width | 4786 |
| Gym | Hips and waist | 2 | `body.6` | Hips Muscle | 4786 |
| Gym | Hips and waist | 3 | `body.7` | Waist / Love Handles | 4786 |
| Gym | Hips and waist | 4 | `body.8` | Waist / Obliques | 4786 |
| Gym | Buttocks | 1 | `body.2` | Buttocks Size | 4787 |
| Gym | Buttocks | 2 | `body.3` | Buttocks Weight | 4787 |
| Gym | Buttocks | 3 | `body.4` | Buttocks Muscle | 4787 |
| Gym | Back and shoulders | 1 | `body.13` | Back Weight | 4788 |
| Gym | Back and shoulders | 2 | `body.14` | Back / Lats Muscle | 4788 |
| Gym | Back and shoulders | 3 | `body.15` | Shoulders Width | 4788 |
| Gym | Back and shoulders | 4 | `body.16` | Shoulders / Delts | 4788 |
| Gym | Neck | 1 | `body.17` | Neck Thickness | 4789 |
| Gym | Neck | 2 | `body.18` | Neck / Traps Muscle | 4789 |
| Gym | Arms | 1 | `body.19` | Upper Arms Weight | 4790 |
| Gym | Arms | 2 | `body.20` | Upper Arms / Biceps | 4790 |
| Gym | Arms | 3 | `body.21` | Forearms Weight | 4790 |
| Gym | Arms | 4 | `body.22` | Forearms Muscle | 4790 |
| Gym | Legs | 1 | `body.23` | Thighs Weight | 4791 |
| Gym | Legs | 2 | `body.24` | Thighs / Quads Muscle | 4791 |
| Gym | Legs | 3 | `body.25` | Calves Weight | 4791 |
| Gym | Legs | 4 | `body.26` | Calves Muscle | 4791 |
| Gym | Legs | 5 | `player.morphreset` | Reset the body (the model's own shape) | 4791 |
| Gym | Body apply method (test) | 1 | `body.method` | Body apply method (test) | 4792 |
| Weapons | Weapons | 1 | `weapon.search` | Give weapons | 4793 |
| Weapons | Weapons | 2 | `weapon.showhidden` | Show hidden weapons in that list | 4793 |
| Weapons | Weapons | 3 | `weapon.pick` | Weapon | 4793 |
| Weapons | Weapons | 4 | `weapon.give` | Give that weapon | 4793 |
| Weapons | Weapons | 5 | `weapon.clearslots` | Empty my weapon slots | 4793 |
| Weapons | Weapons | 6 | `weapon.collection` | Give weapon collection | 4793 |
| Weapons | Weapons | 7 | `weapon.bestcollection` | Give the largest weapon collection | 4794 |
| Weapons | Weapons | 8 | `weapon.equip` | Equip weapon | 4794 |
| Weapons | Weapons | 9 | `weapon.givecount` | Give: count | 4794 |
| Weapons | Weapons | 10 | `weapon.giveall` | Give every weapon | 4794 |
| Weapons | Weapons | 11 | `weapon.saveloadout` | Save my loadout | 4794 |
| Weapons | Weapons | 12 | `weapon.loadloadout` | Give my saved loadout | 4795 |
| Weapons | Weapons | 13 | `weapon.drop` | Drop current weapon | 4795 |
| Weapons | Weapons | 14 | `weapon.hide` | Hide carried weapons | 4795 |
| Weapons | Weapons | 15 | `weapon.keepdrop` | Keep weapons when dead | 4795 |
| Weapons | Ammo | 1 | `weapon.infclip` | Infinite ammo (no reload) | 4796 |
| Weapons | Ammo | 2 | `weapon.refill` | Refill all ammo | 4796 |
| Weapons | Ammo | 3 | `weapon.autorefill` | Keep all ammo full | 4796 |
| Weapons | Ammo | 4 | `weapon.fillclip` | Fill clip of best handgun | 4796 |
| Weapons | Ammo | 5 | `weapon.ammotype` | Ammo type | 4796 |
| Weapons | Ammo | 6 | `weapon.setammo` | Raise ammo of that type to | 4797 |
| Weapons | Ammo | 7 | `weapon.removeammo` | Remove all ammo | 4797 |
| Weapons | Gun modes | 1 | `weapon.indoors` | Weapons usable indoors | 4798 |
| Weapons | Gun modes | 2 | `weapon.explosive` | Explosive bullets (what you shoot at) | 4798 |
| Weapons | Gun modes | 3 | `weapon.oneshot` | One-shot kills (what you shoot at) | 4798 |
| Weapons | Gun modes | 4 | `weapon.ammolock` | Unlimited ammo (never goes down) | 4798 |
| Weapons | Gun modes | 5 | `weapon.jamothers` | Jam everyone else's guns | 4798 |
| Weapons | Gun modes | 6 | `weapon.fungun` | Fun gun | 4799 |
| Weapons | Gun modes | 7 | `weapon.tpgun` | Teleport gun | 4799 |
| Weapons | Wear | 1 | `weapon.neverwear` | Weapon in hand never wears out | 4800 |
| Weapons | Wear | 2 | `weapon.clean` | Clean the weapon in hand (soot, dirt, rust) | 4800 |
| Vehicle | Condition | 1 | `veh.repair` | Repair | 4801 |
| Vehicle | Condition | 2 | `veh.removetracker` | Remove tracker | 4801 |
| Vehicle | Condition | 3 | `veh.autorepair` | Auto repair | 4801 |
| Vehicle | Condition | 4 | `veh.god` | Indestructible | 4801 |
| Vehicle | Condition | 5 | `veh.clean` | Wash | 4801 |
| Vehicle | Condition | 6 | `veh.dirt` | Dirt level (0–15) | 4801 |
| Vehicle | Condition | 7 | `veh.fixtyres` | Fix tyres | 4802 |
| Vehicle | Condition | 8 | `veh.bursttyres` | Burst tyres | 4802 |
| Vehicle | Condition | 9 | `veh.extinguish` | Put out fire on vehicle | 4802 |
| Vehicle | Condition | 10 | `veh.explode` | Explode current vehicle | 4802 |
| Vehicle | Condition | 11 | `veh.delete` | Delete current vehicle | 4802 |
| Vehicle | Driving | 1 | `veh.engine` | Engine running | 4803 |
| Vehicle | Driving | 2 | `veh.boostspeed` | Boost speed (m/s) | 4803 |
| Vehicle | Driving | 3 | `veh.boost` | Boost | 4803 |
| Vehicle | Driving | 4 | `veh.stop` | Stop dead | 4803 |
| Vehicle | Driving | 5 | `veh.handbrake` | Handbrake | 4803 |
| Vehicle | Driving | 6 | `veh.burnout` | Burnout | 4803 |
| Vehicle | Driving | 7 | `veh.flip` | Set on wheels | 4804 |
| Vehicle | Driving | 8 | `veh.launch` | Launch current vehicle | 4804 |
| Vehicle | Driving | 9 | `veh.nogravity` | No gravity | 4804 |
| Vehicle | Driving | 10 | `veh.gravityvalue` | Vehicle gravity | 4804 |
| Vehicle | Driving | 11 | `veh.holdgravity` | Apply vehicle gravity | 4804 |
| Vehicle | Driving | 12 | `veh.seatbelt` | Never fall out/eject | 4804 |
| Vehicle | Driving | 13 | `veh.nokeys` | No key needed | 4804 |
| Vehicle | Driving | 14 | `veh.nofuel` | Uses no fuel | 4805 |
| Vehicle | Driving | 15 | `veh.spawnnokey` | Spawned cars need no key | 4805 |
| Vehicle | Driving | 16 | `veh.unlocknokey` | Unlock | 4805 |
| Vehicle | Driving | 17 | `veh.refuel` | Refuel | 4805 |
| Vehicle | Driving | 18 | `veh.inffuel` | Infinite fuel | 4805 |
| Vehicle | Driving | 19 | `veh.flycar` | Flying car | 4805 |
| Vehicle | Stunts | 1 | `veh.hop` | Hop | 4806 |
| Vehicle | Stunts | 2 | `veh.dash` | Dash forward | 4806 |
| Vehicle | Stunts | 3 | `veh.bigjump` | Big jump | 4806 |
| Vehicle | Stunts | 4 | `veh.sidejump` | Side jump | 4806 |
| Vehicle | Lights and doors | 1 | `veh.lightson` | Headlights on | 4807 |
| Vehicle | Lights and doors | 2 | `veh.lightsoff` | Headlights off | 4807 |
| Vehicle | Lights and doors | 3 | `veh.lightsauto` | Restore game light control | 4807 |
| Vehicle | Lights and doors | 4 | `veh.fullbeam` | Full beam | 4807 |
| Vehicle | Lights and doors | 5 | `veh.hazards` | Hazard lights | 4807 |
| Vehicle | Lights and doors | 6 | `veh.interiorlighton` | Interior light on | 4808 |
| Vehicle | Lights and doors | 7 | `veh.interiorlightoff` | Interior light off | 4808 |
| Vehicle | Lights and doors | 8 | `veh.siren` | Siren (any vehicle) | 4808 |
| Vehicle | Lights and doors | 9 | `veh.alarm` | Alarm | 4808 |
| Vehicle | Lights and doors | 10 | `veh.locks` | Door locks | 4808 |
| Vehicle | Lights and doors | 11 | `veh.opendoors` | Open all doors | 4808 |
| Vehicle | Lights and doors | 12 | `veh.closedoors` | Close all doors | 4809 |
| Vehicle | Lights and doors | 13 | `veh.breakdoors` | Break off doors | 4809 |
| Vehicle | Lights and siren (lightbar, ViceNativeELS) | 1 | `veh.sirenstages` | Siren in stages | 4810 |
| Vehicle | Lights and siren (lightbar, ViceNativeELS) | 2 | `veh.elslights` | Emergency lights on/off (silent) | 4810 |
| Vehicle | Lights and siren (lightbar, ViceNativeELS) | 3 | `veh.elssiren` | Siren sound on/off | 4810 |
| Vehicle | Lights and siren (lightbar, ViceNativeELS) | 4 | `veh.elspattern` | Next light pattern | 4810 |
| Vehicle | Lights and siren (lightbar, ViceNativeELS) | 5 | `veh.elsblip` | Siren blip | 4810 |
| Vehicle | Auto drive (Kerosene) | 1 | `veh.apwaypoint` | Auto drive to waypoint | 4811 |
| Vehicle | Auto drive (Kerosene) | 2 | `veh.apwander` | Cruise around | 4811 |
| Vehicle | Auto drive (Kerosene) | 3 | `veh.apstop` | Stop autodrive | 4811 |
| Vehicle | Auto drive (Kerosene) | 4 | `veh.apspeed` | Auto drive speed | 4811 |
| Vehicle | Auto drive (Kerosene) | 5 | `veh.apstyle` | Auto drive style | 4811 |
| Vehicle | Speedometer | 1 | `veh.speedo` | Speedometer | 4812 |
| Vehicle | Speedometer | 2 | `veh.speedounit` | Speedometer unit | 4812 |
| Vehicle | Personal vehicle | 1 | `veh.jasonpersonal` | Replace Jason's personal vehicle | 4813 |
| Tuning | Performance | 1 | `veh.maxengine` | Max engine | 4814 |
| Tuning | Performance | 2 | `veh.maxbrakes` | Max brakes | 4814 |
| Tuning | Performance | 3 | `veh.maxgearbox` | Max gearbox | 4814 |
| Tuning | Performance | 4 | `veh.maxsuspension` | Max suspension | 4814 |
| Tuning | Performance | 5 | `veh.power` | Engine power boost | 4814 |
| Tuning | Performance | 6 | `veh.maxspeed` | Top speed limit | 4815 |
| Tuning | Performance | 7 | `veh.steerbias` | Steering bias | 4815 |
| Tuning | Performance | 8 | `veh.tyresproof` | Bulletproof tyres | 4815 |
| Tuning | Performance | 9 | `veh.grip` | Grip (downforce) | 4815 |
| Tuning | Parts | 1 | `veh.modcats` | Read car's part categories | 4816 |
| Tuning | Parts | 2 | `veh.modcat` | Part category | 4816 |
| Tuning | Parts | 3 | `veh.modlist` | List parts in category | 4816 |
| Tuning | Parts | 4 | `veh.moditem` | Part | 4816 |
| Tuning | Parts | 5 | `veh.modfit` | Fit that part | 4816 |
| Tuning | Parts | 6 | `veh.modremove` | Remove that part | 4816 |
| Tuning | Paint and neon | 1 | `veh.paintprimary` | Primary colour | 4817 |
| Tuning | Paint and neon | 2 | `veh.paintsecondary` | Secondary colour | 4817 |
| Tuning | Paint and neon | 3 | `veh.paint` | Apply paint | 4817 |
| Tuning | Paint and neon | 4 | `veh.neon` | Neon lights | 4817 |
| Tuning | Paint and neon | 5 | `veh.neoncolour` | Neon colour | 4817 |
| Tuning | Extras | 1 | `veh.extra` | Extra (1 to 13) | 4818 |
| Tuning | Extras | 2 | `veh.extraon` | Extra on | 4818 |
| Tuning | Extras | 3 | `veh.extraoff` | Extra off | 4818 |
| Tuning | Tyre smoke and lights | 1 | `veh.tyresmoke` | Tyre smoke colour | 4819 |
| Tuning | Tyre smoke and lights | 2 | `veh.lightmult` | Lights brightness | 4819 |
| Tuning | Tyre smoke and lights | 3 | `veh.applylight` | Apply lights brightness | 4819 |
| Tuning | Tyre smoke and lights | 4 | `veh.maxupgrade` | Max upgrade | 4819 |
| Spawn | Models | 1 | `spawn.model` | Model (shvi\\trainer_models.txt) | 4820 |
| Spawn | Models | 2 | `spawn.distance` | Distance ahead (m) | 4820 |
| Spawn | Models | 3 | `spawn.vehicle` | Spawn vehicle: listed model | 4820 |
| Spawn | Models | 4 | `spawn.vehiclecopy` | Spawn vehicle: same model as mine or nearest | 4820 |
| Spawn | Models | 5 | `spawn.collectvehicles` | Add nearby vehicle models to the list | 4820 |
| Spawn | Models | 6 | `spawn.object` | Spawn object: listed model | 4821 |
| Spawn | Models | 7 | `spawn.objectcopy` | Spawn object: same model as nearest | 4821 |
| Npcs | Spawn people | 1 | `spawn.ped` | Spawn person: saved look (Player > Appearance) | 4822 |
| Npcs | Spawn people | 2 | `spawn.pedcopy` | Spawn ped: same model as nearest | 4822 |
| Npcs | Spawn people | 3 | `spawn.clone` | Spawn ped: same model as player | 4822 |
| Npcs | Spawn people | 4 | `spawn.deletepeds` | Delete nearby peds | 4822 |
| Npcs | Bodyguards and squad | 1 | `spawn.bodyguard` | Spawn a bodyguard | 4823 |
| Npcs | Bodyguards and squad | 2 | `squad.arm` | Bodyguard weapons | 4823 |
| Npcs | Bodyguards and squad | 3 | `squad.dismiss` | Dismiss my bodyguards (they walk away) | 4823 |
| Npcs | Bodyguards and squad | 4 | `spawn.squadmodel` | Squad model | 4823 |
| Npcs | Bodyguards and squad | 5 | `spawn.squadinvincible` | Bodyguards cannot be killed | 4823 |
| Npcs | Bodyguards and squad | 6 | `spawn.attacker` | Spawn an attacker | 4823 |
| Npcs | Bodyguards and squad | 7 | `spawn.gangwar` | Gang war (3 bodyguards against 3 attackers) | 4823 |
| Npcs | Bodyguards and squad | 8 | `spawn.zombies` | Zombie horde (5) | 4824 |
| Npcs | Bodyguards and squad | 9 | `spawn.waves` | Survival waves | 4824 |
| Npcs | Bodyguards and squad | 10 | `spawn.guardsattack` | Bodyguards attack the attackers | 4824 |
| Npcs | Bodyguards and squad | 11 | `spawn.cleansquad` | Delete the squad (bodyguards, attackers, zombies) | 4824 |
| Npcs | Squad orders | 1 | `squad.recruit` | Recruit the person you aimed at | 4825 |
| Npcs | Squad orders | 2 | `squad.attackaimed` | Bodyguards attack the person you aimed at | 4825 |
| Npcs | Squad orders | 3 | `squad.defend` | Bodyguards defend you | 4825 |
| Npcs | Squad orders | 4 | `squad.follow` | Bodyguards: follow me | 4825 |
| Npcs | Squad orders | 5 | `squad.hold` | Bodyguards: hold this position | 4825 |
| Npcs | Squad orders | 6 | `squad.bring` | Bring my bodyguards to me | 4825 |
| Npcs | Squad orders | 7 | `squad.ride` | Bodyguards ride in your vehicle | 4825 |
| Npcs | Squad orders | 8 | `squad.keepup` | Bodyguards keep up after a teleport | 4825 |
| Spawn | Clean up | 1 | `spawn.deletepeds` | Delete nearby peds | 4826 |
| Spawn | Clean up | 2 | `spawn.deletevehicles` | Delete nearby vehicles | 4826 |
| Teleport | Quick | 1 | `tp.train` | Into nearest train | 4827 |
| Teleport | Quick | 2 | `tp.waypoint` | To map waypoint | 4827 |
| Teleport | Quick | 3 | `tp.clearwaypoint` | Remove map waypoint | 4827 |
| Teleport | Quick | 4 | `tp.step` | Step (m) | 4827 |
| Teleport | Quick | 5 | `tp.forward` | Step forward | 4827 |
| Teleport | Quick | 6 | `tp.up` | Step up | 4827 |
| Teleport | Quick | 7 | `tp.down` | Step down | 4828 |
| Teleport | Quick | 8 | `tp.noclip` | No-clip | 4828 |
| Teleport | Quick | 9 | `tp.noclipspeed` | No-clip speed | 4828 |
| Teleport | Quick | 10 | `tp.heading` | Heading (degrees) | 4828 |
| Teleport | Quick | 11 | `tp.undo` | Undo last teleport | 4828 |
| Teleport | Freecam | 1 | `cam.freecam` | Detached freecam | 4829 |
| Teleport | Freecam | 2 | `cam.ghost` | Ghost Observer | 4829 |
| Teleport | Freecam | 3 | `cam.movetocam` | Move player to camera | 4829 |
| Teleport | Places | 1 | `tp.placecat` | Kind of place | 4830 |
| Teleport | Places | 2 | `tp.place` | Place | 4830 |
| Teleport | Places | 3 | `tp.goplace` | Go there | 4830 |
| Teleport | Places | 4 | `tp.markplace` | Set waypoint at place | 4830 |
| Teleport | Interiors (Open All Interiors) | 1 | `tp.interior` | Interior | 4831 |
| Teleport | Interiors (Open All Interiors) | 2 | `tp.gointerior` | Go inside | 4831 |
| Teleport | Saved positions | 1 | `tp.slot` | Slot | 4832 |
| Teleport | Saved positions | 2 | `tp.save` | Save position to slot | 4832 |
| Teleport | Saved positions | 3 | `tp.load` | Go to slot | 4832 |
| Teleport | Waypoint | 1 | `tp.waypointahead` | Set waypoint 500 m ahead | 4833 |
| Teleport | Waypoint | 2 | `tp.waypointxyz` | Set waypoint at XYZ | 4833 |
| Teleport | Coordinates | 1 | `tp.x` | X | 4834 |
| Teleport | Coordinates | 2 | `tp.y` | Y | 4834 |
| Teleport | Coordinates | 3 | `tp.z` | Z | 4834 |
| Teleport | Coordinates | 4 | `tp.fill` | Copy current position to XYZ | 4834 |
| Teleport | Coordinates | 5 | `tp.go` | Go to XYZ | 4834 |
| Teleport | Coordinates | 6 | `tp.streamed` | Engine teleport / load area | 4834 |
| Teleport | Coordinates | 7 | `tp.streamedstop` | Cancel engine teleport | 4834 |
| World | Population | 1 | `world.traffic` | Traffic density | 4835 |
| World | Population | 2 | `world.holdtraffic` | Apply traffic density | 4835 |
| World | Population | 3 | `world.peds` | Pedestrian density | 4835 |
| World | Population | 4 | `world.holdpeds` | Apply pedestrian density | 4835 |
| World | Population | 5 | `world.holdambient` | Apply pedestrian density to ambient peds too | 4835 |
| World | Population | 6 | `world.flee` | Everyone flees from player | 4836 |
| World | Population | 7 | `world.nocops` | No random police | 4836 |
| World | Population | 8 | `world.notrains` | No random trains | 4836 |
| World | Population | 9 | `world.noboats` | No random boats | 4836 |
| World | Area | 1 | `world.radius` | Radius (m) | 4837 |
| World | Area | 2 | `world.cleararea` | Clear area | 4837 |
| World | Area | 3 | `world.clearspare` | Clear area (spares story missions) | 4837 |
| World | Area | 4 | `world.stopfires` | Put out fires nearby | 4837 |
| Npcs | People around you | 1 | `world.protectpeds` | Protect nearby peds (anti-crash) | 4838 |
| Npcs | People around you | 2 | `world.killpeds` | Kill nearby pedestrians | 4838 |
| Npcs | People around you | 3 | `world.revive` | Revive dead pedestrians nearby | 4838 |
| Npcs | People around you | 4 | `world.pedcash` | Cash to put on nearby peds | 4838 |
| Npcs | People around you | 5 | `world.givepedcash` | Put cash on nearby pedestrians | 4838 |
| Npcs | People around you | 6 | `world.freezepeds` | Stop nearby pedestrians | 4838 |
| Npcs | People around you | 7 | `world.deletepeds` | Delete nearby pedestrians | 4839 |
| Npcs | People around you | 8 | `world.restrain` | Handcuff the nearest pedestrian | 4839 |
| Npcs | People around you | 9 | `world.release` | Release the handcuffed pedestrian | 4839 |
| Npcs | People around you | 10 | `world.surrender` | Nearby pedestrians surrender | 4839 |
| Npcs | People around you | 11 | `world.launchpeds` | Launch nearby pedestrians | 4839 |
| Npcs | People around you | 12 | `world.stripnearby` | Undress nearby pedestrians | 4839 |
| Npcs | People around you | 13 | `world.riot` | Riot (nearby people fight each other) | 4840 |
| Npcs | People around you | 14 | `world.freezetraffic` | Freeze traffic | 4840 |
| World | Nearby vehicles | 1 | `world.deletevehicles` | Delete nearby vehicles | 4841 |
| World | Nearby vehicles | 2 | `world.explodevehicles` | Explode nearby vehicles | 4841 |
| World | Nearby vehicles | 3 | `world.repairvehicles` | Repair nearby vehicles | 4841 |
| World | Nearby vehicles | 4 | `world.launchvehicles` | Launch nearby vehicles | 4842 |
| Npcs | Nearest person | 1 | `npc.freeze` | Freeze the nearest person | 4843 |
| Npcs | Nearest person | 2 | `npc.unfreeze` | Unfreeze frozen people | 4843 |
| Npcs | Nearest person | 3 | `npc.attack` | Nearest person attacks you | 4843 |
| Npcs | Nearest person | 4 | `npc.handsup` | Nearest person puts their hands up | 4843 |
| Npcs | Nearest person | 5 | `npc.kill` | Kill the nearest person | 4843 |
| Npcs | Nearest person | 6 | `npc.launch` | Launch the nearest person | 4843 |
| World | Map | 1 | `world.revealfog` | Reveal the whole map (no fog) | 4844 |
| World | Map | 2 | `world.fowid` | Unregistered; skipped by `Ordered()` | 4844 |
| World | Map | 3 | `world.revealmap` | Reveal the whole map (press twice) | 4844 |
| World | Open access (Open All Interiors) | 1 | `world.openplaces` | Unlock all story places (733) | 4845 |
| World | Open access (Open All Interiors) | 2 | `world.opendoors` | Unlock doors as you walk up | 4845 |
| World | Water | 1 | `world.seastate` | Sea state | 4846 |
| World | Water | 2 | `world.sealevel` | Sea level (m, 0 normal) | 4846 |
| World | Water | 3 | `world.applysealevel` | Apply sea level | 4846 |
| World | Physics | 1 | `world.explosiontype` | Explosion type | 4847 |
| World | Physics | 2 | `world.explosion` | Explosion ahead | 4847 |
| World | Physics | 3 | `world.orbital` | Orbital strike ahead | 4847 |
| World | Physics | 4 | `world.gravity` | Gravity level | 4847 |
| World | Physics | 5 | `world.pause` | Pause game (freeze the world) | 4847 |
| World | Scenery | 1 | `world.lod` | Draw distance (detail scale) | 4848 |
| World | Scenery | 2 | `world.holdlod` | Apply draw distance | 4848 |
| World | Scenery | 3 | `world.freezeworld` | Freeze the world around you | 4848 |
| Misc | HUD | 1 | `misc.hidehud` | Hide HUD | 4849 |
| Misc | Presets (Palmline) | 1 | `preset.drive` | Drive preset | 4850 |
| Misc | Presets (Palmline) | 2 | `preset.chaos` | Chaos preset | 4850 |
| Misc | Presets (Palmline) | 3 | `preset.calm` | Calm (turn those off) | 4850 |
| Mission | Mission | 1 | `misc.skipstage` | Skip mission stage | 4851 |
| Mission | Mission | 2 | `misc.restartstage` | Restart mission stage | 4851 |
| Mission | Mission | 3 | `misc.restartmission` | Restart mission | 4851 |
| Mission | Mission | 4 | `misc.quitmission` | Quit mission | 4851 |
| Mission | Mission | 5 | `misc.forcefail` | Force mission fail (wasted) | 4851 |
| Mission | Cutscenes | 1 | `skip.cutscene` | Skip cutscene | 4852 |
| Mission | Cutscenes | 2 | `skip.auto` | Auto-skip cutscenes | 4852 |
| Mission | Cutscenes | 3 | `skip.opening` | Fast-forward opening scenes | 4852 |
| Mission | Go to a mission start (VISE) | 1 | `mission.start` | Mission | 4853 |
| Mission | Go to a mission start (VISE) | 2 | `mission.gostart` | Go to mission start | 4853 |
| Mission | Relationship and criminal profile | 1 | `rel.value` | Relationship (0–100) | 4854 |
| Mission | Relationship and criminal profile | 2 | `rel.set` | Set relationship | 4854 |
| Mission | Relationship and criminal profile | 3 | `rel.lock` | Lock relationship | 4854 |
| Mission | Relationship and criminal profile | 4 | `rel.show` | Show relationship | 4854 |
| Mission | Relationship and criminal profile | 5 | `crim.who` | Criminal profile of | 4854 |
| Mission | Relationship and criminal profile | 6 | `crim.profile` | Criminal profile | 4854 |
| Mission | Relationship and criminal profile | 7 | `crim.apply` | Apply criminal profile | 4854 |
| Mission | Relationship and criminal profile | 8 | `crim.read` | Read criminal profile from the game (registered as Misc; this Mission placement is skipped) | 4854 |
| Mission | Relationship and criminal profile | 9 | `crim.score` | Criminal score (-100 to 10) | 4855 |
| Mission | Relationship and criminal profile | 10 | `crim.lock` | Lock criminal profile | 4855 |
| Mission | Relationship and criminal profile | 11 | `crim.show` | Show criminal profiles | 4855 |
| Mission | Jason and Lucia | 1 | `player.storytake` | Take control of the second character (Jason / Lucia) | 4856 |
| Mission | Jason and Lucia | 2 | `player.storyswitch` | Switch to the other story character (Jason / Lucia) | 4856 |
| Mission | Jason and Lucia | 3 | `player.bringsecond` | Bring the second character here | 4856 |
| Mission | Jason and Lucia | 4 | `player.stoptasks` | Stop current action (can crash in scripted scenes) | 4856 |
| Mission | Jason and Lucia | 5 | `teleport.tosecond` | Teleport to second character | 4856 |
| Mission | Jason and Lucia | 6 | `veh.jasonpersonal` | Replace Jason's personal vehicle | 4856 |
| Mission | Jason and Lucia | 7 | `misc.character` | Log current character | 4856 |
| Mission | Spawn story characters | 1 | `spawn.other` | Spawn the other character here (a look-alike) | 4857 |
| Mission | Spawn story characters | 2 | `spawn.character` | Story character | 4857 |
| Mission | Spawn story characters | 3 | `spawn.charspawn` | Spawn that story character here | 4857 |
| Mission | Spawn story characters | 4 | `spawn.charlist` | Log which story characters are available | 4857 |
| Mission | Spawn story characters | 5 | `spawn.charinfo` | Log the spawned character | 4857 |
| Mission | Spawn story characters | 6 | `spawn.charbring` | Bring the spawned character here | 4858 |
| Mission | Spawn story characters | 7 | `spawn.chardespawn` | Despawn the spawned character | 4858 |
| Weather | Weather | 1 | `weather.every` | Weather | 4859 |
| Weather | Weather | 2 | `weather.type` | Weather | 4859 |
| Weather | Weather | 3 | `weather.random` | Random weather | 4859 |
| Weather | Weather | 4 | `weather.clear` | Clear weather override | 4859 |
| Weather | Weather | 5 | `weather.hold` | Hold selected weather | 4859 |
| Weather | Weather | 6 | `weather.keep` | Keep this weather | 4859 |
| Weather | Weather | 7 | `weather.normal` | Back to normal weather | 4860 |
| Weather | Rain, snow and storms | 1 | `weather.rain` | Rain level | 4861 |
| Weather | Rain, snow and storms | 2 | `weather.rainfx` | Rain | 4861 |
| Weather | Rain, snow and storms | 3 | `weather.snow` | Snow | 4861 |
| Weather | Rain, snow and storms | 4 | `weather.lightning` | Lightning strike | 4861 |
| Weather | Wind | 1 | `weather.wind` | Wind speed | 4862 |
| Weather | Wind | 2 | `weather.winddir` | Wind direction | 4862 |
| Weather | Wind | 3 | `weather.windlevel` | Wind | 4862 |
| Misc | First person | 1 | `player.firstperson` | First person view | 4863 |
| Misc | First person | 2 | `player.firstpersonveh` | First person in vehicles too | 4863 |
| Misc | First person | 3 | `misc.firstperson` | First-person view | 4863 |
| Misc | First person | 4 | `misc.fpfov` | First-person FOV | 4863 |
| Misc | First person | 5 | `misc.fpheight` | First-person eye height | 4863 |
| Misc | Visuals (ESP, radar, info) | 1 | `vis.peds` | ESP people | 4864 |
| Misc | Visuals (ESP, radar, info) | 2 | `vis.vehicles` | ESP vehicles | 4864 |
| Misc | Visuals (ESP, radar, info) | 3 | `vis.health` | ESP health bars | 4864 |
| Misc | Visuals (ESP, radar, info) | 4 | `vis.tracers` | ESP tracers | 4864 |
| Misc | Visuals (ESP, radar, info) | 5 | `vis.arrows` | Off-screen hostile arrows | 4864 |
| Misc | Visuals (ESP, radar, info) | 6 | `vis.distance` | ESP/radar range | 4864 |
| Misc | Visuals (ESP, radar, info) | 7 | `vis.radar` | Mini radar | 4865 |
| Misc | Visuals (ESP, radar, info) | 8 | `vis.info` | Position/heading/speed/FPS panel | 4865 |
| Misc | Visuals (ESP, radar, info) | 9 | `vis.fps` | FPS counter | 4865 |
| Misc | Screen and sound | 1 | `misc.camshake` | Camera shake | 4866 |
| Misc | Screen and sound | 2 | `misc.stopshake` | Stop camera shake | 4866 |
| Misc | Screen and sound | 3 | `misc.clearfx` | Clear screen effects | 4866 |
| Misc | Screen and sound | 4 | `misc.tcstrength` | Colour-filter strength | 4866 |
| Misc | Screen and sound | 5 | `misc.radionext` | Next radio station | 4866 |
| Misc | Logging | 1 | `misc.logpos` | Log position | 4867 |
| Misc | Logging | 2 | `misc.logmodel` | Log player/vehicle model | 4867 |
| Misc | Logging | 3 | `misc.logcash` | Log cash (player and nearest ped) | 4867 |
| Misc | Logging | 4 | `misc.character` | Log current character | 4867 |
| Misc | Logging | 5 | `misc.probe` | Read-only player probe | 4867 |
| Misc | Logging | 6 | `misc.counts` | Log entity counts | 4867 |
| Weather | Sky | 1 | `weather.skycolour` | Sky colour | 4868 |
| Vehicle | Police and service version | 1 | `veh.policever` | Police / service version | 4869 |
| Vehicle | Police and service version | 2 | `veh.policespawn` | Spawn it | 4869 |
| Vehicle | Factory versions | 1 | `veh.nextpreset` | Next factory version | 4870 |
| Appearance | Clothes in place | 1 | `player.undressplace` | Undress where you stand | 4871 |
| Appearance | Clothes in place | 2 | `player.stayundressed` | Stay undressed | 4871 |
| Appearance | Clothes in place | 3 | `player.clothesback` | Put clothes back | 4871 |
| Animations | Animations | 1 | `anim.target` | Play on | 4872 |
| Animations | Animations | 2 | `anim.method` | Method | 4872 |
| Animations | Animations | 3 | `anim.enter` | Play the intro (sit down, light up...) | 4872 |
| Animations | Animations | 4 | `anim.stop` | Stop animation | 4872 |
| Animations | Animations | 5 | `anim.replay` | Replay the last animation | 4872 |
| Animations | Animations | 6 | `anim.random` | Random animation | 4872 |
| Animations | Animations | 7 | `anim.list` | Animations | 4873 |
| Teleport | Undo | 1 | `tp.undo` | Undo last teleport | 4874 |
| Spawn | Spawn people | 1 | `spawn.pedcopy` | Spawn ped: same model as nearest | 4875 |
| Spawn | Spawn people | 2 | `spawn.ped` | Spawn person: saved look (Player > Appearance) | 4875 |
| Spawn | Spawn people | 3 | `spawn.clone` | Spawn ped: same model as player | 4875 |
| Spawn | Spawn people | 4 | `spawn.other` | Spawn the other character here (a look-alike) | 4875 |

**Coverage/status:** 506 placements in 92 groups; 497 distinct IDs. Duplicate occurrences retained. A full registration scan found **485 literal feature IDs** and 43 IDs expanded from five bounded/helper constructors, for **528 registered feature IDs** total. Of the section IDs, 458 literal IDs and 37 helper-generated IDs (four animal actions, two outfit-cycle actions, 27 body morphs, and four max-part actions) are correctly placed in their post-move categories. `crim.read` is a literal registration in `Misc`, but its `kSections` row is under `Mission`; that row is skipped and the feature is appended under `Misc > More`. `world.fowid` has no registration and is skipped. Therefore 495 registered features are correctly section-placed, 33 are appended under `More`, and one section ID is stale.

## Table B — registered features appended under `More`

Appendix order is the `features_` registration order after accounting for all 490 feature-factory call sites in `trainer.hpp`, the five bounded/helper-generated ID sources, and `ApplyMoves()`. All IDs below are in a post-move category with no matching `kSections` placement, so `Ordered()` appends them under `More`. Hidden rows still participate in this source order but are filtered out by `BuildMenu()`.

| Post-move category | More ordinal in category | Feature ID | Display label | Registration line |
|---|---:|---|---|---:|
| Tuning | 1 | `veh.vmpreset` | Paint colour | 8812 |
| Tuning | 2 | `veh.vmlive` | Live paint | 8820 |
| Tuning | 3 | `veh.vmr1` | Primary red | 8824 |
| Tuning | 4 | `veh.vmg1` | Primary green | 8824 |
| Tuning | 5 | `veh.vmb1` | Primary blue | 8824 |
| Tuning | 6 | `veh.vmr2` | Secondary red | 8824 |
| Tuning | 7 | `veh.vmg2` | Secondary green | 8824 |
| Tuning | 8 | `veh.vmb2` | Secondary blue | 8824 |
| Tuning | 9 | `veh.vmapply` | Apply paint | 8828 |
| Tuning | 10 | `veh.vmsame` | Secondary same as primary | 8829 |
| Tuning | 11 | `veh.vmrestore` | Restore original paint | 8836 |
| Tuning | 12 | `veh.vmcatalog` | Paint catalog | 8849 |
| Tuning | 13 | `veh.vmnitrous` | Nitrous (fit / take off) | 8855 |
| Tuning | 14 | `veh.vmnitrostate` | Nitrous now | 8869 |
| Tuning | 15 | `veh.vmunlimited` | Unlimited nitrous | 8871 |
| Tuning | 16 | `veh.vmrefill` | Refill nitrous | 8873 |
| Misc | 1 | `crim.read` | Read criminal profile from the game | 8051 |
| Appearance | 1 | `player.become` | Become the nearest person | 10163 |
| Appearance | 2 | `player.becomeback` | Go back to my character | 10205 |
| Time | 1 | `time.dayspeed` | Day cycle speed | 10573 |
| Vehicle | 1 | `veh.invisible` | Invisible vehicle | 10665 |
| Vehicle | 2 | `veh.warpnearest` | Enter nearest vehicle | 10672 |
| Vehicle | 3 | `veh.own` | Mark as owned, not stolen | 10735 |
| Time | 2 | `time.hour` | Hour | 11006 |
| Time | 3 | `time.minute` | Minute | 11008 |
| Time | 4 | `time.plus1` | Forward one hour | 11010 |
| Time | 5 | `time.minus1` | Back one hour | 11011 |
| Time | 6 | `time.preset` | Preset | 11014 |
| Time | 7 | `time.pause` | Freeze clock | 11019 |
| Time | 8 | `time.scale` | Game speed | 11023 |
| Time | 9 | `time.holdscale` | Hold game speed | 11027 |
| Time | 10 | `time.bullettime` | Bullet time while aiming | 11033 |
| Time | 11 | `time.sync` | Follow system clock | 11041 |

Inventory reconciliation: **485 literal IDs** (458 correctly placed + 27 literal `More` rows) plus **43 helper-expanded IDs** (37 correctly placed + 6 RGB `More` rows) = **528 registered IDs**. Every feature is either in a matching-category `kSections` group or in Table B. The sole stale section reference is `world.fowid`. The earlier direct-call extraction missed 39 labels/rows; source tracing accounts for them as 37 helper-generated placements, the direct `weather.skycolour` registration (line 3670), and that stale ID.

| Nonstandard section entry | Source behavior |
|---|---|
| `crim.read` | Registered as `Misc`, but listed in the `Mission` section. `Ordered(Mission)` skips it because its final category is `Misc`; `Ordered(Misc)` appends it under `More`. |
| `world.fowid` | Appears in `kSections`, but no feature is registered. `Find` returns null and `Ordered()` skips it. |

Dynamic/runtime catalog rows are intentionally not enumerated as static registrations. The feature labels, dynamic additions, and final availability must be checked against the game/build state for live-visible confirmation.

## Resume point

Current evidence proves the 92-group / 506-placement parse, preserves duplicates, and reconciles all 528 registered feature IDs against matching-category `kSections` placements and the 33-row `More` appendix after `ApplyMoves()`. It also records the skipped `crim.read` Mission placement and stale `world.fowid` entry. Final visible order remains conditional on availability, hidden/EXP flags, story/runtime state and settings; dynamic catalog rows and live behavior still require runtime verification.
