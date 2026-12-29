//! Lista virtualizada de resultados (60 FPS) suportando dois modos de visualização:
//! - **Lista Detalhada (2 linhas):** alta visibilidade com caminho e prévia de trecho Grep.
//! - **Tabela Compacta (colunas):** máxima densidade com colunas alinhadas.
//!
//! Ambos os modos incluem menu de contexto completo no botão direito.

use crate::format::{format_size, format_timestamp};
use crate::model::{ContentSnippet, FileEntry, SearchMatch, ViewMode};
use crate::search::compute_highlight_mask;
use crate::ui::theme::{build_highlighted_job, category_color, Palette};
use egui::{Color32, RichText, Rounding, ScrollArea, Sense, Stroke, Vec2};
use std::collections::HashMap;

const DETAILED_ROW_HEIGHT: f32 = 56.0;
const DETAILED_GREP_ROW_HEIGHT: f32 = 72.0;
const TABLE_ROW_HEIGHT: f32 = 30.0;

/// Ação executada pelo usuário diretamente sobre um resultado (clique ou botão direito).
#[derive(Debug, Clone)]
pub enum RowAction {
    /// Seleciona o item para exibição no painel lateral.
    Select(usize),
    /// Abre o arquivo ou pasta no aplicativo padrão do Windows.
    Open(String),
    /// Abre o Windows Explorer com o arquivo selecionado.
    Reveal(String),
    /// Abre a pasta pai diretamente no Explorer.
    OpenParent(String),
    /// Abre o item no Visual Studio Code.
    OpenInVsCode(String),
    /// Abre o Terminal (Windows Terminal / PowerShell) na pasta do item.
    OpenTerminal { path: String, is_dir: bool },
    /// Copia o caminho completo para a área de transferência.
    CopyPath(String),
    /// Copia apenas o nome do arquivo/pasta.
    CopyName(String),
    /// Copia o caminho da pasta pai.
    CopyParentDir(String),
    /// Fixa ou remove o item dos favoritos (★).
    ToggleFavorite(usize),
}

/// Parâmetros de renderização da área central de resultados.
pub struct ResultsListProps<'a> {
    pub entries: &'a [FileEntry],
    pub matches: &'a [SearchMatch],
    pub content_snippets: &'a HashMap<usize, ContentSnippet>,
    pub highlight_tokens: &'a [String],
    pub selected_pos: Option<usize>,
    pub view_mode: ViewMode,
    pub favorites_lookup: &'a dyn Fn(&str) -> bool,
    pub palette: Palette,
    pub is_indexing: bool,
    pub content_searching: bool,
}

/// Renderiza a lista virtualizada no modo escolhido (Lista Detalhada ou Tabela Compacta).
pub fn show_results_list(ui: &mut egui::Ui, props: ResultsListProps<'_>) -> Option<RowAction> {
    let p = props.palette;

    if props.matches.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(60.0);
                if props.content_searching {
                    ui.label(
                        RichText::new("Pesquisando dentro do conteúdo dos arquivos...")
                            .size(18.0)
                            .strong()
                            .color(p.accent),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Os resultados aparecerão em tempo real assim que encontrados.")
                            .size(13.0)
                            .color(p.text_secondary),
                    );
                } else if props.entries.is_empty() && props.is_indexing {
                    ui.label(
                        RichText::new("Indexando seus discos do Windows...")
                            .size(18.0)
                            .strong()
                            .color(p.accent),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Os arquivos aparecerão automaticamente conforme a varredura avança.",
                        )
                        .size(13.0)
                        .color(p.text_secondary),
                    );
                } else {
                    ui.label(
                        RichText::new("Nenhum arquivo encontrado")
                            .size(18.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Tente termos mais curtos ou ajuste filtros (ext:pdf, d:, data:7d, >1mb).",
                        )
                        .size(13.0)
                        .color(p.text_secondary),
                    );
                }
            });
        });
        return None;
    }

    match props.view_mode {
        ViewMode::Detailed => show_detailed_list(ui, props),
        ViewMode::CompactTable => show_compact_table(ui, props),
    }
}

