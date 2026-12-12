# Notas — Vidi Vice

## Estado real

- **Implementado e compilado:** ações assíncronas, reset de emergência teclado/controle, 340 veículos, 863 peds, 1.424 animações por cenário, 4 idiomas, logger/crash log e autopilot com anti-stuck.
- **Testado localmente:**
  - Base: 108 testes core + 2 loader.
  - Skills: 110 testes core + 2 loader.
  - Experiments: 132 testes core + 2 loader.
  - Build release passou.
  - 340 veículos, 863 peds e 1.424 animações gerados e instalados nos dois data dirs.
  - Core final SHA256 `3C68D6C9917355999AADB68856EFA52FB0ACCA2877B521494B4C13B7C63DB5F6`.
- **Testado ao vivo pelo usuário:** o menu e os recursos foram confirmados como instalados, mas a conversa não registra logs ou um checklist final verificável por cada bug. Portanto, não declarar que spawn, Give weapons, tunagem, animações e autopilot passaram em runtime sem evidência.

## Falta

- Evidência pós-instalação: arquivos de log novos, resultado de spawn/arma/tuning e mensagem final de cada ação.
- Evidência da tecla de emergência: Ctrl+Shift+F8 e segurar B com movimento recuperado.
- Evidência das animações: escolher Dance, começar cenário, Stop e Replay.
- Evidência do autopilot: chegada em 25 m, Evade police sem reemissão do alvo e anti-stuck só em Fast/Aggressive após 6 s.
- `names.txt`, `names2.txt`, `props.txt`, `liveries.tsv` e afins: props/prédios continuam dependendo de catálogo externo.

## Instalação no VODKA (feita)

- DLL final copiado para `B:\Jogos\GTA6 Vodka\mods\worldsmith\worldsmith_core.dll`.
- Catálogos instalados em `%LOCALAPPDATA%\worldsmith` e `B:\Jogos\GTA6 Vodka\data\worldsmith`.
- Backup anterior em `B:\Jogos\GTA6 Vodka\mods\_backup-vodka-20261211-192101\`.

## Decisões

- Ações do menu rodam em thread própria; reset é cooperativo por epoch, prazo curto e liberação do gate.
- Listas de catálogo ficam fora do repositório por Rule 2 e só entram se a chave pública confirma o modelo.
- Logger usa fila limitada `try_send`; não há handler global de exceções do Windows.
- Frame Generation permanece desligado nos testes de estabilidade.

