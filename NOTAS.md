# Notas — Vidi Vice

## Estado real

- **Implementado e compilado:** ações assíncronas, reset de emergência teclado/controle, 340 veículos, 863 peds, 1.424 animações por cenário, 4 idiomas, logger/crash log e autopilot com anti-stuck.
- **Testado localmente:**
  - Base: 112 testes core + 2 loader.
  - Skills: 114 testes core + 2 loader.
  - Experiments: 136 testes core + 2 loader.
  - Build release passou.
  - 340 veículos, 863 peds, 1.424 animações e 340 nomes de veículo (`vehicle-names.txt`) gerados e instalados nos dois data dirs.
  - Core final SHA256 `76C388765EC7415435CD1729C0B1DD0404D172B2C497C03CAC4E3818B0249960`.
- **Testado ao vivo pelo usuário:** o menu e os recursos foram confirmados como instalados, mas a conversa não registra logs ou um checklist final verificável por cada bug. Portanto, não declarar que spawn, Give weapons, tunagem, animações e autopilot passaram em runtime sem evidência.

## Falta

- Teste ao vivo de `Criar guarda-costas`, `Spawn person` e `Spawn enemies` com a mensagem nova: `0/1 soldier: <motivo>` e a lista `scriptspawn: type ...` no log dizem se falta o tipo de tarefa ou se o comando recusou. Sem log do jogo não há como afirmar a causa.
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

- Ações do menu rodam em thread própria; reset é cooperativo por epoch, prazo curto e liberação do gate.
- Listas de catálogo ficam fora do repositório por Rule 2 e só entram se a chave pública confirma o modelo.
- Logger usa fila limitada `try_send`; não há handler global de exceções do Windows.
- Frame Generation permanece desligado nos testes de estabilidade.

