# Notas — Vidi Vice

## Estado real

- **Instalação local autorizada (2026-12-14):** copiei as DLLs de `target/release` para `B:\Jogos\GTA6 Vodka\mods\` depois de salvar o par anterior. Loader SHA256 `49BDADACEC3529CC17EA07D1ACBE8C310CB33F3E55B7E1275088833B316F9EC7`; core SHA256 `0769E04D6EF0778F60A481307DCA42347EE22A422A148221B88AC720F85D4D4B`. Backup: `C:\Users\Desktop\AppData\Local\Temp\opencode\worldsmith-before-autodrive-20261214-150756`. Build do HEAD `42d2d3e` com mudanças não commitadas; hashes confirmam a cópia, não o funcionamento no jogo.

- **Escopo total confirmado (2026-12-14):** fazer todos os grupos pedidos em fatias, começando por Personagem; não substituir a DLL instalada sem autorização. API `.asi` será documentada para código confiável no processo, sem promessa de sandbox. Simulador offline começa como harness determinístico. Ordem e critérios observáveis estão em `ROADMAP.md`.
- **Já existe no código e precisa de verificação, não reescrita automática:** sirene, dash/side jump, RGB por cor de catálogo, 20 slots de pessoas, despir/restaurar roupa, navegador runtime e várias ações de ped/mundo. Teste automatizado não comprova comportamento ao vivo.
- **Cópia reversível de roupa (2026-12-14):** `Clothes > Copy outfit from nearby ped` copia peças de um ped próximo/último spawn somente quando o modelo é idêntico. `Restore original outfit` tenta recolocar o snapshot anterior, mantido só na sessão. A ação verifica o conjunto de kits/variantes, recusa outro modelo e não roda enquanto o modo de despir está ativo. Não copia modelo/rosto nem transfere entre modelos; falta validar no jogo.
- **Verificação após cópia de roupa:** `cargo test --release --locked`: 126 core + 2 ignorados; `--features skills`: 128 + 2 ignorados; `--features experiments`: 150 + 2 ignorados; cada configuração teve 2 testes loader aprovados. `cargo build --release --locked` e `git diff --check` passaram.

- **Catálogo runtime de roupas e tatuagens (2026-12-14):** `Clothes > Refresh runtime clothing and tattoo catalog` enumera itens carregados para o modelo do jogador; `Browse runtime clothing and tattoo catalog` lista hashes, região/tag e variantes. Enter só seleciona e mostra identificadores, não aplica a peça. A pesquisa local mostrou que a native de coleção só preenche um inventário intermediário; aplicação visual exige callback seguro ainda não disponível. Cobertura dos cinco idiomas e testes de estrutura/navegação incluídos. **Não** inclui kits. Enumeração ao vivo pendente.
- **Comprimento dos braços (2026-12-14):** `Character editor > Arm length` aplica extensão axial de 0–10 cm aos ossos de braço, antebraço e mão; usa passo de 0,5 cm, salva em presets e zera com `Reset body sliders`. Testes de limites, persistência, transformação e ligação ao menu passaram. O hook compilou, mas a deformação/restauração ainda não foi confirmada no jogo. `Clothes fit` continua pendente e requer mapeamento runtime de ossos de roupas separado.
- **Menu de spawn de peds (2026-12-14):** `People > Ped spawner` reúne seleção do modelo, spawn normal, inimigos, guarda-costas, quantidades, composição/ordem do grupo e dispensa. As rotinas existentes já usam o modelo selecionado; a mudança organiza o menu, não valida spawn no jogo. Testes de navegação e idiomas incluídos.
- **Autodrive revisado (2026-12-14):** `My vehicles > Autodrive` agrupa destino, estilo, velocidade, motorista e iniciar/parar. A última velocidade consulta o máximo estimado do veículo; tarefas de waypoint próprias foram adicionadas para carro, barco, helicóptero e avião. Agressivo não ativa contramão e reduz agressividade do motorista de `1.0` para `0.5`; Partner exige parceiro válido e deixa o jogador no banco dianteiro. Testes base: 133 passaram/2 ignorados; `skills`: 135/2; `experiments`: 157/2; 2 testes loader passaram em cada modo. Build e Clippy normal passaram; Clippy mostrou avisos do workspace e `cargo fmt --check` falhou por divergências espalhadas. Falta teste ao vivo; detalhes em `docs/VEHICLE_AUTODRIVE_VERIFICATION.md`.
- **Spawn de peds/guarda-costas corrigido no código (2026-12-13):** o log provou que `has_ped_task()` consultava estado local da thread errada e concluía que não havia programa aberto. A checagem e o diagnóstico agora rodam numa thread do jogo; o seletor `Person` existente define o modelo para `Spawn person` e `Spawn bodyguards`. A build local foi instalada em 2026-12-14; falta confirmar no jogo.
- **Rows 271-285 implementadas:** lançar para cima, opacidade, drunk, suor, secar água, sem colisão, shockwave, minuto e relógio do PC, relâmpago, brilho dos faróis, gravidade do veículo, recarregar/esvaziar munição e ordens de guarda-costas; ações próximas incluem mãos para cima, atacar, algemar/soltar, render-se, lançar e excluir. Strings nos cinco idiomas. A instalação local atual inclui essas mudanças; falta teste ao vivo. Neve e outras lacunas de catálogo seguem abertas.
- **Implementado e enviado no PR #5 (branch `fix/bodyguard-ped-spawn`, aberto):** gaps 240-285, diagnóstico de spawn, pool de peds correto, teleporte ao último slot, `vehicle-names.txt`, seleção de modelo, 20 vagas salvas e sirene policial via instalação das peças comuns. A correção de spawn e a sirene ainda não foram testadas no jogo. A instalação local atual inclui alterações não commitadas além do PR.
- **Portado do Kerosene/chiev-vi:** emotes (mãos para cima, encolher, queda livre, parar), suicídio com dupla pressão, ghost, sem gravidade, limpar sangue, apagar fogo, status do player (vida, armadura, move rate, precisão), 6 estrelas travadas, desativar procurado, hop e pulo grande, sem chave (trava + bits do imobilizador, re-check), desfazer teleporte, coordenadas X/Y/Z + ir, revelar mapa (grid FOW incremental de 420.009 pontos), velocidade do jogo, chuva, vento (força e direção). O que o jogo reseta por frame é reaplicado em `gaps::tick`; todo teleporte chama `gaps::remember`.
- **Implementado e compilado:** ações assíncronas, reset de emergência teclado/controle, 340 veículos, 863 peds, 1.424 animações por cenário, cinco idiomas, logger/crash log e autopilot com anti-stuck.
- **PT-BR revisado (2026-12-13):** arquivo TOML válido, todas as 744 chaves atuais cobertas; quatro descrições que ainda estavam em inglês e erros de concordância corrigidos. Teste de cobertura de idiomas passou.
- **Pessoas salvas: 20 vagas (2026-12-13):** limite ampliado mantendo o formato de persistência `personN=` e compatibilidade das vagas 1-10. Teste de ida e volta da vaga 20 passou; a instalação local atual inclui a mudança, ainda sem teste ao vivo.
- **Sirene policial (2026-12-13):** `Vehicles > Controls > Police siren` instala as quatro peças compartilhadas via catálogo de itens em runtime; a buzina controla luz e som. A ação detecta as peças existentes e evita duplicatas. A base nativa do build não contém `SET_VEHICLE_SIREN`; evidência local e crédito estão em `NOTICE.md` e `docs/DECISIONS.md`. A instalação local atual contém a ação; validar no jogo ainda está pendente.
- **Dash e Side jump veiculares (2026-12-13):** `Controls > Dash forward` aplica impulso para frente com leve elevação; `Side jump` combina velocidades para frente, lado direito e cima, relativas à direção do veículo. Ações 435/436 usam os hashes corroborados no NativeDB local, método do sample trainer Chiev VI e teste puro da composição vetorial. Testes/build passaram; a build local está instalada, mas a sensação física no jogo não foi validada.
- **Pintura RGB veicular (2026-12-14):** `Vehicle looks` ganhou sliders vermelho, verde e azul (437-439); cada ajuste procura a tinta runtime mais próxima e a aplica pelo caminho existente de respray. Não é RGB arbitrário exato. O matcher, os limites 0-255 e a cobertura dos cinco idiomas passaram nos testes; a build local está instalada, mas falta validação ao vivo.
- **Testes após a fatia de roupas:** `cargo test --release --locked`: 125 core passaram, 2 ignorados e 2 loader passaram; `--features skills`: 127 core passaram, 2 ignorados e 2 loader passaram; `--features experiments`: 149 core passaram, 2 ignorados e 2 loader passaram. `cargo build --release --locked` passou. `rustfmt --check` nos dois arquivos reporta diferenças de formatação amplas; não foi feita formatação em massa.
- **Testado localmente:**
  - Base: 121 testes core passaram + 2 ignorados; 2 testes loader passaram.
  - Skills: 123 testes core passaram + 2 ignorados; 2 testes loader passaram.
  - Experiments: 145 testes core passaram + 2 ignorados; 2 testes loader passaram.
  - `cargo build --release --locked` passou após RGB. `cargo fmt --all -- --check` falha por diferenças de formatação espalhadas pelo repositório; não apliquei formatação em massa.
  - 340 veículos, 863 peds, 1.424 animações e 340 nomes de veículo (`vehicle-names.txt`) gerados e instalados nos dois data dirs.
  - Core instalado SHA256 `ADFC39A29326F0F7752EC41B1216C0697267392E44552148D044DA9DD7C0CC55`; não contém a branch de trabalho atual.
- **Testado ao vivo pelo usuário:** o menu e os recursos foram confirmados como instalados, mas a conversa não registra logs ou um checklist final verificável por cada bug. Portanto, não declarar que spawn, Give weapons, tunagem, animações e autopilot passaram em runtime sem evidência.

## Falta

- Teste ao vivo no Series S, FG off, uma ação por vez: rows 271-285 e ações em pessoas próximas; conferir `vidi-vice.log`.
- Instalar o commit `e7f0a87` e testar seleção em `Person`, `Spawn person`, `Spawn bodyguards` e `Spawn enemies`; confirmar o modelo e consultar `scriptspawn:` / `people:` no log.
- Teste ao vivo de pessoa próxima (`Spawn a copy of the nearest person`, `Play as nearest person`): `peds_near` agora acha o pool certo pelo ped do jogador; se continuar "nobody within 10 m" perto de gente, o log mostra `people: no entity pool holds the player ped`.
- Teste ao vivo de `Go to last saved position` (Teleport) e de `Make this vehicle mine` num carro da lista (agora com `vehicle-names.txt` instalado; "unknown model" só para carro fora da lista).
- Teste ao vivo da sirene: instalar as peças uma vez, confirmar buzina com luz e som, repetir a ação e confirmar que não duplica peças.
- Teste ao vivo de RGB: ajustar os três canais perto ou dentro de um veículo e confirmar que cada passo aplica a tinta mais próxima. Não instalar a DLL sem autorização.
- Implementar aplicação segura de roupa/tatuagem e então testar no jogo; o botão atual apenas seleciona item e mostra hashes.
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

