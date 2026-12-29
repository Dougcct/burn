//! Modulo principal da interface grafica nativa do Burn (`eframe::App`).

pub mod inspector;
pub mod results_list;
pub mod search_bar;
pub mod theme;

use crate::actions;
use crate::cache;
use crate::config::AppConfig;
use crate::drives;
use crate::format::{format_count, is_previewable_text, read_text_preview};
use crate::indexer::{self, IndexEvent, IndexerHandle};
use crate::model::{DriveInfo, FileCategory, FileEntry, SearchMatch, SortOrder};
use crate::query::ParsedQuery;
use crate::search::{execute_search, SearchOptions};
use crate::ui::inspector::{show_inspector, InspectorAction};
use crate::ui::results_list::{show_results_list, RowAction};
use crate::ui::search_bar::{show_search_bar, SearchBarProps};
use crate::ui::theme::{apply_theme, Palette};
use egui::{Frame, Margin, RichText, Stroke};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

const PREVIEW_MAX_BYTES: usize = 16_384;

/// Estado completo da aplicacao desktop Burn.
pub struct BurnApp {
    config: AppConfig,
    drives: Vec<DriveInfo>,
    /// Indice ativo pesquisavel em memoria.
    entries: Vec<FileEntry>,
    /// Buffer temporario usado ao reindexar sem perder o indice ja carregado do cache.
    staging_entries: Option<Vec<FileEntry>>,
    indexer: Option<IndexerHandle>,
    index_status_msg: String,

    query_text: String,
    parsed_query: ParsedQuery,
    category: FileCategory,
    sort: SortOrder,
    matches: Vec<SearchMatch>,
    total_matched: usize,
    last_search_ms: f64,
    search_dirty: bool,

    selected_pos: Option<usize>,
    preview_path: Option<String>,
    preview_content: Option<Result<String, String>>,
    focus_search_requested: bool,

    toast: Option<(String, bool, Instant)>,
}

impl BurnApp {
    /// Inicializa o Burn carregando preferencias, unidades, cache binario e
    /// disparando atualizacao em segundo plano.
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
                "Iniciando indexacao rapida dos discos...".to_string(),
            ),
        };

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
            sort: SortOrder::Relevance,
            matches: Vec::new(),
            total_matched: 0,
            last_search_ms: 0.0,
            search_dirty: true,
            selected_pos: None,
            preview_path: None,
            preview_content: None,
            focus_search_requested: true,
            toast: None,
        };

        app.start_reindex(has_cache);
        app
    }

    /// Inicia (ou reinicia) a varredura paralela de todas as unidades ativas.
    fn start_reindex(&mut self, use_staging: bool) {
        if let Some(handle) = self.indexer.take() {
            handle.cancel();
        }

        let roots: Vec<PathBuf> = self
            .drives
            .iter()
            .filter(|d| d.enabled)
            .map(|d| PathBuf::from(&d.root))
            .collect();

        if roots.is_empty() {
            self.index_status_msg = "Nenhuma unidade selecionada para indexacao.".to_string();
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
                    "Indexacao cancelada ({} itens em memoria).",
                    format_count(self.entries.len())
                );
            } else {
                self.index_status_msg = format!(
                    "Indice pronto: {} itens em {:.1}s",
                    format_count(total.max(self.entries.len())),
                    secs
                );
                self.save_cache_async();
            }
        }
    }

    /// Persiste o cache binario em uma thread separada para nao travar a janela.
    fn save_cache_async(&self) {
        let snapshot = self.entries.clone();
        let path = AppConfig::cache_path();
        thread::spawn(move || {
            let _ = cache::save_cache(&path, &snapshot);
        });
    }

    /// Reexecuta o motor de busca sempre que consulta, filtros ou indice mudarem.
    fn refresh_search_if_dirty(&mut self) {
        if !self.search_dirty {
            return;
        }
        self.search_dirty = false;
        self.parsed_query = ParsedQuery::parse(&self.query_text);

        let enabled_drives: Vec<char> = self
            .drives
            .iter()
            .filter(|d| d.enabled)
            .map(|d| d.letter)
            .collect();

        let options = SearchOptions {
            category: self.category,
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

        self.sync_preview();
    }

    /// Atualiza o cache de previa de texto quando o item selecionado muda.
    fn sync_preview(&mut self) {
        let selected_info = self
            .selected_entry()
            .map(|entry| (entry.full_path(), entry.is_dir, entry.ext_lower.clone()));
        let Some((full_path, is_dir, ext_lower)) = selected_info else {
            self.preview_path = None;
            self.preview_content = None;
            return;
        };

        if self.preview_path.as_deref() == Some(full_path.as_str()) {
            return;
        }

        self.preview_path = Some(full_path.clone());
        if !is_dir && is_previewable_text(&ext_lower) {
            self.preview_content = Some(read_text_preview(
                std::path::Path::new(&full_path),
                PREVIEW_MAX_BYTES,
            ));
        } else {
            self.preview_content = None;
        }
    }

    fn selected_entry(&self) -> Option<&FileEntry> {
        let pos = self.selected_pos?;
        let m = self.matches.get(pos)?;
        self.entries.get(m.entry_index)
    }

    fn set_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some((msg.into(), is_error, Instant::now()));
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let search_focused = ctx.memory(|m| m.has_focus(egui::Id::new("burn_main_search_input")));
        let (
            focus_search,
            clear_search,
            move_down,
            move_up,
            open_selected,
            reveal_selected,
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
                ctrl && i.key_pressed(egui::Key::C) && (shift || !search_focused),
                i.key_pressed(egui::Key::F5),
            )
        });

        if focus_search {
            self.focus_search_requested = true;
        }

        if clear_search && !self.query_text.is_empty() {
            self.query_text.clear();
            self.search_dirty = true;
            self.focus_search_requested = true;
        }

        if move_down && !self.matches.is_empty() {
            let next = match self.selected_pos {
                Some(pos) => (pos + 1).min(self.matches.len() - 1),
                None => 0,
            };
            self.selected_pos = Some(next);
            self.sync_preview();
        }

        if move_up && !self.matches.is_empty() {
            let prev = match self.selected_pos {
                Some(pos) => pos.saturating_sub(1),
                None => 0,
            };
            self.selected_pos = Some(prev);
            self.sync_preview();
        }

        if open_selected {
            if let Some(entry) = self.selected_entry() {
                let path = entry.full_path();
                if let Err(err) = actions::open_file(&path) {
                    self.set_toast(err, true);
                }
            }
        }

        if reveal_selected {
            if let Some(entry) = self.selected_entry() {
                let path = entry.full_path();
                if let Err(err) = actions::reveal_in_explorer(&path) {
                    self.set_toast(err, true);
                }
            }
        }

        if copy_selected {
            if let Some(entry) = self.selected_entry() {
                let path = entry.full_path();
                self.execute_copy_path(ctx, path);
            }
        }

        if reindex {
            self.start_reindex(true);
        }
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

    fn execute_copy_path(&mut self, ctx: &egui::Context, path: String) {
        ctx.copy_text(path);
        self.set_toast("Caminho copiado para a area de transferencia!", false);
    }
}

