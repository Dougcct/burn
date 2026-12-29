//! Testes de integração ponta a ponta do fluxo:
//! Indexação -> Cache -> Busca -> Filtro de Data -> Busca por Conteúdo (Grep) -> Exportação CSV/TXT.

use burn::cache::{load_cache, save_cache};
use burn::content_search::{start_content_search, ContentSearchEvent};
use burn::export::{export_results_to_path, ExportFormat};
use burn::indexer::{start_indexing, IndexEvent};
use burn::model::{DateFilter, FileCategory, FileEntry, SortOrder};
use burn::query::ParsedQuery;
use burn::search::{compute_highlight_mask, execute_search, SearchOptions};
use std::env;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn end_to_end_index_cache_search_grep_and_export_pipeline() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let base_dir = env::temp_dir().join(format!("burn_e2e_test_{unique}"));
    let docs_dir = base_dir.join("Documentos");
    let ignored_dir = base_dir.join("node_modules");

    fs::create_dir_all(&docs_dir).expect("falha ao criar pasta de teste");
    fs::create_dir_all(&ignored_dir).expect("falha ao criar pasta ignorada");

    fs::write(docs_dir.join("Relatorio_Final_2026.pdf"), vec![b'A'; 4096])
        .expect("falha ao gravar pdf de teste");
    fs::write(
        docs_dir.join("consulta_faturamento.sql"),
        b"SELECT id, valor FROM faturamento_mensal WHERE ano = 2026;\n",
    )
    .expect("falha ao gravar sql de teste");
    fs::write(ignored_dir.join("Relatorio_Ignorado.pdf"), b"nao indexar")
        .expect("falha ao gravar arquivo ignorado");

    // 1. Indexação paralela respeitando exclusões
    let handle = start_indexing(
        vec![base_dir.clone()],
        vec!["node_modules".to_string()],
        true,
    );

    let mut entries: Vec<FileEntry> = Vec::new();
    while let Ok(event) = handle.receiver.recv() {
        match event {
            IndexEvent::Batch(batch) => entries.extend(batch),
            IndexEvent::Progress { .. } => {}
            IndexEvent::Finished { cancelled, .. } => {
                assert!(!cancelled);
                break;
            }
        }
    }

    assert!(entries.iter().any(|e| e.name == "Relatorio_Final_2026.pdf"));
    assert!(entries.iter().any(|e| e.name == "consulta_faturamento.sql"));
    assert!(!entries.iter().any(|e| e.name == "Relatorio_Ignorado.pdf"));

    // 2. Persistência e recarga via cache binário BURN v1
    let cache_file = base_dir.join("index_cache.bin");
    save_cache(&cache_file, &entries).expect("falha ao gravar cache binário");
    let loaded = load_cache(&cache_file).expect("falha ao recarregar cache binário");
    assert_eq!(loaded.entries.len(), entries.len());

    // 3. Busca filtrada + data + destaque
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let query = ParsedQuery::parse("relatorio 2026 ext:pdf >1kb data:hoje");
    let options = SearchOptions {
        category: FileCategory::Document,
        date_filter: DateFilter::Any,
        now_secs,
        enabled_drives: Vec::new(),
        sort: SortOrder::Relevance,
        max_results: 50,
    };
    let response = execute_search(&loaded.entries, &query, &options);
    assert_eq!(response.total_matched, 1);

    let top = &loaded.entries[response.matches[0].entry_index];
    assert_eq!(top.name, "Relatorio_Final_2026.pdf");

    let mask = compute_highlight_mask(&top.name, &query.tokens);
    let highlighted: String = top
        .name
        .chars()
        .zip(mask.iter())
        .filter_map(|(c, &on)| on.then_some(c))
        .collect();
    assert_eq!(highlighted, "Relatorio2026");

    // 4. Busca dentro do conteúdo (modo Grep)
    let all_indices: Vec<usize> = (0..loaded.entries.len()).collect();
    let grep = start_content_search(&loaded.entries, &all_indices, "faturamento_mensal".into());
    let mut grep_hits = Vec::new();
    while let Ok(ev) = grep.receiver.recv() {
        match ev {
            ContentSearchEvent::Found {
                entry_index,
                snippet,
            } => grep_hits.push((entry_index, snippet)),
            ContentSearchEvent::Progress { .. } => {}
            ContentSearchEvent::Finished { cancelled, .. } => {
                assert!(!cancelled);
                break;
            }
        }
    }
    assert_eq!(grep_hits.len(), 1);
    assert_eq!(
        loaded.entries[grep_hits[0].0].name,
        "consulta_faturamento.sql"
    );
    assert_eq!(grep_hits[0].1.line_number, 1);

    // 5. Exportação CSV e TXT
    let csv_out = base_dir.join("saida.csv");
    export_results_to_path(
        &csv_out,
        &loaded.entries,
        &response.matches,
        "relatorio",
        ExportFormat::Csv,
    )
    .expect("falha ao exportar CSV");
    assert!(fs::read(&csv_out).unwrap().starts_with(b"\xEF\xBB\xBF"));

    let _ = fs::remove_dir_all(&base_dir);
}
