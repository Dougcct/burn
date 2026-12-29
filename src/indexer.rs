//! Indexador paralelo multi-thread para sistemas de arquivos Windows.
//!
//! Percorre todas as unidades habilitadas em paralelo utilizando um pool
//! dedicado do `rayon` e envia lotes (`IndexEvent::Batch`) em tempo real para
//! a interface grafica, permitindo pesquisar arquivos antes mesmo da conclusao
//! total da varredura.

use crate::model::FileEntry;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Instant, UNIX_EPOCH};

const BATCH_SIZE: usize = 1_500;
const PROGRESS_DIR_INTERVAL: usize = 300;

#[cfg(target_os = "windows")]
const FILE_ATTRIBUTE_HIDDEN: u32 = 0x0002;
#[cfg(target_os = "windows")]
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x0004;
#[cfg(target_os = "windows")]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

/// Eventos emitidos de forma assincrona durante a indexacao.
#[derive(Debug)]
pub enum IndexEvent {
    /// Novo lote de arquivos e pastas descobertos.
    Batch(Vec<FileEntry>),
    /// Atualizacao periodica de progresso.
    Progress {
        /// Total de diretorios percorridos ate o momento.
        scanned_dirs: usize,
        /// Total de arquivos e pastas indexados ate o momento.
        indexed_entries: usize,
        /// Unidade atualmente em processamento.
        current_drive: char,
    },
    /// Conclusao (normal ou cancelada) da tarefa de indexacao.
    Finished {
        /// Total final de entradas coletadas.
        total_entries: usize,
        /// Tempo total gasto em milissegundos.
        elapsed_ms: u128,
        /// Indica se o processo foi interrompido antes do termino.
        cancelled: bool,
    },
}

/// Controlador de uma indexacao em execucao em segundo plano.
pub struct IndexerHandle {
    cancel_flag: Arc<AtomicBool>,
    /// Canal receptor de eventos consumido pelo loop principal da GUI.
    pub receiver: mpsc::Receiver<IndexEvent>,
}

impl IndexerHandle {
    /// Sinaliza cancelamento cooperativo da indexacao em andamento.
    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }
}

/// Inicia a varredura paralela dos diretorios raiz informados em uma thread dedicada.
pub fn start_indexing(
    roots: Vec<PathBuf>,
    excluded_dirs: Vec<String>,
    include_hidden: bool,
) -> IndexerHandle {
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let cancel_worker = Arc::clone(&cancel_flag);
    let (tx, rx) = mpsc::channel();

    let excluded_lower: Arc<Vec<String>> = Arc::new(
        excluded_dirs
            .into_iter()
            .map(|s| s.to_lowercase().replace('/', "\\"))
            .collect(),
    );

    thread::spawn(move || {
        let start = Instant::now();
        let scanned_dirs = Arc::new(AtomicUsize::new(0));
        let indexed_entries = Arc::new(AtomicUsize::new(0));

        let threads = thread::available_parallelism()
            .map(|n| n.get().clamp(2, 8))
            .unwrap_or(4);

        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|idx| format!("burn-indexer-{idx}"))
            .build();

        if let Ok(pool) = pool {
            for root in roots {
                if cancel_worker.load(Ordering::Relaxed) {
                    break;
                }
                let drive_letter = root
                    .to_string_lossy()
                    .chars()
                    .next()
                    .unwrap_or('/')
                    .to_ascii_uppercase();

                let ctx = Arc::new(WalkContext {
                    cancel: Arc::clone(&cancel_worker),
                    excluded: Arc::clone(&excluded_lower),
                    scanned_dirs: Arc::clone(&scanned_dirs),
                    indexed_entries: Arc::clone(&indexed_entries),
                    include_hidden,
                    drive_letter,
                });

                let root_tx = tx.clone();
                pool.scope(|scope| {
                    walk_dir(root, scope, ctx, root_tx);
                });
            }
        }

        let cancelled = cancel_worker.load(Ordering::Relaxed);
        let total_entries = indexed_entries.load(Ordering::Relaxed);
        let _ = tx.send(IndexEvent::Finished {
            total_entries,
            elapsed_ms: start.elapsed().as_millis(),
            cancelled,
        });
    });

    IndexerHandle {
        cancel_flag,
        receiver: rx,
    }
}

