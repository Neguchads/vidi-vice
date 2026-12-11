# Easy Install & Uninstall Guide — Vidi Vice

Quick guide for installing, testing, and cleanly removing **Vidi Vice** on **Vodka**, **Larp**, **Darner**, and **VIctory** (Windows x64, build `1.0.2.1`).

---

## 1. Easy Install (2 Options)

### Option A — Automatic Script (`tools\install.cmd`)

Run from the repository or release folder:

```powershell
tools\install.cmd "C:\Games\Vodka"
```

*(If you double-click `tools\install.cmd` without arguments, it auto-detects Darner / VIctory / Larp and asks if you want to paste a custom Vodka folder.)*

### Option B — Manual Copy (2 Files)

1. Close the game and launcher.
2. Inside your launcher's `mods\` folder (`<launcher>\mods\`), place:

```text
<launcher>\mods\
├── worldsmith.dll
└── worldsmith\
    └── worldsmith_core.dll
```

3. Start the game normally.

> [!TIP]
> **Vodka & Larp Hotkey Tip:** Vodka uses `F5`-`F10` (`F8` cycles vehicle camera auto-center, `F6` toggles cursor lock), so `F8` may never reach the menu. Open it once with the controller (`D-pad down` by default, changeable in **Menu -> Keys**), then rebind **Open the menu** to `F4` and **Act on a prompt** to `F2`. The choice is saved in `%LOCALAPPDATA%\worldsmith\settings.txt`.

---

## 2. Quick Live-Test Checklist

1. **Open the menu:** Press `F8`, or on a controller the `D-pad down` (rebindable in **Menu -> Keys**).
2. **Character Editor:** Open **Character & body -> Character editor**:
   - Adjust `Body size` (`0.94`–`1.25`), `Overall body fat` / `Overall muscle`, any region under `Body: ...`, and `Face sculpt`.
   - Toggle `Compare: before / after` and save to `Save preset 1`.
3. **Aggressive Autodrive & Police Evasion:** Get into any car and open **Vehicles -> My vehicles**:
   - Set `Autopilot style` to `Aggressive (cut traffic)`.
   - Set `Autopilot driver` to `Solo (you drive)` or `Ghost driver (you shoot)` (lets you shoot from the passenger seat even when playing alone).
   - Set `Autopilot mode` to `To waypoint` (with a map waypoint) or `Evade police`, then toggle `Autopilot to waypoint` on/off.
4. **Logs & Diagnostics:** If anything fails or skips a hook, check `%LOCALAPPDATA%\worldsmith\worldsmith.log`.

---

## 3. Easy Removal (2 Options)

### Option A — Automatic Script (`tools\uninstall.cmd`)

```powershell
tools\uninstall.cmd "C:\Games\Vodka"
```

### Option B — Manual 10-Second Removal

1. Close the game and launcher.
2. Delete from `<launcher>\mods\`:
   - `worldsmith.dll`
   - `worldsmith\` folder (`worldsmith_core.dll`)
3. *(Optional)* To also wipe saved settings, character presets, and logs, delete `%LOCALAPPDATA%\worldsmith\`.

---

# Guia Rápido (Português)

## Instalar
- **Automático:** rode `tools\install.cmd "C:\Pasta\Do\Vodka"` (ou dê dois cliques e cole a pasta do Vodka).
- **Manual:** feche o jogo e copie `worldsmith.dll` para `<launcher>\mods\worldsmith.dll` e `worldsmith_core.dll` para `<launcher>\mods\worldsmith\worldsmith_core.dll`.
- **Dica para Vodka/Larp:** o `F8` do launcher (câmera) pode capturar a tecla antes do menu. Abra uma vez pelo controle (`D-pad baixo` por padrão, trocável em **Menu -> Keys**) e mude **Abrir o menu** para `F4` e **Agir no aviso** para `F2`.

## Remover (10 segundos)
- **Automático:** rode `tools\uninstall.cmd "C:\Pasta\Do\Vodka"`.
- **Manual:** feche o jogo e apague `mods\worldsmith.dll` e a pasta `mods\worldsmith\`. (Opcional: apague `%LOCALAPPDATA%\worldsmith` para limpar configurações, presets e log).
