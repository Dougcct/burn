//! Módulo principal da interface gráfica nativa do Burn (`eframe::App`).

pub mod inspector;
pub mod quick_viewer;
pub mod results_list;
pub mod search_bar;
pub mod settings_modal;
pub mod theme;
pub mod vlc_player;

use crate::actions;
use crate::cache;
use crate::config::AppConfig;
use crate::content_search::{self, ContentSearchEvent, ContentSearchHandle};
use crate::drives;
use crate::export::{self, ExportFormat};
use crate::format::{
    format_count, is_previewable_image, is_previewable_text, load_image_preview, read_text_preview,
};
use crate::indexer::{self, IndexEvent, IndexerHandle};
use crate::model::{
    ContentSnippet, DateFilter, DriveInfo, FileCategory, FileEntry, SearchMatch, SortOrder,
};
use crate::query::ParsedQuery;
use crate::search::{execute_search, SearchOptions};
use crate::ui::inspector::{show_inspector, ImagePreviewState, InspectorAction};
use crate::ui::quick_viewer::{QuickViewKind, QuickViewer, QuickViewerAction};
use crate::ui::results_list::{show_results_list, ResultsListProps, RowAction};
use crate::ui::search_bar::{show_search_bar, SearchBarProps};
use crate::ui::settings_modal::{show_settings_modal, SettingsModalState};
use crate::ui::theme::{apply_theme, Palette};
use crate::ui::vlc_player::PlaylistEntry;
use egui::{Frame, Margin, RichText, Stroke};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const PREVIEW_MAX_BYTES: usize = 16_384;
const IMAGE_PREVIEW_MAX_BYTES: u64 = 20 * 1024 * 1024;
const IMAGE_PREVIEW_MAX_DIM: u32 = 512;

/// Estado completo da aplicação desktop Burn.
pub struct BurnApp {
    config: AppConfig,
    drives: Vec<DriveInfo>,
    /// Índice ativo pesquisável em memória.
    entries: Vec<FileEntry>,
    /// Buffer temporário usado ao reindexar sem perder o índice já carregado do cache.
    staging_entries: Option<Vec<FileEntry>>,
    indexer: Option<IndexerHandle>,
    index_status_msg: String,

    query_text: String,
    parsed_query: ParsedQuery,
    category: FileCategory,
    date_filter: DateFilter,
    sort: SortOrder,
    matches: Vec<SearchMatch>,
    total_matched: usize,
    last_search_ms: f64,
    search_dirty: bool,

    // Busca dentro do conteúdo dos arquivos (Grep)
    content_query_text: String,
    content_bar_open: bool,
    content_handle: Option<ContentSearchHandle>,
    content_snippets: HashMap<usize, ContentSnippet>,
    content_matches: Vec<SearchMatch>,
    content_status: String,
    content_mode_active: bool,

    selected_pos: Option<usize>,
    preview_path: Option<String>,
    text_preview: Option<Result<String, String>>,
    image_preview: ImagePreviewState,
    focus_search_requested: bool,

    show_favorites_bar: bool,
    settings_modal: SettingsModalState,
    quick_viewer: QuickViewer,
    last_exported_path: Option<String>,
    toast: Option<(String, bool, Instant)>,
}

impl BurnApp {
    /// Inicializa o Burn carregando preferências, unidades, cache binário e
    /// disparando atualização em segundo plano.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = AppConfig::load();
        apply_theme(&cc.egui_ctx, config.dark_mode);

        let detected_drives = drives::detect_drives(config.include_network_drives);
        let cache_path = AppConfig::cache_path();

        let (entries, has_cache, status_msg) = match cache::load_cache(&cache_path) {
            Ok(loaded) if !loaded.entries.is_empty() => {
                let count = loaded.entries.len();
                (
                    loaded.entries,
                    true,
                    format!(
                        "Cache carregado ({} itens). Atualizando em segundo plano...",
                        format_count(count)
                    ),
                )
            }
            _ => (
                Vec::with_capacity(64_000),
                false,
                "Iniciando indexação rápida dos discos...".to_string(),
            ),
        };

        let show_favorites_bar = !config.favorites.is_empty();
        let initial_sort = config.sort_order;

        let mut app = Self {
            config,
            drives: detected_drives,
            entries,
            staging_entries: None,
            indexer: None,
            index_status_msg: status_msg,
            query_text: String::new(),
            parsed_query: ParsedQuery::default(),
            category: FileCategory::All,
            date_filter: DateFilter::Any,
            sort: initial_sort,
            matches: Vec::new(),
            total_matched: 0,
            last_search_ms: 0.0,
            search_dirty: true,
            content_query_text: String::new(),
            content_bar_open: false,
            content_handle: None,
            content_snippets: HashMap::new(),
            content_matches: Vec::new(),
            content_status: String::new(),
            content_mode_active: false,
            selected_pos: None,
            preview_path: None,
            text_preview: None,
            image_preview: ImagePreviewState::None,
            focus_search_requested: true,
            show_favorites_bar,
            settings_modal: SettingsModalState::default(),
            quick_viewer: QuickViewer::default(),
            last_exported_path: None,
            toast: None,
        };