struct WalkContext {
    cancel: Arc<AtomicBool>,
    excluded: Arc<Vec<String>>,
    scanned_dirs: Arc<AtomicUsize>,
    indexed_entries: Arc<AtomicUsize>,
    include_hidden: bool,
    drive_letter: char,
}

fn walk_dir<'scope>(
    dir: PathBuf,
    scope: &rayon::Scope<'scope>,
    ctx: Arc<WalkContext>,
    tx: mpsc::Sender<IndexEvent>,
) {
    if ctx.cancel.load(Ordering::Relaxed) {
        return;
    }

    let read_dir = match fs::read_dir(&dir) {
        Ok(rd) => rd,
        Err(_) => return,
    };

    let dirs_now = ctx.scanned_dirs.fetch_add(1, Ordering::Relaxed) + 1;
    if dirs_now % PROGRESS_DIR_INTERVAL == 0 {
        let _ = tx.send(IndexEvent::Progress {
            scanned_dirs: dirs_now,
            indexed_entries: ctx.indexed_entries.load(Ordering::Relaxed),
            current_drive: ctx.drive_letter,
        });
    }

    let dir_str = dir.to_string_lossy().into_owned();
    let mut batch: Vec<FileEntry> = Vec::with_capacity(128);
    let mut subdirs: Vec<PathBuf> = Vec::new();

    for entry_res in read_dir {
        if ctx.cancel.load(Ordering::Relaxed) {
            return;
        }
        let entry = match entry_res {
            Ok(e) => e,
            Err(_) => continue,
        };

        let file_name = entry.file_name().to_string_lossy().into_owned();
        let entry_path = entry.path();

        let metadata = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };

        if should_skip_by_attributes(&metadata, ctx.include_hidden) {
            continue;
        }

        let is_dir = metadata.is_dir();

        if is_dir && is_excluded(&entry_path, &file_name, &ctx.excluded) {
            continue;
        }

        let size = if is_dir { 0 } else { metadata.len() };
        let modified_secs = metadata
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        batch.push(FileEntry::from_parts(
            file_name,
            dir_str.clone(),
            size,
            modified_secs,
            is_dir,
        ));

        if batch.len() >= BATCH_SIZE {
            ctx.indexed_entries
                .fetch_add(batch.len(), Ordering::Relaxed);
            let _ = tx.send(IndexEvent::Batch(std::mem::take(&mut batch)));
        }

        if is_dir && !is_reparse_point(&metadata) {
            subdirs.push(entry_path);
        }
    }

    if !batch.is_empty() {
        ctx.indexed_entries
            .fetch_add(batch.len(), Ordering::Relaxed);
        let _ = tx.send(IndexEvent::Batch(batch));
    }

    for subdir in subdirs {
        if ctx.cancel.load(Ordering::Relaxed) {
            break;
        }
        let child_ctx = Arc::clone(&ctx);
        let child_tx = tx.clone();
        scope.spawn(move |s| {
            walk_dir(subdir, s, child_ctx, child_tx);
        });
    }
}

fn is_excluded(path: &Path, name: &str, excluded_lower: &[String]) -> bool {
    let name_lower = name.to_lowercase();
    let path_lower = path.to_string_lossy().to_lowercase();
    excluded_lower.iter().any(|rule| {
        if rule.contains('\\') {
            path_lower.contains(rule.as_str())
        } else {
            name_lower == *rule
        }
    })
}

#[cfg(target_os = "windows")]
fn should_skip_by_attributes(metadata: &fs::Metadata, include_hidden: bool) -> bool {
    use std::os::windows::fs::MetadataExt;
    if include_hidden {
        return false;
    }
    let attrs = metadata.file_attributes();
    (attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM)) != 0
}

#[cfg(not(target_os = "windows"))]
fn should_skip_by_attributes(_metadata: &fs::Metadata, _include_hidden: bool) -> bool {
    false
}

#[cfg(target_os = "windows")]
fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    (metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
}

#[cfg(not(target_os = "windows"))]
fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}
