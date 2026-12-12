# Notas — Vidi Vice

## Feito
- **Ações do menu fora do worker (2026-12-12):** `menu::start_job` roda uma ação por vez em thread própria; `tick` só consulta o status. `scriptspawn::run_task`/`run_tasks` abortam quando o tipo de tarefa não existe, desistem após 4 sondagens sem resposta ou 12 s, e obedecem a uma época de cancelamento. `menu::reset` fecha o menu, limpa fila de teclas/busca, cancela a tarefa e devolve o controle ao jogo.
- **Tecla de emergência:** `Ctrl+Shift+F8` (teclado) ou segurar B (controle dirigindo o menu) reinicia o menu travado.
- **Listas de spawn:** `tools/make_spawn_data.py` gera `vehicles.txt` (340 modelos) e `ped-models.tsv` (863 peds) a partir das listas públicas do Kerosene e do chiev, com chave = 64 bits baixos do MurmurHash3 x64 128 (seed 0) do nome em minúsculas, conferida contra a coluna `mm3_lo64` do chiev. Arquivos gerados ficam nos data dirs, fora do repositório (Regra 2).
- **Parser das listas:** `menu::load` aceita nome com espaço e tamanho ausente/zero, pedindo `spawn::model_size` ao jogo em tempo de execução.
- Logger do core em `core/src/bg_log.rs`: fila limitada de 1.024 eventos, envio `try_send`, escritor em background, flush periódico, contagem de descartes e rotação em 2 MiB.
- `vidi-vice.log` recebe eventos do core; `vidi-vice-crash.log` recebe panics Rust capturados. Os dois redigem o caminho do perfil do usuário e têm um arquivo de rotação anterior.
- Captura integrada ao `guard`, ao worker principal e ao hook de teclado; o encerramento descarrega a fila por até 500 ms e junta o writer antes do unload.
- `core/src/log.rs` encaminha os logs existentes para a fila; o `worldsmith.log` do loader continua separado para mensagens de carga.
- Fase 0 completa: `core/src/conflict_guard.rs` (registro de RVA build 1.0.2.1, testes estáticos de sobreposição/IDs/hotkeys/Regra 2/Regra 3, pré-voo de hook estrangeiro e quarentena em runtime), circuit breaker de 3 falhas em 30 s em `crate::guard`, `core/src/selftest.rs` (self-test opt-in via `selftest.run` com checagens de somente-leitura).
- Documentação atualizada em READMEs, guia de instalação, blueprint, decisões, roadmap e handoff.

## Falta
- Validar ao vivo: com o menu aberto, spawnar um veículo da lista, aplicar "Give weapons" e mexer na tunagem; o menu deve continuar respondendo e mostrar o resultado ao terminar.
- Confirmar no jogo que `Ctrl+Shift+F8` e segurar B fecham um menu com ação presa e devolvem o movimento do personagem.
- As listas geradas cobrem veículos e peds. `names.txt`, `names2.txt`, `props.txt`, `liveries.tsv` e afins continuam ausentes; as seções de props/prédios ficam vazias até existir uma fonte pública com tamanho por modelo.
- O logger captura panics Rust e falhas internas capturadas pelo mod. Não intercepta violações de acesso nativas nem perda de dispositivo da GPU; esses eventos continuam nos logs do host/runtime.
- Verificar ao vivo o fix do autopilot: no modo To waypoint, o carro deve parar ao chegar (sem entrar em ré em loop); no Evade police, a tarefa não deve ser reemitida a cada 1,5 s; a recuperação de "preso" só roda nos estilos Fast/Aggressive depois de 6 s parado.

## Instalação no VODKA (feita)
- `worldsmith.dll` e `worldsmith\worldsmith_core.dll` copiados para `B:\Jogos\GTA6 Vodka\mods\` (build `target/release` do worktree `feat/crash-logging`; core `3.430.912` bytes, SHA256 `3CC312558548AC26...`).
- `vehicles.txt` e `ped-models.tsv` instalados em `%LOCALAPPDATA%\worldsmith` (launcher) e `B:\Jogos\GTA6 Vodka\data\worldsmith` (`series-s.cmd`).
- Backup dos DLLs anteriores em `B:\Jogos\GTA6 Vodka\mods\_backup-vodka-20261211-192101\`.
- `bin\launch.ps1` define `WORLDSMITH_DATA_DIR = data\worldsmith` (modo portable; logs e presets ficam dentro da pasta do VODKA).

## Verificação
- `cargo test --release --locked`: 106 testes core passaram, 2 ignorados; 2 testes loader passaram.
- `cargo test --release --locked --features skills`: 108 testes core passaram, 2 ignorados; 2 loader passaram.
- `cargo test --release --locked --features experiments`: 130 testes core passaram, 2 ignorados; 2 loader passaram.
- `cargo build --release --locked` passou. `cargo fmt --all -- --check` continua com diffs antigos em arquivos pré-existentes (`build.rs`, `blips.rs`, `menu.rs`, etc.); não foram introduzidos por esta mudança.

## Decisões
- Ações do menu rodam em thread própria e o reset é cooperativo: thread em Rust não pode ser morta, então o prazo curto mais a época de cancelamento resolvem o "working..." sem matar processo.
- Listas de spawn são geradas fora do repositório porque a Regra 2 proíbe commitar catálogo do jogo; só entram linhas cuja chave o chiev confirma.
- Usar `try_send` em uma fila limitada para que logs de erro não esperem espaço na fila nem façam I/O de arquivo no thread do jogo.
- Não instalar handler global de exceções do Windows: ele poderia substituir o handler do processo hospedeiro. O crash log registra panics Rust capturados, não todo tipo de crash nativo.
- Não instalar o novo build por cima dos DLLs existentes sem autorização explícita.

