//! Lista virtualizada de resultados (60 FPS) suportando dois modos de visualização:
//! - **Lista Detalhada (2 linhas):** alta visibilidade com caminho e prévia de trecho Grep.
//! - **Tabela Compacta (colunas):** máxima densidade com colunas alinhadas.
//!
//! Ambos os modos incluem menu de contexto completo no botão direito.

use crate::format::{format_size, format_timestamp};
use crate::model::{ContentSnippet, FileEntry, SearchMatch, SortOrder, ViewMode};
use crate::search::compute_highlight_mask;
use crate::ui::quick_viewer::can_quick_view;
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
    /// Abre o arquivo instantaneamente no Visualizador Integrado do Burn.
    QuickView(usize),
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
    /// Altera a ordenação ao clicar no cabeçalho de uma coluna da tabela.
    ChangeSort(SortOrder),
}

/// Parâmetros de renderização da área central de resultados.
pub struct ResultsListProps<'a> {
    pub entries: &'a [FileEntry],
    pub matches: &'a [SearchMatch],
    pub content_snippets: &'a HashMap<usize, ContentSnippet>,
    pub highlight_tokens: &'a [String],
    pub selected_pos: Option<usize>,
    pub view_mode: ViewMode,
    pub current_sort: SortOrder,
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
        DETAILED_ROW_HEIGHT + 4.0
    };

    let scrollbar_reserve = 14.0_f32;
    let full_width = ui.available_width();
    let content_width = (full_width - scrollbar_reserve).max(460.0);

    let mut action: Option<RowAction> = None;

    // Cabeçalho clicável no Modo Lista (TIPO | NOME | CAMINHO | TAMANHO | MODIFICADO)
    let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(full_width, 28.0), Sense::hover());
    ui.painter()
        .rect_filled(hdr_rect, Rounding::same(6.0), p.bg_panel);
    ui.painter()
        .rect_stroke(hdr_rect, Rounding::same(6.0), Stroke::new(1.0_f32, p.border));

    let list_left = hdr_rect.left() + 10.0;
    let list_right = hdr_rect.left() + content_width - 10.0;
    let col_badge = (list_left, list_left + 46.0);
    let col_date = ((list_right - 122.0).max(list_left + 220.0), list_right);
    let col_size = ((col_date.0 - 94.0).max(list_left + 140.0), col_date.0 - 10.0);
    let mid_left = col_badge.1 + 10.0;
    let mid_right = (col_size.0 - 10.0).max(mid_left + 120.0);
    let col_name_hdr = (mid_left, mid_left + 72.0);
    let col_path_hdr = (mid_left + 82.0, (mid_left + 170.0).min(mid_right));

    let hdr_font = egui::FontId::proportional(10.5);
    let sort = props.current_sort;

    if let Some(next_sort) = interactive_header_col(
        ui,
        hdr_rect,
        col_badge,
        "TIPO",
        egui::Align2::LEFT_CENTER,
        hdr_font.clone(),
        sort,
        SortOrder::TypeAsc,
        SortOrder::TypeDesc,
        p,
    ) {
        action = Some(RowAction::ChangeSort(next_sort));
    }
    if let Some(next_sort) = interactive_header_col(
        ui,
        hdr_rect,
        col_name_hdr,
        "NOME",
        egui::Align2::LEFT_CENTER,
        hdr_font.clone(),
        sort,
        SortOrder::NameAsc,
        SortOrder::NameDesc,
        p,
    ) {
        action = Some(RowAction::ChangeSort(next_sort));
    }
    if let Some(next_sort) = interactive_header_col(
        ui,
        hdr_rect,
        col_path_hdr,
        "CAMINHO",
        egui::Align2::LEFT_CENTER,
        hdr_font.clone(),
        sort,
        SortOrder::PathAsc,
        SortOrder::PathDesc,
        p,
    ) {
        action = Some(RowAction::ChangeSort(next_sort));
    }
    if let Some(next_sort) = interactive_header_col(
        ui,
        hdr_rect,
        col_size,
        "TAMANHO",
        egui::Align2::RIGHT_CENTER,
        hdr_font.clone(),
        sort,
        SortOrder::SizeDesc,
        SortOrder::SizeAsc,
        p,
    ) {
        action = Some(RowAction::ChangeSort(next_sort));
    }
    if let Some(next_sort) = interactive_header_col(
        ui,
        hdr_rect,
        col_date,
        "MODIFICADO",
        egui::Align2::RIGHT_CENTER,
        hdr_font,
        sort,
        SortOrder::ModifiedDesc,
        SortOrder::ModifiedAsc,
        p,
    ) {
        action = Some(RowAction::ChangeSort(next_sort));
    }

    for &sep_x in &[
        col_name_hdr.0 - 5.0,
        col_path_hdr.0 - 5.0,
        col_size.0 - 5.0,
        col_date.0 - 5.0,
    ] {
        ui.painter().line_segment(
            [
                egui::pos2(sep_x, hdr_rect.top() + 5.0),
                egui::pos2(sep_x, hdr_rect.bottom() - 5.0),
            ],
            Stroke::new(1.0_f32, p.border),
        );
    }

    ui.add_space(3.0);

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
                    Vec2::new(content_width, row_height - 2.0),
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
                    if can_quick_view(&entry.ext_lower, entry.is_dir) {
                        action = Some(RowAction::QuickView(m.entry_index));
                    } else {
                        action = Some(RowAction::Open(full_path.clone()));
                    }
                }
                attach_context_menu(
                    &response,
                    entry,
                    m.entry_index,
                    &full_path,
                    is_fav,
                    &mut action,
                );

                let r_left = rect.left() + 10.0;
                let r_right = rect.right() - 10.0;
                let r_date_l = (r_right - 122.0).max(r_left + 220.0);
                let r_size_r = r_date_l - 10.0;
                let r_size_l = (r_size_r - 84.0).max(r_left + 140.0);
                let r_mid_l = r_left + 56.0;
                let r_mid_r = (r_size_l - 10.0).max(r_mid_l + 120.0);

                // Badge sob a coluna TIPO
                let badge_rect = egui::Rect::from_center_size(
                    egui::pos2(r_left + 22.0, rect.center().y),
                    Vec2::new(44.0, 28.0),
                );
                paint_badge_in_rect(ui, entry, badge_rect);

                // Área central: Nome + categoria/unidade + botões rápidos (linha 1) e Caminho + Grep (linha 2)
                let mid_rect = egui::Rect::from_min_max(
                    egui::pos2(r_mid_l, rect.top() + 5.0),
                    egui::pos2(r_mid_r, rect.bottom() - 5.0),
                );
                let mut mid_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(mid_rect)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                mid_ui.set_clip_rect(mid_rect.intersect(ui.clip_rect()));

                mid_ui.horizontal(|ui| {
                    if is_fav {
                        ui.label(RichText::new("★").size(13.0).color(p.warning));
                    }
                    let name_mask = compute_highlight_mask(&entry.name, props.highlight_tokens);
                    let name_job = build_highlighted_job(
                        &entry.name,
                        &name_mask,
                        14.0,
                        p.text_primary,
                        p.hl_fg,
                        p.hl_bg,
                    );
                    ui.add(egui::Label::new(name_job).truncate());

                    if is_selected || is_hovered {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                            if can_quick_view(&entry.ext_lower, entry.is_dir)
                                && ui
                                    .small_button(
                                        RichText::new("Visualizar").strong().color(p.accent),
                                    )
                                    .on_hover_text(
                                        "Abrir instantaneamente no Burn (Duplo clique / Ctrl+P)",
                                    )
                                    .clicked()
                            {
                                action = Some(RowAction::QuickView(m.entry_index));
                            }
                        });
                    }
                });

                mid_ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{} • {}:\\", entry.category.label(), entry.drive))
                            .size(10.5)
                            .color(p.text_muted),
                    );
                    ui.label(RichText::new("|").size(10.5).color(p.border));
                    let dir_mask = compute_highlight_mask(&entry.dir, props.highlight_tokens);
                    let dir_job = build_highlighted_job(
                        &entry.dir,
                        &dir_mask,
                        11.5,
                        p.text_secondary,
                        p.hl_fg,
                        p.hl_bg,
                    );
                    ui.add(egui::Label::new(dir_job).truncate());
                });

                if let Some(snip) = snippet {
                    let snip_line = format!(
                        "L{} ({}x): {}",
                        snip.line_number, snip.match_count, snip.snippet
                    );
                    mid_ui.add(
                        egui::Label::new(
                            RichText::new(snip_line)
                                .size(11.0)
                                .monospace()
                                .color(p.hl_fg),
                        )
                        .truncate(),
                    );
                }

                // Coluna TAMANHO (sempre visível, nunca escondida pelo hover/seleção)
                let size_str = if entry.is_dir {
                    "Pasta".to_string()
                } else {
                    format_size(entry.size)
                };
                ui.painter().text(
                    egui::pos2(r_size_r, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    size_str,
                    egui::FontId::proportional(12.0),
                    p.text_primary,
                );

                // Coluna MODIFICADO (sempre visível, alinhada sob o cabeçalho MODIFICADO)
                ui.painter().text(
                    egui::pos2(r_right, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    format_timestamp(entry.modified_secs),
                    egui::FontId::proportional(11.0),
                    p.text_muted,
                );
            }
        });

    action
}

