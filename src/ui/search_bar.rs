//! Cabeçalho superior refinado com barra de busca, histórico, busca por conteúdo,
//! favoritos, filtros de categoria/data/unidades e exportação CSV/TXT.

use crate::export::ExportFormat;
use crate::model::{DateFilter, DriveInfo, DriveKind, FileCategory, PinnedItem, SortOrder, ViewMode};
use crate::ui::theme::Palette;
use egui::{Color32, FontId, Frame, Margin, RichText, Rounding, Stroke, TextEdit};

/// Ações disparadas pelo usuário na barra superior.
#[derive(Debug, Default)]
pub struct SearchBarEvents {
    pub query_changed: bool,
    pub filters_changed: bool,
    pub view_mode_changed: bool,
    pub toggle_theme: bool,
    pub toggle_inspector: bool,
    pub open_settings: bool,
    pub request_reindex: bool,
    pub cancel_reindex: bool,
    pub drives_changed: bool,
    pub export_format: Option<ExportFormat>,
    pub clear_history: bool,
    pub select_history_query: Option<String>,
    pub trigger_content_search: bool,
    pub cancel_content_search: bool,
    pub clear_content_search: bool,
    pub open_favorite: Option<String>,
    pub reveal_favorite: Option<String>,
    pub remove_favorite: Option<String>,
}

/// Parâmetros de estado necessários para desenhar a barra superior.
pub struct SearchBarProps<'a> {
    pub query: &'a mut String,
    pub content_query: &'a mut String,
    pub content_bar_open: &'a mut bool,
    pub content_searching: bool,
    pub content_status: &'a str,
    pub category: &'a mut FileCategory,
    pub date_filter: &'a mut DateFilter,
    pub sort: &'a mut SortOrder,
    pub view_mode: &'a mut ViewMode,
    pub drives: &'a mut [DriveInfo],
    pub extra_roots_count: usize,
    pub recent_searches: &'a [String],
    pub favorites: &'a [PinnedItem],
    pub show_favorites_bar: &'a mut bool,
    pub dark_mode: bool,
    pub show_inspector: bool,
    pub is_indexing: bool,
    pub has_results: bool,
    pub focus_search_requested: &'a mut bool,
    pub palette: Palette,
}

