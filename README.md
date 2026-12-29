# Burn — Busca Instantânea de Arquivos no Windows

![Linguagem: Rust](https://img.shields.io/badge/Linguagem-Rust%20100%25-orange?style=flat-square)
![Plataforma: Windows](https://img.shields.io/badge/Plataforma-Windows%2010%2F11%20(.exe)-0078D6?style=flat-square)
![Versão: 1.1.0](https://img.shields.io/badge/Vers%C3%A3o-1.1.0-brightgreen?style=flat-square)
![Licença: MIT](https://img.shields.io/badge/Licen%C3%A7a-MIT-blue?style=flat-square)

**Burn** é um aplicativo nativo para Windows (`burn.exe`), desenvolvido **exclusivamente em Rust**, projetado para localizar qualquer arquivo ou pasta em discos locais (`C:\`, `D:\`, `A:\`, etc.) e unidades de rede (`U:\`) de forma **extremamente rápida** e com **alta visibilidade visual**.

Sem Electron, sem WebView, sem runtime externo: um único executável `.exe` leve, responsivo a 60 FPS e pronto para uso corporativo ou pessoal.

---

## Principais Recursos

- **Busca em Tempo Real (sub-10 ms):** Filtragem paralela com `rayon` sobre centenas de milhares de registros em memória, com ranking inteligente (match exato > prefixo > fronteira de palavra > substring > caminho > busca difusa).
- **Alta Visibilidade Visual:**
  - Destaque colorido exato dos caracteres pesquisados no nome do arquivo e no caminho completo (100% seguro para acentuação em português).
  - Badges coloridos por categoria/extensão (`PDF`, `XLSX`, `DOCX`, `DIR`, `IMG`, `EXE`, `ZIP`, `COD`).
  - Alternância entre **Modo Lista Detalhada (2 linhas)** e **Modo Tabela Compacta (colunas alinhadas)**, ambos virtualizados a 60 FPS.
  - Painel lateral de **Detalhes, Prévia Visual de Imagens (`PNG`, `JPG`, `WEBP`, `BMP`, `GIF`, `ICO`) e Prévia Instantânea UTF-8** para texto, código, logs, SQL, JSON e CSV.
  - **Histórico de Buscas Recentes** (últimas 15 consultas) e barra expansível de **★ Favoritos / Itens Fixados**.
  - Alternância entre **Tema Escuro (padrão)** e **Tema Claro**.
- **Ferramentas Extras de Produtividade:**
  - **Busca Dentro do Conteúdo (Modo Grep):** pesquisa paralela multi-thread dentro de arquivos `.txt`, `.sql`, `.csv`, `.log`, `.json`, `.md` e código-fonte com exibição do número da linha e trecho encontrado.
  - **Filtro Rápido por Data de Modificação:** `Hoje`, `Últimos 7 dias`, `Últimos 30 dias` e `Este ano` (na barra ou via `data:hoje`, `data:7d`, `data:30d`, `data:ano`).
  - **Exportação em 1 Clique:** exporta os resultados filtrados para **CSV (UTF-8 com BOM para Excel PT-BR)** ou **TXT**.
  - **Menu de Contexto Completo (Botão Direito):** Abrir, Explorer, Pasta Pai, **Abrir no VS Code**, **Abrir Terminal na Pasta**, Copiar Caminho, Copiar Nome, Copiar Pasta e **★ Fixar nos Favoritos**.
  - **Janela de Configurações na Interface:** adicione/remova pastas extras para indexação, gerencie pastas excluídas, ajuste limites e limpe histórico/cache sem editar JSON manualmente.
- **Indexação Paralela com Streaming + Cache Binário:**
  - Detecta automaticamente todas as unidades do Windows via Win32 API (`GetLogicalDrives` / `GetDriveTypeW`).
  - Indexa todos os discos locais em paralelo e envia lotes em tempo real para a tela (você já pesquisa antes mesmo de terminar).
  - Persiste um cache binário compacto (`%LOCALAPPDATA%\Burn\index_cache.bin`, formato `BURN v1`) que recarrega o índice instantaneamente nas aberturas seguintes enquanto atualiza em segundo plano.
  - Permite habilitar/desabilitar unidades (incluindo unidades de rede mapeadas como `U:\`) com 1 clique.
- **Integração Direta com o Windows:**
  - Abrir arquivo no programa padrão (`Enter` ou duplo clique).
  - Revelar e selecionar o arquivo diretamente no Windows Explorer (`Ctrl+Enter` ou botão **Pasta**).
  - Copiar o caminho completo para a área de transferência (`Ctrl+Shift+C` ou botão **Copiar**).

---

## Sintaxe de Busca Inteligente

Você pode digitar palavras livres ou combinar filtros avançados na barra de busca:

| Consulta de Exemplo | O que encontra |
|---|---|
| `relatorio 2026` | Itens que contenham **ambos** os termos em qualquer ordem |
| `"relatorio anual"` | Frase exata com espaço |
| `ext:pdf` ou `*.pdf` | Apenas arquivos `.pdf` |
| `ext:pdf,docx,xlsx` | Arquivos `.pdf`, `.docx` **ou** `.xlsx` |
| `d:` ou `drive:d` | Apenas itens localizados na unidade `D:\` |
| `dir:` ou `pasta:` | Apenas pastas (diretórios) |
| `file:` ou `arquivo:` | Apenas arquivos |
| `path:financeiro` | Itens cujo caminho completo contenha `financeiro` |
| `>10mb` / `<500kb` | Arquivos maiores que 10 MB ou menores que 500 KB |
| `data:hoje` / `data:7d` / `data:30d` / `data:ano` | Filtra pela data da última modificação |
| `conteudo:"SELECT *"` ou botão **Conteúdo** | Pesquisa texto **dentro** de arquivos de texto/código/SQL/LOG |
| `rf26` | Busca difusa (encontra `relatorio_financeiro_2026.xlsx`) |
| `relatorio d: ext:xlsx data:7d >1mb` | Combinação de todos os filtros simultaneamente |

---

## Atalhos de Teclado

| Atalho | Ação |
|---|---|
| `Ctrl + F` ou `Ctrl + K` | Focar na barra de busca |
| `Esc` | Limpar a busca atual |
| `↑` / `↓` | Navegar pelos resultados |
| `Enter` | Abrir o arquivo ou pasta selecionada |
| `Ctrl + Enter` | Mostrar e selecionar o item no Windows Explorer |
| `Ctrl + Shift + C` | Copiar o caminho completo do item selecionado |
| `F5` | Forçar reindexação das unidades ativas |

---

## Arquitetura em Visão Geral

```mermaid
flowchart LR
    WIN["Win32 API\n(GetLogicalDrives / GetDriveTypeW)"] --> IDX["Indexador Paralelo\n(rayon ThreadPool)"]
    IDX -- "Lotes em Streaming (mpsc)" --> MEM["Índice em Memória\n(Vec<FileEntry>)"]
    CACHE[("Cache Binário\nindex_cache.bin")] <--> MEM
    Q["Barra de Busca\n(ParsedQuery)"] --> ENG["Motor de Busca Paralela\n(Ranking + Highlight)"]
    MEM --> ENG
    ENG --> UI["Interface Nativa egui/eframe\n(Lista 60 FPS + Inspector)"]
    UI --> SHELL["Windows Shell\n(Abrir / Explorer /select)"]
```

Para detalhes completos da arquitetura interna, consulte [docs/ARQUITETURA.md](docs/ARQUITETURA.md).

---

## Estrutura do Projeto

```text
Burn/
├── .vscode/                     # Tasks, debug e configurações recomendadas do VS Code
├── docs/
│   ├── ARQUITETURA.md           # Arquitetura técnica, fluxos e formato do cache binário
│   ├── GUIA-DO-USUARIO.md       # Manual ilustrado para uso diário
│   ├── POP-001-OPERACAO-BURN.md # Procedimento Operacional Padrão (POP) formal
│   └── VERSIONAMENTO.md         # Política de SemVer, Conventional Commits e Releases
├── src/
│   ├── main.rs                  # Ponto de entrada do executável burn.exe (sem console em release)
│   ├── lib.rs                   # Raiz da biblioteca interna
│   ├── model.rs                 # Estruturas FileEntry, FileCategory, DriveInfo, SortOrder
│   ├── config.rs                # Preferências persistentes (%LOCALAPPDATA%\Burn\config.json)
│   ├── drives.rs                # Detecção nativa de unidades Windows via windows-sys
│   ├── cache.rs                 # Serialização/desserialização binária atômica (BURN v1)
│   ├── indexer.rs               # Varredura multi-thread paralela com streaming e cancelamento
│   ├── query.rs                 # Parser de consultas avançadas e operadores
│   ├── search.rs                # Motor de busca paralela, ranking e máscara Unicode de destaque
│   ├── content_search.rs        # Busca paralela dentro do conteúdo de arquivos (modo Grep)
│   ├── export.rs                # Exportação de resultados para CSV (Excel PT-BR) e TXT
│   ├── actions.rs               # Ações do Windows Shell (abrir, Explorer, VS Code, Terminal)
│   ├── format.rs                # Formatação PT-BR, prévia UTF-8 e miniatura de imagens
│   └── ui/
│       ├── mod.rs               # Loop principal da aplicação eframe::App e atalhos
│       ├── theme.rs             # Paletas Escuro/Claro e construtor de texto destacado
│       ├── search_bar.rs        # Cabeçalho, barra de busca, histórico, Grep, favoritos e filtros
│       ├── results_list.rs      # Lista Detalhada e Tabela Compacta com menu de contexto
│       ├── inspector.rs         # Painel lateral de metadados, prévia de imagens e texto
│       └── settings_modal.rs    # Janela modal de Configurações (pastas extras/excluídas)
├── tests/
│   └── search_integration.rs    # Teste de integração ponta a ponta (Index -> Cache -> Busca)
├── Cargo.toml                   # Manifesto Rust e otimizações LTO de release
├── CHANGELOG.md                 # Histórico de versões
├── CONTRIBUTING.md              # Diretrizes de contribuição
└── LICENSE                      # Licença MIT
```

---

## Como Compilar e Gerar o `burn.exe` (VS Code ou Terminal)

### Pré-requisitos
- **Windows 10 ou 11 (64 bits)**
- **Toolchain Rust >= 1.80** (`rustup`, `rustc`, `cargo`) — disponível em [rustup.rs](https://rustup.rs/)
- **VS Code** com a extensão `rust-analyzer` (listada automaticamente em `.vscode/extensions.json`)

### Opção 1 — Pelo VS Code (Recomendado)
1. Abra a pasta `Burn` no VS Code.
2. Aceite a instalação das extensões recomendadas (`rust-analyzer`, `Even Better TOML`).
3. Pressione `Ctrl + Shift + B` para executar a task padrão **Burn: Build Release (.exe)**.
4. O executável otimizado será gerado em:
   ```text
   target\release\burn.exe
   ```

### Opção 2 — Pelo Terminal (PowerShell)

```powershell
# Compilar o executável final otimizado (.exe)
cargo build --release

# Executar diretamente em modo release
cargo run --release

# Rodar todos os testes unitários e de integração
cargo test

# Verificar qualidade estática com Clippy
cargo clippy --all-targets -- -D warnings

# Gerar documentação técnica Rustdoc localmente
cargo doc --no-deps --open
```

---

## Documentação Completa

- [POP-001 — Procedimento Operacional Padrão](docs/POP-001-OPERACAO-BURN.md)
- [Arquitetura Técnica](docs/ARQUITETURA.md)
- [Guia do Usuário](docs/GUIA-DO-USUARIO.md)
- [Política de Versionamento e Releases](docs/VERSIONAMENTO.md)
- [Changelog](CHANGELOG.md)
- [Guia de Contribuição](CONTRIBUTING.md)

---

## Licença

Distribuído sob a licença **MIT**. Consulte o arquivo [LICENSE](LICENSE) para mais informações.
