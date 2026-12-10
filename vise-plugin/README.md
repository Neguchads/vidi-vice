# Prone with Firing Enabled

A VISE plugin for game build 1.0.2.1. It lies down on a key, and aims and fires while lying down. It was tested with VISE 0.3.2 only.

The lie-down, the two checks, and the crouch hold are the lab 10 code from the prone edition of worldsmith by worldsmithh. The prone work is by Zyder. See `NOTICE.md`. Licence: GPL-3.0-or-later (`LICENSE`).

## Build

From this folder, on Windows x64, Rust stable. One release build at a time, with two jobs:

```
cargo test --release -j 2 -- --test-threads=1
cargo build --release -j 2
```

`.cargo/config.toml` passes `+crt-static`. The release command also sets `RUSTFLAGS`, which replaces those config flags, so the static CRT is repeated there. Remap every real folder to a neutral name. This compiler takes `--remap-path-prefix` (not `-C remap-path-prefix`).

PowerShell, with your own folders filled in:

```
$source = '<path-to-this-folder>'
$targetDir = '<path-for-build-output>'
$cargoHome = '<cargo-home>'
$rustupHome = '<rustup-home>'
$profile = '<home-folder>'
$env:CARGO_TARGET_DIR = $targetDir
$env:RUSTFLAGS = @(
  '-C target-feature=+crt-static',
  '-C debuginfo=0',
  '--remap-path-scope=all',
  "--remap-path-prefix=$source=source",
  "--remap-path-prefix=$($source.Replace('\','/'))=source",
  "--remap-path-prefix=$targetDir=target",
  "--remap-path-prefix=$($targetDir.Replace('\','/'))=target",
  "--remap-path-prefix=$cargoHome=cargo",
  "--remap-path-prefix=$($cargoHome.Replace('\','/'))=cargo",
  "--remap-path-prefix=$rustupHome=rustup",
  "--remap-path-prefix=$($rustupHome.Replace('\','/'))=rustup",
  "--remap-path-prefix=$profile=home",
  "--remap-path-prefix=$($profile.Replace('\','/'))=home",
  '-C link-arg=/PDBALTPATH:prone-firing.pdb',
  '-C link-arg=/DEF:exports.def'
) -join ' '
cargo build --release -j 2
```

The DLL is `<path-for-build-output>\release\prone_firing.dll`. Rename it to `prone-firing.asi`. Do not ship the `.pdb`.

## Patches (build 1.0.2.1)

Each write is one aligned 8-byte store. If the bytes are not the original ones, that spot is left alone.

| Spot | RVA | Original | Written |
| --- | --- | --- | --- |
| Item check | `0x0077D0E0` | `BA 26 00 00 00 45 31 C0` then `E9 B3 FB FF FF` | `B0 01 C3 90 90 45 31 C0` |
| Use check | store at `0x00C7B0E8` (jump byte at `0x00C7B0EC`) | `59 FF 84 C0 75 40 4C 89` | `59 FF 84 C0 EB 40 4C 89` |
| Set stance | `0x00A00F00` | `56 57 55 53 48 83 EC 28` | `E9` + relative offset + three `90` bytes; the original eight run from the trampoline unless the crouch is held back |
| Frame hook | `PLAYER_PED_ID` handler, published `0x04504480` | `56 57 53 48 83 EC 30 83` | `E9` + relative offset + two `90` bytes; the last byte stays `83` |

VISE 0.3.2 already hooks RVA `0x03DE2550` (19 bytes). Those four writes do not cover it.

## Tested

Game build 1.0.2.1, VISE 0.3.2. Lying down, firing, and aiming while down were confirmed in that session. This tree's fresh settings file starts with firing on (`weapons=1`).

## Credits

Based on worldsmith by worldsmithh. Prone work by Zyder. GPL v3.

Source: https://github.com/Zyder99/worldsmith-prone-firing