        app.start_reindex(has_cache);
        app
    }

    /// Inicia (ou reinicia) a varredura paralela das unidades ativas e pastas extras.
    fn start_reindex(&mut self, use_staging: bool) {
        if let Some(handle) = self.indexer.take() {
            handle.cancel();
        }

        let mut roots: Vec<PathBuf> = self
            .drives
            .iter()
            .filter(|d| d.enabled)
            .map(|d| PathBuf::from(&d.root))
            .collect();

        for extra in &self.config.extra_roots {
            let p = PathBuf::from(extra);
            if p.is_dir() && !roots.iter().any(|r| r == &p) {
                roots.push(p);
            }
        }

        if roots.is_empty() {
            self.index_status_msg = "Nenhuma unidade ou pasta selecionada.".to_string();
            return;
        }

        self.staging_entries = if use_staging && !self.entries.is_empty() {
            Some(Vec::with_capacity(self.entries.len()))
        } else {
            self.entries.clear();
            self.matches.clear();
            self.selected_pos = None;
            None
        };

        self.indexer = Some(indexer::start_indexing(
            roots,
            self.config.excluded_dirs.clone(),
            self.config.include_hidden,
        ));
    }

    /// Consome eventos emitidos pela thread do indexador sem bloquear a UI.
    fn poll_indexer(&mut self) {
        let mut finished_info: Option<(usize, u128, bool)> = None;
        let mut received_batches = false;

        if let Some(handle) = &self.indexer {
            while let Ok(event) = handle.receiver.try_recv() {
                match event {
                    IndexEvent::Batch(batch) => {
                        if let Some(staging) = &mut self.staging_entries {
                            staging.extend(batch);
                        } else {
                            self.entries.extend(batch);
                            received_batches = true;
                        }
                    }
                    IndexEvent::Progress {
                        scanned_dirs,
                        indexed_entries,
                        current_drive,
                    } => {
                        self.index_status_msg = format!(
                            "Indexando {}: ({} pastas | {} itens)...",
                            current_drive,
                            format_count(scanned_dirs),
                            format_count(indexed_entries)
                        );
                    }
                    IndexEvent::Finished {
                        total_entries,
                        elapsed_ms,
                        cancelled,
                    } => {
                        finished_info = Some((total_entries, elapsed_ms, cancelled));
                    }
                }
            }
        }

        if received_batches {
            self.search_dirty = true;
        }

        if let Some((total, elapsed_ms, cancelled)) = finished_info {
            self.indexer = None;
            if let Some(staging) = self.staging_entries.take() {
                if !cancelled || !staging.is_empty() {
                    self.entries = staging;
                }
            }
            self.search_dirty = true;

            let secs = elapsed_ms as f64 / 1000.0;
            if cancelled {
                self.index_status_msg = format!(
                    "Indexação cancelada ({} itens em memória).",
                    format_count(self.entries.len())
                );
            } else {
                self.index_status_msg = format!(
                    "Índice pronto: {} itens em {:.1}s",
                    format_count(total.max(self.entries.len())),
                    secs
                );
                self.save_cache_async();
            }
        }
    }

    /// Consome resultados em streaming da busca por conteúdo (modo Grep).
    fn poll_content_search(&mut self) {
        let mut finished = None;
        let mut added = false;

        if let Some(handle) = &self.content_handle {
            while let Ok(event) = handle.receiver.try_recv() {
                match event {
                    ContentSearchEvent::Found {
                        entry_index,
                        snippet,
                    } => {
                        let score = (snippet.match_count as i64) * 100;
                        self.content_snippets.insert(entry_index, snippet);
                        self.content_matches.push(SearchMatch { entry_index, score });
                        added = true;
                    }
                    ContentSearchEvent::Progress { scanned, total } => {
                        self.content_status = format!(
                            "Lendo conteúdo: {}/{} arquivos ({} encontrados)...",
                            format_count(scanned),
                            format_count(total),
                            self.content_matches.len()
                        );
                    }
                    ContentSearchEvent::Finished {
                        matched,
                        scanned,
                        elapsed_ms,
                        cancelled,
                    } => {
                        finished = Some((matched, scanned, elapsed_ms, cancelled));
                    }
                }
            }
        }

        if added {
            self.total_matched = self.content_matches.len();
            if self.selected_pos.is_none() && !self.content_matches.is_empty() {
                self.selected_pos = Some(0);
            }
        }

        if let Some((matched, scanned, elapsed_ms, cancelled)) = finished {
            self.content_handle = None;
            let secs = elapsed_ms as f64 / 1000.0;
            self.last_search_ms = elapsed_ms as f64;
            self.total_matched = matched;
            self.content_status = if cancelled {
                format!(
                    "Busca por conteúdo cancelada ({} encontrados em {} arquivos lidos).",
                    format_count(matched),
                    format_count(scanned)
                )
            } else {
                format!(
                    "Conteúdo: {} arquivo(s) encontrado(s) em {} lidos ({:.2}s).",
                    format_count(matched),
                    format_count(scanned),
                    secs
                )
            };
        }
    }

    /// Dispara a varredura paralela de conteúdo sobre os candidatos atuais.
    fn trigger_content_search(&mut self, needle: String) {
        let trimmed = needle.trim().to_string();
        if trimmed.is_empty() {
            self.clear_content_search();
            return;
        }

        if let Some(handle) = self.content_handle.take() {
            handle.cancel();
        }

        // Garante que a lista de candidatos por nome/filtros está atualizada antes do grep.
        self.refresh_filename_search();

        let candidates: Vec<usize> = self.matches.iter().map(|m| m.entry_index).collect();
        self.content_snippets.clear();
        self.content_matches.clear();
        self.content_mode_active = true;
        self.selected_pos = None;
        self.content_status = format!(
            "Analisando conteúdo de até {} arquivos candidatos...",
            format_count(candidates.len())
        );

        self.content_handle = Some(content_search::start_content_search(
            &self.entries,
            &candidates,
            trimmed,
        ));
    }

    fn clear_content_search(&mut self) {
        if let Some(handle) = self.content_handle.take() {
            handle.cancel();
        }
        self.content_mode_active = false;
        self.content_snippets.clear();
        self.content_matches.clear();
        self.content_status.clear();
        self.search_dirty = true;
    }

    /// Persiste o cache binário em uma thread separada para não travar a janela.
    fn save_cache_async(&self) {
        let snapshot = self.entries.clone();
        let path = AppConfig::cache_path();
        thread::spawn(move || {
            let _ = cache::save_cache(&path, &snapshot);
        });
    }

    /// Reexecuta o motor de busca por nome/metadados sempre que consulta ou filtros mudarem.
    fn refresh_filename_search(&mut self) {
        self.parsed_query = ParsedQuery::parse(&self.query_text);

        let enabled_drives: Vec<char> = self
            .drives
            .iter()
            .filter(|d| d.enabled)
            .map(|d| d.letter)
            .collect();

        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        let options = SearchOptions {
            category: self.category,
            date_filter: self.date_filter,
            now_secs,
            enabled_drives,
            sort: self.sort,
            max_results: self.config.max_results,
        };

        let response = execute_search(&self.entries, &self.parsed_query, &options);
        self.matches = response.matches;
        self.total_matched = response.total_matched;
        self.last_search_ms = response.elapsed_ms;

        if self.matches.is_empty() {
            self.selected_pos = None;
        } else if let Some(pos) = self.selected_pos {
            if pos >= self.matches.len() {
                self.selected_pos = Some(0);
            }
        } else {
            self.selected_pos = Some(0);
        }
    }

    fn refresh_search_if_dirty(&mut self, ctx: &egui::Context) {
        if !self.search_dirty {
            return;
        }
        self.search_dirty = false;
        self.refresh_filename_search();

        // Se o usuário digitou `conteudo:termo` direto na barra principal, ativa grep automaticamente.
        if let Some(inline_content) = self.parsed_query.content_query.clone() {
            if inline_content != self.content_query_text || !self.content_mode_active {
                self.content_query_text = inline_content.clone();
                self.content_bar_open = true;
                self.trigger_content_search(inline_content);
            }
        } else if self.content_mode_active && self.content_query_text.trim().is_empty() {
            self.clear_content_search();
        }

        self.sync_preview(ctx);
    }

    fn active_matches(&self) -> &[SearchMatch] {
        if self.content_mode_active {
            &self.content_matches
        } else {
            &self.matches
        }
    }

    fn selected_entry_index(&self) -> Option<usize> {
        let pos = self.selected_pos?;
        self.active_matches().get(pos).map(|m| m.entry_index)
    }

    fn selected_entry(&self) -> Option<&FileEntry> {
        let idx = self.selected_entry_index()?;
        self.entries.get(idx)
    }

    /// Atualiza o cache de prévia (imagem ou texto UTF-8) quando a seleção muda.
    fn sync_preview(&mut self, ctx: &egui::Context) {
        let selected_info = self
            .selected_entry()
            .map(|entry| (entry.full_path(), entry.is_dir, entry.ext_lower.clone()));

        let Some((full_path, is_dir, ext_lower)) = selected_info else {
            self.preview_path = None;
            self.text_preview = None;
            self.image_preview = ImagePreviewState::None;
            return;
        };

        if self.preview_path.as_deref() == Some(full_path.as_str()) {
            return;
        }

        self.preview_path = Some(full_path.clone());
        self.text_preview = None;
        self.image_preview = ImagePreviewState::None;

        if is_dir {
            return;
        }

        if is_previewable_image(&ext_lower) {
            match load_image_preview(
                Path::new(&full_path),
                IMAGE_PREVIEW_MAX_BYTES,
                IMAGE_PREVIEW_MAX_DIM,
            ) {
                Ok(loaded) => {
                    let color_img = egui::ColorImage::from_rgba_unmultiplied(
                        [loaded.width, loaded.height],
                        &loaded.rgba,
                    );
                    let texture = ctx.load_texture(
                        format!("burn_img_preview_{full_path}"),
                        color_img,
                        egui::TextureOptions::LINEAR,
                    );
                    self.image_preview = ImagePreviewState::Loaded {
                        texture,
                        orig_width: loaded.orig_width,
                        orig_height: loaded.orig_height,
                    };
                }
                Err(err) => {
                    self.image_preview = ImagePreviewState::Error(err);
                }
            }
        } else if is_previewable_text(&ext_lower) {
            self.text_preview = Some(read_text_preview(Path::new(&full_path), PREVIEW_MAX_BYTES));
        }
    }

    fn record_current_query_in_history(&mut self) {
        if self.query_text.trim().len() >= 2 {
            self.config.record_search(&self.query_text);
            let _ = self.config.save();
        }
    }

    fn set_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some((msg.into(), is_error, Instant::now()));
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.settings_modal.open || self.quick_viewer.is_modal_open() {
            return;
        }

        let search_focused = ctx.memory(|m| m.has_focus(egui::Id::new("burn_main_search_input")));
        let (
            focus_search,
            clear_search,
            move_down,
            move_up,
            open_selected,
            reveal_selected,
            quick_view_selected,
            copy_selected,
            reindex,
        ) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let shift = i.modifiers.shift;
            (
                ctrl && (i.key_pressed(egui::Key::F) || i.key_pressed(egui::Key::K)),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::ArrowUp),
                !ctrl && i.key_pressed(egui::Key::Enter),
                ctrl && i.key_pressed(egui::Key::Enter),
                (ctrl && i.key_pressed(egui::Key::P))
                    || (!search_focused && !self.content_bar_open && i.key_pressed(egui::Key::Space)),
                ctrl && i.key_pressed(egui::Key::C) && (shift || !search_focused),
                i.key_pressed(egui::Key::F5),
            )
        });

        if focus_search {
            self.focus_search_requested = true;
        }

        if clear_search && (!self.query_text.is_empty() || self.content_mode_active) {
            self.query_text.clear();
            self.content_query_text.clear();
            self.clear_content_search();
            self.search_dirty = true;
            self.focus_search_requested = true;
        }

        let total = self.active_matches().len();
        if move_down && total > 0 {
            let next = match self.selected_pos {
                Some(pos) => (pos + 1).min(total - 1),
                None => 0,
            };
            self.selected_pos = Some(next);
            self.sync_preview(ctx);
        }

        if move_up && total > 0 {
            let prev = match self.selected_pos {
                Some(pos) => pos.saturating_sub(1),
                None => 0,
            };
            self.selected_pos = Some(prev);
            self.sync_preview(ctx);
        }

        if quick_view_selected {
            if let Some(idx) = self.selected_entry_index() {
                self.open_quick_viewer(ctx, idx);
            }
        }

        if open_selected && !self.content_bar_open {
            if let Some(entry) = self.selected_entry() {
                let path = entry.full_path();
                self.record_current_query_in_history();
                self.execute_shell_open(&path);
            }
        }

        if reveal_selected {
            if let Some(entry) = self.selected_entry() {
                let path = entry.full_path();
                self.record_current_query_in_history();
                self.execute_shell_reveal(&path);
            }
        }

        if copy_selected {
            if let Some(entry) = self.selected_entry() {
                let path = entry.full_path();
                self.execute_copy_text(ctx, path, "Caminho completo copiado!");
            }
        }

        if reindex {
            self.start_reindex(true);
        }
    }

    fn open_quick_viewer(&mut self, ctx: &egui::Context, entry_index: usize) {
        if let Some(entry) = self.entries.get(entry_index).cloned() {
            self.record_current_query_in_history();
            self.quick_viewer.open_entry(ctx, &entry);
        }
    }

    fn viewer_sibling_positions(&self, kind: QuickViewKind) -> Vec<(usize, usize)> {
        self.active_matches()
            .iter()
            .enumerate()
            .filter_map(|(pos, m)| {
                let entry = self.entries.get(m.entry_index)?;
                if QuickViewKind::classify(&entry.ext_lower, entry.is_dir) == kind {
                    Some((pos, m.entry_index))
                } else {
                    None
                }
            })
            .collect()
    }

    fn navigate_viewer_sibling(&mut self, ctx: &egui::Context, delta: isize) {
        let kind = self.quick_viewer.kind();
        let siblings = self.viewer_sibling_positions(kind);
        if siblings.len() <= 1 {
            return;
        }
        let cur_path = self.quick_viewer.current_path();
        let cur_idx = siblings
            .iter()
            .position(|&(_, entry_idx)| {
                self.entries
                    .get(entry_idx)
                    .map(|e| e.full_path().eq_ignore_ascii_case(cur_path))
                    .unwrap_or(false)
            })
            .unwrap_or(0);

        let len = siblings.len() as isize;
        let next_idx = ((cur_idx as isize + delta).rem_euclid(len)) as usize;
        let (list_pos, entry_idx) = siblings[next_idx];
        self.selected_pos = Some(list_pos);
        self.sync_preview(ctx);
        self.open_quick_viewer(ctx, entry_idx);
    }

    fn execute_shell_open(&mut self, path: &str) {
        if let Err(err) = actions::open_file(path) {
            self.set_toast(err, true);
        }
    }

    fn execute_shell_reveal(&mut self, path: &str) {
        if let Err(err) = actions::reveal_in_explorer(path) {
            self.set_toast(err, true);
        }
    }

    fn execute_shell_parent(&mut self, path: &str) {
        if let Err(err) = actions::open_parent_folder(path) {
            self.set_toast(err, true);
        }
    }

    fn execute_open_vscode(&mut self, path: &str) {
        if let Err(err) = actions::open_in_vscode(path) {
            self.set_toast(err, true);
        }
    }

    fn execute_open_terminal(&mut self, path: &str, is_dir: bool) {
        if let Err(err) = actions::open_terminal_in_dir(path, is_dir) {
            self.set_toast(err, true);
        }
    }

    fn execute_copy_text(&mut self, ctx: &egui::Context, text: String, msg: &str) {
        ctx.copy_text(text);
        self.set_toast(msg, false);
    }

    fn execute_toggle_favorite(&mut self, entry_index: usize) {
        if let Some(entry) = self.entries.get(entry_index).cloned() {
            let added = self.config.toggle_favorite(&entry);
            let _ = self.config.save();
            if added {
                self.show_favorites_bar = true;
                self.set_toast(format!("★ '{}' fixado nos Favoritos!", entry.name), false);
            } else {
                self.set_toast(
                    format!("'{}' removido dos Favoritos.", entry.name),
                    false,
                );
            }
        }
    }

    fn execute_export(&mut self, format: ExportFormat) {
        let active = self.active_matches().to_vec();
        match export::export_results(&self.entries, &active, &self.query_text, format) {
            Ok(saved_path) => {
                let path_str = saved_path.to_string_lossy().into_owned();
                self.last_exported_path = Some(path_str.clone());
                self.set_toast(format!("Exportado com sucesso: {path_str}"), false);
            }
            Err(err) => self.set_toast(err, true),
        }
    }
}

