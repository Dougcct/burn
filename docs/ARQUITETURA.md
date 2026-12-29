# Arquitetura Técnica — Burn

Este documento descreve a arquitetura interna do aplicativo **Burn** (`burn.exe`), suas decisões de desempenho, modelo de concorrência, formato de cache binário e algoritmo de busca.

---

## 1. Visão Arquitetural em Camadas

O Burn foi estruturado como uma biblioteca interna (`src/lib.rs`) consumida pelo binário desktop (`src/main.rs`). Essa separação garante testabilidade total das regras de negócio sem depender de janela gráfica.

```mermaid
flowchart TB
    subgraph Presentation["Camada de Apresentação (src/ui/)"]
        MAIN["main.rs\n(Viewport + Ícone RGBA)"]
        APP["ui/mod.rs\n(BurnApp / eframe::App)"]
        SB["ui/search_bar.rs"]
        RL["ui/results_list.rs\n(ScrollArea Virtualizado)"]
        INSP["ui/inspector.rs\n(Metadados + Prévia Imagem/Texto)"]
        CFG_UI["ui/settings_modal.rs\n(Modal de Configurações)"]
        TH["ui/theme.rs\n(Paletas + LayoutJob)"]
    end

    subgraph Engine["Núcleo de Busca e Indexação"]
        QP["query.rs\n(Parser de Operadores)"]
        SE["search.rs\n(Busca Paralela + Data + Ranking)"]
        CS["content_search.rs\n(Grep Paralelo de Conteúdo)"]
        IDX["indexer.rs\n(ThreadPool + Streaming)"]
        MOD["model.rs\n(FileEntry Compacto)"]
    end

    subgraph Platform["Integração Windows & Persistência"]
        DRV["drives.rs\n(Win32 GetLogicalDrives)"]
        ACT["actions.rs\n(Shell / Explorer / VS Code / Terminal)"]
        EXP["export.rs\n(Exportação CSV BOM / TXT)"]
        CACHE["cache.rs\n(Formato Binário BURN v1)"]
        CFG["config.rs\n(config.json + Favoritos/Histórico)"]
    end

    MAIN --> APP
    APP --> SB
    APP --> RL
    APP --> INSP
    RL --> TH
    APP --> QP
    QP --> SE
    SE --> MOD
    APP --> IDX
    IDX --> MOD
    APP --> DRV
    APP --> ACT
    APP --> CACHE
    APP --> CFG
```

---

## 2. Modelo de Concorrência e Fluidez (60 FPS)

Para impedir qualquer congelamento da interface gráfica mesmo durante a varredura de milhões de arquivos:

1. **Thread Principal (UI):** Executa exclusivamente o loop do `eframe::App::update`. Nunca realiza varredura recursiva de disco nem gravação síncrona de cache.
2. **Thread Coordenadora + `rayon::ThreadPool` (`indexer.rs`):**
   - Limita o paralelismo a `clamp(núcleos_disponíveis, 2, 8)` para saturar SSDs NVMe/SATA sem degradar a responsividade geral do Windows.
   - Envia lotes (`IndexEvent::Batch`) de **1.500 itens** por canal `std::sync::mpsc`.
   - Suporta cancelamento imediato via `Arc<AtomicBool>`.
3. **Double-Buffering (`staging_entries`):**
   - Se o cache binário existir na abertura, os dados são carregados instantaneamente em `entries` e ficam pesquisáveis em milissegundos.
   - A reindexação automática em segundo plano preenche `staging_entries` e faz a troca atômica ao concluir, sem interromper a busca do usuário.
4. **Persistência Assíncrona de Cache:** Ao concluir uma indexação, `save_cache_async` dispara uma thread dedicada com escrita atômica via `.bin.tmp` + `rename`.

---

## 3. Otimização de Memória (`FileEntry`)

Cada item indexado mantém campos pré-normalizados em minúsculas (`name_lower`, `path_lower`, `ext_lower`) e categoria pré-calculada (`FileCategory`):
- Elimina chamadas repetitivas a `to_lowercase()` durante cada tecla digitada.
- Evita reconstrução de caminhos em milhões de comparações.
- No cache em disco (`index_cache.bin`), apenas os campos brutos essenciais são salvos (`is_dir`, `size`, `modified_secs`, `name`, `dir`), reduzindo o tamanho do arquivo em ~50%.

