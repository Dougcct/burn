//! Testes de integracao ponta a ponta do fluxo Indexacao -> Cache -> Busca -> Destaque.

use burn::cache::{load_cache, save_cache};
use burn::indexer::{start_indexing, IndexEvent};
use burn::model::{FileCategory, FileEntry, SortOrder};
use burn::query::ParsedQuery;
use burn::search::{compute_highlight_mask, execute_search, SearchOptions};
use std::env;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn end_to_end_index_cache_and_search_pipeline() {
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
    fs::write(docs_dir.join("notas_reuniao.txt"), b"Ata de reuniao tecnica")
        .expect("falha ao gravar txt de teste");
    fs::write(ignored_dir.join("Relatorio_Ignorado.pdf"), b"nao indexar")
        .expect("falha ao gravar arquivo ignorado");

    // 1. Indexacao paralela respeitando exclusoes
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

    assert!(
        entries
            .iter()
            .any(|e| e.name == "Relatorio_Final_2026.pdf"),
        "PDF de teste deveria ter sido indexado"
    );
    assert!(
        !entries.iter().any(|e| e.name == "Relatorio_Ignorado.pdf"),
        "Arquivo dentro de node_modules deveria ter sido ignorado"
    );

    // 2. Persistencia e recarga via cache binario BURN v1
    let cache_file = base_dir.join("index_cache.bin");
    save_cache(&cache_file, &entries).expect("falha ao gravar cache binario");
    let loaded = load_cache(&cache_file).expect("falha ao recarregar cache binario");
    assert_eq!(loaded.entries.len(), entries.len());

    // 3. Busca filtrada + destaque
    let query = ParsedQuery::parse("relatorio 2026 ext:pdf >1kb");
    let options = SearchOptions {
        category: FileCategory::Document,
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

    let _ = fs::remove_dir_all(&base_dir);
}
