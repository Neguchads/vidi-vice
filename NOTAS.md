# Notas — Vidi Vice

## Feito
- Mapeamento completo de paridade entre `Lechefdev/chiev-vi` e `Neguchads/vidi-vice` em `docs/CHIEV_VI_GAP_MAP.md`.
- Módulo `core/src/character_editor.rs` portado do Chiev VI / Modmee:
  - 36 sliders corporais (55 controles nomeados SixNG em 7 regiões), 2 sliders gerais (gordura e músculo), escala de altura em 4 matrizes (piso adulto `0.942`–`1.25`), escultura facial em 30 ossos via detour `vmhook`, comparação antes/depois, randomização segura, resets e 5 slots em `character_editor.txt`.
- Integração no menu (`core/src/menu.rs`) e tradução completa em `en.toml`, `ru.toml`, `tr.toml` e `zh-CN.toml`.
- Redesign da página inicial (`README.md`, `README.pt-BR.md` e 11 SVGs em `docs/assets/readme/`) no padrão visual Neguchads.
- Atualização de `NOTICE.md`, `ROADMAP.md`, `HANDOFF.md` e `docs/DECISIONS.md`.

## Falta
- Teste ao vivo dentro do jogo (build `1.0.2.1`) para confirmar visualmente sliders corporais, altura e escultura facial.
- Próximas fases do `ROADMAP.md` (wardrobe em runtime, emotes, stunts de veículo, tradução PT-BR no menu).

## Decisões
- Integração direta no menu GDI nativo do WorldSmith (sem janela Win32 separada), mantendo suporte total a teclado e controle.
- Nenhuma tabela estática do jogo portada (regra 2 do `AGENTS.md`).
- Limites adultos fixos em código (`0.942` altura mínima, `0.10` cabeça, `0.12` olhos, sem `gcheadscale`).