---

## 4. Formato Binário do Cache (`BURN v1`)

Armazenado em `%LOCALAPPDATA%\Burn\index_cache.bin` (Little-Endian):

| Offset / Ordem | Campo | Tipo | Descrição |
|---|---|---|---|
| 1 | `magic` | `[u8; 4]` | Assinatura literal `"BURN"` |
| 2 | `version` | `u8` | Versão do schema (`1`) |
| 3 | `saved_at_secs` | `i64` | Timestamp UNIX UTC da gravação |
| 4 | `entry_count` | `u64` | Quantidade total de registros |
| 5..N | `entry.is_dir` | `u8` | `1` para pasta, `0` para arquivo |
| | `entry.size` | `u64` | Tamanho em bytes |
| | `entry.modified_secs` | `i64` | Timestamp UNIX da modificação |
| | `entry.name` | `u32 + UTF-8` | Comprimento + bytes do nome |
| | `entry.dir` | `u32 + UTF-8` | Comprimento + bytes do diretório pai |

---

## 5. Motor de Busca, Ranking e Destaque Visual

### 5.1 Paralelismo Adaptativo
- Para índices `< 15.000` entradas: iteração sequencial (evita overhead de sincronização de threads).
- Para índices `>= 15.000` entradas: iteração paralela via `rayon::par_iter()`.

### 5.2 Pontuação de Relevância (`score_token`)

| Tipo de Correspondência | Pontuação Base | Observação |
|---|---|---|
| Nome exato (`name == token`) | `+10.000` | Prioridade máxima |
| Nome exato sem extensão (`stem == token`) | `+8.500` | Ideal para buscar sem digitar `.pdf`/`.xlsx` |
| Prefixo (`name.starts_with(token)`) | `+5.000` | Penalidade leve para nomes mais longos |
| Substring em fronteira de palavra (`_`, `-`, espaço, `.`) | `+3.600` | Destaca termos separados corretamente |
| Substring no meio do nome | `+2.400` | Quanto mais à esquerda, maior a nota |
| Substring no caminho completo (`dir`) | `+750` | Permite localizar por nome de pasta |
| Subsequência difusa (fuzzy, `>= 2` chars) | `+350+` | Bônus para letras consecutivas |

### 5.3 Destaque Seguro para Unicode
O cálculo de destaque (`compute_highlight_mask`) é executado **apenas para as ~15 a 30 linhas visíveis** na janela atual. Ele gera uma máscara `Vec<bool>` indexada por caractere (`chars()`), garantindo correspondência 1:1 mesmo em nomes com acentos brasileiros (`ç`, `ã`, `é`, `ó`) ou símbolos especiais.

---

## 6. Segurança e Proteção contra Loops no Windows

- **Reparse Points / Junctions:** O indexador inspeciona `FILE_ATTRIBUTE_REPARSE_POINT (0x0400)` via `std::os::windows::fs::MetadataExt` e não entra recursivamente em links simbólicos/junctions, prevenindo ciclos infinitos no NTFS (como `C:\Documents and Settings`).
- **Exclusões Inteligentes Padrão:** Ignora por padrão `$Recycle.Bin`, `System Volume Information`, `Windows\WinSxS`, `node_modules` e `.git` (configurável em `config.json`).
- **Prévia Segura (Texto e Imagem):**
  - A prévia de texto limita a leitura a `16 KB` (`Read::take`) e detecta bytes nulos (`0x00`) nos primeiros 512 bytes para bloquear arquivos binários disfarçados.
  - A prévia de imagens (`PNG`, `JPG`, `WEBP`, `BMP`, `GIF`, `ICO`) recusa arquivos acima de `20 MB` e gera miniaturas redimensionadas em memória (máximo `512×512 px`) antes de enviar à GPU.
  - A busca por conteúdo (`content_search.rs`) limita cada arquivo a `4 MB`, ignora binários e executa em pool `rayon` dedicado com cancelamento cooperativo.
