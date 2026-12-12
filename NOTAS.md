# Notas — Vidi Vice

## Feito
- Logger do core em `core/src/bg_log.rs`: fila limitada de 1.024 eventos, envio `try_send`, escritor em background, flush periódico, contagem de descartes e rotação em 2 MiB.
- `vidi-vice.log` recebe eventos do core; `vidi-vice-crash.log` recebe panics Rust capturados. Os dois redigem o caminho do perfil do usuário e têm um arquivo de rotação anterior.
- Captura integrada ao `guard`, ao worker principal e ao hook de teclado; o encerramento descarrega a fila por até 500 ms e junta o writer antes do unload.
- `core/src/log.rs` encaminha os logs existentes para a fila; o `worldsmith.log` do loader continua separado para mensagens de carga.
- Fase 0 completa: `core/src/conflict_guard.rs` (registro de RVA build 1.0.2.1, testes estáticos de sobreposição/IDs/hotkeys/Regra 2/Regra 3, pré-voo de hook estrangeiro e quarentena em runtime), circuit breaker de 3 falhas em 30 s em `crate::guard`, `core/src/selftest.rs` (self-test opt-in via `selftest.run` com checagens de somente-leitura).
- Documentação atualizada em READMEs, guia de instalação, blueprint, decisões, roadmap e handoff.

## Falta
- Validar os arquivos de log e o self-test em uma sessão real de jogo.
- O logger captura panics Rust e falhas internas capturadas pelo mod. Não intercepta violações de acesso nativas nem perda de dispositivo da GPU; esses eventos continuam nos logs do host/runtime.
- Verificar ao vivo o fix do autopilot: no modo To waypoint, o carro deve parar ao chegar (sem entrar em ré em loop); no Evade police, a tarefa não deve ser reemitida a cada 1,5 s; a recuperação de "preso" só roda nos estilos Fast/Aggressive depois de 6 s parado.

## Instalação no VODKA (feita)
- `worldsmith.dll` e `worldsmith\worldsmith_core.dll` copiados para `B:\Jogos\GTA6 Vodka\mods\` (build `target/release` do worktree `feat/crash-logging`).
- Backup dos DLLs anteriores em `B:\Jogos\GTA6 Vodka\mods\_backup-vodka-20261211-192101\`.
- `bin\launch.ps1` define `WORLDSMITH_DATA_DIR = data\worldsmith` (modo portable; logs e presets ficam dentro da pasta do VODKA).

## Verificação
- `cargo test --release --locked`: 104 testes core passaram, 2 ignorados; 2 testes loader passaram.
- `cargo test --release --locked --features skills`: 106 testes core passaram, 2 ignorados; 2 loader passaram.
- `cargo test --release --locked --features experiments`: 128 testes core passaram, 2 ignorados; 2 loader passaram.
- `cargo build --release --locked` passou. `cargo fmt --all -- --check` passou apenas para arquivos novos; arquivos pré-existentes (incluindo `car.rs`) têm diffs de formatação anteriores (não introduzidos por esta mudança).

## Decisões
- Usar `try_send` em uma fila limitada para que logs de erro não esperem espaço na fila nem façam I/O de arquivo no thread do jogo.
- Não instalar handler global de exceções do Windows: ele poderia substituir o handler do processo hospedeiro. O crash log registra panics Rust capturados, não todo tipo de crash nativo.
- Não instalar o novo build por cima dos DLLs existentes sem autorização explícita.

