//! Visualizador Integrado Nativo do Burn (`Quick View`).
//!
//! Permite abrir instantaneamente arquivos diretamente dentro do Burn, evitando
//! a lentidão de inicialização dos aplicativos externos do Windows:
//! - **Burn Notepad:** leitura, busca interna, modo tabela CSV/TSV e edição com salvamento (`Ctrl+S`).
//! - **Burn Galeria:** visualização em alta resolução com zoom, arrastar (pan), rotação 90° e navegação Anterior/Próxima.
//! - **Burn Audio Player:** reprodução nativa de MP3/WAV/FLAC/M4A/AAC/WMA/OGG com timeline, volume, mudo e velocidade.
//! - **Burn Video Player:** reprodução acelerada por hardware (MP4/MOV/WMV/AVI/MKV/WEBM) com controles sincronizados e tela cheia.

use crate::format::{format_size, is_previewable_image, is_previewable_text};
use crate::media_player::{
    format_duration, is_playable_audio, is_playable_video, MediaPlayerController,
};
use crate::model::FileEntry;
use crate::ui::theme::Palette;
use egui::{Color32, Frame, Margin, RichText, Rounding, ScrollArea, Sense, Stroke, TextureHandle, Vec2};
use image::DynamicImage;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

const TEXT_VIEWER_MAX_BYTES: usize = 4 * 1024 * 1024;
const GALLERY_MAX_FILE_BYTES: u64 = 40 * 1024 * 1024;
const GALLERY_MAX_TEX_DIM: u32 = 2048;

/// Categoria de visualizador integrado suportada para uma extensão.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickViewKind {
    Text,
    Image,
    Audio,
    Video,
    Unsupported,
}

impl QuickViewKind {
    /// Classifica uma extensão em minúsculas no visualizador integrado adequado.
    pub fn classify(ext_lower: &str, is_dir: bool) -> Self {
        if is_dir {
            return Self::Unsupported;
        }
        if is_previewable_image(ext_lower) {
            Self::Image
        } else if is_playable_audio(ext_lower) {
            Self::Audio
        } else if is_playable_video(ext_lower) {
            Self::Video
        } else if is_previewable_text(ext_lower) {
            Self::Text
        } else {
            Self::Unsupported
        }
    }

    /// Indica se o arquivo possui visualizador nativo integrado no Burn.
    pub fn is_supported(self) -> bool {
        !matches!(self, Self::Unsupported)
    }

    /// Nome amigável do visualizador exibido no título da janela.
    pub fn app_title(self) -> &'static str {
        match self {
            Self::Text => "Burn Notepad",
            Self::Image => "Burn Galeria",
            Self::Audio => "Burn Audio Player",
            Self::Video => "Burn Video Player",
            Self::Unsupported => "Burn Visualizador",
        }
    }
}

/// Verifica rapidamente se o arquivo pode ser aberto no Visualizador Integrado do Burn.
pub fn can_quick_view(ext_lower: &str, is_dir: bool) -> bool {
    QuickViewKind::classify(ext_lower, is_dir).is_supported()
}

/// Ações devolvidas pelo visualizador integrado para o `BurnApp`.
#[derive(Debug, Clone)]
pub enum QuickViewerAction {
    OpenExternal(String),
    RevealInExplorer(String),
    CopyText(String, String),
    NavigateSibling(isize),
    Toast(String, bool),
}

enum ViewerPayload {
    Text(TextViewerState),
    Image(ImageViewerState),
    Media(MediaViewerState),
    Unsupported,
}

struct TextViewerState {
    content: String,
    edit_mode: bool,
    dirty: bool,
    truncated: bool,
    font_size: f32,
    word_wrap: bool,
    show_line_numbers: bool,
    csv_table_mode: bool,
    is_tabular: bool,
    find_query: String,
    error: Option<String>,
}

struct ImageViewerState {
    raw_image: Option<DynamicImage>,
    texture: Option<TextureHandle>,
    orig_width: u32,
    orig_height: u32,
    zoom: f32,
    fit_to_window: bool,
    pan: Vec2,
    error: Option<String>,
}

struct MediaViewerState {
    controller: MediaPlayerController,
    seeking_secs: Option<f64>,
    volume_ui: f32,
    muted_ui: bool,
    rate_ui: f32,
}