/// Renderiza o cabeçalho, campo de busca principal, busca por conteúdo e filtros rápidos.
pub fn show_search_bar(ui: &mut egui::Ui, props: SearchBarProps<'_>) -> SearchBarEvents {
    let mut events = SearchBarEvents::default();
    let p = props.palette;

    // Linha 1: Marca Burn + controles compactos
    ui.horizontal(|ui| {
        ui.label(RichText::new("BURN").size(20.0).strong().color(p.accent));
        ui.label(
            RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                .size(11.0)
                .color(p.text_muted),
        );
        ui.separator();
        ui.label(
            RichText::new("Busca Instantânea de Arquivos")
                .size(12.5)
                .color(p.text_secondary),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if props.is_indexing {
                if ui
                    .button(RichText::new("Cancelar Indexação").color(p.warning))
                    .clicked()
                {
                    events.cancel_reindex = true;
                }
            } else if ui
                .button("Reindexar (F5)")
                .on_hover_text("Atualiza o índice de todas as unidades e pastas configuradas")
                .clicked()
            {
                events.request_reindex = true;
            }

            if ui
                .button("Configurações")
                .on_hover_text("Gerenciar pastas excluídas, pastas extras, histórico e cache")
                .clicked()
            {
                events.open_settings = true;
            }

            let theme_label = if props.dark_mode { "Claro" } else { "Escuro" };
            if ui
                .button(theme_label)
                .on_hover_text("Alternar entre tema Escuro e tema Claro")
                .clicked()
            {
                events.toggle_theme = true;
            }

            let inspector_label = if props.show_inspector {
                "Detalhes: ON"
            } else {
                "Detalhes: OFF"
            };
            if ui
                .selectable_label(props.show_inspector, inspector_label)
                .on_hover_text("Mostrar ou ocultar o painel lateral de metadados e prévia")
                .clicked()
            {
                events.toggle_inspector = true;
            }

            // Exportação CSV / TXT
            ui.add_enabled_ui(props.has_results, |ui| {
                ui.menu_button("Exportar ▾", |ui| {
                    if ui.button("Exportar CSV (Excel PT-BR)").clicked() {
                        events.export_format = Some(ExportFormat::Csv);
                        ui.close_menu();
                    }
                    if ui.button("Exportar TXT (Relatório)").clicked() {
                        events.export_format = Some(ExportFormat::Txt);
                        ui.close_menu();
                    }
                });
            });

            // Botão de Favoritos (★)
            let fav_label = format!("★ Favoritos ({})", props.favorites.len());
            if ui
                .selectable_label(*props.show_favorites_bar, fav_label)
                .on_hover_text("Exibir ou ocultar a barra rápida de arquivos e pastas fixados")
                .clicked()
            {
                *props.show_favorites_bar = !*props.show_favorites_bar;
            }

            // Alternância Lista Detalhada vs Tabela Compacta
            let is_table = *props.view_mode == ViewMode::CompactTable;
            let view_label = if is_table {
                "Modo: Tabela"
            } else {
                "Modo: Lista"
            };
            if ui
                .button(view_label)
                .on_hover_text("Alternar entre Lista Detalhada (2 linhas) e Tabela Compacta (colunas)")
                .clicked()
            {
                *props.view_mode = if is_table {
                    ViewMode::Detailed
                } else {
                    ViewMode::CompactTable
                };
                events.view_mode_changed = true;
            }
        });
    });

    ui.add_space(8.0);

    // Linha 2: Caixa de busca principal + Histórico + Botão de Conteúdo (Grep)
    let search_id = egui::Id::new("burn_main_search_input");
    ui.horizontal(|ui| {
        let search_box_width = (ui.available_width() - 215.0).max(260.0);
        Frame::none()
            .fill(p.bg_input)
            .stroke(Stroke::new(1.5_f32, p.accent))
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::symmetric(12.0, 7.0))
            .show(ui, |ui| {
                ui.set_width(search_box_width);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("BUSCAR").size(11.0).strong().color(p.accent));
                    ui.add_space(4.0);

                    let clear_space = if props.query.is_empty() { 8.0 } else { 68.0 };
                    let response = ui.add(
                        TextEdit::singleline(props.query)
                            .id(search_id)
                            .hint_text(
                                "Nome do arquivo... (Ex.: relatório 2026 ext:pdf d: data:7d >1mb)",
                            )
                            .desired_width((ui.available_width() - clear_space).max(120.0))
                            .font(FontId::proportional(16.5))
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
                            .button(RichText::new("Limpar").size(11.5).color(p.text_secondary))
                            .on_hover_text("Limpar pesquisa (Esc)")
                            .clicked()
                    {
                        props.query.clear();
                        events.query_changed = true;
                        *props.focus_search_requested = true;
                    }
                });
            });

        // Menu de Histórico de Buscas Recentes
        ui.menu_button("Histórico ▾", |ui| {
            if props.recent_searches.is_empty() {
                ui.label(
                    RichText::new("Nenhuma busca recente ainda.")
                        .size(12.0)
                        .color(p.text_muted),
                );
            } else {
                for item in props.recent_searches {
                    if ui.button(item).clicked() {
                        events.select_history_query = Some(item.clone());
                        ui.close_menu();
                    }
                }
                ui.separator();
                if ui
                    .button(RichText::new("Limpar histórico").color(p.warning))
                    .clicked()
                {
                    events.clear_history = true;
                    ui.close_menu();
                }
            }
        });

        // Botão de Busca por Conteúdo (Grep)
        let content_active = *props.content_bar_open || !props.content_query.is_empty();
        let content_btn = egui::Button::new(
            RichText::new("Conteúdo")
                .size(12.5)
                .strong()
                .color(if content_active {
                    Color32::WHITE
                } else {
                    p.text_primary
                }),
        )
        .fill(if content_active { p.accent } else { p.bg_input })
        .stroke(Stroke::new(
            1.0_f32,
            if content_active { p.accent } else { p.border },
        ))
        .rounding(Rounding::same(8.0));

        if ui
            .add(content_btn)
            .on_hover_text(
                "Buscar texto DENTRO do conteúdo dos arquivos (TXT, SQL, CSV, LOG, JSON, código)",
            )
            .clicked()
        {
            *props.content_bar_open = !*props.content_bar_open;
        }
    });

    // Barra auxiliar de busca dentro do conteúdo (modo Grep)
    if *props.content_bar_open {
        ui.add_space(6.0);
        Frame::none()
            .fill(p.bg_input)
            .stroke(Stroke::new(1.0_f32, p.border))
            .rounding(Rounding::same(8.0))
            .inner_margin(Margin::symmetric(10.0, 6.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("CONTEÚDO (GREP)")
                            .size(10.5)
                            .strong()
                            .color(p.accent),
                    );
                    let resp = ui.add(
                        TextEdit::singleline(props.content_query)
                            .hint_text(
                                "Texto dentro do arquivo (ex.: SELECT FROM clientes, erro 500)...",
                            )
                            .desired_width((ui.available_width() - 250.0).max(160.0)),
                    );

                    let enter_pressed =
                        resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

                    if props.content_searching {
                        if ui
                            .button(RichText::new("Cancelar").color(p.warning))
                            .clicked()
                        {
                            events.cancel_content_search = true;
                        }
                    } else if ui
                        .button(RichText::new("Pesquisar Conteúdo").color(p.accent))
                        .clicked()
                        || enter_pressed
                    {
                        events.trigger_content_search = true;
                    }

                    if !props.content_query.is_empty() && ui.button("Limpar").clicked() {
                        props.content_query.clear();
                        events.clear_content_search = true;
                    }
                });

                if !props.content_status.is_empty() {
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(props.content_status)
                            .size(11.0)
                            .color(p.text_secondary),
                    );
                }
            });
    }

    ui.add_space(8.0);

    // Linha 3: Chips de categoria + filtro de data + ordenação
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
                .width(126.0)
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
            ui.label(RichText::new("Ordenar:").size(11.5).color(p.text_muted));

            ui.add_space(6.0);

            egui::ComboBox::from_id_salt("burn_date_filter")
                .selected_text(props.date_filter.label())
                .width(124.0)
                .show_ui(ui, |ui| {
                    for &df in DateFilter::all() {
                        if ui
                            .selectable_value(props.date_filter, df, df.label())
                            .changed()
                        {
                            events.filters_changed = true;
                        }
                    }
                });
            ui.label(RichText::new("Data:").size(11.5).color(p.text_muted));
        });
    });

    ui.add_space(6.0);

    // Linha 4: Unidades detectadas no Windows + contagem de pastas extras
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new("Unidades:")
                .size(11.5)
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
                "{} ({}) — Clique para ativar/desativar na busca",
                drive.root,
                drive.kind.label()
            );
            if ui.add(btn).on_hover_text(tip).clicked() {
                drive.enabled = !drive.enabled;
                events.filters_changed = true;
                events.drives_changed = true;
            }
        }

        if props.extra_roots_count > 0 {
            ui.separator();
            ui.label(
                RichText::new(format!(
                    "+{} pasta(s) extra(s)",
                    props.extra_roots_count
                ))
                .size(11.5)
                .color(p.accent),
            );
        }
    });

    // Barra expansível de Favoritos / Fixados (★)
    if *props.show_favorites_bar {
        ui.add_space(6.0);
        Frame::none()
            .fill(p.bg_input)
            .stroke(Stroke::new(1.0_f32, p.border))
            .rounding(Rounding::same(8.0))
            .inner_margin(Margin::symmetric(10.0, 6.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("★ FIXADOS:")
                            .size(11.0)
                            .strong()
                            .color(p.warning),
                    );
                    if props.favorites.is_empty() {
                        ui.label(
                            RichText::new(
                                "Clique com o botão direito em qualquer resultado e escolha 'Fixar nos Favoritos'.",
                            )
                            .size(11.5)
                            .color(p.text_muted),
                        );
                    } else {
                        for fav in props.favorites {
                            let tag = if fav.is_dir { "📁 " } else { "★ " };
                            let resp = ui
                                .button(
                                    RichText::new(format!("{tag}{}", fav.name))
                                        .size(11.5)
                                        .color(p.text_primary),
                                )
                                .on_hover_text(&fav.path);

                            if resp.clicked() {
                                events.open_favorite = Some(fav.path.clone());
                            }
                            resp.context_menu(|ui| {
                                if ui.button("Abrir").clicked() {
                                    events.open_favorite = Some(fav.path.clone());
                                    ui.close_menu();
                                }
                                if ui.button("Mostrar no Explorer").clicked() {
                                    events.reveal_favorite = Some(fav.path.clone());
                                    ui.close_menu();
                                }
                                ui.separator();
                                if ui.button("Remover dos Favoritos").clicked() {
                                    events.remove_favorite = Some(fav.path.clone());
                                    ui.close_menu();
                                }
                            });
                        }
                    }
                });
            });
    }

    events
}