/// Geometria fixa compartilhada entre o cabeçalho e todas as linhas da Tabela Compacta.
struct TableColumns {
    badge: (f32, f32),
    name: (f32, f32),
    dir: (f32, f32),
    size: (f32, f32),
    date: (f32, f32),
}

impl TableColumns {
    /// Calcula os intervalos exatos `(left, right)` de cada coluna dentro de `[left, right]`.
    fn compute(left: f32, right: f32) -> Self {
        let gap = 10.0_f32;
        let badge_w = 46.0_f32;
        let size_w = 84.0_f32;
        let date_w = 122.0_f32;

        let badge_l = left;
        let badge_r = badge_l + badge_w;

        let date_r = right;
        let date_l = (date_r - date_w).max(badge_r + gap);

        let size_r = (date_l - gap).max(badge_r + gap);
        let size_l = (size_r - size_w).max(badge_r + gap);

        let mid_l = badge_r + gap;
        let mid_r = (size_l - gap).max(mid_l + 80.0);
        let mid_w = (mid_r - mid_l - gap).max(60.0);

        let name_w = (mid_w * 0.42).max(90.0);
        let name_l = mid_l;
        let name_r = (name_l + name_w).min(mid_r);

        let dir_l = (name_r + gap).min(mid_r);
        let dir_r = mid_r;

        Self {
            badge: (badge_l, badge_r),
            name: (name_l, name_r),
            dir: (dir_l, dir_r),
            size: (size_l, size_r),
            date: (date_l, date_r),
        }
    }
}

