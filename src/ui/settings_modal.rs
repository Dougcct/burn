//! Janela modal de Configurações na própria interface do Burn.
//!
//! Permite gerenciar pastas excluídas, adicionar pastas extras específicas para
//! indexação, ajustar limites de resultados e limpar histórico ou cache local.

use crate::config::{default_excluded_dirs, AppConfig};
use crate::ui::theme::Palette;
use egui::{Color32, RichText, Rounding, ScrollArea, Stroke};
use std::path::Path;

/// Estado temporario de edicao da janela de configuracoes.
#[derive(Debug, Default)]
pub struct SettingsModalState {
    pub open: bool,
    pub new_extra_root: String,
    pub new_excluded_dir: String,
    pub feedback: Option<String>,
}

/// Eventos disparados pelas acoes da janela de configuracoes.
#[derive(Debug, Default)]
pub struct SettingsEvents {
    pub config_saved: bool,
    pub reindex_requested: bool,
    pub clear_history: bool,
    pub clear_cache: bool,
}

/// Renderiza a janela modal de configuracoes quando `state.open` for `true`.
pub fn show_settings_modal(
    ctx: &egui::Context,
    state: &mut SettingsModalState,
    config: &mut AppConfig,
    palette: Palette,
) -> SettingsEvents {
    let mut events = SettingsEvents::default();
    if !state.open {
        return events;
    }

    let mut is_open = state.open;
    let mut close_requested = false;
    egui::Window::new("Configurações do Burn")
        .open(&mut is_open)
        .collapsible(false)
        .resizable(true)
        .default_width(560.0)
        .default_height(520.0)
        .show(ctx, |ui| {
            ScrollArea::vertical()
                .id_salt("burn_settings_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Seção 1: Opções Gerais
                    ui.label(
                        RichText::new("Geral e Indexação")
                            .size(14.0)
                            .strong()
                            .color(palette.accent),
                    );
                    ui.add_space(4.0);

                    ui.checkbox(
                        &mut config.include_hidden,
                        "Incluir arquivos e pastas ocultos / de sistema",
                    );
                    ui.checkbox(
                        &mut config.include_network_drives,
                        "Habilitar unidades de rede mapeadas (ex.: U:\\) automaticamente",
                    );

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("Limite máximo de resultados exibidos:");
                        ui.add(
                            egui::DragValue::new(&mut config.max_results)
                                .range(200..=15_000)
                                .speed(100),
                        );
                    });

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);

                    // Seção 2: Pastas Extras para Indexar
                    ui.label(
                        RichText::new("Pastas Extras para Indexar")
                            .size(14.0)
                            .strong()
                            .color(palette.accent),
                    );
                    ui.label(
                        RichText::new(
                            "Adicione caminhos específicos (locais ou compartilhamentos \\\\servidor\\pasta) além das unidades padrão.",
                        )
                        .size(11.5)
                        .color(palette.text_secondary),
                    );
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.new_extra_root)
                                .hint_text("Ex.: D:\\Projetos\\Importante ou \\\\servidor\\docs")
                                .desired_width(ui.available_width() - 95.0),
                        );
                        if ui.button("Adicionar").clicked() {
                            let candidate = state.new_extra_root.trim().to_string();
                            if candidate.is_empty() {
                                state.feedback = Some("Informe um caminho de pasta válido.".into());
                            } else if !Path::new(&candidate).is_dir() {
                                state.feedback = Some(format!(
                                    "A pasta '{candidate}' não foi encontrada ou está inacessível."
                                ));
                            } else if !config
                                .extra_roots
                                .iter()
                                .any(|r| r.eq_ignore_ascii_case(&candidate))
                            {
                                config.extra_roots.push(candidate);
                                state.new_extra_root.clear();
                                state.feedback =
                                    Some("Pasta extra adicionada. Clique em Salvar e Reindexar.".into());
                            }
                        }
                    });

                    ui.add_space(4.0);
                    if config.extra_roots.is_empty() {
                        ui.label(
                            RichText::new("Nenhuma pasta extra configurada.")
                                .size(11.5)
                                .color(palette.text_muted),
                        );
                    } else {
                        let mut remove_idx: Option<usize> = None;
                        for (idx, root) in config.extra_roots.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(root)
                                        .size(12.0)
                                        .monospace()
                                        .color(palette.text_primary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("Remover").clicked() {
                                            remove_idx = Some(idx);
                                        }
                                    },
                                );
                            });
                        }
                        if let Some(idx) = remove_idx {
                            config.extra_roots.remove(idx);
                        }
                    }

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);

                    // Seção 3: Pastas Excluídas
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Pastas Excluídas da Indexação")
                                .size(14.0)
                                .strong()
                                .color(palette.accent),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Restaurar Padrões").clicked() {
                                config.excluded_dirs = default_excluded_dirs();
                                state.feedback =
                                    Some("Lista de pastas excluídas restaurada para o padrão.".into());
                            }
                        });
                    });
                    ui.label(
                        RichText::new(
                            "Pastas listadas aqui são ignoradas na varredura para aumentar a velocidade e reduzir ruído.",
                        )
                        .size(11.5)
                        .color(palette.text_secondary),
                    );
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.new_excluded_dir)
                                .hint_text("Ex.: target, .venv, AppData\\Local\\Temp")
                                .desired_width(ui.available_width() - 95.0),
                        );
                        if ui.button("Adicionar").clicked() {
                            let rule = state.new_excluded_dir.trim().to_string();
                            if !rule.is_empty()
                                && !config
                                    .excluded_dirs
                                    .iter()
                                    .any(|e| e.eq_ignore_ascii_case(&rule))
                            {
                                config.excluded_dirs.push(rule);
                                state.new_excluded_dir.clear();
                            }
                        }
                    });

                    ui.add_space(4.0);
                    let mut remove_excl: Option<usize> = None;
                    for (idx, excl) in config.excluded_dirs.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(excl)
                                    .size(12.0)
                                    .monospace()
                                    .color(palette.text_primary),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("Remover").clicked() {
                                        remove_excl = Some(idx);
                                    }
                                },
                            );
                        });
                    }
                    if let Some(idx) = remove_excl {
                        config.excluded_dirs.remove(idx);
                    }

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);

                    // Seção 4: Manutenção
                    ui.label(
                        RichText::new("Manutenção")
                            .size(14.0)
                            .strong()
                            .color(palette.accent),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Limpar Histórico de Buscas").clicked() {
                            events.clear_history = true;
                            state.feedback = Some("Histórico de buscas limpo.".into());
                        }
                        if ui.button("Apagar Cache do Índice").clicked() {
                            events.clear_cache = true;
                            state.feedback =
                                Some("Cache binário removido. Reindexe para reconstruir.".into());
                        }
                    });

                    if let Some(msg) = &state.feedback {
                        ui.add_space(8.0);
                        ui.label(RichText::new(msg).size(12.0).color(palette.warning));
                    }
                });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                let save_reindex = egui::Button::new(
                    RichText::new("Salvar e Reindexar")
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(palette.accent)
                .stroke(Stroke::new(1.0_f32, palette.accent))
                .rounding(Rounding::same(6.0));

                if ui.add(save_reindex).clicked() {
                    events.config_saved = true;
                    events.reindex_requested = true;
                    close_requested = true;
                }

                if ui.button("Salvar").clicked() {
                    events.config_saved = true;
                    close_requested = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Fechar").clicked() {
                        close_requested = true;
                    }
                });
            });
        });

    state.open = is_open && !close_requested;
    events
}
