# Burn — Busca Instantânea de Arquivos no Windows

<p align="center">
  <strong>Aplicativo nativo Windows (<code>burn.exe</code>) desenvolvido 100% em Rust para localizar qualquer arquivo em milissegundos com alta visibilidade visual.</strong>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Linguagem-Rust%20100%25-FF6B35?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 100%" />
  <img src="https://img.shields.io/badge/Plataforma-Windows%2010%2F11%20(.exe)-0078D6?style=for-the-badge&logo=windows&logoColor=white" alt="Windows .exe" />
  <img src="https://img.shields.io/badge/Vers%C3%A3o-1.4.0-2EA043?style=for-the-badge" alt="Versão 1.4.0" />
  <img src="https://img.shields.io/badge/Licen%C3%A7a-MIT-blue?style=for-the-badge" alt="Licença MIT" />
</p>

![Tela Principal do Burn em Modo Escuro](docs/assets/01-tela-principal-lista.png)

> **Desempenho real medido:** mais de **740.000 arquivos** indexados em ~6 segundos no primeiro carregamento, recarga instantânea via cache binário nas aberturas seguintes e consultas respondidas em **3 a 6 ms**!

---

## Sumário

1. [Por que usar o Burn?](#por-que-usar-o-burn)
2. [Galeria de Telas do Sistema](#galeria-de-telas-do-sistema)
3. [Manual Completo de Uso](#manual-completo-de-uso)
   - [Primeiros Passos](#31-primeiros-passos)
   - [Sintaxe de Busca e Operadores](#32-sintaxe-de-busca-e-operadores)
   - [Busca Dentro do Conteúdo (Modo Grep)](#33-busca-dentro-do-conteúdo-modo-grep)
   - [Modos de Visualização (Lista vs. Tabela)](#34-modos-de-visualização-lista-vs-tabela)
   - [Menu de Contexto (Botão Direito) e Ações Extras](#35-menu-de-contexto-botão-direito-e-ações-extras)
   - [Favoritos, Histórico e Exportação CSV/TXT](#36-favoritos-histórico-e-exportação-csvtxt)
   - [Janela de Configurações](#37-janela-de-configurações)
   - [Atalhos de Teclado](#38-atalhos-de-teclado)
4. [Arquitetura e Desempenho](#arquitetura-e-desempenho)
5. [Como Compilar o `burn.exe`](#como-compilar-o-burnexe)
6. [Estrutura do Repositório](#estrutura-do-repositório)
7. [Documentação Técnica e POP](#documentação-técnica-e-pop)
8. [Licença](#licença)

---

## Por que usar o Burn?

- **100% Rust Nativo (Sem Electron / Sem WebView / Sem Runtime):** gera um único `burn.exe` (~5,8 MB) leve, seguro e independente.
- **Busca Paralela Sub-10 ms:** paralelismo adaptativo via `rayon` sobre índice compacto em memória, com ranking inteligente (match exato > nome sem extensão > prefixo > fronteira de palavra > substring > caminho > busca difusa).
- **Indexação Multi-Thread com Streaming + Cache Binário:** detecta todas as unidades do Windows (`C:\`, `D:\`, `A:\`, USB e rede `U:\`) via Win32 API (`GetLogicalDrives` / `GetDriveTypeW`), exibe resultados em tempo real e persiste um cache binário atômico (`%LOCALAPPDATA%\Burn\index_cache.bin`) para abertura instantânea.
- **Alta Visibilidade Visual:** destaque colorido Unicode-safe para acentos em português, badges por tipo/extensão, Modo Lista Detalhada e Modo Tabela Compacta a 60 FPS, temas Escuro e Claro, prévia visual de imagens e prévia rápida UTF-8 de código/texto.
- **Visualizador Integrado Nativo (`Visualizar` / `Ctrl+P` / `Espaço`):** abre texto/código/CSV (**Burn Notepad** com edição e `Ctrl+S`), fotos (**Burn Galeria** com zoom, pan, rotação e navegação), músicas (**Burn Audio Player**) e vídeos (**Burn Video Player** com aceleração por hardware via Windows Media Foundation) instantaneamente — sem esperar os apps lentos do Windows, mas preservando todas as ações do Windows!
- **Somente Leitura por Padrão e Privacidade Total:** não altera nem exclui arquivos automaticamente (edição no Burn Notepad só ocorre quando o usuário ativa o modo Edição e clica em Salvar) e não realiza nenhuma telemetria ou conexão externa.

---

## Galeria de Telas do Sistema

### 1. Tela Principal — Modo Lista Detalhada, Favoritos e Prévia UTF-8
Destaque colorido no caminho/nome, barra de favoritos fixados (`★ FIXADOS`), chips de categoria, unidades ativas e prévia instantânea de código/texto à direita.

![Tela Principal — Lista Detalhada](docs/assets/01-tela-principal-lista.png)

### 2. Modo Tabela Compacta (Colunas Alinhadas)
Máxima densidade de visualização com colunas fixas (`TIPO | NOME | CAMINHO | TAMANHO | MODIFICADO`) e rolagem virtualizada a 60 FPS.

![Modo Tabela Compacta](docs/assets/02-modo-tabela.png)

### 3. Busca Dentro do Conteúdo (Modo Grep Paralelo)
Localiza texto dentro de arquivos `.txt`, `.sql`, `.csv`, `.log`, `.json`, `.md` e código-fonte mostrando o número da linha, quantidade de ocorrências e trecho encontrado.

![Busca por Conteúdo — Modo Grep](docs/assets/03-busca-conteudo-grep.png)

### 4. Tema Claro e Prévia Visual de Imagens
Alternância em 1 clique para o Tema Claro com renderização segura de miniaturas (`PNG`, `JPG`, `WEBP`, `BMP`, `GIF`, `ICO`) e resolução original no painel Inspector.

![Tema Claro e Prévia de Imagem](docs/assets/04-tema-claro-previa-imagem.png)

---

## Manual Completo de Uso

### 3.1 Primeiros Passos

1. **Execute `burn.exe`:** não requer instalação nem privilégios de Administrador.
2. **Indexação inicial:** na primeira abertura, o Burn detecta automaticamente seus discos locais (`C:\`, `D:\`, `A:\`, etc.) e começa a indexar em paralelo. Você já pode pesquisar antes mesmo da barra inferior mostrar `Índice pronto`.
3. **Aberturas seguintes:** o índice salvo em `%LOCALAPPDATA%\Burn\index_cache.bin` é carregado instantaneamente enquanto uma atualização silenciosa em segundo plano mantém os dados em dia.
4. **Unidades de Rede (ex.: `U:\`):** iniciam desativadas por padrão para evitar lentidão na rede; basta clicar no botão **`U: (Rede)`** na barra de unidades quando desejar incluí-las.

---

### 3.2 Sintaxe de Busca e Operadores

Você pode digitar palavras livres em qualquer ordem ou combinar múltiplos operadores simultaneamente na barra de busca:

| Operador / Exemplo | O que faz |
|---|---|
| `relatorio 2026` | Encontra itens que contenham **ambos** os termos em qualquer ordem |
| `"relatorio anual"` | Busca pela frase exata contendo espaço |
| `ext:pdf` ou `*.pdf` | Restringe apenas a arquivos `.pdf` |
| `ext:pdf,docx,xlsx` | Filtra por múltiplas extensões (lógica **OU**) |
| `d:` ou `drive:d` | Pesquisa somente na unidade `D:\` |
| `dir:` ou `pasta:` | Retorna apenas diretórios (pastas) |
| `file:` ou `arquivo:` | Retorna apenas arquivos |
| `path:financeiro\2026` | Filtra itens cujo caminho completo contenha o trecho informado |
| `>10mb` / `<500kb` | Filtra arquivos por tamanho mínimo ou máximo (`b`, `kb`, `mb`, `gb`, `tb`) |
| `data:hoje` / `data:7d` / `data:30d` / `data:ano` | Filtra pela data de última modificação |
| `conteudo:faturamento` | Ativa a busca dentro do conteúdo de arquivos de texto/código |
| `rf26` | Busca difusa (encontra `relatorio_financeiro_2026.xlsx`) |
| `relatorio d: ext:xlsx data:7d >1mb` | Combinação completa de todos os filtros ao mesmo tempo |

---

### 3.3 Busca Dentro do Conteúdo (Modo Grep)

Existem duas formas de pesquisar texto **dentro** dos arquivos (`.txt`, `.sql`, `.csv`, `.log`, `.json`, `.xml`, `.md`, `.ini`, `.rs`, `.py`, `.js`, `.ts`, `.cs`, `.java`, `.ps1`, etc.):

1. **Pela barra dedicada:** clique no botão **`Conteúdo`** ao lado da barra de busca, digite o texto procurado (ex.: `SELECT FROM clientes` ou `erro 500`) e clique em **`Pesquisar Conteúdo`** (ou pressione `Enter`).
2. **Direto na busca principal:** digite `conteudo:termo` ou `conteudo:"frase exata"` combinado com filtros de pasta/extensão (ex.: `a: path:burn\src ext:rs conteudo:execute_search`).

> **Dica de velocidade:** filtre primeiro por extensão ou pasta (`ext:sql`, `ext:log`, `path:projetos`) para que o Grep analise apenas os arquivos relevantes em frações de segundo! Arquivos binários e arquivos maiores que 4 MB são ignorados automaticamente com segurança.

---

### 3.4 Modos de Visualização (Lista vs. Tabela)

Clique no botão **`Modo: Lista`** / **`Modo: Tabela`** na barra superior para alternar instantaneamente (a preferência fica salva automaticamente):

- **Modo Lista (2 linhas):** ideal para leitura rápida, exibe badge colorido, nome em destaque, caminho completo abaixo, prévia da linha Grep (quando ativo) e botões inline (`Abrir`, `Pasta`, `Copiar`, `★`).
- **Modo Tabela (colunas fixas e clicáveis):** ideal para comparar dezenas de arquivos ao mesmo tempo nas colunas alinhadas `TIPO | NOME | CAMINHO | TAMANHO | MODIFICADO` — os resultados iniciam sempre pelos **mais recentemente modificados**, e você pode clicar em qualquer cabeçalho de coluna (ou usar o seletor `Ordenar:`) para reordenar por **Tipo**, **Nome**, **Caminho**, **Tamanho** ou **Modificado**.

---

### 3.5 Visualizador Integrado Nativo (`Visualizar` / `Ctrl+P` / `Espaço`)

Para eliminar a lentidão de abertura dos aplicativos padrão do Windows (Fotos, Bloco de Notas, Media Player), o Burn traz 4 visualizadores nativos integrados acessíveis pelo botão **`Visualizar`** (na linha, no painel lateral ou no botão direito) ou pelos atalhos **`Ctrl + P`** / **`Espaço`**:

- **Burn Notepad** (`.txt`, `.md`, `.sql`, `.csv`, `.tsv`, `.log`, `.json`, `.xml`, `.ini`, código-fonte): leitura instantânea até 4 MB, busca interna no documento, números de linha, controle de fonte, **Tabela CSV** automática e modo **Edição** com salvamento (`Ctrl + S`).
- **Burn Galeria** (`.png`, `.jpg`, `.jpeg`, `.webp`, `.bmp`, `.gif`, `.ico`): zoom interativo (scroll ou botões), arrastar (pan), rotação `±90°` e navegação **`← Anterior` / `Próxima →`** entre todas as imagens da busca atual.
- **Burn Audio & Video Player (Esquema Visual VLC)** (`.mp3`, `.wav`, `.flac`, `.m4a`, `.aac`, `.wma`, `.ogg`, `.mp4`, `.mov`, `.m4v`, `.wmv`, `.avi`, `.mkv`, `.webm`): interface inspirada no **VLC Media Player** com janela de vídeo unificada em tema escuro (barra de título na cor do player + ícone oficial do Burn), emblema vetorial do Cone VLC, analisador de espectro de 40 bandas, barra de tempo laranja com *tooltip* sob o cursor, alternância Tempo Total / Restante, botão circular Play/Pause, `-10s`/`+10s`, **Loop (`L`)**, velocidade (`[`/`]`/`=`), controle **`| ( - ) FPS ( + ) |`** (voltar/avançar 1 quadro), **rampa triangular clássica de volume do VLC**, gaveta expansível de **Playlist** e **Tela Cheia (`F` / `F11` / `Esc` para sair)** com barra auto-ocultável.

> **Todas as funções do Windows continuam preservadas:** dentro de qualquer visualizador ou na lista principal, você continua podendo usar **`Abrir no Windows` (`Enter`)**, **`Explorer` (`Ctrl+Enter`)**, **`VS Code`** e **`Terminal`**.

---

### 3.6 Menu de Contexto (Botão Direito) e Ações Extras

Clique com o **botão direito** sobre qualquer resultado (ou use o painel lateral de Detalhes) para acessar todas as ações integradas ao Windows:

- **Duplo clique / `Visualizar no Burn` (`Ctrl + P`):** abre instantaneamente no visualizador interno do Burn (Notepad, Galeria, Áudio ou Vídeo).
- **Visualizar com o padrão do Sistema (`Enter` ou botão direito):** abre o arquivo no aplicativo padrão do Windows.
- **Mostrar no Windows Explorer (`Ctrl + Enter`)** — abre a pasta já com o arquivo selecionado e destacado.
- **Abrir Pasta Pai** — abre diretamente o diretório onde o arquivo está localizado.
- **Abrir no VS Code** — abre o arquivo ou pasta diretamente no Visual Studio Code (`code`).
- **Abrir Terminal na Pasta** — abre o Windows Terminal (`wt.exe`) ou PowerShell já posicionado no diretório do item.
- **Copiar Caminho Completo (`Ctrl + Shift + C`)**, **Copiar Apenas o Nome** ou **Copiar Caminho da Pasta**.
- **★ Fixar / Remover dos Favoritos** — adiciona ou remove o item da barra rápida `★ FIXADOS`.

---

### 3.6 Favoritos, Histórico e Exportação CSV/TXT

- **★ Favoritos:** clique no botão **`★ Favoritos (N)`** no topo para exibir ou recolher sua barra de atalhos fixados. Clique em qualquer favorito para abrir imediatamente ou use o botão direito para revelar no Explorer / remover.
- **Histórico de Buscas:** clique em **`Histórico`** ao lado da barra de busca para reutilizar rapidamente suas últimas 15 pesquisas.
- **Exportar Resultados:** clique em **`Exportar`** e escolha:
  - **Exportar CSV (Excel PT-BR):** arquivo `.csv` com BOM UTF-8 e separador `;`, pronto para abrir com acentos perfeitos no Microsoft Excel.
  - **Exportar TXT (Relatório):** listagem formatada com consulta, data/hora, caminhos, tamanhos e datas.
  - O arquivo é salvo automaticamente na sua **Área de Trabalho** (com botão **`Abrir Pasta`** na barra inferior).

---

### 3.7 Janela de Configurações

Clique em **`Configurações`** no cabeçalho para gerenciar tudo sem precisar editar arquivos manualmente:

- **Geral e Indexação:** incluir/ocultar arquivos de sistema e ocultos, ativar unidades de rede por padrão e ajustar o limite máximo de resultados exibidos (`200` a `15.000`).
- **Pastas Extras para Indexar:** adicione caminhos específicos locais ou compartilhamentos de rede (`\\servidor\pasta`).
- **Pastas Excluídas:** adicione ou remova pastas ignoradas (`node_modules`, `.git`, `target`, `$Recycle.Bin`, etc.) ou restaure os padrões em 1 clique.
- **Manutenção:** limpar histórico de buscas ou apagar o cache binário do índice.

---

### 3.8 Atalhos de Teclado

| Atalho | Ação |
|---|---|
| `Ctrl + F` ou `Ctrl + K` | Focar imediatamente na barra de busca |
| `Esc` | Limpar a busca atual (e cancelar Grep ativo) |
| `↑` / `↓` | Navegar pelos resultados atualizando a prévia lateral |
| `Ctrl + P` ou `Espaço` *(fora da busca)* | Abrir no **Visualizador Integrado** (Notepad, Galeria, Áudio ou Vídeo) |
| `Enter` | Abrir o arquivo ou pasta no aplicativo padrão do Windows |
| `Ctrl + Enter` | Mostrar e selecionar o item no Windows Explorer |
| `Ctrl + Shift + C` | Copiar o caminho completo do item selecionado |
| `F5` | Forçar reindexação de todas as unidades e pastas ativas |

---

## Arquitetura e Desempenho

```mermaid
flowchart LR
    WIN["Win32 API\n(GetLogicalDrives / GetDriveTypeW)"] --> IDX["Indexador Paralelo\n(rayon ThreadPool)"]
    IDX -- "Lotes em Streaming (mpsc)" --> MEM["Índice em Memória\n(Vec<FileEntry>)"]
    CACHE[("Cache Binário\nindex_cache.bin")] <--> MEM
    Q["Barra de Busca\n(ParsedQuery)"] --> ENG["Motor de Busca Paralela\n(Data + Ranking + Highlight)"]
    MEM --> ENG
    ENG --> GREP["Busca por Conteúdo\n(Grep Paralelo)"]
    ENG --> UI["Interface Nativa egui/eframe\n(Lista / Tabela / Prévia / Config)"]
    GREP --> UI
    UI --> SHELL["Windows Shell\n(Abrir / Explorer / VS Code / Terminal)"]
    UI --> EXP["Exportação\n(CSV BOM / TXT)"]
```

Para detalhes completos da arquitetura, formato binário `BURN v1` e modelo de concorrência, consulte [docs/ARQUITETURA.md](docs/ARQUITETURA.md).

---

## Como Compilar o `burn.exe`

### Pré-requisitos
- **Windows 10 ou 11 (64 bits)**
- **Rust >= 1.80** via [rustup.rs](https://rustup.rs/) (`winget install Rustlang.Rustup`)
  - Funciona tanto com o toolchain **MSVC** quanto com o toolchain **GNU autocontido** (`rustup toolchain install stable-x86_64-pc-windows-gnu && rustup default stable-x86_64-pc-windows-gnu`), sem exigir instalação do Visual Studio Build Tools.

### Pelo VS Code (Recomendado)
1. Clone o repositório e abra a pasta `Burn` no VS Code:
   ```powershell
   git clone https://github.com/Dougcct/burn.git
   cd burn
   code .
   ```
2. Pressione **`Ctrl + Shift + B`** para executar a task padrão **Burn: Build Release (.exe)**.
3. O executável otimizado estará pronto em `target\release\burn.exe`.

### Pelo Terminal (PowerShell)
```powershell
# Compilar o executável final otimizado (burn.exe)
cargo build --release

# Executar diretamente em modo release
cargo run --release

# Rodar todos os 24 testes unitários e de integração
cargo test

# Análise estática estrita (0 avisos)
cargo clippy --all-targets -- -D warnings

# Gerar documentação técnica Rustdoc localmente
cargo doc --no-deps --open
```

---

## Estrutura do Repositório

```text
Burn/
├── .vscode/                             # Tasks, debug e extensões recomendadas do VS Code
├── docs/
│   ├── assets/                          # Capturas reais do aplicativo exibidas neste README
│   ├── ARQUITETURA.md                   # Arquitetura técnica, concorrência e cache BURN v1
│   ├── GUIA-DO-USUARIO.md               # Guia rápido ilustrado para usuários finais
│   ├── POP-001-OPERACAO-BURN.md         # Procedimento Operacional Padrão (POP-TI-001 v1.1)
│   └── VERSIONAMENTO.md                 # Política de SemVer, Conventional Commits e Releases
├── src/
│   ├── main.rs                          # Ponto de entrada burn.exe (sem console em release)
│   ├── lib.rs                           # Raiz da biblioteca interna
│   ├── model.rs                         # FileEntry, FileCategory, DateFilter, ViewMode, PinnedItem
│   ├── config.rs                        # Preferências, favoritos e histórico em config.json
│   ├── drives.rs                        # Detecção nativa de unidades Windows (Win32 API)
│   ├── cache.rs                         # Cache binário atômico (BURN v1)
│   ├── indexer.rs                       # Varredura multi-thread paralela com streaming
│   ├── query.rs                         # Parser de consultas avançadas e operadores
│   ├── search.rs                        # Motor de busca paralela, ranking e destaque Unicode
│   ├── content_search.rs                # Busca paralela dentro do conteúdo (modo Grep)
│   ├── export.rs                        # Exportação CSV (UTF-8 BOM / Excel) e TXT
│   ├── actions.rs                       # Shell Windows: Abrir, Explorer, VS Code e Terminal
│   ├── format.rs                        # Formatação PT-BR, prévia UTF-8 e miniaturas de imagem
│   └── ui/
│       ├── mod.rs                       # Loop principal eframe::App e atalhos globais
│       ├── theme.rs                     # Paletas Escuro/Claro e destaque de texto
│       ├── search_bar.rs                # Barra de busca, histórico, Grep, favoritos e filtros
│       ├── results_list.rs              # Lista Detalhada e Tabela Compacta com menu de contexto
│       ├── inspector.rs                 # Painel lateral de metadados, imagens e prévia texto
│       └── settings_modal.rs            # Janela modal de Configurações
├── tests/
│   └── search_integration.rs            # Teste E2E: Index -> Cache -> Busca -> Grep -> CSV
├── build.rs                             # Suporte automático ao link GNU autocontido no Windows
├── Cargo.toml / Cargo.lock              # Manifesto Rust e lockfile reproduzível
├── CHANGELOG.md                         # Histórico completo de versões
├── CONTRIBUTING.md                      # Padrões de contribuição e Conventional Commits
└── LICENSE                              # Licença MIT
```

---

## Documentação Técnica e POP

- [POP-TI-001 — Procedimento Operacional Padrão (v1.1)](docs/POP-001-OPERACAO-BURN.md)
- [Arquitetura Técnica](docs/ARQUITETURA.md)
- [Guia do Usuário](docs/GUIA-DO-USUARIO.md)
- [Política de Versionamento e Releases](docs/VERSIONAMENTO.md)
- [Histórico de Versões (CHANGELOG)](CHANGELOG.md)
- [Guia de Contribuição](CONTRIBUTING.md)

---

## Licença

Distribuído sob a licença **MIT**. Consulte o arquivo [LICENSE](LICENSE) para mais detalhes.