fn show_compact_table(ui: &mut egui::Ui, props: ResultsListProps<'_>) -> Option<RowAction> {
    let p = props.palette;
    // Reserva largura da barra de rolagem vertical para alinhamento 1:1 entre cabeçalho e linhas.
    let scrollbar_reserve = 14.0_f32;
    let full_width = ui.available_width();
    let content_width = (full_width - scrollbar_reserve).max(420.0);

    let mut action: Option<RowAction> = None;

    // Cabeçalho fixo clicável ocupando 100% da largura (ordena por Tipo, Nome, Caminho, Tamanho ou Modificado)
    let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(full_width, 28.0), Sense::hover());
    ui.painter()
        .rect_filled(hdr_rect, Rounding::same(6.0), p.bg_panel);
    ui.painter()
        .rect_stroke(hdr_rect, Rounding::same(6.0), Stroke::new(1.0_f32, p.border));

    let hdr_cols = TableColumns::compute(hdr_rect.left() + 8.0, hdr_rect.left() + content_width - 8.0);
    let hdr_font = egui::FontId::proportional(10.5);
    let sort = props.current_sort;

    if let Some(next_sort) = interactive_header_col(
        ui,
        hdr_rect,
        hdr_cols.badge,
        "TIPO",
        egui::Align2::LEFT_CENTER,
        hdr_font.clone(),
        sort,
        SortOrder::TypeAsc,
        SortOrder::TypeDesc,
        p,
    ) {
        action = Some(RowAction::ChangeSort(next_sort));
    }
    if let Some(next_sort) = interactive_header_col(
        ui,
        hdr_rect,
        hdr_cols.name,
        "NOME",
        egui::Align2::LEFT_CENTER,
        hdr_font.clone(),
        sort,
        SortOrder::NameAsc,
        SortOrder::NameDesc,
        p,
    ) {
        action = Some(RowAction::ChangeSort(next_sort));
    }
    if let Some(next_sort) = interactive_header_col(
        ui,
        hdr_rect,
        hdr_cols.dir,
        "CAMINHO",
        egui::Align2::LEFT_CENTER,
        hdr_font.clone(),
        sort,
        SortOrder::PathAsc,
        SortOrder::PathDesc,
        p,
    ) {
        action = Some(RowAction::ChangeSort(next_sort));
    }
    if let Some(next_sort) = interactive_header_col(
        ui,
        hdr_rect,
        hdr_cols.size,
        "TAMANHO",
        egui::Align2::RIGHT_CENTER,
        hdr_font.clone(),
        sort,
        SortOrder::SizeDesc,
        SortOrder::SizeAsc,
        p,
    ) {
        action = Some(RowAction::ChangeSort(next_sort));
    }
    if let Some(next_sort) = interactive_header_col(
        ui,
        hdr_rect,
        hdr_cols.date,
        "MODIFICADO",
        egui::Align2::RIGHT_CENTER,
        hdr_font,
        sort,
        SortOrder::ModifiedDesc,
        SortOrder::ModifiedAsc,
        p,
    ) {
        action = Some(RowAction::ChangeSort(next_sort));
    }

    // Divisores verticais sutis no cabeçalho
    for &sep_x in &[
        hdr_cols.name.0 - 5.0,
        hdr_cols.dir.0 - 5.0,
        hdr_cols.size.0 - 5.0,
        hdr_cols.date.0 - 5.0,
    ] {
        ui.painter().line_segment(
            [
                egui::pos2(sep_x, hdr_rect.top() + 5.0),
                egui::pos2(sep_x, hdr_rect.bottom() - 5.0),
            ],
            Stroke::new(1.0_f32, p.border),
        );
    }

    ui.add_space(3.0);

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
                    Vec2::new(content_width, TABLE_ROW_HEIGHT - 1.0),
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
                    if can_quick_view(&entry.ext_lower, entry.is_dir) {
                        action = Some(RowAction::QuickView(m.entry_index));
                    } else {
                        action = Some(RowAction::Open(full_path.clone()));
                    }
                }
                attach_context_menu(
                    &response,
                    entry,
                    m.entry_index,
                    &full_path,
                    is_fav,
                    &mut action,
                );

                let cols = TableColumns::compute(rect.left() + 8.0, rect.right() - 8.0);
                let row_top = rect.top() + 2.0;
                let row_bottom = rect.bottom() - 2.0;

                // Coluna 1: TIPO (badge)
                let badge_rect = egui::Rect::from_center_size(
                    egui::pos2((cols.badge.0 + cols.badge.1) * 0.5, rect.center().y),
                    Vec2::new(42.0, 20.0),
                );
                paint_badge_in_rect(ui, entry, badge_rect);

                // Coluna 2: NOME (com favorito + destaque Unicode truncado estritamente na coluna)
                let name_rect = egui::Rect::from_min_max(
                    egui::pos2(cols.name.0, row_top),
                    egui::pos2(cols.name.1, row_bottom),
                );
                let mut name_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(name_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                name_ui.set_clip_rect(name_rect.intersect(ui.clip_rect()));
                if is_fav {
                    name_ui.label(RichText::new("★").size(11.5).color(p.warning));
                }
                let name_mask = compute_highlight_mask(&entry.name, props.highlight_tokens);
                let name_job = build_highlighted_job(
                    &entry.name,
                    &name_mask,
                    12.5,
                    p.text_primary,
                    p.hl_fg,
                    p.hl_bg,
                );
                name_ui.add(egui::Label::new(name_job).truncate());

                // Coluna 3: CAMINHO (truncado estritamente dentro da coluna)
                let dir_rect = egui::Rect::from_min_max(
                    egui::pos2(cols.dir.0, row_top),
                    egui::pos2(cols.dir.1, row_bottom),
                );
                let mut dir_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(dir_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                dir_ui.set_clip_rect(dir_rect.intersect(ui.clip_rect()));
                let dir_mask = compute_highlight_mask(&entry.dir, props.highlight_tokens);
                let dir_job = build_highlighted_job(
                    &entry.dir,
                    &dir_mask,
                    11.5,
                    p.text_secondary,
                    p.hl_fg,
                    p.hl_bg,
                );
                dir_ui.add(egui::Label::new(dir_job).truncate());

                // Coluna 4: TAMANHO (alinhado à direita exatamente sob o cabeçalho TAMANHO)
                let size_str = if entry.is_dir {
                    "Pasta".to_string()
                } else {
                    format_size(entry.size)
                };
                ui.painter().text(
                    egui::pos2(cols.size.1, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    size_str,
                    egui::FontId::proportional(11.5),
                    p.text_primary,
                );

                // Coluna 5: MODIFICADO (alinhado à direita exatamente sob o cabeçalho MODIFICADO)
                ui.painter().text(
                    egui::pos2(cols.date.1, rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    format_timestamp(entry.modified_secs),
                    egui::FontId::proportional(11.0),
                    p.text_muted,
                );
            }
        });

    action
}

