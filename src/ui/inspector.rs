//! Painel lateral direito de detalhes completos e previa instantanea de texto.

use crate::format::{format_count, format_size, format_timestamp, is_previewable_text};
use crate::model::FileEntry;
use crate::ui::theme::{category_color, Palette};
use egui::{Color32, Frame, Margin, RichText, Rounding, ScrollArea, Stroke};

/// Acoes acionadas a partir do painel lateral de inspecao.
#[derive(Debug, Clone)]
pub enum InspectorAction {
    Open(String),
    Reveal(String),
    OpenParent(String),
    CopyPath(String),
}

/// Renderiza os metadados completos e a previa do arquivo selecionado.
pub fn show_inspector(
    ui: &mut egui::Ui,
    entry: Option<&FileEntry>,
    preview_text: Option<&Result<String, String>>,
    palette: Palette,
) -> Option<InspectorAction> {
    let mut action = None;

    let Some(entry) = entry else {
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            ui.label(
                RichText::new("Detalhes do Arquivo")
                    .size(15.0)
                    .strong()
                    .color(palette.text_primary),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(
                    "Clique em qualquer resultado para visualizar caminho completo, metadados e previa rapida.",
                )
                .size(12.5)
                .color(palette.text_secondary),
            );
        });
        return None;
    };

    let full_path = entry.full_path();

    // Cabecalho do item selecionado
    ui.horizontal(|ui| {
        let badge_color = category_color(entry.category);
        Frame::none()
            .fill(badge_color)
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(8.0, 4.0))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(entry.category.badge())
                        .size(11.0)
                        .strong()
                        .color(Color32::WHITE),
                );
            });

        ui.label(
            RichText::new(entry.category.label())
                .size(12.0)
                .color(palette.text_secondary),
        );
    });

    ui.add_space(6.0);
    ui.label(
        RichText::new(&entry.name)
            .size(16.0)
            .strong()
            .color(palette.text_primary),
    );
    ui.add_space(8.0);

    // Botoes de acao imediata
    ui.horizontal_wrapped(|ui| {
        let open_btn = egui::Button::new(
            RichText::new("Abrir Arquivo")
                .size(12.5)
                .strong()
                .color(Color32::WHITE),
        )
        .fill(palette.accent)
        .rounding(Rounding::same(6.0));
        if ui.add(open_btn).clicked() {
            action = Some(InspectorAction::Open(full_path.clone()));
        }

        if ui.button("Mostrar no Explorer").clicked() {
            action = Some(InspectorAction::Reveal(full_path.clone()));
        }
        if ui.button("Abrir Pasta").clicked() {
            action = Some(InspectorAction::OpenParent(full_path.clone()));
        }
        if ui.button("Copiar Caminho").clicked() {
            action = Some(InspectorAction::CopyPath(full_path.clone()));
        }
    });

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);

    // Cartao de metadados
    Frame::none()
        .fill(palette.bg_input)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::symmetric(10.0, 8.0))
        .show(ui, |ui| {
            metadata_row(ui, "Unidade", &format!("{}:\\", entry.drive), palette);
            metadata_row(
                ui,
                "Tamanho",
                &if entry.is_dir {
                    "Diretorio".to_string()
                } else {
                    format!(
                        "{} ({} bytes)",
                        format_size(entry.size),
                        format_count(entry.size as usize)
                    )
                },
                palette,
            );
            metadata_row(
                ui,
                "Modificado",
                &format_timestamp(entry.modified_secs),
                palette,
            );
            if !entry.ext_lower.is_empty() {
                metadata_row(ui, "Extensao", &format!(".{}", entry.ext_lower), palette);
            }

            ui.add_space(4.0);
            ui.label(
                RichText::new("Caminho completo")
                    .size(11.0)
                    .color(palette.text_muted),
            );
            ui.label(
                RichText::new(&full_path)
                    .size(11.5)
                    .monospace()
                    .color(palette.text_secondary),
            );
        });

    ui.add_space(10.0);

    // Previa instantanea para arquivos de texto/codigo
    if !entry.is_dir && is_previewable_text(&entry.ext_lower) {
        ui.label(
            RichText::new("Previa Rapida (UTF-8)")
                .size(12.5)
                .strong()
                .color(palette.text_primary),
        );
        ui.add_space(4.0);

        Frame::none()
            .fill(palette.bg_input)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .rounding(Rounding::same(8.0))
            .inner_margin(Margin::symmetric(10.0, 8.0))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("burn_preview_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match preview_text {
                        Some(Ok(content)) => {
                            ui.label(
                                RichText::new(content)
                                    .size(11.5)
                                    .monospace()
                                    .color(palette.text_secondary),
                            );
                        }
                        Some(Err(err)) => {
                            ui.label(RichText::new(err).size(12.0).color(palette.warning));
                        }
                        None => {
                            ui.label(
                                RichText::new("Carregando previa...")
                                    .size(12.0)
                                    .color(palette.text_muted),
                            );
                        }
                    });
            });
    } else {
        ui.label(
            RichText::new(
                "Dica: pressione Enter para abrir o arquivo ou Ctrl+Enter para destacar no Explorer.",
            )
            .size(11.5)
            .color(palette.text_muted),
        );
    }

    action
}

fn metadata_row(ui: &mut egui::Ui, label: &str, value: &str, palette: Palette) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{label}:"))
                .size(11.5)
                .color(palette.text_muted),
        );
        ui.label(
            RichText::new(value)
                .size(12.0)
                .strong()
                .color(palette.text_primary),
        );
    });
}