fn show_detailed_list(ui: &mut egui::Ui, props: ResultsListProps<'_>) -> Option<RowAction> {
    let p = props.palette;
    let has_snippets = !props.content_snippets.is_empty();
    let row_height = if has_snippets {
        DETAILED_GREP_ROW_HEIGHT
    } else {
        DETAILED_ROW_HEIGHT
    };
    let mut action: Option<RowAction> = None;

    ScrollArea::vertical()
        .id_salt("burn_results_scroll_detailed")
        .auto_shrink([false, false])
        .show_rows(ui, row_height, props.matches.len(), |ui, row_range| {
            for pos in row_range {
                let m = props.matches[pos];
                let entry = &props.entries[m.entry_index];
                let full_path = entry.full_path();
                let is_selected = props.selected_pos == Some(pos);
                let is_fav = (props.favorites_lookup)(&full_path);
                let snippet = props.content_snippets.get(&m.entry_index);

                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), row_height - 2.0),
                    Sense::click(),
                );

                let is_hovered = response.hovered();
                let row_bg = row_background(pos, is_selected, is_hovered, p);

                ui.painter().rect_filled(rect, Rounding::same(6.0), row_bg);
                if is_selected {
                    ui.painter()
                        .rect_stroke(rect, Rounding::same(6.0), Stroke::new(1.0_f32, p.accent));
                }

                if response.clicked() {
                    action = Some(RowAction::Select(pos));
                }
                if response.double_clicked() {
                    action = Some(RowAction::Open(full_path.clone()));
                }
                attach_context_menu(&response, entry, m.entry_index, &full_path, is_fav, &mut action);

                let inner_rect = rect.shrink2(Vec2::new(10.0, 5.0));
                let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner_rect));

                child_ui.horizontal_centered(|ui| {
                    draw_badge(ui, entry, 44.0, 28.0);
                    ui.add_space(8.0);

                    let info_width = (ui.available_width() - 220.0).max(180.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(info_width, inner_rect.height()),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.horizontal(|ui| {
                                if is_fav {
                                    ui.label(RichText::new("★").size(13.0).color(p.warning));
                                }
                                let name_mask =
                                    compute_highlight_mask(&entry.name, props.highlight_tokens);
                                let name_job = build_highlighted_job(
                                    &entry.name,
                                    &name_mask,
                                    14.5,
                                    p.text_primary,
                                    p.hl_fg,
                                    p.hl_bg,
                                );
                                ui.add(egui::Label::new(name_job).truncate());
                            });

                            let dir_mask =
                                compute_highlight_mask(&entry.dir, props.highlight_tokens);
                            let dir_job = build_highlighted_job(
                                &entry.dir,
                                &dir_mask,
                                11.5,
                                p.text_secondary,
                                p.hl_fg,
                                p.hl_bg,
                            );
                            ui.add(egui::Label::new(dir_job).truncate());

                            if let Some(snip) = snippet {
                                let snip_line = format!(
                                    "L{} ({}x): {}",
                                    snip.line_number, snip.match_count, snip.snippet
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(snip_line)
                                            .size(11.0)
                                            .monospace()
                                            .color(p.hl_fg),
                                    )
                                    .truncate(),
                                );
                            }
                        },
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if is_selected || is_hovered {
                            if ui
                                .small_button(if is_fav { "★" } else { "☆" })
                                .on_hover_text("Fixar / Remover dos Favoritos")
                                .clicked()
                            {
                                action = Some(RowAction::ToggleFavorite(m.entry_index));
                            }
                            if ui
                                .small_button("Copiar")
                                .on_hover_text("Copiar caminho completo (Ctrl+Shift+C)")
                                .clicked()
                            {
                                action = Some(RowAction::CopyPath(full_path.clone()));
                            }
                            if ui
                                .small_button("Pasta")
                                .on_hover_text("Revelar no Windows Explorer (Ctrl+Enter)")
                                .clicked()
                            {
                                action = Some(RowAction::Reveal(full_path.clone()));
                            }
                            if ui
                                .small_button(RichText::new("Abrir").color(p.accent))
                                .on_hover_text("Abrir arquivo (Enter)")
                                .clicked()
                            {
                                action = Some(RowAction::Open(full_path.clone()));
                            }
                        } else {
                            ui.vertical(|ui| {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Min),
                                    |ui| {
                                        let size_str = if entry.is_dir {
                                            "Pasta".to_string()
                                        } else {
                                            format_size(entry.size)
                                        };
                                        ui.label(
                                            RichText::new(size_str)
                                                .size(12.0)
                                                .strong()
                                                .color(p.text_primary),
                                        );
                                    },
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Min),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format_timestamp(entry.modified_secs))
                                                .size(11.0)
                                                .color(p.text_muted),
                                        );
                                    },
                                );
                            });
                        }
                    });
                });
            }
        });

    action
}