/// Estado completo da janela do Visualizador Integrado do Burn.
pub struct QuickViewer {
    open: bool,
    path: String,
    name: String,
    ext_lower: String,
    size: u64,
    kind: QuickViewKind,
    payload: ViewerPayload,
}

impl Default for QuickViewer {
    fn default() -> Self {
        Self {
            open: false,
            path: String::new(),
            name: String::new(),
            ext_lower: String::new(),
            size: 0,
            kind: QuickViewKind::Unsupported,
            payload: ViewerPayload::Unsupported,
        }
    }
}

impl QuickViewer {
    /// Indica se o visualizador integrado está aberto no momento.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Tipo de mídia atualmente aberta no visualizador.
    pub fn kind(&self) -> QuickViewKind {
        self.kind
    }

    /// Caminho completo do arquivo aberto atualmente.
    pub fn current_path(&self) -> &str {
        &self.path
    }

    /// Fecha o visualizador liberando imediatamente mídia/áudio/vídeo e texturas.
    pub fn close(&mut self) {
        self.open = false;
        self.payload = ViewerPayload::Unsupported;
    }

    /// Abre um `FileEntry` diretamente no visualizador integrado adequado.
    pub fn open_entry(&mut self, ctx: &egui::Context, entry: &FileEntry) {
        let full_path = entry.full_path();
        let kind = QuickViewKind::classify(&entry.ext_lower, entry.is_dir);

        // Encerra qualquer player anterior antes de abrir o novo arquivo.
        self.payload = ViewerPayload::Unsupported;

        self.open = true;
        self.path = full_path.clone();
        self.name = entry.name.clone();
        self.ext_lower = entry.ext_lower.clone();
        self.size = entry.size;
        self.kind = kind;

        self.payload = match kind {
            QuickViewKind::Text => ViewerPayload::Text(load_text_state(
                Path::new(&full_path),
                &entry.ext_lower,
            )),
            QuickViewKind::Image => {
                ViewerPayload::Image(load_image_state(ctx, Path::new(&full_path)))
            }
            QuickViewKind::Audio => ViewerPayload::Media(MediaViewerState {
                controller: MediaPlayerController::open(
                    Path::new(&full_path),
                    entry.name.clone(),
                    false,
                ),
                seeking_secs: None,
                volume_ui: 0.85,
                muted_ui: false,
                rate_ui: 1.0,
            }),
            QuickViewKind::Video => ViewerPayload::Media(MediaViewerState {
                controller: MediaPlayerController::open(
                    Path::new(&full_path),
                    entry.name.clone(),
                    true,
                ),
                seeking_secs: None,
                volume_ui: 0.85,
                muted_ui: false,
                rate_ui: 1.0,
            }),
            QuickViewKind::Unsupported => ViewerPayload::Unsupported,
        };
    }

