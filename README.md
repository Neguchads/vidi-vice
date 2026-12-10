# WorldSmith, public edition: prone and firing while prone (by Zyder)

This is a modified edition of WorldSmith that adds prone and firing while prone, for game build 1.0.2.1. It replaces an existing WorldSmith install and is not worldsmithh's current release.

## Also as a VISE plugin

The same prone and firing while prone is available as one small plugin for VISE, with no WorldSmith menu: `prone-firing.asi`, "Prone with Firing Enabled", version 0.1.0 (10 Dec 2026).

- Download `prone-firing-vise-0.1.0.zip` from the Releases page: <https://github.com/Zyder99/worldsmith-prone-firing/releases>
- Copy `prone-firing.asi` into the `plugins` folder that sits next to `vise_core.dll`.
- Press F3 to lie down, or hold Cross (A) and press L3. Firing while prone is on from the start.
- The key and the controller button are changed in `prone-firing.ini`, which appears in the `plugins` folder after the first run. `README.txt` in the zip has the list.
- Tested with game build 1.0.2.1 and VISE 0.3.2 only.
- Do not run the plugin and this WorldSmith edition together. Both change the same spots in the game; the second one to load leaves the game alone and says so in its log.

Its source is in the `vise-plugin` folder, with its own readme and build steps.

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
4. Press F3 to lie down, or press Cross (A) and L3 together. The Prone page can change the controller button, including to the DualSense Mute button or the PS button.

The Prone page also has three rows that are saved:

- "Prone: way down": Straight (the default) or Crouch first.
- "Prone: way up": As it is now (the default) or Move first, which presses the stick forward when you are still and then stands.
- "Hold fire while moving": on by default. While you are lying down or getting up, the game does not see aim or fire. They come back when the move has settled.

## What works and what does not

This is the second version of this edition (9 Dec 2026, late evening). The first one went down through a crouch.

From the owner's play on 9 Dec 2026 with a pistol, way down on Straight (the trainer's log, and for the second point what the owner reported):

- Lying down from standing, crawling, aiming, firing and reloading while prone, and standing up again all happened.
- Pressing fire over and over while going down did not stand the player up into a crouch.
- With no shot fired, or about 22 seconds or more after the last shot, the game played its lie-down (0.6 to 1.4 seconds).

Known fault: for about 20 seconds after a shot the game does not play the lie-down from standing. This version then switches the player to prone at once, about 0.1 seconds after the press, and aim and fire come back about half a second after the press. The lie-down is not shown in that case. The cause in the game has not been found. Once, 114 seconds after the last shot, the game did not play it either; the switch then came 1.6 seconds after the press. Going down from a crouch plays normally (Crouch first uses that).

Not tried in this version: a rifle or any other long gun.

Movement while aiming does not work. "Weapons while prone" is labelled experimental in the menu. The other kept switches (noclip, free camera, enemy blips, infinite ammo, focus, and so on) were not separately confirmed in this edition.

While prone is used, `worldsmith.log` receives lines that begin `prone:` and `prone-lab:`. They record timings and what the game reported, and nothing about the computer or the person playing.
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

The ready-made DLLs are on the Releases page of this repository: <https://github.com/Zyder99/worldsmith-prone-firing/releases>

## Licence

GPL-3.0-or-later. See `LICENSE`. `NOTICE.md` is part of the work and must stay with it. Credit **worldsmith by worldsmithh**, and **Cavs** where the banner and menu art are used.