impl eframe::App for BurnApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_indexer();
        self.handle_shortcuts(ctx);
        self.refresh_search_if_dirty();

        // Mantem atualizacao suave enquanto indexa em segundo plano ou exibe toast.
        if self.indexer.is_some() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        if let Some((_, _, created)) = &self.toast {
            if created.elapsed() > Duration::from_secs(3) {
                self.toast = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }

        let palette = Palette::for_mode(self.config.dark_mode);

        // Painel Superior: Cabecalho + Busca + Filtros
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
                        category: &mut self.category,
                        sort: &mut self.sort,
                        drives: &mut self.drives,
                        dark_mode: self.config.dark_mode,
                        show_inspector: self.config.show_inspector,
                        include_hidden: self.config.include_hidden,
                        is_indexing: self.indexer.is_some(),
                        focus_search_requested: &mut self.focus_search_requested,
                        palette,
                    },
                );

                if events.query_changed || events.filters_changed {
                    self.search_dirty = true;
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
                if events.toggle_hidden {
                    self.config.include_hidden = !self.config.include_hidden;
                    let _ = self.config.save();
                    self.start_reindex(true);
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
            });

        // Painel Inferior: Barra de Status e Desempenho
        egui::TopBottomPanel::bottom("burn_status_bar")
            .frame(
                Frame::none()
                    .fill(palette.bg_panel)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .inner_margin(Margin::symmetric(14.0, 6.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let status_color = if self.indexer.is_some() {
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
                    let results_summary = if self.total_matched > self.matches.len() {
                        format!(
                            "Exibindo {} de {} resultados em {} ms",
                            format_count(self.matches.len()),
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
                            ui.label(
                                RichText::new(toast_msg)
                                    .size(11.5)
                                    .strong()
                                    .color(toast_color),
                            );
                        } else {
                            ui.label(
                                RichText::new(
                                    "Atalhos: Ctrl+F Buscar | Enter Abrir | Ctrl+Enter Explorer | F5 Reindexar",
                                )
                                .size(11.0)
                                .color(palette.text_muted),
                            );
                        }
                    });
                });
            });

        // Painel Lateral Direito: Detalhes e Previa Rapida
        if self.config.show_inspector {
            let mut inspector_action: Option<InspectorAction> = None;
            egui::SidePanel::right("burn_inspector_panel")
                .resizable(true)
                .default_width(340.0)
                .min_width(260.0)
                .max_width(520.0)
                .frame(
                    Frame::none()
                        .fill(palette.bg_panel)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .inner_margin(Margin::symmetric(12.0, 12.0)),
                )
                .show(ctx, |ui| {
                    let entry = self.selected_entry();
                    inspector_action =
                        show_inspector(ui, entry, self.preview_content.as_ref(), palette);
                });

            if let Some(act) = inspector_action {
                match act {
                    InspectorAction::Open(p) => self.execute_shell_open(&p),
                    InspectorAction::Reveal(p) => self.execute_shell_reveal(&p),
                    InspectorAction::OpenParent(p) => self.execute_shell_parent(&p),
                    InspectorAction::CopyPath(p) => self.execute_copy_path(ctx, p),
                }
            }
        }

        // Painel Central: Lista Virtualizada de Resultados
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

                row_action = show_results_list(
                    ui,
                    &self.entries,
                    &self.matches,
                    &highlight_tokens,
                    self.selected_pos,
                    palette,
                    self.indexer.is_some(),
                );
            });

        if let Some(act) = row_action {
            match act {
                RowAction::Select(pos) => {
                    self.selected_pos = Some(pos);
                    self.sync_preview();
                }
                RowAction::Open(p) => self.execute_shell_open(&p),
                RowAction::Reveal(p) => self.execute_shell_reveal(&p),
                RowAction::CopyPath(p) => self.execute_copy_path(ctx, p),
            }
        }
    }
}