    /// Renderiza o visualizador integrado como janela modal flutuante responsiva.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        palette: Palette,
        has_siblings: bool,
    ) -> Option<QuickViewerAction> {
        if !self.open {
            return None;
        }

        // Atalho Esc fecha o visualizador rapidamente (e para áudio/vídeo).
        let esc_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if esc_pressed {
            self.close();
            return None;
        }

        // Mantém animação suave de timeline/equalizador quando mídia estiver ativa.
        if matches!(self.payload, ViewerPayload::Media(_)) {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }

        let mut action: Option<QuickViewerAction> = None;
        let mut keep_open = self.open;
        let mut close_clicked = false;

        let default_size = match self.kind {
            QuickViewKind::Audio => [640.0, 320.0],
            QuickViewKind::Video => [660.0, 290.0],
            QuickViewKind::Unsupported => [520.0, 230.0],
            QuickViewKind::Text | QuickViewKind::Image => [960.0, 640.0],
        };

        let window_title = format!("{} — {}", self.kind.app_title(), self.name);

        egui::Window::new(window_title)
            .id(egui::Id::new("burn_quick_viewer_window"))
            .open(&mut keep_open)
            .collapsible(false)
            .resizable(true)
            .default_size(default_size)
            .min_size([460.0, 220.0])
            .show(ctx, |ui| {
                // Cabeçalho comum: caminho + ações rápidas do Windows preservadas
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&self.path)
                            .size(11.5)
                            .monospace()
                            .color(palette.text_secondary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Fechar (Esc)").clicked() {
                            close_clicked = true;
                        }
                        if ui
                            .button("Explorer")
                            .on_hover_text("Mostrar arquivo no Windows Explorer")
                            .clicked()
                        {
                            action = Some(QuickViewerAction::RevealInExplorer(self.path.clone()));
                        }
                        if ui
                            .button(RichText::new("Abrir no Windows").color(palette.accent))
                            .on_hover_text("Abrir com o aplicativo padrão do Windows")
                            .clicked()
                        {
                            action = Some(QuickViewerAction::OpenExternal(self.path.clone()));
                        }
                    });
                });

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(6.0);

                match &mut self.payload {
                    ViewerPayload::Text(state) => {
                        show_text_viewer(ui, &self.path, self.size, state, palette, &mut action);
                    }
                    ViewerPayload::Image(state) => {
                        show_image_viewer(
                            ctx,
                            ui,
                            self.size,
                            state,
                            has_siblings,
                            palette,
                            &mut action,
                        );
                    }
                    ViewerPayload::Media(state) => {
                        let closed_externally = show_media_viewer(
                            ui,
                            &self.name,
                            &self.ext_lower,
                            self.size,
                            state,
                            has_siblings,
                            palette,
                            &mut action,
                        );
                        if closed_externally {
                            close_clicked = true;
                        }
                    }
                    ViewerPayload::Unsupported => {
                        ui.vertical_centered(|ui| {
                            ui.add_space(22.0);
                            ui.label(
                                RichText::new(format!(
                                    "Visualização nativa indisponível para arquivos .{}",
                                    self.ext_lower
                                ))
                                .size(15.0)
                                .strong()
                                .color(palette.text_primary),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(
                                    "O visualizador integrado suporta Texto/Código/CSV, Imagens (PNG/JPG/WEBP/BMP/GIF), Áudio (MP3/WAV/FLAC/M4A) e Vídeo (MP4/MOV/WMV/AVI/MKV).",
                                )
                                .size(12.0)
                                .color(palette.text_secondary),
                            );
                            ui.add_space(16.0);
                            let open_btn = egui::Button::new(
                                RichText::new("Abrir no Aplicativo Padrão do Windows")
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(palette.accent)
                            .rounding(Rounding::same(6.0));
                            if ui.add(open_btn).clicked() {
                                action = Some(QuickViewerAction::OpenExternal(self.path.clone()));
                            }
                        });
                    }
                }
            });

        if !keep_open || close_clicked {
            self.close();
        }

        action
    }
}

fn load_text_state(path: &Path, ext_lower: &str) -> TextViewerState {
    let is_tabular = matches!(ext_lower, "csv" | "tsv");
    let mut state = TextViewerState {
        content: String::new(),
        edit_mode: false,
        dirty: false,
        truncated: false,
        font_size: 13.0,
        word_wrap: false,
        show_line_numbers: true,
        csv_table_mode: false,
        is_tabular,
        find_query: String::new(),
        error: None,
    };

    match File::open(path) {
        Ok(file) => {
            let mut buf = Vec::new();
            match file.take(TEXT_VIEWER_MAX_BYTES as u64).read_to_end(&mut buf) {
                Ok(_) => {
                    if buf.iter().take(512).any(|&b| b == 0) {
                        state.error = Some(
                            "Este arquivo contém dados binários e não pode ser exibido como texto."
                                .into(),
                        );
                    } else {
                        state.truncated = buf.len() >= TEXT_VIEWER_MAX_BYTES;
                        state.content = String::from_utf8_lossy(&buf).into_owned();
                    }
                }
                Err(e) => state.error = Some(format!("Erro ao ler arquivo: {e}")),
            }
        }
        Err(e) => state.error = Some(format!("Não foi possível abrir o arquivo: {e}")),
    }

    state
}

