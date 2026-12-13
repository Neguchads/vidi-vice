# Notas — Vidi Vice

## Estado real

- **Spawn de peds/guarda-costas corrigido no código, ainda não instalado (2026-12-13):** o log provou que `has_ped_task()` consultava estado local da thread errada e concluía que não havia programa aberto. A checagem e o diagnóstico agora rodam numa thread do jogo; o seletor `Person` existente define o modelo para `Spawn person` e `Spawn bodyguards`. Testes e build passaram; falta instalar e confirmar no jogo.
- **Em andamento (rows 271-285):** lançar para cima, opacidade, drunk, suor, secar água, sem colisão, shockwave, minuto e relógio do PC, relâmpago, brilho dos faróis, gravidade do veículo, recarregar/esvaziar munição e ordens de guarda-costas; ações em pessoa próxima incluem mãos para cima, atacar, algemar/soltar, se render, lançar e excluir. Strings adicionadas nos cinco idiomas. Core instalado nos dois data dirs; SHA256 `ADFC39A29326F0F7752EC41B1216C0697267392E44552148D044DA9DD7C0CC55`. Teste ao vivo pendente. Faltam snow, siren, dash/side jump e outras lacunas das próximas fatias.
- **Implementado e compilado (PR #5, branch `fix/bodyguard-ped-spawn`, ainda não mergeado):** diagnóstico de spawn com motivo (`create_detailed`), dump de tipos de tarefa via `warn!`, pool de peds correto em `peds_near`, row 8 = `Go to last saved position`, `vehicle-names.txt` (340 nomes) nos dois data dirs, seletor de entrada do menu (`core/src/input.rs`, row 240) e gaps portados em `core/src/gaps.rs` (rows 241-270, `SECTIONS` com 40 entradas, submenus `Player status` e `Coordinates`). Testes: base 116+2, skills 118+2, experiments 140+2; build release OK; DLL instalada SHA256 `93D06FFC195C22127D50881476B90D34886C1CD088504122FC8F5DAFEEA8D8A6`; 5 traduções copiadas para os dois data dirs.
- **Portado do Kerosene/chiev-vi:** emotes (mãos para cima, encolher, queda livre, parar), suicídio com dupla pressão, ghost, sem gravidade, limpar sangue, apagar fogo, status do player (vida, armadura, move rate, precisão), 6 estrelas travadas, desativar procurado, hop e pulo grande, sem chave (trava + bits do imobilizador, re-check), desfazer teleporte, coordenadas X/Y/Z + ir, revelar mapa (grid FOW incremental de 420.009 pontos), velocidade do jogo, chuva, vento (força e direção). O que o jogo reseta por frame é reaplicado em `gaps::tick`; todo teleporte chama `gaps::remember`.
- **Implementado e compilado:** ações assíncronas, reset de emergência teclado/controle, 340 veículos, 863 peds, 1.424 animações por cenário, 4 idiomas (+ pt-BR no PR #4), logger/crash log e autopilot com anti-stuck.
- **Testado localmente:**
  - Base: 116 testes core + 2 loader.
  - Skills: 118 testes core + 2 loader.
  - Experiments: 140 testes core + 2 loader.
  - `cargo build --release --locked` passou após as mudanças atuais.
  - 340 veículos, 863 peds, 1.424 animações e 340 nomes de veículo (`vehicle-names.txt`) gerados e instalados nos dois data dirs.
  - Core final SHA256 `93D06FFC195C22127D50881476B90D34886C1CD088504122FC8F5DAFEEA8D8A6`.
- **Testado ao vivo pelo usuário:** o menu e os recursos foram confirmados como instalados, mas a conversa não registra logs ou um checklist final verificável por cada bug. Portanto, não declarar que spawn, Give weapons, tunagem, animações e autopilot passaram em runtime sem evidência.

## Falta

- Teste ao vivo no Series S, FG off, uma ação por vez: rows 271-285 e ações em pessoas próximas; conferir `vidi-vice.log`.
- Instalar esta correção e testar seleção em `Person`, `Spawn person`, `Spawn bodyguards` e `Spawn enemies`; confirmar no jogo o modelo e consultar as novas linhas `scriptspawn:` / `people:` no log.
- Teste ao vivo de pessoa próxima (`Spawn a copy of the nearest person`, `Play as nearest person`): `peds_near` agora acha o pool certo pelo ped do jogador; se continuar "nobody within 10 m" perto de gente, o log mostra `people: no entity pool holds the player ped`.
- Teste ao vivo de `Go to last saved position` (Teleport) e de `Make this vehicle mine` num carro da lista (agora com `vehicle-names.txt` instalado; "unknown model" só para carro fora da lista).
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

- "Auto input switch" = seletor dentro do menu do mod (Auto / teclado-mouse / controle) para navegar o próprio menu; a tecla de abrir/fechar continua funcionando nos dois dispositivos em todos os modos, então o menu nunca prende o jogador.
- Gaps portados usam os hashes confirmados no nativedb do chiev (build 1794606036 = 1.0.2.1) e os mecanismos do Kerosene (no-key com re-check, reveal map em grid FOW incremental, force no centro de massa para hop/pulo).
- Ações do menu rodam em thread própria; reset é cooperativo por epoch, prazo curto e liberação do gate.
- Listas de catálogo ficam fora do repositório por Rule 2 e só entram se a chave pública confirma o modelo.
- Logger usa fila limitada `try_send`; não há handler global de exceções do Windows.
- Frame Generation permanece desligado nos testes de estabilidade.

