//! Motor assincrono de busca dentro do conteudo de arquivos de texto (modo Grep rapido).
//!
//! Executa varredura paralela com `rayon` em segundo plano sobre os arquivos de
//! texto candidatos (`.txt`, `.sql`, `.csv`, `.log`, `.json`, `.md`, codigo-fonte),
//! transmitindo resultados em tempo real sem travar a interface grafica.

use crate::format::is_previewable_text;
use crate::model::{ContentSnippet, FileEntry};
use rayon::prelude::*;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Instant;

/// Tamanho maximo por arquivo analisado na busca por conteudo (4 MB).
pub const MAX_CONTENT_SCAN_BYTES: u64 = 4 * 1024 * 1024;
/// Limite maximo de resultados simultaneos na busca por conteudo.
const MAX_CONTENT_MATCHES: usize = 500;
const PROGRESS_INTERVAL: usize = 120;

/// Eventos enviados pela thread de busca por conteudo para a UI.
#[derive(Debug)]
pub enum ContentSearchEvent {
    /// Um arquivo candidato contem o termo pesquisado.
    Found {
        entry_index: usize,
        snippet: ContentSnippet,
    },
    /// Atualizacao de progresso durante a varredura.
    Progress { scanned: usize, total: usize },
    /// Conclusao da varredura de conteudo.
    Finished {
        matched: usize,
        scanned: usize,
        elapsed_ms: u128,
        cancelled: bool,
    },
}

/// Controlador da tarefa de busca por conteudo em segundo plano.
pub struct ContentSearchHandle {
    cancel_flag: Arc<AtomicBool>,
    /// Canal receptor consumido no loop da GUI.
    pub receiver: mpsc::Receiver<ContentSearchEvent>,
}

impl ContentSearchHandle {
    /// Cancela imediatamente a varredura de conteudo em andamento.
    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }
}

/// Inicia busca paralela de `needle` dentro do conteudo dos indices candidatos informados.
pub fn start_content_search(
    entries: &[FileEntry],
    candidate_indices: &[usize],
    needle: String,
) -> ContentSearchHandle {
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let cancel_worker = Arc::clone(&cancel_flag);
    let (tx, rx) = mpsc::channel();

    // Seleciona apenas arquivos de texto com tamanho dentro do limite seguro.
    let jobs: Vec<(usize, PathBuf)> = candidate_indices
        .iter()
        .filter_map(|&idx| {
            let entry = entries.get(idx)?;
            if entry.is_dir
                || entry.size == 0
                || entry.size > MAX_CONTENT_SCAN_BYTES
                || !is_previewable_text(&entry.ext_lower)
            {
                return None;
            }
            Some((idx, PathBuf::from(entry.full_path())))
        })
        .collect();

    let needle_lower = needle.to_lowercase();

    thread::spawn(move || {
        let start = Instant::now();
        let total = jobs.len();
        let scanned = Arc::new(AtomicUsize::new(0));
        let matched = Arc::new(AtomicUsize::new(0));

        let threads = thread::available_parallelism()
            .map(|n| n.get().clamp(2, 6))
            .unwrap_or(4);

        if let Ok(pool) = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("burn-grep-{i}"))
            .build()
        {
            pool.install(|| {
                jobs.par_iter().for_each_with(tx.clone(), |local_tx, (idx, path)| {
                    if cancel_worker.load(Ordering::Relaxed)
                        || matched.load(Ordering::Relaxed) >= MAX_CONTENT_MATCHES
                    {
                        return;
                    }

                    let done = scanned.fetch_add(1, Ordering::Relaxed) + 1;
                    if done % PROGRESS_INTERVAL == 0 {
                        let _ = local_tx.send(ContentSearchEvent::Progress {
                            scanned: done,
                            total,
                        });
                    }

                    if let Some(snippet) = search_file_content(path, &needle_lower) {
                        if matched.fetch_add(1, Ordering::Relaxed) < MAX_CONTENT_MATCHES {
                            let _ = local_tx.send(ContentSearchEvent::Found {
                                entry_index: *idx,
                                snippet,
                            });
                        }
                    }
                });
            });
        }

        let _ = tx.send(ContentSearchEvent::Finished {
            matched: matched.load(Ordering::Relaxed).min(MAX_CONTENT_MATCHES),
            scanned: scanned.load(Ordering::Relaxed),
            elapsed_ms: start.elapsed().as_millis(),
            cancelled: cancel_worker.load(Ordering::Relaxed),
        });
    });

    ContentSearchHandle {
        cancel_flag,
        receiver: rx,
    }
}

/// Procura `needle_lower` (ja em minusculas) dentro de um unico arquivo de texto.
///
/// Retorna a primeira linha encontrada com trecho resumido e o total de linhas com ocorrencia.
pub fn search_file_content(path: &Path, needle_lower: &str) -> Option<ContentSnippet> {
    if needle_lower.is_empty() {
        return None;
    }

    let file = File::open(path).ok()?;
    let mut buf = Vec::new();
    file.take(MAX_CONTENT_SCAN_BYTES)
        .read_to_end(&mut buf)
        .ok()?;

    // Rejeita arquivos binarios contendo byte NUL no cabecalho.
    if buf.iter().take(512).any(|&b| b == 0) {
        return None;
    }

    let content = String::from_utf8_lossy(&buf);
    let mut first_line: Option<(usize, String)> = None;
    let mut match_count: usize = 0;

    for (zero_idx, line) in content.lines().enumerate() {
        if line.to_lowercase().contains(needle_lower) {
            match_count += 1;
            if first_line.is_none() {
                let clean = summarize_line(line, 140);
                first_line = Some((zero_idx + 1, clean));
            }
        }
    }

    let (line_number, snippet) = first_line?;
    Some(ContentSnippet {
        line_number,
        snippet,
        match_count,
    })
}

fn summarize_line(line: &str, max_chars: usize) -> String {
    let trimmed = line.trim();
    let mut out = String::new();
    for (i, ch) in trimmed.chars().enumerate() {
        if i >= max_chars {
            out.push_str("...");
            break;
        }
        if ch == '\t' {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs;

    #[test]
    fn finds_case_insensitive_matches_with_line_number_and_count() {
        let path = env::temp_dir().join("burn_test_content_grep.sql");
        fs::write(
            &path,
            "CREATE TABLE clientes (id INT);\nSELECT nome, email FROM clientes WHERE ativo = 1;\n-- segunda ocorrencia CLIENTES\n",
        )
        .expect("falha ao criar arquivo de teste");

        let found = search_file_content(&path, "clientes").expect("deveria localizar termo");
        assert_eq!(found.line_number, 1);
        assert_eq!(found.match_count, 3);
        assert!(found.snippet.contains("CREATE TABLE clientes"));

        assert!(search_file_content(&path, "inexistente").is_none());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn ignores_binary_files_with_nul_bytes() {
        let path = env::temp_dir().join("burn_test_binary_grep.txt");
        fs::write(&path, b"header\x00texto_secreto").expect("falha ao gravar binario");
        assert!(search_file_content(&path, "texto_secreto").is_none());
        let _ = fs::remove_file(&path);
    }
}