fn show_text_viewer(
    ui: &mut egui::Ui,
    path: &str,
    size: u64,
    state: &mut TextViewerState,
    palette: Palette,
    action: &mut Option<QuickViewerAction>,
) {
    if let Some(err) = &state.error {
        ui.label(RichText::new(err).size(13.0).color(palette.warning));
        return;
    }

    // Atalho Ctrl+S para salvar em modo edição
    let ctrl_s = ui.input(|i| (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::S));

    // Barra de ferramentas estilo Notepad moderno
    ui.horizontal_wrapped(|ui| {
        if !state.truncated {
            let edit_label = if state.edit_mode {
                "Modo: Edição"
            } else {
                "Modo: Leitura"
            };
            if ui
                .selectable_label(state.edit_mode, edit_label)
                .on_hover_text("Alternar entre leitura segura e edição estilo Notepad")
                .clicked()
            {
                state.edit_mode = !state.edit_mode;
                if state.edit_mode {
                    state.csv_table_mode = false;
                }
            }

            if state.edit_mode {
                let save_clicked = ui
                    .add_enabled(
                        state.dirty,
                        egui::Button::new(
                            RichText::new(if state.dirty {
                                "Salvar * (Ctrl+S)"
                            } else {
                                "Salvo"
                            })
                            .color(if state.dirty {
                                Color32::WHITE
                            } else {
                                palette.text_muted
                            }),
                        )
                        .fill(if state.dirty {
                            palette.accent
                        } else {
                            palette.bg_input
                        }),
                    )
                    .clicked();

                if (save_clicked || ctrl_s) && state.dirty {
                    match fs::write(path, state.content.as_bytes()) {
                        Ok(()) => {
                            state.dirty = false;
                            *action = Some(QuickViewerAction::Toast(
                                "Arquivo salvo com sucesso no Burn Notepad!".into(),
                                false,
                            ));
                        }
                        Err(e) => {
                            *action = Some(QuickViewerAction::Toast(
                                format!("Erro ao salvar arquivo: {e}"),
                                true,
                            ));
                        }
                    }
                }
            }
        }

        if state.is_tabular
            && ui
                .selectable_label(state.csv_table_mode, "Tabela CSV")
                .on_hover_text("Visualizar colunas separadas em formato de planilha")
                .clicked()
        {
            state.csv_table_mode = !state.csv_table_mode;
            if state.csv_table_mode {
                state.edit_mode = false;
            }
        }

        if ui.small_button("A-").clicked() {
            state.font_size = (state.font_size - 1.5).max(9.5);
        }
        if ui.small_button("A+").clicked() {
            state.font_size = (state.font_size + 1.5).min(24.0);
        }

        ui.checkbox(&mut state.word_wrap, "Quebra de linha");
        if !state.edit_mode && !state.csv_table_mode {
            ui.checkbox(&mut state.show_line_numbers, "Linhas");
        }

        if ui.small_button("Copiar Tudo").clicked() {
            *action = Some(QuickViewerAction::CopyText(
                state.content.clone(),
                "Conteúdo do arquivo copiado!".into(),
            ));
        }

        ui.separator();
        ui.label(RichText::new("Localizar:").size(11.5).color(palette.text_muted));
        ui.add(
            egui::TextEdit::singleline(&mut state.find_query)
                .desired_width(145.0)
                .hint_text("buscar no texto..."),
        );

        let needle = state.find_query.trim().to_lowercase();
        if !needle.is_empty() {
            let count = state
                .content
                .lines()
                .filter(|l| l.to_lowercase().contains(&needle))
                .count();
            ui.label(
                RichText::new(format!("{count} linha(s)"))
                    .size(11.5)
                    .strong()
                    .color(if count > 0 {
                        palette.success
                    } else {
                        palette.warning
                    }),
            );
        }
    });

    if state.truncated {
        ui.label(
            RichText::new(format!(
                "Arquivo grande ({}) — exibindo os primeiros 4 MB em modo somente leitura.",
                format_size(size)
            ))
            .size(11.5)
            .color(palette.warning),
        );
    }

    ui.add_space(6.0);

    let area_h = (ui.available_height() - 24.0).max(200.0);
    Frame::none()
        .fill(palette.bg_input)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::symmetric(10.0, 8.0))
        .show(ui, |ui| {
            ui.set_min_height(area_h);

            if state.csv_table_mode {
                show_csv_table(ui, &state.content, &state.find_query, state.font_size, palette);
            } else if state.edit_mode {
                ScrollArea::both()
                    .id_salt("burn_notepad_edit_scroll")
                    .auto_shrink([false, false])
                    .max_height(area_h)
                    .show(ui, |ui| {
                        let resp = ui.add(
                            egui::TextEdit::multiline(&mut state.content)
                                .font(egui::FontId::monospace(state.font_size))
                                .desired_width(if state.word_wrap {
                                    ui.available_width()
                                } else {
                                    1800.0
                                })
                                .desired_rows(28)
                                .frame(false),
                        );
                        if resp.changed() {
                            state.dirty = true;
                        }
                    });
            } else {
                let needle = state.find_query.trim().to_lowercase();
                let lines: Vec<&str> = state.content.lines().collect();
                let row_h = (state.font_size * 1.45).max(16.0);

                ScrollArea::both()
                    .id_salt("burn_notepad_read_scroll")
                    .auto_shrink([false, false])
                    .max_height(area_h)
                    .show_rows(ui, row_h, lines.len().max(1), |ui, row_range| {
                        for idx in row_range {
                            let line = lines.get(idx).copied().unwrap_or("");
                            let matched = !needle.is_empty() && line.to_lowercase().contains(&needle);

                            ui.horizontal(|ui| {
                                if state.show_line_numbers {
                                    ui.label(
                                        RichText::new(format!("{:>5} ", idx + 1))
                                            .size(state.font_size - 1.0)
                                            .monospace()
                                            .color(palette.text_muted),
                                    );
                                }
                                let text_color = if matched {
                                    palette.hl_fg
                                } else {
                                    palette.text_primary
                                };
                                let rt = RichText::new(line)
                                    .size(state.font_size)
                                    .monospace()
                                    .color(text_color);
                                if state.word_wrap {
                                    ui.add(egui::Label::new(rt).wrap());
                                } else {
                                    ui.add(egui::Label::new(rt).extend());
                                }
                            });
                        }
                    });
            }
        });

    ui.add_space(4.0);
    let line_count = state.content.lines().count();
    let char_count = state.content.chars().count();
    ui.label(
        RichText::new(format!(
            "{} linhas • {} caracteres • {}",
            line_count,
            char_count,
            format_size(size)
        ))
        .size(11.0)
        .color(palette.text_muted),
    );
}

