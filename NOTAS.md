# Notas — Vidi Vice

## Feito
- Character Editor v1 (`core/src/character_editor.rs`) portado do Chiev VI / Modmee e integrado ao menu (`en`, `ru`, `tr`, `zh-CN`).
- Autodrive Agressivo & Fuga da Polícia (`core/src/car.rs`, ações `420..=423`): modos Solo (você dirige), Ghost driver (motorista invisível para atirar sozinho) e Partner (parceiro dirige); modos `To waypoint`, `Evade police` e `Wander`; estilos `Normal`, `Fast (skip lights)` e `Aggressive (cut traffic)`; velocidade `72`–`324 km/h` e anti-travamento (ré curta após 3 s parado).
- Mapeamento completo de lacunas vs. Chiev VI (`docs/CHIEV_VI_GAP_MAP.md`) e vs. Kerosene (`docs/KEROSENE_GAP_MAP.md`).
- Blueprint mestre de integração (`docs/INTEGRATION_BLUEPRINT.md`) cobrindo:
  - Arquitetura unificada por thread (Worker / Game / Script / Pose / Background Log).
  - Sistema de log em background (`bg_log.rs` com canal limitado não-bloqueante, rotação 2 MiB e redação de caminhos).
  - Teste de conflito estático + guarda em runtime (`conflict_guard.rs` com tabela de RVAs `1.0.2.1`, matriz de hotkeys por runner e quarentena de DLL estrangeira).
  - Protocolo de bug-check em 4 camadas (`cargo test`, harness offline, `selftest.run`, circuit breaker 3-em-30s).
  - Roadmap ordenado em 7 fases (Fases 0–6), incluindo fontes secundárias mapeadas (**Palmline** abas/favoritos/perfis/presets/FPS/PL, **WorldSmith upstream** flying car/teleport gun/train, **larp-trainer** fome/fadiga/clear police attention/saldo mínimo/stealth, **VISE** `pad_merge.hpp` e **ScriptHook VI** NativeDB).
- Guia fácil de instalação e remoção (`docs/INSTALL.md`) + scripts `tools/install.cmd` e `tools/uninstall.cmd` prontos para Vodka/Larp/custom.
- O guia e os READMEs registram o atalho correto: `F8` no teclado ou segurar `RB` + `D-pad esquerda` no controle (`core/src/padmenu.rs`). A primeira revisão confundiu o atalho de primeira pessoa (`D-pad baixo`) com o de abrir o menu; corrigido após revisão do código.

## Falta
- Teste ao vivo no jogo (build `1.0.2.1`) do Character Editor e do autopilot; testes Rust e cópia dos DLLs não validam execução visual.
- Confirmar instalador com pacote de release (DLL único) e com build local (DLL + core); os dois layouts passaram em pasta de teste, incluindo caminho com espaços e `!`.
- Implementação da **Fase 0** (`bg_log.rs`, `conflict_guard.rs`, `selftest.rs`) e fases seguintes (1–6).

## Decisões
- Fase 0 (log em background + conflict guard + selftest) vem antes de novos recursos do Kerosene para evitar conflitos de RVA/hotkey e travamentos em hooks.
- Nenhuma tabela estática de jogo será importada do Kerosene ou Chiev VI (Regra 2 do `AGENTS.md`).
