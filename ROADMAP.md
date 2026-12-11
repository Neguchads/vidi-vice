# Roadmap — Vidi Vice

## Done

- **WorldSmith + Zyder Prone Edition baseline**: Native Rust 2024 loader (`worldsmith.dll`) and menu core (`worldsmith_core.dll`), prone & firing while prone, standalone VISE plugin (`prone-firing.asi`), DualSense & Larp pad support, 4-language menu (`en`, `ru`, `tr`, `zh-CN`).
- **Chiev VI Feature Gap Map (`docs/CHIEV_VI_GAP_MAP.md`)**: Full inventory comparing `Lechefdev/chiev-vi` and `Neguchads/vidi-vice`.
- **Character Editor (`core/src/character_editor.rs`)**:
  - 36 granular body sliders covering 55 named SixNG/Modmee MetaPed controls across 7 body regions.
  - 2 whole-body macro sliders (*Overall body fat*, *Overall muscle*).
  - Flicker-free 4-matrix body height scale (`0.942`–`1.25` adult floor).
  - 30-bone face sculpting via lock-free double-buffered `vmhook` skeleton pose detour.
  - Compare before/after toggle, bounded randomize, partial/full reset, 5 persistent preset slots (`character_editor.txt`).
  - Full menu integration and 4-language translations (`en.toml`, `ru.toml`, `tr.toml`, `zh-CN.toml`).
- **Neguchads Landing Page & Docs**: Custom SVG hero & light/dark feature cards (`docs/assets/readme/`), bilingual `README.md` + `README.pt-BR.md`, `NOTICE.md` section 7(b) updates, `HANDOFF.md`, `NOTAS.md`, `docs/DECISIONS.md`.

## In Progress

- **Live in-game QA on build `1.0.2.1`**: Verify MetaPed `SetFloatParam`, 4-matrix height scaling, and `S_SKEL_POSE` face sculpting hooks against the running game binary.

## Planned

- **Phase 2 (Appearance & Runtime Enumeration)**: Runtime-enumerated wardrobe & tattoo browser (no static game tables per Rule 2), stay-undressed toggle, clothes-fit garment bone offsets.
- **Phase 3 (Player, Police & Vehicles)**: Continuous move rate slider, emotes, ghost mode, six-star wanted level, vehicle stunts (`Hop`, `Dash`, `Big jump`, `Side jump`), `km/h` / `mph` speedometer toggle.
- **Phase 4 (World, NPCs & Localization)**: Named teleport presets, weather/rain/wind intensity, animation player, PT-BR / FR / ES / AR in-game menu translations.