fn show_compact_table(ui: &mut egui::Ui, props: ResultsListProps<'_>) -> Option<RowAction> {
    let p = props.palette;
    let total_w = ui.available_width();
    let col_badge = 48.0;
    let col_size = 86.0;
    let col_date = 122.0;
    let remaining = (total_w - col_badge - col_size - col_date - 42.0).max(200.0);
    let col_name = remaining * 0.42;
    let col_dir = remaining * 0.58;

    // Cabeçalho fixo das colunas
    egui::Frame::none()
        .fill(p.bg_panel)
        .stroke(Stroke::new(1.0_f32, p.border))
        .rounding(Rounding::same(6.0))
        .inner_margin(egui::Margin::symmetric(8.0, 5.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                header_cell(ui, "TIPO", col_badge, p);
                header_cell(ui, "NOME", col_name, p);
                header_cell(ui, "CAMINHO", col_dir, p);
                header_cell(ui, "TAMANHO", col_size, p);
                header_cell(ui, "MODIFICADO", col_date, p);
            });
        });

    ui.add_space(3.0);

    let mut action: Option<RowAction> = None;

    ScrollArea::vertical()
        .id_salt("burn_results_scroll_table")
        .auto_shrink([false, false])
        .show_rows(ui, TABLE_ROW_HEIGHT, props.matches.len(), |ui, row_range| {
            for pos in row_range {
                let m = props.matches[pos];
                let entry = &props.entries[m.entry_index];
                let full_path = entry.full_path();
                let is_selected = props.selected_pos == Some(pos);
                let is_fav = (props.favorites_lookup)(&full_path);

                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), TABLE_ROW_HEIGHT - 1.0),
                    Sense::click(),
                );

                let is_hovered = response.hovered();
                let row_bg = row_background(pos, is_selected, is_hovered, p);
                ui.painter().rect_filled(rect, Rounding::same(4.0), row_bg);
                if is_selected {
                    ui.painter()
                        .rect_stroke(rect, Rounding::same(4.0), Stroke::new(1.0_f32, p.accent));
                }

                if response.clicked() {
                    action = Some(RowAction::Select(pos));
                }
                if response.double_clicked() {
                    action = Some(RowAction::Open(full_path.clone()));
                }
                attach_context_menu(&response, entry, m.entry_index, &full_path, is_fav, &mut action);

                let inner_rect = rect.shrink2(Vec2::new(8.0, 3.0));
                let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner_rect));

                child_ui.horizontal_centered(|ui| {
                    draw_badge(ui, entry, 40.0, 20.0);
                    ui.add_space(6.0);

                    // Coluna Nome
                    ui.allocate_ui_with_layout(
                        Vec2::new(col_name, inner_rect.height()),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            if is_fav {
                                ui.label(RichText::new("★").size(11.5).color(p.warning));
                            }
                            let name_mask =
                                compute_highlight_mask(&entry.name, props.highlight_tokens);
                            let name_job = build_highlighted_job(
                                &entry.name,
                                &name_mask,
                                12.5,
                                p.text_primary,
                                p.hl_fg,
                                p.hl_bg,
                            );
                            ui.add(egui::Label::new(name_job).truncate());
                        },
                    );

                    // Coluna Caminho
                    ui.allocate_ui_with_layout(
                        Vec2::new(col_dir, inner_rect.height()),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let dir_mask =
                                compute_highlight_mask(&entry.dir, props.highlight_tokens);
                            let dir_job = build_highlighted_job(
                                &entry.dir,
                                &dir_mask,
                                11.5,
                                p.text_secondary,
                                p.hl_fg,
                                p.hl_bg,
                            );
                            ui.add(egui::Label::new(dir_job).truncate());
                        },
                    );

                    // Coluna Tamanho
                    ui.allocate_ui_with_layout(
                        Vec2::new(col_size, inner_rect.height()),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            let size_str = if entry.is_dir {
                                "Pasta".to_string()
                            } else {
                                format_size(entry.size)
                            };
                            ui.label(RichText::new(size_str).size(11.5).color(p.text_primary));
                        },
                    );

                    // Coluna Data
                    ui.allocate_ui_with_layout(
                        Vec2::new(col_date, inner_rect.height()),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.label(
                                RichText::new(format_timestamp(entry.modified_secs))
                                    .size(11.0)
                                    .color(p.text_muted),
                            );
                        },
                    );
                });
            }
        });

    action
}

