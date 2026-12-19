# Vidi Vice

<p align="center">
  <img src="docs/assets/readme/hero.svg" width="100%" alt="Vidi Vice — Mod Menu e Editor de Personagem para Modo História">
</p>

<p align="center">
  <a href="https://github.com/Neguchads/vidi-vice/actions/workflows/ci.yml"><img src="https://github.com/Neguchads/vidi-vice/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/Rust-2024%20Edition-dea584?style=for-the-badge" alt="Rust 2024">
  <img src="https://img.shields.io/badge/Escopo-Apenas%20Modo%20Hist%C3%B3ria-166534?style=for-the-badge" alt="Apenas modo história">
  <a href="LICENSE"><img src="https://img.shields.io/badge/Licen%C3%A7a-GPL--3.0--or--later-8b2c43?style=for-the-badge" alt="GPL-3.0-or-later"></a>
  <a href="README.md"><img src="docs/assets/readme/language-en.svg" alt="Read in English" height="28"></a>
</p>

Mod menu open-source para modo história na build `1.0.2.1`, escrito em Rust 2024. Baseado no **worldsmith by worldsmithh** e na edição **prone &amp; firing while prone** de Zyder, agora expandido com um **Editor de Personagem** nativo portado do **Chiev VI** e do **Modmee Character Editor**.

<p align="center"><a href="https://github.com/Neguchads/vidi-vice/releases/tag/v0.1.0-beta.1"><strong>Baixar a versão preview: v0.1.0-beta.1</strong></a></p>

> **Estado preview:** o pacote e as verificações locais de build foram conferidos; ainda falta validar as funções dentro do jogo. Leia as [notas do release](release/v0.1.0-beta.1/RELEASE-NOTES.md) antes de instalar.

