//! Painel lateral direito de detalhes completos, ações rápidas, prévia de imagem
//! (PNG/JPG/WEBP/BMP/GIF/ICO) e prévia instantânea de texto UTF-8.

use crate::format::{
    format_count, format_size, format_timestamp, is_previewable_image, is_previewable_text,
};
use crate::model::{ContentSnippet, FileEntry};
use crate::ui::quick_viewer::can_quick_view;
use crate::ui::theme::{category_color, Palette};
use egui::{Color32, Frame, Margin, RichText, Rounding, ScrollArea, Stroke, TextureHandle, Vec2};

/// Estado da prévia visual de imagem mantida em cache na GPU pelo `egui`.
pub enum ImagePreviewState {
    None,
    Loaded {
        texture: TextureHandle,
        orig_width: u32,
        orig_height: u32,
    },
    Error(String),
}

/// Ações acionadas a partir do painel lateral de inspeção.
#[derive(Debug, Clone)]
pub enum InspectorAction {
    QuickView,
    Open(String),
    Reveal(String),
    OpenParent(String),
    OpenInVsCode(String),
    OpenTerminal { path: String, is_dir: bool },
    CopyPath(String),
    CopyName(String),
    ToggleFavorite,
}

/// Renderiza os metadados completos, ações extras e prévia (imagem ou texto) do item selecionado.
pub fn show_inspector(
    ui: &mut egui::Ui,
    entry: Option<&FileEntry>,
    is_favorite: bool,
    snippet: Option<&ContentSnippet>,
    text_preview: Option<&Result<String, String>>,
    image_preview: &ImagePreviewState,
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
                    "Clique em qualquer resultado para visualizar metadados, ações rápidas e prévia instantânea de texto ou imagem.",
                )
                .size(12.5)
                .color(palette.text_secondary),
            );
        });
        return None;
    };

    let full_path = entry.full_path();

    // Cabeçalho com badge + botão de favorito (★)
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

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let fav_btn_text = if is_favorite {
                RichText::new("★ Fixado").size(11.5).color(palette.warning)
            } else {
                RichText::new("☆ Fixar").size(11.5).color(palette.text_secondary)
            };
            if ui.button(fav_btn_text).clicked() {
                action = Some(InspectorAction::ToggleFavorite);
            }
        });
    });

    ui.add_space(6.0);
    ui.label(
        RichText::new(&entry.name)
            .size(15.5)
            .strong()
            .color(palette.text_primary),
    );
    ui.add_space(8.0);

    // Botões de ação imediata
    ui.horizontal_wrapped(|ui| {
        if can_quick_view(&entry.ext_lower, entry.is_dir) {
            let view_btn = egui::Button::new(
                RichText::new("Visualizar")
                    .size(12.0)
                    .strong()
                    .color(Color32::WHITE),
            )
            .fill(palette.accent)
            .rounding(Rounding::same(6.0));
            if ui
                .add(view_btn)
                .on_hover_text(
                    "Abrir instantaneamente no visualizador interno do Burn (Ctrl+P / Espaço)",
                )
                .clicked()
            {
                action = Some(InspectorAction::QuickView);
            }

            if ui
                .button("Abrir no Windows")
                .on_hover_text("Abrir com o programa padrão do Windows (Enter)")
                .clicked()
            {
                action = Some(InspectorAction::Open(full_path.clone()));
            }
        } else {
            let open_btn = egui::Button::new(
                RichText::new("Abrir")
                    .size(12.0)
                    .strong()
                    .color(Color32::WHITE),
            )
            .fill(palette.accent)
            .rounding(Rounding::same(6.0));
            if ui.add(open_btn).clicked() {
                action = Some(InspectorAction::Open(full_path.clone()));
            }
        }

        if ui.button("Explorer").clicked() {
            action = Some(InspectorAction::Reveal(full_path.clone()));
        }
        if ui.button("VS Code").clicked() {
            action = Some(InspectorAction::OpenInVsCode(full_path.clone()));
        }
        if ui.button("Terminal").clicked() {
            action = Some(InspectorAction::OpenTerminal {
                path: full_path.clone(),
                is_dir: entry.is_dir,
            });
        }
        if ui.button("Abrir Pasta").clicked() {
            action = Some(InspectorAction::OpenParent(full_path.clone()));
        }
        if ui.button("Copiar Caminho").clicked() {
            action = Some(InspectorAction::CopyPath(full_path.clone()));
        }
        if ui.button("Copiar Nome").clicked() {
            action = Some(InspectorAction::CopyName(entry.name.clone()));
        }
    });

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);

    // Cartão de metadados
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
                    "Diretório".to_string()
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
                metadata_row(ui, "Extensão", &format!(".{}", entry.ext_lower), palette);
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

    // Cartão de trecho encontrado quando busca por conteúdo (Grep) estiver ativa
    if let Some(snip) = snippet {
        ui.add_space(8.0);
        Frame::none()
            .fill(palette.accent_soft)
            .stroke(Stroke::new(1.0_f32, palette.accent))
            .rounding(Rounding::same(8.0))
            .inner_margin(Margin::symmetric(10.0, 7.0))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!(
                        "Ocorrência no conteúdo — Linha {} ({} ocorrência(s))",
                        snip.line_number, snip.match_count
                    ))
                    .size(11.5)
                    .strong()
                    .color(palette.hl_fg),
                );
                ui.label(
                    RichText::new(&snip.snippet)
                        .size(11.5)
                        .monospace()
                        .color(palette.text_primary),
                );
            });
    }

    ui.add_space(10.0);

    // Prévia visual de imagem
    if !entry.is_dir && is_previewable_image(&entry.ext_lower) {
        ui.label(
            RichText::new("Prévia da Imagem")
                .size(12.5)
                .strong()
                .color(palette.text_primary),
        );
        ui.add_space(4.0);

        Frame::none()
            .fill(palette.bg_input)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .rounding(Rounding::same(8.0))
            .inner_margin(Margin::symmetric(10.0, 10.0))
            .show(ui, |ui| match image_preview {
                ImagePreviewState::Loaded {
                    texture,
                    orig_width,
                    orig_height,
                } => {
                    let avail_w = ui.available_width().max(120.0);
                    let max_h = 260.0_f32;
                    let tex_size = texture.size_vec2();
                    let scale = (avail_w / tex_size.x).min(max_h / tex_size.y).min(1.0);
                    let display_size = Vec2::new(tex_size.x * scale, tex_size.y * scale);

                    ui.vertical_centered(|ui| {
                        ui.add(
                            egui::Image::new((texture.id(), display_size))
                                .rounding(Rounding::same(6.0)),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!("Resolução original: {orig_width} × {orig_height} px"))
                                .size(11.0)
                                .color(palette.text_muted),
                        );
                    });
                }
                ImagePreviewState::Error(err) => {
                    ui.label(RichText::new(err).size(12.0).color(palette.warning));
                }
                ImagePreviewState::None => {
                    ui.label(
                        RichText::new("Carregando miniatura...")
                            .size(12.0)
                            .color(palette.text_muted),
                    );
                }
            });
    } else if !entry.is_dir && is_previewable_text(&entry.ext_lower) {
        // Prévia instantânea para arquivos de texto/código
        ui.label(
            RichText::new("Prévia Rápida (UTF-8)")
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
                    .show(ui, |ui| match text_preview {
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
                                RichText::new("Carregando prévia...")
                                    .size(12.0)
                                    .color(palette.text_muted),
                            );
                        }
                    });
            });
    } else {
        ui.label(
            RichText::new(
                "Dica: clique com o botão direito em qualquer item para ações extras (VS Code, Terminal, Favoritos).",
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