fn show_csv_table(
    ui: &mut egui::Ui,
    content: &str,
    find_query: &str,
    font_size: f32,
    palette: Palette,
) {
    let first_line = content.lines().next().unwrap_or("");
    let delimiter = if first_line.contains(';') {
        ';'
    } else if first_line.contains('\t') {
        '\t'
    } else {
        ','
    };

    let needle = find_query.trim().to_lowercase();
    let rows: Vec<&str> = content
        .lines()
        .filter(|l| needle.is_empty() || l.to_lowercase().contains(&needle))
        .take(2_000)
        .collect();

    ScrollArea::both()
        .id_salt("burn_csv_table_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("burn_csv_grid")
                .striped(true)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    for (r_idx, row) in rows.iter().enumerate() {
                        for cell in row.split(delimiter) {
                            let clean = cell.trim().trim_matches('"');
                            let rt = if r_idx == 0 {
                                RichText::new(clean)
                                    .size(font_size - 0.5)
                                    .strong()
                                    .color(palette.accent)
                            } else {
                                RichText::new(clean)
                                    .size(font_size - 0.5)
                                    .color(palette.text_primary)
                            };
                            ui.label(rt);
                        }
                        ui.end_row();
                    }
                });
        });
}

fn load_image_state(ctx: &egui::Context, path: &Path) -> ImageViewerState {
    let mut state = ImageViewerState {
        raw_image: None,
        texture: None,
        orig_width: 0,
        orig_height: 0,
        zoom: 1.0,
        fit_to_window: true,
        pan: Vec2::ZERO,
        error: None,
    };

    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) => {
            state.error = Some(format!("Erro ao acessar imagem: {e}"));
            return state;
        }
    };

    if meta.len() > GALLERY_MAX_FILE_BYTES {
        state.error = Some(format!(
            "Imagem muito grande ({}) para visualização em memória. Use 'Abrir no Windows'.",
            format_size(meta.len())
        ));
        return state;
    }

    match image::open(path) {
        Ok(img) => {
            state.orig_width = img.width();
            state.orig_height = img.height();
            let capped = if img.width() > GALLERY_MAX_TEX_DIM || img.height() > GALLERY_MAX_TEX_DIM
            {
                img.thumbnail(GALLERY_MAX_TEX_DIM, GALLERY_MAX_TEX_DIM)
            } else {
                img
            };
            state.texture = Some(upload_dynamic_image(ctx, &capped, "burn_gallery_tex"));
            state.raw_image = Some(capped);
        }
        Err(e) => {
            state.error = Some(format!("Não foi possível decodificar a imagem: {e}"));
        }
    }

    state
}

