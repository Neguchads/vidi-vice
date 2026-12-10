# WorldSmith, public edition (prone by Zyder)

This is a modified edition of WorldSmith that adds prone and firing while prone, for game build 1.0.2.1. It replaces an existing WorldSmith install and is not worldsmithh's current release.

## Whose work this is

WorldSmith is by worldsmithh (<https://github.com/worldsmithh/WorldSmithTrainerVI>). This edition is forked from that tree at commit `ef4f3ca` (7 Dec 2026), five commits after release `v2026.12.06`. Banner, logo and menu art are by Cavs. The prone work, and the other additions in this edition, are by Zyder.

The credit this edition has to show is **worldsmith by worldsmithh**. See `NOTICE.md`. `UPSTREAM-README.md` is upstream's readme, unchanged.

## Install

1. Close the game.
2. Open the zip you downloaded.
3. Drag `worldsmith.dll` and the `worldsmith` folder into the folder that already holds `worldsmith.dll` (on Larp, `mods` beside the launcher), and choose Replace.
4. Start the game.

## Turn it on

1. Press F8 (on a controller, hold RB and press D-pad left).
2. Open Player, then Prone.
3. Switch "Weapons while prone (experimental)" to on; it starts off.
4. Press F3 to lie down, or press Cross (A) and L3 together.

## What works and what does not

On 9 Dec 2026 the owner installed this edition's two DLLs in a test copy of their game setup and played.

The menu showed none of the switched-off rows: no dive test, no scene test rows, and no Skills & gym page. The owner said so.

From the trainer's log: prone was taken three times from the controller with a pistol in hand, going down via a crouch first. The player crawled. "Weapons while prone" was on and both of its code changes applied each time. Standing up again worked.

The recorder files were not written during the session, and the log has no "prone: probe:" lines.

Not done in this edition: no shot was fired while prone (the log counts zero shots), and a rifle was not tried.

Earlier, on 8 Dec 2026, firing while prone was confirmed in play with a pistol and a rifle, but that was in the owner's full fork, not this edition. The firing code is the same in both.

Movement while aiming does not work. "Weapons while prone" is labelled experimental in the menu. The other kept switches (noclip, free camera, enemy blips, infinite ammo, focus, and so on) were not separately confirmed in this edition.

## How to build

From this folder. The source is Rust on Windows x64 and needs Rust stable, as `UPSTREAM-README.md` says. The crates use edition 2024. `.cargo/config.toml` passes `+crt-static` for the Windows MSVC target.

Public build, the one in the download:

```
cargo build --release --locked
```

That produces `target\release\worldsmith.dll` (the loader) and `target\release\worldsmith_core.dll` (the menu). The loader looks for `worldsmith\worldsmith_core.dll` beside itself.

`skills` is the one-line decision for Skills & gym. `experiments` is the recorders and the unfinished tests. Either can be built without the other. They are not compiled into the public DLLs. No key or controller chord reaches them in that build, because the code is absent.

The full configuration from this same tree:

```
cargo build --release --locked --workspace --features experiments,skills
```

Skills & gym alone, with the recorders still compiled out:

```
cargo build --release --locked --workspace --features skills
```

Do not use the upstream `Install.cmd` or `tools\package.py` release path for this edition. The installer copies only the loader and would leave the core behind. This edition is the two DLLs, not one embedded DLL.

## Ready-made DLLs

The ready-made DLLs are on the Releases page of this repository: <https://github.com/Zyder99/worldsmith-prone>

## Licence

GPL-3.0-or-later. See `LICENSE`. `NOTICE.md` is part of the work and must stay with it. Credit **worldsmith by worldsmithh**, and **Cavs** where the banner and menu art are used.