fn header_cell(ui: &mut egui::Ui, title: &str, width: f32, palette: Palette) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 16.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.label(
                RichText::new(title)
                    .size(10.5)
                    .strong()
                    .color(palette.text_muted),
            );
        },
    );
}

fn row_background(pos: usize, is_selected: bool, is_hovered: bool, p: Palette) -> Color32 {
    if is_selected {
        p.bg_row_selected
    } else if is_hovered {
        p.bg_row_hover
    } else if pos % 2 == 1 {
        p.bg_row_alt
    } else {
        p.bg_app
    }
}

fn draw_badge(ui: &mut egui::Ui, entry: &FileEntry, width: f32, height: f32) {
    let badge_color = category_color(entry.category);
    let badge_text = if !entry.is_dir && !entry.ext_lower.is_empty() && entry.ext_lower.len() <= 4 {
        entry.ext_lower.to_ascii_uppercase()
    } else {
        entry.category.badge().to_string()
    };

    let (badge_rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter()
        .rect_filled(badge_rect, Rounding::same(5.0), badge_color);
    ui.painter().text(
        badge_rect.center(),
        egui::Align2::CENTER_CENTER,
        badge_text,
        egui::FontId::proportional(if height < 24.0 { 9.5 } else { 10.5 }),
        Color32::WHITE,
    );
}

fn attach_context_menu(
    response: &egui::Response,
    entry: &FileEntry,
    entry_index: usize,
    full_path: &str,
    is_fav: bool,
    action: &mut Option<RowAction>,
) {
    response.context_menu(|ui| {
        if ui.button("Abrir Arquivo (Enter)").clicked() {
            *action = Some(RowAction::Open(full_path.to_string()));
            ui.close_menu();
        }
        if ui.button("Mostrar no Windows Explorer (Ctrl+Enter)").clicked() {
            *action = Some(RowAction::Reveal(full_path.to_string()));
            ui.close_menu();
        }
        if ui.button("Abrir Pasta Pai").clicked() {
            *action = Some(RowAction::OpenParent(full_path.to_string()));
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Abrir no VS Code").clicked() {
            *action = Some(RowAction::OpenInVsCode(full_path.to_string()));
            ui.close_menu();
        }
        if ui.button("Abrir Terminal na Pasta").clicked() {
            *action = Some(RowAction::OpenTerminal {
                path: full_path.to_string(),
                is_dir: entry.is_dir,
            });
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Copiar Caminho Completo (Ctrl+Shift+C)").clicked() {
            *action = Some(RowAction::CopyPath(full_path.to_string()));
            ui.close_menu();
        }
        if ui.button("Copiar Apenas o Nome").clicked() {
            *action = Some(RowAction::CopyName(entry.name.clone()));
            ui.close_menu();
        }
        if ui.button("Copiar Caminho da Pasta").clicked() {
            *action = Some(RowAction::CopyParentDir(entry.dir.clone()));
            ui.close_menu();
        }
        ui.separator();
        let fav_text = if is_fav {
            "☆ Remover dos Favoritos"
        } else {
            "★ Fixar nos Favoritos"
        };
        if ui.button(fav_text).clicked() {
            *action = Some(RowAction::ToggleFavorite(entry_index));
            ui.close_menu();
        }
    });
}