impl eframe::App for BurnApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_indexer();
        self.poll_content_search();
        self.handle_shortcuts(ctx);
        self.refresh_search_if_dirty(ctx);

        // Mantém atualização suave durante indexação, busca de conteúdo ou toast ativo.
        if self.indexer.is_some() || self.content_handle.is_some() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        if let Some((_, _, created)) = &self.toast {
            if created.elapsed() > Duration::from_secs(4) {
                self.toast = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }

        let palette = Palette::for_mode(self.config.dark_mode);

        // Modal de Configurações (quando aberto)
        let settings_events =
            show_settings_modal(ctx, &mut self.settings_modal, &mut self.config, palette);
        if settings_events.clear_history {
            self.config.recent_searches.clear();
            let _ = self.config.save();
        }
        if settings_events.clear_cache {
            let _ = fs::remove_file(AppConfig::cache_path());
            self.set_toast("Cache de índice apagado.", false);
        }
        if settings_events.config_saved {
            let _ = self.config.save();
            self.search_dirty = true;
            self.set_toast("Configurações salvas com sucesso!", false);
        }
        if settings_events.reindex_requested {
            self.start_reindex(true);
        }

        // Visualizador Integrado Nativo (Burn Notepad, Galeria, Áudio VLC e Vídeo nativo unificado)
        if self.quick_viewer.is_open() {
            let kind = self.quick_viewer.kind();
            let (has_siblings, playlist) = if kind == QuickViewKind::Video {
                (false, Vec::new())
            } else {
                let siblings = self.viewer_sibling_positions(kind);
                let has_sibs = siblings.len() > 1;
                let cur_path = self.quick_viewer.current_path();
                let list: Vec<PlaylistEntry> = if kind == QuickViewKind::Audio {
                    siblings
                        .iter()
                        .filter_map(|&(list_pos, entry_index)| {
                            let e = self.entries.get(entry_index)?;
                            Some(PlaylistEntry {
                                list_pos,
                                entry_index,
                                name: e.name.clone(),
                                ext_upper: e.ext_lower.to_ascii_uppercase(),
                                size: e.size,
                                is_current: e.full_path().eq_ignore_ascii_case(cur_path),
                            })
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                (has_sibs, list)
            };

            if let Some(qv_action) = self
                .quick_viewer
                .show(ctx, palette, has_siblings, &playlist)
            {
                match qv_action {
                    QuickViewerAction::OpenExternal(p) => self.execute_shell_open(&p),
                    QuickViewerAction::RevealInExplorer(p) => self.execute_shell_reveal(&p),
                    QuickViewerAction::CopyText(txt, msg) => {
                        self.execute_copy_text(ctx, txt, &msg)
                    }
                    QuickViewerAction::NavigateSibling(delta) => {
                        self.navigate_viewer_sibling(ctx, delta)
                    }
                    QuickViewerAction::SelectTrack {
                        list_pos,
                        entry_index,
                    } => {
                        self.selected_pos = Some(list_pos);
                        self.sync_preview(ctx);
                        self.open_quick_viewer(ctx, entry_index);
                    }
                    QuickViewerAction::Toast(msg, is_err) => self.set_toast(msg, is_err),
                }
            }
        }

        // Painel Superior: Cabeçalho + Busca + Conteúdo + Filtros + Favoritos
        let has_results = !self.active_matches().is_empty();
        egui::TopBottomPanel::top("burn_top_panel")
            .frame(
                Frame::none()
                    .fill(palette.bg_panel)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .inner_margin(Margin::symmetric(14.0, 10.0)),
            )
            .show(ctx, |ui| {
                let events = show_search_bar(
                    ui,
                    SearchBarProps {
                        query: &mut self.query_text,
                        content_query: &mut self.content_query_text,
                        content_bar_open: &mut self.content_bar_open,
                        content_searching: self.content_handle.is_some(),
                        content_status: &self.content_status,
                        category: &mut self.category,
                        date_filter: &mut self.date_filter,
                        sort: &mut self.sort,
                        view_mode: &mut self.config.view_mode,
                        drives: &mut self.drives,
                        extra_roots_count: self.config.extra_roots.len(),
                        recent_searches: &self.config.recent_searches,
                        favorites: &self.config.favorites,
                        show_favorites_bar: &mut self.show_favorites_bar,
                        dark_mode: self.config.dark_mode,
                        show_inspector: self.config.show_inspector,
                        is_indexing: self.indexer.is_some(),
                        has_results,
                        focus_search_requested: &mut self.focus_search_requested,
                        palette,
                    },
                );

                if events.query_changed || events.filters_changed {
                    self.search_dirty = true;
                    if self.config.sort_order != self.sort {
                        self.config.sort_order = self.sort;
                        let _ = self.config.save();
                    }
                    if self.content_mode_active && self.content_query_text.trim().is_empty() {
                        self.clear_content_search();
                    }
                }
                if events.view_mode_changed {
                    let _ = self.config.save();
                }
                if events.toggle_theme {
                    self.config.dark_mode = !self.config.dark_mode;
                    apply_theme(ctx, self.config.dark_mode);
                    let _ = self.config.save();
                }
                if events.toggle_inspector {
                    self.config.show_inspector = !self.config.show_inspector;
                    let _ = self.config.save();
                }
                if events.open_settings {
                    self.settings_modal.open = true;
                    self.settings_modal.feedback = None;
                }
                if events.request_reindex {
                    self.start_reindex(true);
                }
                if events.cancel_reindex {
                    if let Some(handle) = &self.indexer {
                        handle.cancel();
                    }
                }
                if events.drives_changed {
                    let any_enabled_unindexed = self.drives.iter().any(|d| {
                        d.enabled && !self.entries.iter().any(|e| e.drive == d.letter)
                    });
                    if any_enabled_unindexed {
                        self.start_reindex(true);
                    }
                }
                if let Some(fmt) = events.export_format {
                    self.execute_export(fmt);
                }
                if events.clear_history {
                    self.config.recent_searches.clear();
                    let _ = self.config.save();
                    self.set_toast("Histórico de buscas limpo.", false);
                }
                if let Some(hist_query) = events.select_history_query {
                    self.query_text = hist_query;
                    self.search_dirty = true;
                    self.focus_search_requested = true;
                }
                if events.trigger_content_search {
                    let needle = self.content_query_text.clone();
                    self.trigger_content_search(needle);
                }
                if events.cancel_content_search {
                    if let Some(handle) = &self.content_handle {
                        handle.cancel();
                    }
                }
                if events.clear_content_search {
                    self.clear_content_search();
                }
                if let Some(p) = events.open_favorite {
                    self.execute_shell_open(&p);
                }
                if let Some(p) = events.reveal_favorite {
                    self.execute_shell_reveal(&p);
                }
                if let Some(p) = events.remove_favorite {
                    self.config.remove_favorite(&p);
                    let _ = self.config.save();
                    self.set_toast("Favorito removido.", false);
                }
            });

        // Painel Inferior: Barra de Status e Desempenho
        let active_len = self.active_matches().len();
        let active_video_name = self.quick_viewer.active_video_name().map(str::to_string);
        let mut reveal_exported_path: Option<String> = None;
        let mut focus_active_video = false;
        let mut close_active_video = false;
        egui::TopBottomPanel::bottom("burn_status_bar")
            .frame(
                Frame::none()
                    .fill(palette.bg_panel)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .inner_margin(Margin::symmetric(14.0, 6.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let status_color = if self.indexer.is_some() || self.content_handle.is_some() {
                        palette.warning
                    } else {
                        palette.success
                    };
                    ui.label(
                        RichText::new(&self.index_status_msg)
                            .size(11.5)
                            .color(status_color),
                    );

                    ui.separator();

                    let latency_str = format!("{:.2}", self.last_search_ms).replace('.', ",");
                    let results_summary = if self.total_matched > active_len {
                        format!(
                            "Exibindo {} de {} resultados em {} ms",
                            format_count(active_len),
                            format_count(self.total_matched),
                            latency_str
                        )
                    } else {
                        format!(
                            "{} resultados em {} ms",
                            format_count(self.total_matched),
                            latency_str
                        )
                    };
                    ui.label(
                        RichText::new(results_summary)
                            .size(11.5)
                            .strong()
                            .color(palette.text_primary),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some((toast_msg, is_error, _)) = &self.toast {
                            let toast_color = if *is_error {
                                palette.error
                            } else {
                                palette.accent
                            };
                            if let Some(exported) = &self.last_exported_path {
                                if !*is_error
                                    && toast_msg.starts_with("Exportado")
                                    && ui.small_button("Abrir Pasta").clicked()
                                {
                                    reveal_exported_path = Some(exported.clone());
                                }
                            }
                            ui.label(
                                RichText::new(toast_msg)
                                    .size(11.5)
                                    .strong()
                                    .color(toast_color),
                            );
                        } else if let Some(video_name) = &active_video_name {
                            if ui
                                .small_button("Fechar")
                                .on_hover_text("Fechar o Burn VLC Video Player")
                                .clicked()
                            {
                                close_active_video = true;
                            }
                            if ui
                                .small_button("Focar")
                                .on_hover_text("Trazer a janela de vídeo para frente")
                                .clicked()
                            {
                                focus_active_video = true;
                            }
                            let short_name: String = if video_name.chars().count() > 42 {
                                let head: String = video_name.chars().take(39).collect();
                                format!("{head}...")
                            } else {
                                video_name.clone()
                            };
                            ui.label(
                                RichText::new(format!("Vídeo ativo: {short_name}"))
                                    .size(11.5)
                                    .strong()
                                    .color(palette.accent),
                            );
                        } else {
                            ui.label(
                                RichText::new(
                                    "Ctrl+P Visualizar no Burn | Enter Abrir Windows | Ctrl+Enter Explorer | F5 Reindexar",
                                )
                                .size(11.0)
                                .color(palette.text_muted),
                            );
                        }
                    });
                });
            });
        if let Some(exported) = reveal_exported_path {
            self.execute_shell_reveal(&exported);
        }
        if focus_active_video {
            self.quick_viewer.focus_active_video();
        }
        if close_active_video {
            self.quick_viewer.close();
        }

        // Painel Lateral Direito: Detalhes, Ações Extras e Prévia (Imagem / Texto)
        if self.config.show_inspector {
            let mut inspector_action: Option<InspectorAction> = None;
            egui::SidePanel::right("burn_inspector_panel")
                .resizable(true)
                .default_width(350.0)
                .min_width(270.0)
                .max_width(540.0)
                .frame(
                    Frame::none()
                        .fill(palette.bg_panel)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .inner_margin(Margin::symmetric(12.0, 12.0)),
                )
                .show(ctx, |ui| {
                    let selected_idx = self.selected_entry_index();
                    let entry = selected_idx.and_then(|i| self.entries.get(i));
                    let is_fav = entry
                        .map(|e| self.config.is_favorite(&e.full_path()))
                        .unwrap_or(false);
                    let snippet = selected_idx.and_then(|i| self.content_snippets.get(&i));

                    inspector_action = show_inspector(
                        ui,
                        entry,
                        is_fav,
                        snippet,
                        self.text_preview.as_ref(),
                        &self.image_preview,
                        palette,
                    );
                });

            if let Some(act) = inspector_action {
                match act {
                    InspectorAction::QuickView => {
                        if let Some(idx) = self.selected_entry_index() {
                            self.open_quick_viewer(ctx, idx);
                        }
                    }
                    InspectorAction::Open(p) => {
                        self.record_current_query_in_history();
                        self.execute_shell_open(&p);
                    }
                    InspectorAction::Reveal(p) => {
                        self.record_current_query_in_history();
                        self.execute_shell_reveal(&p);
                    }
                    InspectorAction::OpenParent(p) => self.execute_shell_parent(&p),
                    InspectorAction::OpenInVsCode(p) => self.execute_open_vscode(&p),
                    InspectorAction::OpenTerminal { path, is_dir } => {
                        self.execute_open_terminal(&path, is_dir)
                    }
                    InspectorAction::CopyPath(p) => {
                        self.execute_copy_text(ctx, p, "Caminho completo copiado!")
                    }
                    InspectorAction::CopyName(n) => {
                        self.execute_copy_text(ctx, n, "Nome do arquivo copiado!")
                    }
                    InspectorAction::ToggleFavorite => {
                        if let Some(idx) = self.selected_entry_index() {
                            self.execute_toggle_favorite(idx);
                        }
                    }
                }
            }
        }

        // Painel Central: Lista Detalhada ou Tabela Compacta Virtualizada
        let mut row_action: Option<RowAction> = None;
        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(palette.bg_app)
                    .inner_margin(Margin::symmetric(10.0, 8.0)),
            )
            .show(ctx, |ui| {
                let mut highlight_tokens = self.parsed_query.tokens.clone();
                highlight_tokens.extend(self.parsed_query.path_tokens.clone());

                let matches_slice = if self.content_mode_active {
                    &self.content_matches[..]
                } else {
                    &self.matches[..]
                };
                let fav_checker = |path: &str| self.config.is_favorite(path);

                row_action = show_results_list(
                    ui,
                    ResultsListProps {
                        entries: &self.entries,
                        matches: matches_slice,
                        content_snippets: &self.content_snippets,
                        highlight_tokens: &highlight_tokens,
                        selected_pos: self.selected_pos,
                        view_mode: self.config.view_mode,
                        current_sort: self.sort,
                        favorites_lookup: &fav_checker,
                        palette,
                        is_indexing: self.indexer.is_some(),
                        content_searching: self.content_handle.is_some(),
                    },
                );
            });

        if let Some(act) = row_action {
            match act {
                RowAction::Select(pos) => {
                    self.selected_pos = Some(pos);
                    self.sync_preview(ctx);
                }
                RowAction::QuickView(entry_idx) => {
                    self.open_quick_viewer(ctx, entry_idx);
                }
                RowAction::Open(p) => {
                    self.record_current_query_in_history();
                    self.execute_shell_open(&p);
                }
                RowAction::Reveal(p) => {
                    self.record_current_query_in_history();
                    self.execute_shell_reveal(&p);
                }
                RowAction::OpenParent(p) => self.execute_shell_parent(&p),
                RowAction::OpenInVsCode(p) => self.execute_open_vscode(&p),
                RowAction::OpenTerminal { path, is_dir } => {
                    self.execute_open_terminal(&path, is_dir)
                }
                RowAction::CopyPath(p) => {
                    self.execute_copy_text(ctx, p, "Caminho completo copiado!")
                }
                RowAction::CopyName(n) => {
                    self.execute_copy_text(ctx, n, "Nome do arquivo copiado!")
                }
                RowAction::CopyParentDir(d) => {
                    self.execute_copy_text(ctx, d, "Caminho da pasta copiado!")
                }
                RowAction::ToggleFavorite(entry_idx) => self.execute_toggle_favorite(entry_idx),
                RowAction::ChangeSort(new_sort) => {
                    self.sort = new_sort;
                    self.config.sort_order = new_sort;
                    let _ = self.config.save();
                    self.search_dirty = true;
                }
            }
        }
    }
}