#[allow(clippy::too_many_arguments)]
fn interactive_header_col(
    ui: &mut egui::Ui,
    hdr_rect: egui::Rect,
    col: (f32, f32),
    title: &str,
    align: egui::Align2,
    font: egui::FontId,
    current: SortOrder,
    primary: SortOrder,
    secondary: SortOrder,
    palette: Palette,
) -> Option<SortOrder> {
    let cell_rect = egui::Rect::from_min_max(
        egui::pos2(col.0 - 2.0, hdr_rect.top() + 2.0),
        egui::pos2(col.1 + 2.0, hdr_rect.bottom() - 2.0),
    );
    let resp = ui
        .interact(cell_rect, ui.id().with(title), Sense::click())
        .on_hover_text(format!("Clique para ordenar por {title}"));

    if resp.hovered() {
        ui.painter()
            .rect_filled(cell_rect, Rounding::same(4.0), palette.bg_row_hover);
    }

    let is_primary = current == primary;
    let is_secondary = current == secondary;
    let label = if is_primary {
        match primary {
            SortOrder::ModifiedDesc | SortOrder::SizeDesc => format!("{title} v"),
            _ => format!("{title} ^"),
        }
    } else if is_secondary {
        match secondary {
            SortOrder::ModifiedAsc | SortOrder::SizeAsc => format!("{title} ^"),
            _ => format!("{title} v"),
        }
    } else {
        title.to_string()
    };

    let color = if is_primary || is_secondary {
        palette.accent
    } else if resp.hovered() {
        palette.text_primary
    } else {
        palette.text_muted
    };

    let x = match align {
        egui::Align2::RIGHT_CENTER => col.1,
        _ => col.0,
    };
    ui.painter()
        .text(egui::pos2(x, hdr_rect.center().y), align, label, font, color);

    if resp.clicked() {
        Some(if is_primary { secondary } else { primary })
    } else {
        None
    }
}

