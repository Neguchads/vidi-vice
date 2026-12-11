# Handoff — Vidi Vice

## Current State

- **Branch:** `feat/character-editor-and-landing-page` (PR #1 merged; the install guide and hotkey fix are going in a new PR)
- **Implemented:** `core/src/character_editor.rs` (v1) integrated into `core/src/lib.rs` and `core/src/menu.rs` (`Character & body -> Character editor`, action IDs `300..=414`, sections `27..=36`), Aggressive Autodrive & Police Evasion in `core/src/car.rs` (`My vehicles`, action IDs `420..=423`: Solo / Ghost / Partner driver, `Evade police` / `To waypoint` / `Wander`, `Aggressive (cut traffic)` style, anti-stuck watchdog), 4-language translations (`en`, `ru`, `tr`, `zh-CN`), Neguchads landing page (`README.md`, `README.pt-BR.md`, 11 SVGs), and `NOTICE.md` (§7(b)).
- **Install & removal:** [docs/INSTALL.md](docs/INSTALL.md) plus `tools/install.cmd` and `tools/uninstall.cmd` (Vodka, Larp, Darner, VIctory or a folder given as argument).
- **Mapped & Blueprinted:**
  - [docs/CHIEV_VI_GAP_MAP.md](docs/CHIEV_VI_GAP_MAP.md)
  - [docs/KEROSENE_GAP_MAP.md](docs/KEROSENE_GAP_MAP.md)
  - [docs/INTEGRATION_BLUEPRINT.md](docs/INTEGRATION_BLUEPRINT.md) (unified modules, `bg_log.rs`, `conflict_guard.rs`, 4-layer bug-check protocol, Phases 0–6, plus Palmline, WorldSmith upstream, larp-trainer, VISE, and ScriptHook VI sources).

## Build `1.0.2.1` RVAs & Byte-Checks (`core/src/character_editor.rs`)

All native/engine calls verify prologue bytes via `site_ok()` before execution:

- `RVA_ENTITY_FROM_ID = 0x04D9_FA40`
- `RVA_SET_FLOAT_PARAM = 0x04F9_5310`
- `RVA_TYPE1 = 0x099A_9FE8`, `RVA_TYPE2 = 0x0A95_DF30`, `RVA_TYPE3 = 0x0ABC_3B18`
- `RVA_SKEL_UPDATE = 0x04DA_4DB0`
- `RVA_SKEL_POSE = 0x04DA_5740` (patched via `vmhook::patch_with`, `nops = 1`, cleanly restored in `shutdown()`)
- `RVA_BONE_ID_TO_IDX = 0x0007_46E0`

## What Is Verified vs. Pending

- **Verified locally:**
  - `cargo test --release --locked` (89 core passed, 2 ignored; 2 loader passed).
  - `cargo build --release --locked` (`worldsmith.dll` + `worldsmith_core.dll`).
  - SVG XML well-formedness (11 SVGs), local link integrity, and Rule 3 compliance.
  - Menu open control matches the code: `F8` on the keyboard, `D-pad down` on a controller (`core/src/hotkey.rs`, `PAD_FP = PAD_DPAD_DOWN`).
- **Pending (requires live game environment):**
  - Runtime injection and visual verification of Character Editor v1 on build `1.0.2.1`.

## Next Steps

1. Test `worldsmith.dll` + `worldsmith_core.dll` in-game on build `1.0.2.1` (see [docs/INSTALL.md](docs/INSTALL.md)).
2. Start **Phase 0** from [docs/INTEGRATION_BLUEPRINT.md](docs/INTEGRATION_BLUEPRINT.md): implement `bg_log.rs`, `conflict_guard.rs` (static tests + runtime foreign-DLL quarantine), fault circuit breaker, and `selftest.run`.
3. Proceed sequentially through Phases 1–6.
