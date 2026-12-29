//! Cabecalho superior com barra de busca em destaque, chips de categoria e unidades.

use crate::model::{DriveInfo, DriveKind, FileCategory, SortOrder};
use crate::ui::theme::Palette;
use egui::{Color32, FontId, Frame, Margin, RichText, Rounding, Stroke, TextEdit};

/// Acoes disparadas pelo usuario na barra superior.
#[derive(Debug, Default)]
pub struct SearchBarEvents {
    pub query_changed: bool,
    pub filters_changed: bool,
    pub toggle_theme: bool,
    pub toggle_inspector: bool,
    pub toggle_hidden: bool,
    pub request_reindex: bool,
    pub cancel_reindex: bool,
    pub drives_changed: bool,
}

/// Parametros de estado necessarios para desenhar a barra superior.
pub struct SearchBarProps<'a> {
    pub query: &'a mut String,
    pub category: &'a mut FileCategory,
    pub sort: &'a mut SortOrder,
    pub drives: &'a mut [DriveInfo],
    pub dark_mode: bool,
    pub show_inspector: bool,
    pub include_hidden: bool,
    pub is_indexing: bool,
    pub focus_search_requested: &'a mut bool,
    pub palette: Palette,
}

/// Renderiza o cabecalho, campo de busca principal e barra de filtros rapidos.
pub fn show_search_bar(ui: &mut egui::Ui, props: SearchBarProps<'_>) -> SearchBarEvents {
    let mut events = SearchBarEvents::default();
    let p = props.palette;

    // Linha 1: Marca Burn + controles rapidos
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("BURN")
                .size(20.0)
                .strong()
                .color(p.accent),
        );
        ui.label(
            RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                .size(11.0)
                .color(p.text_muted),
        );
        ui.separator();
        ui.label(
            RichText::new("Busca Instantanea de Arquivos no Windows")
                .size(12.5)
                .color(p.text_secondary),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if props.is_indexing {
                if ui
                    .button(RichText::new("Cancelar Indexacao").color(p.warning))
                    .clicked()
                {
                    events.cancel_reindex = true;
                }
            } else if ui
                .button("Reindexar (F5)")
                .on_hover_text("Atualiza o indice de todas as unidades selecionadas")
                .clicked()
            {
                events.request_reindex = true;
            }

            let inspector_label = if props.show_inspector {
                "Ocultar Detalhes"
            } else {
                "Mostrar Detalhes"
            };
            if ui.button(inspector_label).clicked() {
                events.toggle_inspector = true;
            }

            let theme_label = if props.dark_mode {
                "Tema Claro"
            } else {
                "Tema Escuro"
            };
            if ui.button(theme_label).clicked() {
                events.toggle_theme = true;
            }

            let hidden_label = if props.include_hidden {
                "Ocultos: SIM"
            } else {
                "Ocultos: NAO"
            };
            if ui
                .selectable_label(props.include_hidden, hidden_label)
                .on_hover_text("Inclui arquivos ocultos e de sistema na proxima indexacao")
                .clicked()
            {
                events.toggle_hidden = true;
            }
        });
    });

    ui.add_space(8.0);

    // Linha 2: Caixa de busca principal com foco automatico e alto contraste
    let search_id = egui::Id::new("burn_main_search_input");
    Frame::none()
        .fill(p.bg_input)
        .stroke(Stroke::new(1.5_f32, p.accent))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("BUSCAR")
                        .size(11.0)
                        .strong()
                        .color(p.accent),
                );
                ui.add_space(4.0);

                let response = ui.add(
                    TextEdit::singleline(props.query)
                        .id(search_id)
                        .hint_text(
                            "Digite o nome do arquivo... (Ex.: relatorio 2026 ext:pdf d: >1mb)",
                        )
                        .desired_width(ui.available_width() - 78.0)
                        .font(FontId::proportional(17.0))
                        .frame(false),
                );

                if *props.focus_search_requested {
                    ui.memory_mut(|m| m.request_focus(search_id));
                    *props.focus_search_requested = false;
                }

                if response.changed() {
                    events.query_changed = true;
                }

                if !props.query.is_empty()
                    && ui
                        .button(RichText::new("Limpar").size(12.0).color(p.text_secondary))
                        .on_hover_text("Limpar pesquisa (Esc)")
                        .clicked()
                {
                    props.query.clear();
                    events.query_changed = true;
                    *props.focus_search_requested = true;
                }
            });
        });

    ui.add_space(8.0);

    // Linha 3: Chips de categoria + seletor de ordenacao
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        for &cat in FileCategory::filter_chips() {
            let selected = *props.category == cat;
            let fill = if selected { p.accent } else { p.bg_input };
            let text_color = if selected {
                Color32::WHITE
            } else {
                p.text_secondary
            };

            let btn = egui::Button::new(RichText::new(cat.label()).size(12.0).color(text_color))
                .fill(fill)
                .stroke(Stroke::new(
                    1.0_f32,
                    if selected { p.accent } else { p.border },
                ))
                .rounding(Rounding::same(14.0));

            if ui.add(btn).clicked() && !selected {
                *props.category = cat;
                events.filters_changed = true;
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            egui::ComboBox::from_id_salt("burn_sort_order")
                .selected_text(props.sort.label())
                .width(135.0)
                .show_ui(ui, |ui| {
                    for &order in SortOrder::all() {
                        if ui
                            .selectable_value(props.sort, order, order.label())
                            .changed()
                        {
                            events.filters_changed = true;
                        }
                    }
                });
            ui.label(
                RichText::new("Ordenar:")
                    .size(12.0)
                    .color(p.text_muted),
            );
        });
    });

    ui.add_space(6.0);

    // Linha 4: Unidades de disco detectadas no Windows (C:, D:, A:, U: [Rede]...)
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new("Unidades:")
                .size(12.0)
                .strong()
                .color(p.text_muted),
        );

        for drive in props.drives.iter_mut() {
            let suffix = match drive.kind {
                DriveKind::Network => " (Rede)",
                DriveKind::Removable => " (USB)",
                DriveKind::CdRom => " (CD)",
                _ => "",
            };
            let label = format!("{}:{}", drive.letter, suffix);
            let fill = if drive.enabled {
                p.accent_soft
            } else {
                p.bg_input
            };
            let stroke_color = if drive.enabled { p.accent } else { p.border };
            let text_color = if drive.enabled {
                p.text_primary
            } else {
                p.text_muted
            };

            let btn = egui::Button::new(RichText::new(label).size(11.5).color(text_color))
                .fill(fill)
                .stroke(Stroke::new(1.0_f32, stroke_color))
                .rounding(Rounding::same(6.0));

            let tip = format!(
                "{} ({}) - Clique para ativar/desativar na busca",
                drive.root,
                drive.kind.label()
            );
            if ui.add(btn).on_hover_text(tip).clicked() {
                drive.enabled = !drive.enabled;
                events.filters_changed = true;
                events.drives_changed = true;
            }
        }
    });

    events
}
