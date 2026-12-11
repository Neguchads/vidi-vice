# Handoff — Vidi Vice

## Current State

- **Branch:** `feat/character-editor-and-landing-page`
- **Core addition:** `core/src/character_editor.rs` integrated into `core/src/lib.rs` and `core/src/menu.rs` (`Character & body -> Character editor`, action IDs `300..=414`, sections `27..=36`).
- **Documentation & Visuals:** `docs/CHIEV_VI_GAP_MAP.md`, `docs/DECISIONS.md`, `ROADMAP.md`, `NOTAS.md`, `README.md`, `README.pt-BR.md`, `NOTICE.md`, and 11 SVG assets in `docs/assets/readme/`.

## Build `1.0.2.1` RVAs & Byte-Checks (`core/src/character_editor.rs`)

All native/engine calls in `character_editor.rs` verify prologue bytes via `site_ok()` before execution:

- `RVA_ENTITY_FROM_ID = 0x04D9_FA40`
- `RVA_SET_FLOAT_PARAM = 0x04F9_5310`
- `RVA_TYPE1 = 0x099A_9FE8`, `RVA_TYPE2 = 0x0A95_DF30`, `RVA_TYPE3 = 0x0ABC_3B18`
- `RVA_SKEL_UPDATE = 0x04DA_4DB0`
- `RVA_SKEL_POSE = 0x04DA_5740` (patched via `vmhook::patch_with`, `nops = 1`, cleanly restored in `shutdown()`)
- `RVA_BONE_ID_TO_IDX = 0x0007_46E0`

## What Is Verified vs. Pending

- **Verified locally:**
  - `cargo test --release --locked` (all unit tests including 8 `character_editor` tests and `every_language_has_every_string` across `en`, `ru`, `tr`, `zh-CN`).
  - `cargo test --release --locked --features skills`.
  - `cargo build --release --locked`.
  - XML well-formedness of all SVGs and local link integrity in `README.md` / `README.pt-BR.md`.
- **Pending (requires live game environment):**
  - Runtime injection and visual verification of body sliders, 4-matrix height scaling, and `S_SKEL_POSE` face sculpting on build `1.0.2.1`.

## Next Steps

1. Test `worldsmith.dll` + `worldsmith_core.dll` in-game on build `1.0.2.1` and confirm `worldsmith.log` shows `character-editor: face sculpt pose hook installed` without prologue mismatches.
2. Review and merge PR from `feat/character-editor-and-landing-page` into `main` once satisfied.
3. Proceed to Phase 2 in `ROADMAP.md` (runtime wardrobe enumeration).