fn paint_badge_in_rect(ui: &egui::Ui, entry: &FileEntry, badge_rect: egui::Rect) {
    let badge_color = category_color(entry.category);
    let badge_text = if !entry.is_dir && !entry.ext_lower.is_empty() && entry.ext_lower.len() <= 4 {
        entry.ext_lower.to_ascii_uppercase()
    } else {
        entry.category.badge().to_string()
    };

    ui.painter()
        .rect_filled(badge_rect, Rounding::same(5.0), badge_color);
    ui.painter().text(
        badge_rect.center(),
        egui::Align2::CENTER_CENTER,
        badge_text,
        egui::FontId::proportional(if badge_rect.height() < 24.0 { 9.5 } else { 10.5 }),
        Color32::WHITE,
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

fn attach_context_menu(
    response: &egui::Response,
    entry: &FileEntry,
    entry_index: usize,
    full_path: &str,
    is_fav: bool,
    action: &mut Option<RowAction>,
) {
    response.context_menu(|ui| {
        if can_quick_view(&entry.ext_lower, entry.is_dir) {
            if ui.button("Visualizar no Burn (Duplo clique / Ctrl+P)").clicked() {
                *action = Some(RowAction::QuickView(entry_index));
                ui.close_menu();
            }
            ui.separator();
        }
        if ui
            .button("Visualizar com o padrão do Sistema (Enter)")
            .clicked()
        {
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
