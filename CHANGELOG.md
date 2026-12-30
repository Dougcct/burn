# Changelog

Todas as alterações relevantes do projeto **Burn** serão documentadas neste arquivo.

O formato segue o padrão [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e este projeto adota o [Versionamento Semântico (SemVer 2.0.0)](https://semver.org/lang/pt-BR/).

## [1.4.4] - 2026-12-30

### Corrigido
- **Avanço e retrocesso quadro a quadro `| ( - ) FPS ( + ) |` no Burn Player ([src/media_player.rs](src/media_player.rs)):**
  - Implementado callback nativo `IMFPMediaPlayerCallback` (`MFP_EVENT_TYPE_PAUSE`, `MFP_EVENT_TYPE_FRAME_STEP`, `MFP_EVENT_TYPE_POSITION_SET`) com máquina de estados sincronizada, evitando que comandos assíncronos do Media Foundation se sobreponham ou sejam descartados.
  - Corrigido o retrocesso quadro a quadro `(-)`: o passo anterior (`0,04 s`) era menor que 1 quadro em vídeos de 24 fps (`0,0417 s`), fazendo o `SetPosition` do Media Foundation arredondar de volta para o mesmo frame; agora o player calibra automaticamente a duração real do quadro, recua `(N + 0,5) × frame_dur` (agrupando cliques rápidos em um único seek preciso) e tenta novamente automaticamente em vídeos de FPS ainda menor.
  - Corrigido o tratamento de `WM_LBUTTONDBLCLK` na barra de controles para que cliques rápidos consecutivos em `(-)` / `(+)` (e demais botões da barra) não sejam engolidos como duplo clique de tela cheia.
  - Quando pausado, o relógio da barra exibe precisão de centésimos (`MM:SS.cc`) em destaque laranja para confirmar visualmente cada quadro avançado ou retrocedido.

## [1.4.3] - 2026-12-30

### Melhorado
- **Título informativo na barra superior do Burn Player ([src/media_player.rs](src/media_player.rs)):** atualizado de `Burn VLC Player — <arquivo>` para o padrão **`[Ícone] | Burn Player — <Nome do arquivo> | <Tamanho> | <Local>`**, exibindo imediatamente o tamanho formatado e a pasta de origem do vídeo na própria barra da janela.

## [1.4.2] - 2026-12-30

### Corrigido
- **Eliminada a janela duplicada de controles ao abrir vídeos ([src/ui/quick_viewer.rs](src/ui/quick_viewer.rs), [src/ui/mod.rs](src/ui/mod.rs)):**
  - Ao abrir um vídeo, o Burn agora exibe **apenas a janela nativa unificada `Burn VLC Player`** (que já possui toda a barra de controles estilo VLC embutida diretamente no vídeo: seekbar, Play/Pause, `-10s`/`+10s`, Stop, Loop, Velocidade, `| (-) FPS (+) |`, volume triangular e Tela Cheia), removendo o modal flutuante redundante que antes aparecia dentro da janela principal do Burn.
  - A janela principal do Burn permanece totalmente livre para continuar pesquisando arquivos enquanto o vídeo reproduz, exibindo apenas um indicador discreto na barra de status inferior (`Vídeo ativo: <arquivo> [Focar] [Fechar]`).
  - Caso o vídeo utilize um codec não disponível no Windows Media Foundation, o Burn ainda exibe automaticamente um aviso compacto com botão de 1 clique para **`Abrir no Aplicativo Padrão do Windows`**.

## [1.4.1] - 2026-12-30

### Melhorado
- **Modo Lista Detalhada ([src/ui/results_list.rs](src/ui/results_list.rs)):**
  - Adicionado cabeçalho fixo e clicável (`TIPO | NOME | CAMINHO | TAMANHO | MODIFICADO`) também no Modo Lista, permitindo ordenar diretamente pelas colunas com o mesmo nível de clareza do Modo Tabela.
  - Colunas **`TAMANHO`** e **`MODIFICADO`** agora ficam **sempre visíveis** à direita em todas as linhas (não somem mais ao selecionar ou passar o mouse), acompanhadas de categoria e unidade (`Código • C:\`) junto ao caminho completo.

## [1.4.0] - 2026-12-30

### Adicionado
- **Controle frame a frame `| ( - ) FPS ( + ) |` ([src/media_player.rs](src/media_player.rs), [src/ui/vlc_player.rs](src/ui/vlc_player.rs)):** permite **voltar 1 frame** (`-` ou `,`) e **avançar 1 frame** (`+`, `E` ou `.`) diretamente na barra VLC da janela de vídeo e no deck do Burn.
- **Janela de vídeo com barra de título escura e ícone oficial do Burn:** aplicada estilização nativa via `DwmSetWindowAttribute` (`DWMWA_USE_IMMERSIVE_DARK_MODE`, `DWMWA_CAPTION_COLOR = #1C1C20`, `DWMWA_TEXT_COLOR`, `DWMWA_BORDER_COLOR`) combinando perfeitamente com o layout escuro do player, além do ícone `assets/burn.ico` carregado automaticamente no título e na barra de tarefas.
- **Duplo clique abre no Visualizador Integrado do Burn:** dar duplo clique em qualquer arquivo suportado (texto, CSV, imagem, áudio ou vídeo) abre instantaneamente no visualizador interno do Burn (e faz fallback automático ao Windows para pastas ou formatos externos).
- **Menu de contexto atualizado:** adicionada explicitamente a opção **`Visualizar com o padrão do Sistema (Enter)`** no botão direito.
- **Ordenação padrão por Modificados mais recentes + Ordenação completa por coluna:** os resultados agora iniciam sempre em **`Modificado (Recentes)`**, podendo ser ordenados pelo seletor **`Ordenar:`** ou clicando diretamente em qualquer cabeçalho do Modo Tabela (**`TIPO`**, **`NOME`**, **`CAMINHO`**, **`TAMANHO`**, **`MODIFICADO`**), com persistência da preferência em `config.json`.

## [1.3.2] - 2026-12-30

### Corrigido
- **Saída da Tela Cheia no Burn VLC Video Player ([src/media_player.rs](src/media_player.rs)):**
  - Pressionar **`Esc`** em tela cheia agora **sai da tela cheia** em vez de fechar o player (padrão VLC); só fecha quando já estiver em modo janela.
  - Adicionado suporte à tecla **`F11`** (além de **`F`**) para alternar tela cheia.
  - Em tela cheia, mover o mouse para a **borda inferior da tela** exibe automaticamente a barra de controles VLC (incluindo o botão de sair da tela cheia `[ ]`), ocultando novamente após 1,5 s fora da barra.
  - Rótulo do botão de avanço quadro a quadro atualizado de `+1Q` para **`Frame+`** para maior clareza.

## [1.3.1] - 2026-12-30

### Corrigido
- **Janela unificada do Burn VLC Video Player (`src/media_player.rs`):** o vídeo acelerado por hardware agora renderiza em um viewport filho superior enquanto a **barra completa de controles estilo VLC** (seekbar laranja com *tooltip* de tempo, Play/Pause circular, `-10s`, Stop, `+10s`, Loop, Velocidade, `+1Q`, alto-falante mudo, **rampa triangular de volume VLC** e botão Tela Cheia) fica embutida diretamente na base da própria janela de vídeo com double-buffering GDI (zero *flicker*), sempre visível junto com o vídeo!

## [1.3.0] - 2026-12-30

### Adicionado
- **Visual do Player redesenhado no esquema do VLC (`src/ui/vlc_player.rs`):**
  - Paleta cinema escura com **Laranja VLC (`#FF8800`)**, emblema vetorial do **Cone VLC** e analisador de espectro de 40 bandas com picos luminosos (Áudio).
  - **Barra de progresso laranja interativa** com *tooltip* flutuante do tempo sob o cursor e alternância entre **Tempo Total** e **Tempo Restante (`-MM:SS`)** ao clicar no marcador direito.
  - **Controles 100% vetoriais** via `egui::Painter` (botão circular Play/Pause, `-10s`, `⏮`, `⏹`, `⏭`, `+10s`, `Loop`, controle de velocidade `[-] 1.00x [+]`, `Focar Vídeo`, `+1 Quadro (E)` e `Tela Cheia (F)`).
  - **Rampa triangular clássica de volume do VLC** (verde → laranja → vermelho) com botão vetorial de mudo (`M`) e leitura em `%`.
  - **Gaveta expansível de Playlist** listando todas as faixas/vídeos da busca atual para troca em 1 clique.
  - **Atalhos completos no padrão VLC** tanto na interface do Burn quanto diretamente na janela de vídeo nativa (`Espaço`, `S`, `←`/`→`, `↑`/`↓`, `M`, `L`, `E`, `F`, `[`, `]`, `=`, `N`, `P`, `Esc`).

## [1.2.0] - 2026-12-30

### Adicionado
- **Visualizador Integrado Nativo (`Quick View` — botão `Visualizar` / `Ctrl+P` / `Espaço`):** abre arquivos instantaneamente dentro do Burn sem esperar a inicialização lenta dos aplicativos externos do Windows, preservando todas as ações nativas do Windows (`Abrir no Windows`, `Explorer`, `VS Code`, `Terminal`).
  - **Burn Notepad (`src/ui/quick_viewer.rs`):** leitor/editor de texto e código (até 4 MB) com números de linha, controle de fonte (`A-`/`A+`), quebra de linha, busca interna com contagem, modo **Tabela CSV/TSV** e modo **Edição** com salvamento (`Ctrl+S`).
  - **Burn Galeria (`src/ui/quick_viewer.rs`):** visualizador de imagens em alta resolução (`PNG`, `JPG`, `JPEG`, `WEBP`, `BMP`, `GIF`, `ICO`) com zoom via scroll/botões, arrastar (pan), rotação ±90° e navegação **Anterior/Próxima** (`←`/`→`) entre todas as imagens encontradas.
  - **Burn Audio Player (`src/media_player.rs`):** reprodutor nativo de áudio (`MP3`, `WAV`, `FLAC`, `M4A`, `AAC`, `WMA`, `OGG`) via Windows Media Foundation (`IMFPMediaPlayer` em Rust puro) com barra de tempo clicável, Play/Pause (`Espaço`), Stop, Volume, Mudo, Velocidade (`0.75x` a `2.0x`), equalizador visual animado e navegação entre faixas.
  - **Burn Video Player (`src/media_player.rs`):** reprodução acelerada por hardware (`MP4`, `MOV`, `M4V`, `WMV`, `AVI`, `MKV`, `WEBM`) em janela nativa instantânea (~40 ms) com controles sincronizados no Burn, tela cheia (`F` ou duplo clique), velocidade e fallback de 1 clique para o aplicativo padrão do Windows caso algum codec raro não esteja instalado.

## [1.1.2] - 2026-12-30

### Corrigido
- Recorte de rolagem (*clipping*) no **Modo Tabela Compacta**: intersectado o `clip_rect` das colunas `NOME` e `CAMINHO` com `ui.clip_rect()` da `ScrollArea`, impedindo que linhas parcialmente visíveis no topo ou na base sobreponham o cabeçalho da tabela ou a barra de status inferior.
- Embutimento automático do ícone `assets/burn.ico` no executável `burn.exe` diretamente pelo `build.rs` em Rust puro (sem ferramentas externas), garantindo que toda nova compilação mantenha o ícone do Windows.

## [1.1.1] - 2026-12-29

### Corrigido
- Alinhamento pixel a pixel das colunas no **Modo Tabela Compacta** (`TIPO | NOME | CAMINHO | TAMANHO | MODIFICADO`): cabeçalho em largura total com divisores verticais e geometria compartilhada (`TableColumns`) garantindo que cada dado fique exatamente sob o respectivo cabeçalho, sem deslocamento por tamanho de nome ou caminho.

## [1.1.0] - 2026-12-29

### Adicionado
- **Busca dentro do Conteúdo (Modo Grep):** novo motor paralelo (`src/content_search.rs`) para pesquisar texto dentro de arquivos `.txt`, `.sql`, `.csv`, `.log`, `.json`, `.md` e código-fonte via barra dedicada **Conteúdo** ou operador `conteudo:termo`, exibindo linha e trecho encontrado.
- **Prévia Visual de Imagens:** renderização segura de miniaturas (`PNG`, `JPG`, `JPEG`, `WEBP`, `BMP`, `GIF`, `ICO`) com resolução original no painel lateral Inspector (via `image` em Rust puro).
- **Modo Tabela Compacta vs Lista Detalhada:** alternância em 1 clique entre visualização em 2 linhas e tabela compacta em colunas (`TIPO | NOME | CAMINHO | TAMANHO | MODIFICADO`) virtualizada a 60 FPS.
- **Filtro Rápido por Data de Modificação:** seletor `Hoje`, `Últimos 7 dias`, `Últimos 30 dias`, `Este ano` e operadores `data:hoje`, `data:7d`, `data:30d`, `data:ano`.
- **Histórico de Buscas Recentes e Barra de Favoritos (★):** menu de últimas 15 consultas e barra expansível de arquivos/pastas fixados persistidos em `config.json`.
- **Menu de Contexto Completo (Botão Direito) e Ações Extras:** abrir no **VS Code**, abrir **Terminal (Windows Terminal / PowerShell)** na pasta, copiar nome, copiar pasta pai e fixar/remover dos favoritos.
- **Exportação de Resultados (`src/export.rs`):** geração instantânea de **CSV (UTF-8 com BOM para Excel PT-BR)** e **TXT** na Área de Trabalho com botão de acesso rápido.
- **Janela Modal de Configurações (`src/ui/settings_modal.rs`):** gerenciamento visual de pastas extras para indexar, pastas excluídas, limite de resultados, arquivos ocultos, histórico e limpeza de cache.
- Refinamento completo de acentuação PT-BR na interface e expansão da suíte para **24 testes automatizados**.

## [1.0.1] - 2026-12-29

### Corrigido
- Compatibilidade total com Rust `1.101.0` (literais explícitos `f32` nos `Stroke::new` e correção de borrow em `BurnApp::sync_preview`).
- Adequação a `clippy::io_other_error` (`io::Error::other`) garantindo **0 avisos** em `cargo clippy --all-targets -- -D warnings`.
- Adicionado `build.rs` e `Cargo.lock` travado para compilação direta em Windows via toolchain GNU autocontido do `rustup` (`stable-x86_64-pc-windows-gnu`), sem depender de Visual Studio Build Tools ou MSYS2.

## [1.0.0] - 2026-12-29

### Adicionado
- Aplicativo desktop nativo Windows (`burn.exe`) desenvolvido 100% em Rust (`eframe` / `egui`).
- Detecção automática de unidades Windows via Win32 API (`GetLogicalDrives` e `GetDriveTypeW`), diferenciando discos locais, removíveis e unidades de rede.
- Indexador paralelo multi-thread (`rayon`) com streaming em lotes em tempo real, proteção contra loops de *reparse points* e cancelamento cooperativo.
- Cache binário atômico (`%LOCALAPPDATA%\Burn\index_cache.bin`, formato `BURN v1`) para inicialização instantânea a partir da segunda abertura.
- Motor de busca paralela com suporte a múltiplos termos, frases entre aspas, operadores (`ext:`, `*.ext`, `drive:`, `d:`, `dir:`, `file:`, `path:`, `>tamanho`, `<tamanho`) e busca difusa (subsequência).
- Ranking por relevância (match exato, prefixo, fronteira de palavra, substring, caminho e busca difusa) e ordenação por nome, tamanho ou data de modificação.
- Destaque visual Unicode-safe dos caracteres encontrados tanto no nome quanto no diretório do arquivo.
- Lista virtualizada a 60 FPS, badges coloridos por categoria/extensão e painel lateral de metadados com prévia rápida UTF-8.
- Integração nativa com o Windows Shell: abrir arquivo, revelar e destacar no Windows Explorer (`explorer.exe /select`), abrir pasta pai e copiar caminho.
- Alternância entre tema escuro (padrão) e tema claro com persistência em `%LOCALAPPDATA%\Burn\config.json`.
- Suíte de testes unitários e de integração ponta a ponta (`tests/search_integration.rs`).
- Configuração completa para VS Code (`.vscode/tasks.json`, `settings.json`, `extensions.json`, `launch.json`).
- Documentação completa: `README.md`, `docs/ARQUITETURA.md`, `docs/GUIA-DO-USUARIO.md`, `docs/VERSIONAMENTO.md`, `docs/POP-001-OPERACAO-BURN.md` e `CONTRIBUTING.md`.
