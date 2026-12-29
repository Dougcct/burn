//! Lista virtualizada de resultados de alta visibilidade (60 FPS com milhares de itens).

use crate::format::{format_size, format_timestamp};
use crate::model::{FileEntry, SearchMatch};
use crate::search::compute_highlight_mask;
use crate::ui::theme::{build_highlighted_job, category_color, Palette};
use egui::{Color32, RichText, Rounding, ScrollArea, Sense, Stroke, Vec2};

const ROW_HEIGHT: f32 = 54.0;

/// Acao executada pelo usuario diretamente em uma linha da lista.
#[derive(Debug, Clone)]
pub enum RowAction {
    /// Seleciona o item para exibicao no painel lateral.
    Select(usize),
    /// Abre o arquivo ou pasta no aplicativo padrao do Windows.
    Open(String),
    /// Abre o Windows Explorer com o arquivo selecionado.
    Reveal(String),
    /// Copia o caminho completo para a area de transferencia.
    CopyPath(String),
}

/// Renderiza a lista virtualizada de resultados usando `ScrollArea::show_rows`.
pub fn show_results_list(
    ui: &mut egui::Ui,
    entries: &[FileEntry],
    matches: &[SearchMatch],
    highlight_tokens: &[String],
    selected_pos: Option<usize>,
    palette: Palette,
    is_indexing: bool,
) -> Option<RowAction> {
    if matches.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(60.0);
                if entries.is_empty() && is_indexing {
                    ui.label(
                        RichText::new("Indexando seus discos do Windows...")
                            .size(18.0)
                            .strong()
                            .color(palette.accent),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Os arquivos aparecerao automaticamente conforme a varredura avanca.",
                        )
                        .size(13.0)
                        .color(palette.text_secondary),
                    );
                } else {
                    ui.label(
                        RichText::new("Nenhum arquivo encontrado")
                            .size(18.0)
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Tente termos mais curtos ou remova filtros (ex.: ext:pdf, d:, >1mb).",
                        )
                        .size(13.0)
                        .color(palette.text_secondary),
                    );
                }
            });
        });
        return None;
    }

    let mut action: Option<RowAction> = None;

    ScrollArea::vertical()
        .id_salt("burn_results_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, ROW_HEIGHT, matches.len(), |ui, row_range| {
            for pos in row_range {
                let m = matches[pos];
                let entry = &entries[m.entry_index];
                let is_selected = selected_pos == Some(pos);

                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), ROW_HEIGHT - 2.0),
                    Sense::click(),
                );

                let is_hovered = response.hovered();
                let row_bg = if is_selected {
                    palette.bg_row_selected
                } else if is_hovered {
                    palette.bg_row_hover
                } else if pos % 2 == 1 {
                    palette.bg_row_alt
                } else {
                    palette.bg_app
                };

                ui.painter()
                    .rect_filled(rect, Rounding::same(6.0), row_bg);

                if is_selected {
                    ui.painter().rect_stroke(
                        rect,
                        Rounding::same(6.0),
                        Stroke::new(1.0_f32, palette.accent),
                    );
                }

                if response.clicked() {
                    action = Some(RowAction::Select(pos));
                }
                if response.double_clicked() {
                    action = Some(RowAction::Open(entry.full_path()));
                }

                // Conteudo interno da linha
                let inner_rect = rect.shrink2(Vec2::new(10.0, 5.0));
                let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner_rect));

                child_ui.horizontal_centered(|ui| {
                    // Badge colorido da categoria / extensao
                    let badge_color = category_color(entry.category);
                    let badge_text = if !entry.is_dir
                        && !entry.ext_lower.is_empty()
                        && entry.ext_lower.len() <= 4
                    {
                        entry.ext_lower.to_ascii_uppercase()
                    } else {
                        entry.category.badge().to_string()
                    };

                    let (badge_rect, _) =
                        ui.allocate_exact_size(Vec2::new(44.0, 28.0), Sense::hover());
                    ui.painter()
                        .rect_filled(badge_rect, Rounding::same(6.0), badge_color);
                    ui.painter().text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        badge_text,
                        egui::FontId::proportional(10.5),
                        Color32::WHITE,
                    );

                    ui.add_space(8.0);

                    // Coluna central: Nome destacado + caminho completo
                    let info_width = (ui.available_width() - 220.0).max(180.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(info_width, inner_rect.height()),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            let name_mask = compute_highlight_mask(&entry.name, highlight_tokens);
                            let name_job = build_highlighted_job(
                                &entry.name,
                                &name_mask,
                                14.5,
                                palette.text_primary,
                                palette.hl_fg,
                                palette.hl_bg,
                            );
                            ui.add(egui::Label::new(name_job).truncate());

                            let dir_mask = compute_highlight_mask(&entry.dir, highlight_tokens);
                            let dir_job = build_highlighted_job(
                                &entry.dir,
                                &dir_mask,
                                11.5,
                                palette.text_secondary,
                                palette.hl_fg,
                                palette.hl_bg,
                            );
                            ui.add(egui::Label::new(dir_job).truncate());
                        },
                    );

                    // Coluna direita: acoes rapidas (quando selecionado/hover) ou tamanho + data
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if is_selected || is_hovered {
                            if ui
                                .small_button("Copiar")
                                .on_hover_text("Copiar caminho completo (Ctrl+C)")
                                .clicked()
                            {
                                action = Some(RowAction::CopyPath(entry.full_path()));
                            }
                            if ui
                                .small_button("Pasta")
                                .on_hover_text("Revelar no Windows Explorer (Ctrl+Enter)")
                                .clicked()
                            {
                                action = Some(RowAction::Reveal(entry.full_path()));
                            }
                            if ui
                                .small_button(RichText::new("Abrir").color(palette.accent))
                                .on_hover_text("Abrir arquivo (Enter)")
                                .clicked()
                            {
                                action = Some(RowAction::Open(entry.full_path()));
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
                                                .color(palette.text_primary),
                                        );
                                    },
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Min),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format_timestamp(entry.modified_secs))
                                                .size(11.0)
                                                .color(palette.text_muted),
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
