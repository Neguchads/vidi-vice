# Easy Install & Uninstall Guide — Vidi Vice

Quick guide for installing, testing, and cleanly removing **Vidi Vice** on **Vodka**, **Larp**, **Darner**, and **VIctory** (Windows x64, build `1.0.2.1`).

---

## Build packages from external catalogues

Catalogue data are external inputs and are never committed. The packager derives the exact embedded file set from `core/src/props.rs` so compile-time includes and packaging stay aligned.

- `complete` (default) refuses to build if any of the 12 embedded catalogue files are missing, empty, unreadable, or not UTF-8.
- `installed-runtime` accepts the four catalogues present in the current Vodka installation (`vehicles.txt`, `vehicle-names.txt`, `ped-models.tsv`, `animations.tsv`) and fills absent optional compile-time slots with empty files. The output is explicitly **LOCAL ONLY** and incomplete. Its manifest records the source commit and whether the worktree contained uncommitted changes.

Validate without compiling:

```powershell
python tools/package.py --data '<Vodka data folder>' --profile installed-runtime --validate-only
```

Build a local test package (output defaults to ignored `target/packages`):

```powershell
python tools/package.py --data '<Vodka data folder>' --profile installed-runtime
```

A complete file set alone does not prove provenance or permission to redistribute its contents. Review and document the source and licence of every catalogue before preparing a public release.

---

## 1. Easy Install (2 Options)

### Option A — Automatic Script

From this source repository, run `tools\install.cmd`:
```powershell
tools\install.cmd "C:\Games\Vodka"
```

From the release ZIP, run `Install.cmd` in the extracted root:

```powershell
.\Install.cmd "C:\Games\Vodka"
```

Close the game and its launcher first. With no argument, the script lists detected Darner, Larp, and VIctory folders so you can choose one or paste the Vodka/custom launcher folder. The installer checks for the selected launcher and game process, preserves existing DLLs under `mods\_backup-vidi-vice-<timestamp>`, then verifies copied files by SHA-256. It does not delete settings or saves. `-WhatIf` previews the operation without writing files:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tools\install.ps1 "C:\Games\Vodka" -WhatIf
```

The release package contains one `worldsmith.dll` with the core embedded. A source build also produces `worldsmith_core.dll`; the installer copies it when present. Installing a one-DLL release backs up and removes an older external core so it cannot be mistaken for the current build.

### Option B — Manual Copy

1. Close the game and launcher.
2. Inside your launcher's `mods\` folder (`<launcher>\mods\`), place the release DLL or the source-build files:

Release layout:

```text
<launcher>\mods\
└── worldsmith.dll  (core embedded)
```

Source-build layout:

```text
<launcher>\mods\
├── worldsmith.dll
└── worldsmith\
    └── worldsmith_core.dll
```

3. Start the game normally.

> [!TIP]
> **Vodka & Larp Hotkey Tip:** If the launcher captures `F8`, open the menu with `RB + D-pad left`, then rebind **Open the menu** to `F4` and **Act on a prompt** to `F2` in **Menu -> Keys**. The choice is saved in `%LOCALAPPDATA%\worldsmith\settings.txt`.

---

## 2. Quick Live-Test Checklist

1. **Open the menu:** Press `F8`, or hold `RB` + press `D-pad left` on a controller.
2. **Character Editor:** Open **Character & body -> Character editor**:
   - Adjust `Body size` (`0.94`–`1.25`), `Overall body fat` / `Overall muscle`, any region under `Body: ...`, and `Face sculpt`.
   - Toggle `Compare: before / after` and save to `Save preset 1`.
3. **Aggressive Autodrive & Police Evasion:** Get into any car and open **Vehicles -> My vehicles**:
   - Set `Autopilot style` to `Aggressive (cut traffic)`.
   - Set `Autopilot driver` to `Solo (you drive)` or `Ghost driver (you shoot)` (lets you shoot from the passenger seat even when playing alone).
   - Set `Autopilot mode` to `To waypoint` (with a map waypoint) or `Evade police`, then toggle `Autopilot to waypoint` on/off.
4. **Logs & Diagnostics:** Check the mod data folder:
   - On **Vodka**, `WORLDSMITH_DATA_DIR = <vodka-folder>\data\worldsmith`, so logs live at `data\worldsmith\vidi-vice.log`, `data\worldsmith\vidi-vice-crash.log`, `data\worldsmith\worldsmith.log`.
   - On **Larp / Darner / VIctory**, the default is `%LOCALAPPDATA%\worldsmith` unless `WORLDSMITH_DATA_DIR` is set.
   - `vidi-vice.log` and `vidi-vice.prev.log`: asynchronous core log, rotated at 2 MiB.
   - `vidi-vice-crash.log` and `vidi-vice-crash.prev.log`: Rust panics caught by mod guards, worker, or keyboard hook.
   - `worldsmith.log`: loader startup/load errors.
   Native access violations and GPU device removal are not intercepted by the mod logger; check the host/runtime crash log too.

---

## 3. Easy Removal (2 Options)

### Option A — Automatic Script

From this source repository, run `tools\uninstall.cmd`:

```powershell
tools\uninstall.cmd "C:\Games\Vodka"
```

From the release ZIP, run `Uninstall.cmd` in the extracted root:

```powershell
.\Uninstall.cmd "C:\Games\Vodka"
```

### Option B — Manual 10-Second Removal

1. Close the game and launcher.
2. Delete from `<launcher>\mods\`:
   - `worldsmith.dll`
   - `worldsmith\` folder (`worldsmith_core.dll`)
3. *(Optional)* To also wipe saved settings, character presets, and logs, delete `%LOCALAPPDATA%\worldsmith\`.

---

## Guia Rápido (Português)

## Instalar
- **Automático:** feche o jogo e a launcher e rode `tools\install.cmd "C:\Pasta\Do\Vodka"` (ou dê dois cliques e escolha um launcher detectado ou cole a pasta do Vodka). DLLs existentes ficam preservadas em `mods\_backup-vidi-vice-<data>` e os hashes SHA-256 são conferidos.
- **Manual:** o release tem só `worldsmith.dll` (core embutido). Build do código-fonte também gera `worldsmith_core.dll` dentro de `mods\worldsmith\`.
- **Dica para Vodka/Larp:** se o launcher capturar `F8`, abra com `RB + D-pad esquerda` e mude **Open the menu** para `F4` e **Act on a prompt** para `F2` em **Menu -> Keys**.

## Remover (10 segundos)
- **Automático:** rode `tools\uninstall.cmd "C:\Pasta\Do\Vodka"` neste repositório, ou `Uninstall.cmd` na pasta do release.
- **Manual:** feche o jogo e apague `mods\worldsmith.dll` e a pasta `mods\worldsmith\`. (Opcional: apague `%LOCALAPPDATA%\worldsmith` ou `<vodka>\data\worldsmith` para limpar configurações, presets e log).
