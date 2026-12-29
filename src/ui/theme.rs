//! Paleta visual, temas (Escuro/Claro) e renderizacao de texto destacado do Burn.

use crate::model::FileCategory;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Rounding, Stroke, Visuals};

/// Conjunto de cores semanticas para alta visibilidade e conforto visual.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_app: Color32,
    pub bg_panel: Color32,
    pub bg_input: Color32,
    pub bg_row_alt: Color32,
    pub bg_row_hover: Color32,
    pub bg_row_selected: Color32,
    pub border: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub hl_fg: Color32,
    pub hl_bg: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub error: Color32,
}

impl Palette {
    /// Retorna a paleta correspondente ao modo escuro ou claro.
    pub fn for_mode(dark_mode: bool) -> Self {
        if dark_mode {
            Self {
                bg_app: Color32::from_rgb(16, 19, 26),
                bg_panel: Color32::from_rgb(24, 29, 40),
                bg_input: Color32::from_rgb(31, 38, 52),
                bg_row_alt: Color32::from_rgb(20, 24, 33),
                bg_row_hover: Color32::from_rgb(34, 42, 58),
                bg_row_selected: Color32::from_rgb(47, 36, 32),
                border: Color32::from_rgb(46, 55, 74),
                accent: Color32::from_rgb(255, 107, 53),
                accent_soft: Color32::from_rgba_unmultiplied(255, 107, 53, 38),
                text_primary: Color32::from_rgb(241, 245, 249),
                text_secondary: Color32::from_rgb(164, 177, 198),
                text_muted: Color32::from_rgb(112, 126, 150),
                hl_fg: Color32::from_rgb(255, 213, 128),
                hl_bg: Color32::from_rgba_unmultiplied(255, 107, 53, 70),
                success: Color32::from_rgb(52, 211, 153),
                warning: Color32::from_rgb(251, 191, 36),
                error: Color32::from_rgb(248, 113, 113),
            }
        } else {
            Self {
                bg_app: Color32::from_rgb(244, 246, 250),
                bg_panel: Color32::from_rgb(255, 255, 255),
                bg_input: Color32::from_rgb(248, 250, 252),
                bg_row_alt: Color32::from_rgb(249, 250, 252),
                bg_row_hover: Color32::from_rgb(237, 242, 249),
                bg_row_selected: Color32::from_rgb(255, 239, 231),
                border: Color32::from_rgb(214, 222, 234),
                accent: Color32::from_rgb(226, 78, 27),
                accent_soft: Color32::from_rgba_unmultiplied(226, 78, 27, 28),
                text_primary: Color32::from_rgb(15, 23, 42),
                text_secondary: Color32::from_rgb(71, 85, 105),
                text_muted: Color32::from_rgb(120, 134, 154),
                hl_fg: Color32::from_rgb(154, 42, 7),
                hl_bg: Color32::from_rgba_unmultiplied(255, 152, 0, 72),
                success: Color32::from_rgb(16, 152, 104),
                warning: Color32::from_rgb(202, 138, 4),
                error: Color32::from_rgb(220, 38, 38),
            }
        }
    }
}

/// Aplica o tema visual do Burn no contexto do `egui`.
pub fn apply_theme(ctx: &egui::Context, dark_mode: bool) {
    let p = Palette::for_mode(dark_mode);
    let mut visuals = if dark_mode {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.panel_fill = p.bg_app;
    visuals.window_fill = p.bg_panel;
    visuals.extreme_bg_color = p.bg_input;
    visuals.faint_bg_color = p.bg_row_alt;
    visuals.selection.bg_fill = p.accent;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.rounding = Rounding::same(6.0);
    visuals.widgets.hovered.rounding = Rounding::same(6.0);
    visuals.widgets.active.rounding = Rounding::same(6.0);
    visuals.widgets.inactive.bg_fill = p.bg_input;
    visuals.widgets.hovered.bg_fill = p.bg_row_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);

    ctx.set_visuals(visuals);
}

/// Retorna a cor distintiva do badge para cada categoria de arquivo.
pub fn category_color(category: FileCategory) -> Color32 {
    match category {
        FileCategory::All => Color32::from_rgb(148, 163, 184),
        FileCategory::Folder => Color32::from_rgb(245, 158, 11),
        FileCategory::Document => Color32::from_rgb(59, 130, 246),
        FileCategory::Spreadsheet => Color32::from_rgb(16, 185, 129),
        FileCategory::Image => Color32::from_rgb(236, 72, 153),
        FileCategory::Video => Color32::from_rgb(139, 92, 246),
        FileCategory::Audio => Color32::from_rgb(6, 182, 212),
        FileCategory::Code => Color32::from_rgb(20, 184, 166),
        FileCategory::Executable => Color32::from_rgb(255, 107, 53),
        FileCategory::Archive => Color32::from_rgb(120, 144, 156),
        FileCategory::Other => Color32::from_rgb(100, 116, 139),
    }
}

/// Constroi um `LayoutJob` destacando os trechos marcados na mascara booleana.
pub fn build_highlighted_job(
    text: &str,
    mask: &[bool],
    font_size: f32,
    normal_color: Color32,
    hl_fg: Color32,
    hl_bg: Color32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return job;
    }

    let font_id = FontId::proportional(font_size);
    let mut i = 0;
    while i < chars.len() {
        let is_hl = mask.get(i).copied().unwrap_or(false);
        let start = i;
        while i < chars.len() && mask.get(i).copied().unwrap_or(false) == is_hl {
            i += 1;
        }
        let segment: String = chars[start..i].iter().collect();
        let format = if is_hl {
            TextFormat {
                font_id: font_id.clone(),
                color: hl_fg,
                background: hl_bg,
                ..Default::default()
            }
        } else {
            TextFormat {
                font_id: font_id.clone(),
                color: normal_color,
                ..Default::default()
            }
        };
        job.append(&segment, 0.0, format);
    }

    job
}