[Recursos](#recursos) · [Editor de Personagem](#editor-de-personagem) · [Mapa de Paridade Chiev VI](#mapa-de-paridade-chiev-vi) · [Instalação](#instala%C3%A7%C3%A3o) · [Como compilar](#como-compilar) · [Documentação](#documenta%C3%A7%C3%A3o) · [Créditos e licença](#cr%C3%A9ditos-e-licen%C3%A7a)

> [!IMPORTANT]
> **Apenas modo história · Sem arquivos do jogo.** Pela política do repositório, nenhum arquivo, asset, dump ou tabela estática do jogo fica salvo aqui. Você usa sua própria cópia obtida legalmente (build `1.0.2.1` no Windows x64).

---

## Recursos

<p align="center">
  <a href="#editor-de-personagem"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/feature-character-editor-dark.svg"><img src="docs/assets/readme/feature-character-editor.svg" alt="Editor de Personagem — 55 controles corporais, 30 ossos faciais, altura, presets" width="49%"></picture></a>
  <a href="#plugin-vise"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/feature-prone-combat-dark.svg"><img src="docs/assets/readme/feature-prone-combat.svg" alt="Prone e Combate — deitar, rastejar, atirar deitado, modo deus, câmera lenta" width="49%"></picture></a>
</p>
<p align="center">
  <a href="docs/CHIEV_VI_GAP_MAP.md"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/feature-world-vehicles-dark.svg"><img src="docs/assets/readme/feature-world-vehicles.svg" alt="Mundo e Veículos — garagem, piloto automático, pintura RGB ao vivo, sirene policial, dash, salto lateral, tuning, ESP, guarda-costas e 20 vagas para pessoas" width="49%"></picture></a>
  <a href="docs/DECISIONS.md"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/readme/feature-architecture-qa-dark.svg"><img src="docs/assets/readme/feature-architecture-qa.svg" alt="Arquitetura Rust e QA — RVAs validados por bytes, 4 idiomas, testes travados" width="49%"></picture></a>
</p>

**Roupas e tatuagens:** `Character & body -> Clothes` navega o catálogo runtime sem listas estáticas; Enter no catálogo mostra identificadores, não aplica a peça. `Copy outfit from nearby ped` transfere roupas de um ped próximo do mesmo modelo; `Restore original outfit` tenta restaurar a roupa anterior. A transferência ainda precisa de validação ao vivo e não copia rosto/modelo nem funciona entre modelos.

**Comprimento dos braços:** o editor tem controle axial de 0–10 cm em passos de 0,5 cm nos ossos de braço, antebraço e mão. O valor entra nos presets e zera com `Reset body sliders`; deformação e restauração ainda não foram testadas no jogo.

**Spawn de peds:** `People -> Ped spawner` reúne a lista de modelos e as opções para gerar como pessoa normal, inimigo ou guarda-costas. Contagens e controles do grupo ficam no mesmo submenu; o spawn ainda precisa de validação ao vivo.

**Favoritos:** com o menu aberto, `Ctrl+F` adiciona ou remove a página ou ação selecionada. Os favoritos ficam salvos em `settings.txt` (até 128). Nesta primeira fatia, páginas e ações fixas estão cobertas; favoritos de veículos, peds e outros itens dos catálogos ainda estão em andamento.

**Autodrive:** `Vehicles -> My vehicles -> Autodrive` reúne destino, estilo, velocidade, motorista e iniciar/parar. A última velocidade usa o máximo estimado do veículo sem adicionar limite do mod. O modo agressivo não pede contramão e reduz a agressividade do motorista de `1.0` para `0.5`. Partner exige o ped parceiro e coloca o jogador no banco dianteiro. Aviões, helicópteros e barcos usam tarefas próprias para ir ao ponto. Tudo ainda precisa de validação no jogo; veja [o registro de verificação](docs/VEHICLE_AUTODRIVE_VERIFICATION.md).

---

## Capturas do menu

<p align="center">
  <a href="docs/assets/readme/screenshots/player-menu.png"><img src="docs/assets/readme/screenshots/player-menu.png" width="32%" alt="Menu do jogador com cabeçalho neon e painel escuro"></a>
  <a href="docs/assets/readme/screenshots/appearance-settings.png"><img src="docs/assets/readme/screenshots/appearance-settings.png" width="32%" alt="Configurações de tema, transparência do painel e fonte"></a>
  <a href="docs/assets/readme/screenshots/vehicle-menu.png"><img src="docs/assets/readme/screenshots/vehicle-menu.png" width="32%" alt="Submenus de veículos do Vidi Vice"></a>
</p>

<p align="center"><sub>Prévias renderizadas pelo harness de captura da interface; não são capturas de gameplay ao vivo. A aparência dentro do jogo ainda aguarda validação.</sub></p>

## Editor de Personagem

Acesse **Character & body -> Character editor** no menu (`F8`, ou segure `RB` e aperte `D-pad esquerda` no controle).

- **Altura do corpo (`0.94`–`1.25`):** Escala em 4 matrizes sem flicker, com piso adulto fixo (`0.942`).
- **Comprimento dos braços (`0`–`10 cm`):** Extensão axial dos ossos de braço, antebraço e mão em passos de `0,5 cm`; salva nos presets e é removida pelo reset dos sliders corporais. Falta validação visual no jogo.
- **Sliders gerais:** Ajustam os 12 controles de gordura corporal ou os 14 controles musculares juntos.
- **36 sliders corporais (55 controles nomeados):** Divididos em 7 regiões (*Chest*, *Belly & waist*, *Hips & butt*, *Legs*, *Arms & shoulders*, *Back*, *Neck & head*). Controles pareados mapeiam positivo para "mais" e negativo para "menos".
- **30 sliders de escultura facial:** Ajustam cabeça, mandíbula, queixo, bochechas, olhos, orelhas, dentes e pescoço via hook de pose do esqueleto (`vmhook`), com travas adultas para cabeça (`<= 0.10`) e olhos (`<= 0.12`).
- **Ferramentas:** Comparação *antes / depois*, randomização segura de corpo e rosto, resets parciais/totais e 5 slots persistentes em `character_editor.txt` ao lado de `settings.txt`.

---

## Mapa de Paridade Chiev VI

Mapeamos todas as funções de [Lechefdev/chiev-vi](https://github.com/Lechefdev/chiev-vi) frente ao Vidi Vice em [docs/CHIEV_VI_GAP_MAP.md](docs/CHIEV_VI_GAP_MAP.md).

> O fluxo de spawn usa a thread de script para checar disponibilidade de tarefa, evitando o falso “no script program” da implementação anterior. O seletor `Person` define o modelo de `Spawn person` e `Spawn bodyguards`; a validação ao vivo ainda está pendente.

---

## Instalação

Veja o [Guia Fácil de Instalação e Remoção](docs/INSTALL.md) (Vodka, Larp, Darner, VIctory) ou siga os passos rápidos:

1. Feche o jogo.
2. Rode o instalador do pacote: `tools\install.cmd "<pasta-do-launcher>"` neste repositório, ou `Install.cmd "<pasta-do-launcher>"` na pasta do release. Cópia manual: o release tem só `worldsmith.dll` (o core está embutido); um build do código-fonte também gera `worldsmith_core.dll` para `<launcher>\mods\worldsmith\`.
3. Inicie o jogo. Para remover, rode `tools\uninstall.cmd "<pasta-do-launcher>"` neste repositório ou `Uninstall.cmd` na pasta do release, ou apague o(s) DLL(s) instalado(s).

### Controles

- **Abrir menu:** `F8` (controle: segure `RB` e aperte `D-pad esquerda`)
- **Navegar:** Setas / Numpad (`8/2/4/6/5`) ou D-pad; `Esquerda / Direita` ajusta sliders
- **Agir no aviso:** `F6`
- **Reset de emergência:** `Ctrl + Shift + F8` (ou segurar `B` quando o controle navega o menu) fecha o menu travado, cancela a ação em curso e devolve os controles
- **Deitar (prone):** `F3` (controle: `X (A) + L3`, configurável em **Player -> Prone**)

<a id="plugin-vise"></a>

### Também como plugin VISE

O modo prone com disparo também existe separado para VISE (`prone-firing.asi`) em [`vise-plugin/`](vise-plugin/README.md). Não carregue os dois ao mesmo tempo.

---

## Como compilar

Requer **Windows x64** e **Rust stable** (Edition 2024).

```powershell
cargo test --release --locked
cargo build --release --locked
```

---

## Documentação

- [docs/INTEGRATION_BLUEPRINT.md](docs/INTEGRATION_BLUEPRINT.md) — Arquitetura unificada, log em background, guarda de conflitos e roadmap em 7 fases
- [docs/CHIEV_VI_GAP_MAP.md](docs/CHIEV_VI_GAP_MAP.md) — Comparativo completo com o Chiev VI
- [docs/KEROSENE_PARITY.md](docs/KEROSENE_PARITY.md) — Inventário atual do Kerosene e plano de portabilidade
- [docs/KEROSENE_GAP_MAP.md](docs/KEROSENE_GAP_MAP.md) — Comparativo histórico com o Kerosene (MIT)
- [docs/SPOTIFY_RADIO.md](docs/SPOTIFY_RADIO.md) — Estado e limites da integração opcional com Spotify Radio
- [ROADMAP.md](ROADMAP.md) — Concluído, em andamento e planejado
- [HANDOFF.md](HANDOFF.md) — Estado técnico, RVAs, escopo de verificação e próximos passos
- [docs/DECISIONS.md](docs/DECISIONS.md) — Decisões técnicas e critérios de reversão
- [CONTRIBUTING.md](CONTRIBUTING.md) · [NOTICE.md](NOTICE.md) · [UPSTREAM-README.md](UPSTREAM-README.md)

---

## Logs e relatórios de crash

O core grava em `vidi-vice.log` e gira o arquivo anterior para `vidi-vice.prev.log` ao chegar a 2 MiB. Panics do Rust capturados pelos guards, worker ou hook de teclado também são gravados e descarregados imediatamente em `vidi-vice-crash.log` (rotação: `vidi-vice-crash.prev.log`).

Os arquivos ficam na pasta de dados do mod (normalmente `%LOCALAPPDATA%/worldsmith`, ou o caminho definido por `WORLDSMITH_DATA_DIR`). Caminhos do perfil do usuário são ocultados. O loader mantém `worldsmith.log` para erros de inicialização/carga. Este logger não intercepta violações de acesso nativas nem remoção do dispositivo gráfico; confira também o log do runtime/host.

## Créditos e licença

Licenciado sob **GPL-3.0-or-later** ([LICENSE](LICENSE)), preservando os avisos da seção 7(b) ([NOTICE.md](NOTICE.md)):

- **worldsmith by worldsmithh** (<https://github.com/worldsmithh/WorldSmithTrainerVI>)
- **Cavs** (arte do menu e banner)
- **Zyder** (<https://github.com/Zyder99/worldsmith-prone-firing>)
- **Chiev VI** (<https://github.com/Lechefdev/chiev-vi>, GPL-3.0-or-later)
- **Modmee Character Editor** (<https://github.com/Modmee/modmee-character-editor>, GPL-3.0-or-later)
- **KLVS and Z-ROX** (GPL-3.0-or-later, seção 7(b))
- **SixNG by holdmysocks / OpenVI by TheoBIET** (GPL-3.0)