fn upload_dynamic_image(ctx: &egui::Context, img: &DynamicImage, name: &str) -> TextureHandle {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let color_img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    ctx.load_texture(name, color_img, egui::TextureOptions::LINEAR)
}

fn show_image_viewer(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    size: u64,
    state: &mut ImageViewerState,
    has_siblings: bool,
    palette: Palette,
    action: &mut Option<QuickViewerAction>,
) {
    if let Some(err) = &state.error {
        ui.label(RichText::new(err).size(13.0).color(palette.warning));
        return;
    }

    // Navegação de galeria pelo teclado (← / →)
    if has_siblings {
        if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
            *action = Some(QuickViewerAction::NavigateSibling(-1));
        } else if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
            *action = Some(QuickViewerAction::NavigateSibling(1));
        }
    }

    // Barra de controles da Galeria
    ui.horizontal_wrapped(|ui| {
        if has_siblings {
            if ui.button("← Anterior").clicked() {
                *action = Some(QuickViewerAction::NavigateSibling(-1));
            }
            if ui.button("Próxima →").clicked() {
                *action = Some(QuickViewerAction::NavigateSibling(1));
            }
            ui.separator();
        }

        if ui.button("Zoom -").clicked() {
            state.fit_to_window = false;
            state.zoom = (state.zoom / 1.25).max(0.15);
        }
        if ui.button("Zoom +").clicked() {
            state.fit_to_window = false;
            state.zoom = (state.zoom * 1.25).min(6.0);
        }
        if ui
            .selectable_label(state.fit_to_window, "Ajustar à Tela")
            .clicked()
        {
            state.fit_to_window = true;
            state.pan = Vec2::ZERO;
        }
        if ui.button("100%").clicked() {
            state.fit_to_window = false;
            state.zoom = 1.0;
            state.pan = Vec2::ZERO;
        }

        ui.separator();
        if ui.button("Girar -90°").clicked() {
            if let Some(img) = state.raw_image.take() {
                let rotated = img.rotate270();
                state.texture = Some(upload_dynamic_image(ctx, &rotated, "burn_gallery_tex"));
                state.raw_image = Some(rotated);
            }
        }
        if ui.button("Girar +90°").clicked() {
            if let Some(img) = state.raw_image.take() {
                let rotated = img.rotate90();
                state.texture = Some(upload_dynamic_image(ctx, &rotated, "burn_gallery_tex"));
                state.raw_image = Some(rotated);
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!(
                    "{} × {} px • {} • {:.0}%",
                    state.orig_width,
                    state.orig_height,
                    format_size(size),
                    state.zoom * 100.0
                ))
                .size(11.5)
                .color(palette.text_secondary),
            );
        });
    });

    ui.add_space(6.0);

    // Canvas interativo com zoom via scroll e arrastar (pan)
    let canvas_size = Vec2::new(
        ui.available_width().max(240.0),
        (ui.available_height() - 8.0).max(220.0),
    );
    let (rect, response) = ui.allocate_exact_size(canvas_size, Sense::drag());
    ui.painter()
        .rect_filled(rect, Rounding::same(8.0), palette.bg_app);
    ui.painter()
        .rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, palette.border));

    if response.hovered() {
        let scroll = ui.input(|i| i.raw_scroll_delta.y);
        if scroll.abs() > 0.5 {
            state.fit_to_window = false;
            let factor = if scroll > 0.0 { 1.15 } else { 1.0 / 1.15 };
            state.zoom = (state.zoom * factor).clamp(0.15, 6.0);
        }
    }

    if response.dragged() {
        state.fit_to_window = false;
        state.pan += response.drag_delta();
    }

    if let Some(tex) = &state.texture {
        let tex_sz = tex.size_vec2();
        if state.fit_to_window {
            let sx = (rect.width() - 24.0) / tex_sz.x.max(1.0);
            let sy = (rect.height() - 24.0) / tex_sz.y.max(1.0);
            state.zoom = sx.min(sy).clamp(0.05, 1.0);
            state.pan = Vec2::ZERO;
        }

        let draw_size = tex_sz * state.zoom;
        let center = rect.center() + state.pan;
        let img_rect = egui::Rect::from_center_size(center, draw_size);

        let painter = ui.painter().with_clip_rect(rect.shrink(2.0));
        painter.image(
            tex.id(),
            img_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn show_media_viewer(
    ui: &mut egui::Ui,
    name: &str,
    ext_lower: &str,
    size: u64,
    state: &mut MediaViewerState,
    has_siblings: bool,
    palette: Palette,
    action: &mut Option<QuickViewerAction>,
) -> bool {
    let snap = state.controller.snapshot();
    if snap.closed {
        return true;
    }

    // Atalho Espaço alterna Play/Pause dentro do player
    if ui.input(|i| i.key_pressed(egui::Key::Space)) {
        state.controller.toggle_play_pause();
    }

    if let Some(err) = &snap.error {
        Frame::none()
            .fill(palette.bg_input)
            .stroke(Stroke::new(1.0_f32, palette.warning))
            .rounding(Rounding::same(8.0))
            .inner_margin(Margin::symmetric(14.0, 12.0))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("Não foi possível reproduzir internamente")
                        .size(14.0)
                        .strong()
                        .color(palette.warning),
                );
                ui.add_space(4.0);
                ui.label(RichText::new(err).size(12.0).color(palette.text_secondary));
            });
        return false;
    }

    // Cartão principal do player (Áudio ou Controle Sincronizado de Vídeo)
    Frame::none()
        .fill(palette.bg_input)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::symmetric(16.0, 14.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let tag = if state.controller.is_video {
                    "VÍDEO"
                } else {
                    "ÁUDIO"
                };
                Frame::none()
                    .fill(palette.accent)
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::symmetric(8.0, 4.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(tag).size(10.5).strong().color(Color32::WHITE));
                    });

                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(name)
                            .size(15.5)
                            .strong()
                            .color(palette.text_primary),
                    );
                    let mut meta_str = format!(
                        ".{} • {}",
                        ext_lower.to_ascii_uppercase(),
                        format_size(size)
                    );
                    if let Some((vw, vh)) = snap.video_size {
                        meta_str.push_str(&format!(" • {vw} × {vh} px"));
                    }
                    let status_txt = if snap.playing {
                        "Reproduzindo"
                    } else if snap.paused {
                        "Pausado"
                    } else if snap.stopped {
                        "Parado"
                    } else {
                        "Carregando..."
                    };
                    meta_str.push_str(&format!(" • {status_txt}"));
                    ui.label(RichText::new(meta_str).size(11.5).color(palette.text_secondary));
                });
            });

            // Visualizador animado de barras para áudio
            if !state.controller.is_video {
                ui.add_space(12.0);
                let (eq_rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 44.0),
                    Sense::hover(),
                );
                ui.painter()
                    .rect_filled(eq_rect, Rounding::same(6.0), palette.bg_app);

                let bar_count = 32usize;
                let t = ui.input(|i| i.time);
                let gap = 4.0_f32;
                let bar_w = ((eq_rect.width() - 16.0) / bar_count as f32 - gap).max(3.0);

                for i in 0..bar_count {
                    let phase = t * 5.2 + i as f64 * 0.45;
                    let amp = if snap.playing && !snap.muted {
                        let wave = ((phase.sin() * 0.5 + 0.5) * 0.65
                            + ((phase * 1.7 + 1.1).cos() * 0.5 + 0.5) * 0.35)
                            as f32;
                        (0.18 + wave * 0.82 * state.volume_ui.max(0.25)).clamp(0.1, 1.0)
                    } else {
                        0.12
                    };
                    let bh = (eq_rect.height() - 10.0) * amp;
                    let x = eq_rect.left() + 8.0 + i as f32 * (bar_w + gap);
                    let r = egui::Rect::from_min_max(
                        egui::pos2(x, eq_rect.bottom() - 5.0 - bh),
                        egui::pos2(x + bar_w, eq_rect.bottom() - 5.0),
                    );
                    let bar_color = if i % 3 == 0 {
                        palette.hl_fg
                    } else {
                        palette.accent
                    };
                    ui.painter().rect_filled(r, Rounding::same(2.0), bar_color);
                }
            }

            ui.add_space(12.0);

            // Barra de tempo (Timeline Scrubber)
            let duration = snap.duration_secs.max(0.1);
            let mut display_pos = state.seeking_secs.unwrap_or(snap.position_secs).clamp(0.0, duration);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format_duration(display_pos))
                        .size(12.0)
                        .monospace()
                        .color(palette.text_primary),
                );

                let slider_w = (ui.available_width() - 62.0).max(120.0);
                ui.spacing_mut().slider_width = slider_w;
                let slider_resp = ui.add(
                    egui::Slider::new(&mut display_pos, 0.0..=duration)
                        .show_value(false)
                        .trailing_fill(true),
                );

                if slider_resp.dragged() {
                    state.seeking_secs = Some(display_pos);
                }
                if slider_resp.drag_stopped()
                    || (slider_resp.changed() && !slider_resp.dragged())
                {
                    state.controller.seek_secs(display_pos);
                    state.seeking_secs = None;
                }

                ui.label(
                    RichText::new(format_duration(snap.duration_secs))
                        .size(12.0)
                        .monospace()
                        .color(palette.text_muted),
                );
            });

            ui.add_space(10.0);

            // Controles de transporte + Volume + Velocidade
            ui.horizontal_wrapped(|ui| {
                if has_siblings && ui.button("Anterior").clicked() {
                    *action = Some(QuickViewerAction::NavigateSibling(-1));
                }

                let play_label = if snap.playing {
                    "Pausar (Espaço)"
                } else {
                    "Reproduzir (Espaço)"
                };
                let play_btn = egui::Button::new(
                    RichText::new(play_label).strong().color(Color32::WHITE),
                )
                .fill(palette.accent)
                .rounding(Rounding::same(6.0));
                if ui.add(play_btn).clicked() {
                    state.controller.toggle_play_pause();
                }

                if ui.button("Parar").clicked() {
                    state.controller.stop();
                }

                if has_siblings && ui.button("Próxima").clicked() {
                    *action = Some(QuickViewerAction::NavigateSibling(1));
                }

                if state.controller.is_video && ui.button("Tela Cheia (F)").clicked() {
                    state.controller.toggle_fullscreen();
                }

                ui.separator();

                let mute_label = if state.muted_ui { "Mudo: SIM" } else { "Volume" };
                if ui.selectable_label(state.muted_ui, mute_label).clicked() {
                    state.muted_ui = !state.muted_ui;
                    state.controller.set_mute(state.muted_ui);
                }

                ui.spacing_mut().slider_width = 88.0;
                let mut vol_pct = (state.volume_ui * 100.0).round();
                if ui
                    .add(egui::Slider::new(&mut vol_pct, 0.0..=100.0).suffix("%"))
                    .changed()
                {
                    state.volume_ui = vol_pct / 100.0;
                    state.muted_ui = false;
                    state.controller.set_mute(false);
                    state.controller.set_volume(state.volume_ui);
                }

                ui.separator();
                ui.label(RichText::new("Vel:").size(11.5).color(palette.text_muted));
                for &r in &[0.75_f32, 1.0_f32, 1.25_f32, 1.5_f32, 2.0_f32] {
                    let active = (state.rate_ui - r).abs() < 0.05;
                    if ui
                        .selectable_label(active, format!("{r}x"))
                        .clicked()
                    {
                        state.rate_ui = r;
                        state.controller.set_rate(r);
                    }
                }
            });

            if state.controller.is_video {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(
                        "Janela de vídeo aberta com aceleração por hardware • Na janela de vídeo: Espaço (Pausar) • F ou Duplo clique (Tela Cheia) • Esc (Fechar)",
                    )
                    .size(11.0)
                    .color(palette.text_muted),
                );
            }
        });

    false
}
