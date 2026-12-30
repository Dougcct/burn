//! Interface do reprodutor de mídia do Burn inspirada no esquema visual do **VLC Media Player**.
//!
//! Implementa componentes vetoriais desenhados diretamente via `egui::Painter`
//! (zero glifos quebrados em qualquer DPI):
//! - Paleta cinema escura + laranja clássico do cone VLC (`#FF8800`)
//! - Palco de mídia com emblema vetorial do Cone VLC + analisador de espectro (Áudio)
//! - Barra de progresso laranja interativa com *tooltip* do tempo sob o cursor e alternância Total / Restante
//! - Botão circular Play/Pause, controles vetoriais (`-10s`, `⏮`, `⏹`, `⏭`, `+10s`), Loop e Velocidade
//! - **Rampa triangular clássica de volume do VLC** (verde → laranja → vermelho)
//! - Gaveta expansível de **Playlist** com seleção direta de qualquer faixa/vídeo
//! - Atalhos clássicos do VLC (`Espaço`, `S`, `←`/`→`, `↑`/`↓`, `M`, `L`, `E`, `F`, `[`, `]`, `=`, `N`, `P`)

use crate::format::format_size;
use crate::media_player::{format_duration, MediaPlayerController};
use egui::{
    pos2, vec2, Align2, Color32, FontId, Frame, Margin, Rect, RichText, Rounding, ScrollArea,
    Sense, Shape, Stroke,
};

// Paleta clássica VLC Dark
const VLC_ORANGE: Color32 = Color32::from_rgb(255, 136, 0);
const VLC_ORANGE_HOVER: Color32 = Color32::from_rgb(255, 160, 42);
const VLC_GOLD: Color32 = Color32::from_rgb(255, 204, 77);
const VLC_BG_STAGE: Color32 = Color32::from_rgb(16, 16, 19);
const VLC_BG_DECK: Color32 = Color32::from_rgb(28, 28, 32);
const VLC_BG_PLAYLIST: Color32 = Color32::from_rgb(21, 21, 25);
const VLC_BTN: Color32 = Color32::from_rgb(44, 44, 50);
const VLC_BTN_HOVER: Color32 = Color32::from_rgb(62, 62, 70);
const VLC_BORDER: Color32 = Color32::from_rgb(58, 58, 66);
const VLC_TEXT: Color32 = Color32::from_rgb(242, 242, 246);
const VLC_MUTED: Color32 = Color32::from_rgb(154, 154, 166);
const VLC_TRACK_BG: Color32 = Color32::from_rgb(62, 62, 70);
const VLC_VOL_GREEN: Color32 = Color32::from_rgb(76, 196, 108);
const VLC_VOL_RED: Color32 = Color32::from_rgb(239, 68, 68);

/// Item exibido na gaveta de Playlist do player VLC.
#[derive(Debug, Clone)]
pub struct PlaylistEntry {
    pub list_pos: usize,
    pub entry_index: usize,
    pub name: String,
    pub ext_upper: String,
    pub size: u64,
    pub is_current: bool,
}

/// Ações de navegação devolvidas pelo player VLC para o `QuickViewer` / `BurnApp`.
#[derive(Debug, Clone)]
pub enum VlcPlayerAction {
    NavigateDelta(isize),
    SelectTrack { list_pos: usize, entry_index: usize },
    OpenExternal,
}

/// Estado persistido durante a sessão do reprodutor estilo VLC.
pub struct VlcMediaState {
    pub controller: MediaPlayerController,
    pub seeking_secs: Option<f64>,
    pub volume_ui: f32,
    pub muted_ui: bool,
    pub rate_ui: f32,
    pub loop_enabled: bool,
    pub show_remaining_time: bool,
    pub show_playlist: bool,
    loop_rearm: bool,
}

impl VlcMediaState {
    /// Cria um novo estado do player VLC vinculado ao `MediaPlayerController`.
    pub fn new(controller: MediaPlayerController) -> Self {
        Self {
            controller,
            seeking_secs: None,
            volume_ui: 0.85,
            muted_ui: false,
            rate_ui: 1.0,
            loop_enabled: false,
            show_remaining_time: false,
            show_playlist: false,
            loop_rearm: true,
        }
    }
}

/// Renderiza o reprodutor completo no esquema visual do VLC.
///
/// Retorna `(fechado_externamente, acao_opcional)`.
pub fn show_vlc_player(
    ui: &mut egui::Ui,
    name: &str,
    dir: &str,
    ext_lower: &str,
    size: u64,
    state: &mut VlcMediaState,
    playlist: &[PlaylistEntry],
) -> (bool, Option<VlcPlayerAction>) {
    let snap = state.controller.snapshot();
    if snap.closed {
        return (true, None);
    }

    let mut action: Option<VlcPlayerAction> = None;
    let has_playlist = playlist.len() > 1;

    // Loop automático da faixa atual quando ativado
    if state.loop_enabled && snap.duration_secs > 1.0 {
        if snap.position_secs >= snap.duration_secs - 0.35 && state.loop_rearm {
            state.loop_rearm = false;
            state.controller.seek_secs(0.0);
            state.controller.play();
        } else if snap.position_secs < snap.duration_secs * 0.5 {
            state.loop_rearm = true;
        }
    }

    // Atalhos clássicos de teclado do VLC
    handle_vlc_shortcuts(ui, state, has_playlist, &mut action);

    if let Some(err) = &snap.error {
        Frame::none()
            .fill(VLC_BG_DECK)
            .stroke(Stroke::new(1.0_f32, VLC_ORANGE))
            .rounding(Rounding::same(8.0))
            .inner_margin(Margin::symmetric(16.0, 14.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (cone_r, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
                    paint_vlc_cone(ui.painter(), cone_r);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Codec não disponível no Media Foundation")
                                .size(14.5)
                                .strong()
                                .color(VLC_ORANGE),
                        );
                        ui.label(RichText::new(err).size(12.0).color(VLC_MUTED));
                    });
                });
                ui.add_space(10.0);
                let btn = egui::Button::new(
                    RichText::new("Abrir no Aplicativo Padrão do Windows")
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(VLC_ORANGE)
                .rounding(Rounding::same(6.0));
                if ui.add(btn).clicked() {
                    action = Some(VlcPlayerAction::OpenExternal);
                }
            });
        return (false, action);
    }

    // =========================================================================
    // 1. PALCO CINEMA ESCURO (Cone VLC + Info da Mídia + Espectro / Ações Vídeo)
    // =========================================================================
    Frame::none()
        .fill(VLC_BG_STAGE)
        .stroke(Stroke::new(1.0_f32, VLC_BORDER))
        .rounding(Rounding {
            nw: 10.0,
            ne: 10.0,
            sw: 0.0,
            se: 0.0,
        })
        .inner_margin(Margin::symmetric(18.0, 14.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                // Emblema vetorial do Cone VLC
                let (cone_rect, _) = ui.allocate_exact_size(vec2(54.0, 54.0), Sense::hover());
                paint_vlc_cone(ui.painter(), cone_rect);
                ui.add_space(10.0);

                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let kind_tag = if state.controller.is_video {
                            "VÍDEO"
                        } else {
                            "ÁUDIO"
                        };
                        pill_badge(ui, kind_tag, VLC_ORANGE, Color32::WHITE);
                        pill_badge(
                            ui,
                            &ext_lower.to_ascii_uppercase(),
                            VLC_BTN,
                            VLC_TEXT,
                        );
                        if let Some((vw, vh)) = snap.video_size {
                            pill_badge(ui, &format!("{vw}×{vh}"), VLC_BTN, VLC_GOLD);
                        }
                        let (st_txt, st_col) = if snap.playing {
                            ("REPRODUZINDO", Color32::from_rgb(34, 197, 94))
                        } else if snap.paused {
                            ("PAUSADO", VLC_ORANGE)
                        } else if snap.stopped {
                            ("PARADO", VLC_MUTED)
                        } else {
                            ("CARREGANDO", VLC_GOLD)
                        };
                        pill_badge(ui, st_txt, Color32::from_rgb(32, 34, 40), st_col);
                    });

                    ui.add_space(4.0);
                    ui.label(RichText::new(name).size(16.0).strong().color(VLC_TEXT));
                    ui.label(
                        RichText::new(format!("{}  •  {}", dir, format_size(size)))
                            .size(11.5)
                            .color(VLC_MUTED),
                    );
                });

                if state.controller.is_video {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if vlc_pill_button(ui, "Tela Cheia (F)", false).clicked() {
                            state.controller.toggle_fullscreen();
                        }
                        // Grupo | ( - ) FPS ( + ) |
                        Frame::none()
                            .fill(Color32::from_rgb(22, 22, 26))
                            .stroke(Stroke::new(1.0_f32, VLC_BORDER))
                            .rounding(Rounding::same(6.0))
                            .inner_margin(Margin::symmetric(4.0, 2.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    if vlc_small_icon_btn(ui, 24.0, "-", false)
                                        .on_hover_text("Voltar 1 quadro (,)")
                                        .clicked()
                                    {
                                        state.controller.frame_step_back();
                                    }
                                    ui.label(
                                        RichText::new("FPS")
                                            .size(11.0)
                                            .strong()
                                            .color(VLC_ORANGE),
                                    );
                                    if vlc_small_icon_btn(ui, 24.0, "+", false)
                                        .on_hover_text("Avançar 1 quadro (E ou .)")
                                        .clicked()
                                    {
                                        state.controller.frame_step();
                                    }
                                });
                            });
                        if vlc_pill_button(ui, "Focar Vídeo", true)
                            .on_hover_text("Trazer a janela de vídeo para frente")
                            .clicked()
                        {
                            state.controller.bring_to_front();
                        }
                    });
                }
            });

            if !state.controller.is_video {
                ui.add_space(12.0);
                paint_audio_spectrum(
                    ui,
                    snap.playing && !state.muted_ui,
                    state.volume_ui,
                );
            } else {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(
                        "Atalhos VLC: Espaço (Play/Pause) • ←/→ (±10s) • ↑/↓ (Volume) • M (Mudo) • E (+1 Quadro) • F ou Duplo clique (Tela Cheia) • L (Loop)",
                    )
                    .size(11.0)
                    .color(VLC_MUTED),
                );
            }
        });

    // =========================================================================
    // 2. BARRA DE CONTROLES INFERIOR ESTILO VLC QT
    // =========================================================================
    Frame::none()
        .fill(VLC_BG_DECK)
        .stroke(Stroke::new(1.0_f32, VLC_BORDER))
        .rounding(Rounding {
            nw: 0.0,
            ne: 0.0,
            sw: if state.show_playlist { 0.0 } else { 10.0 },
            se: if state.show_playlist { 0.0 } else { 10.0 },
        })
        .inner_margin(Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            // 2a. Linha superior do deck: Tempo Atual | Barra Laranja VLC | Tempo Total/Restante
            let duration = snap.duration_secs.max(0.1);
            let display_pos = state
                .seeking_secs
                .unwrap_or(snap.position_secs)
                .clamp(0.0, duration);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format_duration(display_pos))
                        .size(12.0)
                        .monospace()
                        .strong()
                        .color(VLC_TEXT),
                );

                let seek_w = (ui.available_width() - 74.0).max(120.0);
                if let Some(new_pos) = paint_vlc_seekbar(
                    ui,
                    seek_w,
                    display_pos,
                    duration,
                    &mut state.seeking_secs,
                ) {
                    state.controller.seek_secs(new_pos);
                }

                let right_time_str = if state.show_remaining_time && snap.duration_secs > 0.0 {
                    format!("-{}", format_duration((snap.duration_secs - display_pos).max(0.0)))
                } else {
                    format_duration(snap.duration_secs)
                };
                if ui
                    .add(
                        egui::Label::new(
                            RichText::new(right_time_str)
                                .size(12.0)
                                .monospace()
                                .color(VLC_MUTED),
                        )
                        .sense(Sense::click()),
                    )
                    .on_hover_text("Clique para alternar entre Tempo Total e Tempo Restante")
                    .clicked()
                {
                    state.show_remaining_time = !state.show_remaining_time;
                }
            });

            ui.add_space(10.0);

            // 2b. Linha principal 3-zonas: Transporte | Loop & Velocidade | Volume Wedge & Playlist
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                // Botão circular herói Play/Pause (laranja VLC)
                if paint_play_pause_hero(ui, snap.playing).clicked() {
                    state.controller.toggle_play_pause();
                }

                // -10s
                if vlc_small_icon_btn(ui, 34.0, "-10s", false)
                    .on_hover_text("Retroceder 10 segundos (←)")
                    .clicked()
                {
                    state.controller.seek_delta(-10.0);
                }

                // Anterior (⏮)
                if has_playlist
                    && paint_transport_vector_btn(ui, TransportIcon::Prev, false)
                        .on_hover_text("Faixa anterior (P)")
                        .clicked()
                {
                    action = Some(VlcPlayerAction::NavigateDelta(-1));
                }

                // Parar (⏹)
                if paint_transport_vector_btn(ui, TransportIcon::Stop, false)
                    .on_hover_text("Parar reprodução (S)")
                    .clicked()
                {
                    state.controller.stop();
                }

                // Próxima (⏭)
                if has_playlist
                    && paint_transport_vector_btn(ui, TransportIcon::Next, false)
                        .on_hover_text("Próxima faixa (N)")
                        .clicked()
                {
                    action = Some(VlcPlayerAction::NavigateDelta(1));
                }

                // +10s
                if vlc_small_icon_btn(ui, 36.0, "+10s", false)
                    .on_hover_text("Avançar 10 segundos (→)")
                    .clicked()
                {
                    state.controller.seek_delta(10.0);
                }

                ui.add_space(6.0);

                // Loop (L)
                if vlc_small_icon_btn(
                    ui,
                    44.0,
                    "Loop",
                    state.loop_enabled,
                )
                .on_hover_text("Repetir faixa atual continuamente (L)")
                .clicked()
                {
                    state.loop_enabled = !state.loop_enabled;
                }

                // Velocidade estilo VLC ([-] 1.00x [+])
                if vlc_small_icon_btn(ui, 24.0, "-", false)
                    .on_hover_text("Diminuir velocidade ([)")
                    .clicked()
                {
                    state.rate_ui = (state.rate_ui - 0.25).clamp(0.5, 2.0);
                    state.controller.set_rate(state.rate_ui);
                }
                if vlc_small_icon_btn(
                    ui,
                    48.0,
                    &format!("{:.2}x", state.rate_ui),
                    (state.rate_ui - 1.0).abs() > 0.05,
                )
                .on_hover_text("Velocidade de reprodução — clique para voltar a 1.00x (=)")
                .clicked()
                {
                    state.rate_ui = 1.0;
                    state.controller.set_rate(1.0);
                }
                if vlc_small_icon_btn(ui, 24.0, "+", false)
                    .on_hover_text("Aumentar velocidade (])")
                    .clicked()
                {
                    state.rate_ui = (state.rate_ui + 0.25).clamp(0.5, 2.0);
                    state.controller.set_rate(state.rate_ui);
                }

                // Zona Direita: Playlist + Volume Wedge clássico do VLC + Mute
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    if !playlist.is_empty()
                        && vlc_small_icon_btn(
                            ui,
                            84.0,
                            &format!("Playlist ({})", playlist.len()),
                            state.show_playlist,
                        )
                        .on_hover_text("Abrir/fechar lista de reprodução")
                        .clicked()
                    {
                        state.show_playlist = !state.show_playlist;
                    }

                    // Leitura numérica do volume
                    let vol_pct = if state.muted_ui {
                        0
                    } else {
                        (state.volume_ui * 100.0).round() as i32
                    };
                    ui.label(
                        RichText::new(format!("{vol_pct:>3}%"))
                            .size(11.5)
                            .monospace()
                            .color(if state.muted_ui { VLC_VOL_RED } else { VLC_TEXT }),
                    );

                    // Rampa triangular clássica do VLC!
                    if let Some(new_vol) =
                        paint_vlc_volume_wedge(ui, state.volume_ui, state.muted_ui)
                    {
                        state.volume_ui = new_vol;
                        state.muted_ui = new_vol <= 0.005;
                        state.controller.set_mute(state.muted_ui);
                        state.controller.set_volume(state.volume_ui);
                    }

                    // Botão vetorial de Mute (M)
                    if paint_speaker_btn(ui, state.muted_ui || state.volume_ui <= 0.01)
                        .on_hover_text("Silenciar / Ativar áudio (M)")
                        .clicked()
                    {
                        state.muted_ui = !state.muted_ui;
                        state.controller.set_mute(state.muted_ui);
                    }
                });
            });
        });

    // =========================================================================
    // 3. GAVETA DE PLAYLIST ESTILO VLC (quando expandida)
    // =========================================================================
    if state.show_playlist {
        Frame::none()
            .fill(VLC_BG_PLAYLIST)
            .stroke(Stroke::new(1.0_f32, VLC_BORDER))
            .rounding(Rounding {
                nw: 0.0,
                ne: 0.0,
                sw: 10.0,
                se: 10.0,
            })
            .inner_margin(Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("LISTA DE REPRODUÇÃO ({} itens)", playlist.len()))
                            .size(10.5)
                            .strong()
                            .color(VLC_ORANGE),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("Clique em qualquer faixa para reproduzir")
                                .size(10.5)
                                .color(VLC_MUTED),
                        );
                    });
                });
                ui.add_space(4.0);

                ScrollArea::vertical()
                    .id_salt("burn_vlc_playlist_scroll")
                    .max_height(155.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (idx, item) in playlist.iter().enumerate() {
                            let row_h = 26.0_f32;
                            let (rect, resp) = ui.allocate_exact_size(
                                vec2(ui.available_width(), row_h),
                                Sense::click(),
                            );
                            let bg = if item.is_current {
                                Color32::from_rgba_unmultiplied(255, 136, 0, 42)
                            } else if resp.hovered() {
                                VLC_BTN
                            } else if idx % 2 == 1 {
                                Color32::from_rgb(25, 25, 30)
                            } else {
                                VLC_BG_PLAYLIST
                            };
                            ui.painter().rect_filled(rect, Rounding::same(4.0), bg);

                            let num_str = if item.is_current {
                                "▶".to_string()
                            } else {
                                format!("{:>2}.", idx + 1)
                            };
                            ui.painter().text(
                                pos2(rect.left() + 8.0, rect.center().y),
                                Align2::LEFT_CENTER,
                                num_str,
                                FontId::monospace(11.0),
                                if item.is_current {
                                    VLC_ORANGE
                                } else {
                                    VLC_MUTED
                                },
                            );

                            let name_clip = Rect::from_min_max(
                                pos2(rect.left() + 34.0, rect.top()),
                                pos2((rect.right() - 115.0).max(rect.left() + 80.0), rect.bottom()),
                            );
                            ui.painter()
                                .with_clip_rect(name_clip.intersect(ui.clip_rect()))
                                .text(
                                    pos2(name_clip.left(), rect.center().y),
                                    Align2::LEFT_CENTER,
                                    &item.name,
                                    FontId::proportional(12.0),
                                    if item.is_current {
                                        VLC_ORANGE
                                    } else {
                                        VLC_TEXT
                                    },
                                );

                            ui.painter().text(
                                pos2(rect.right() - 8.0, rect.center().y),
                                Align2::RIGHT_CENTER,
                                format!("{} • {}", item.ext_upper, format_size(item.size)),
                                FontId::proportional(10.5),
                                VLC_MUTED,
                            );

                            if resp.clicked() && !item.is_current {
                                action = Some(VlcPlayerAction::SelectTrack {
                                    list_pos: item.list_pos,
                                    entry_index: item.entry_index,
                                });
                            }
                        }
                    });
            });
    }

    (false, action)
}

fn handle_vlc_shortcuts(
    ui: &egui::Ui,
    state: &mut VlcMediaState,
    has_playlist: bool,
    action: &mut Option<VlcPlayerAction>,
) {
    ui.input(|i| {
        if i.key_pressed(egui::Key::Space) {
            state.controller.toggle_play_pause();
        }
        if i.key_pressed(egui::Key::S) {
            state.controller.stop();
        }
        if i.key_pressed(egui::Key::ArrowLeft) {
            let delta = if i.modifiers.shift { -3.0 } else { -10.0 };
            state.controller.seek_delta(delta);
        }
        if i.key_pressed(egui::Key::ArrowRight) {
            let delta = if i.modifiers.shift { 3.0 } else { 10.0 };
            state.controller.seek_delta(delta);
        }
        if i.key_pressed(egui::Key::ArrowUp) {
            state.volume_ui = (state.volume_ui + 0.05).clamp(0.0, 1.0);
            state.muted_ui = false;
            state.controller.set_mute(false);
            state.controller.set_volume(state.volume_ui);
        }
        if i.key_pressed(egui::Key::ArrowDown) {
            state.volume_ui = (state.volume_ui - 0.05).clamp(0.0, 1.0);
            state.controller.set_volume(state.volume_ui);
        }
        if i.key_pressed(egui::Key::M) {
            state.muted_ui = !state.muted_ui;
            state.controller.set_mute(state.muted_ui);
        }
        if i.key_pressed(egui::Key::L) {
            state.loop_enabled = !state.loop_enabled;
        }
        if i.key_pressed(egui::Key::E) && state.controller.is_video {
            state.controller.frame_step();
        }
        if i.key_pressed(egui::Key::Period) && state.controller.is_video {
            state.controller.frame_step();
        }
        if i.key_pressed(egui::Key::Comma) && state.controller.is_video {
            state.controller.frame_step_back();
        }
        if i.key_pressed(egui::Key::F) && state.controller.is_video {
            state.controller.toggle_fullscreen();
        }
        if i.key_pressed(egui::Key::OpenBracket) {
            state.rate_ui = (state.rate_ui - 0.25).clamp(0.5, 2.0);
            state.controller.set_rate(state.rate_ui);
        }
        if i.key_pressed(egui::Key::CloseBracket) {
            state.rate_ui = (state.rate_ui + 0.25).clamp(0.5, 2.0);
            state.controller.set_rate(state.rate_ui);
        }
        if i.key_pressed(egui::Key::Equals) {
            state.rate_ui = 1.0;
            state.controller.set_rate(1.0);
        }
        if has_playlist && i.key_pressed(egui::Key::N) {
            *action = Some(VlcPlayerAction::NavigateDelta(1));
        }
        if has_playlist && i.key_pressed(egui::Key::P) {
            *action = Some(VlcPlayerAction::NavigateDelta(-1));
        }
    });
}

/// Desenha o emblema vetorial estilizado do Cone VLC (laranja + faixas brancas).
fn paint_vlc_cone(painter: &egui::Painter, rect: Rect) {
    // Fundo circular suave
    painter.circle_filled(
        rect.center(),
        rect.width() * 0.5,
        Color32::from_rgb(30, 30, 36),
    );
    painter.circle_stroke(
        rect.center(),
        rect.width() * 0.5,
        Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 136, 0, 120)),
    );

    let cx = rect.center().x;
    let w = rect.width() * 0.62;
    let h = rect.height() * 0.66;
    let top_y = rect.center().y - h * 0.52;
    let bot_y = rect.center().y + h * 0.44;

    // Base do cone
    let base_rect = Rect::from_min_max(
        pos2(cx - w * 0.54, bot_y - h * 0.14),
        pos2(cx + w * 0.54, bot_y + h * 0.04),
    );
    painter.rect_filled(base_rect, Rounding::same(2.5), Color32::from_rgb(220, 108, 0));

    // Corpo principal triangular laranja
    let cone_pts = vec![
        pos2(cx - w * 0.09, top_y),
        pos2(cx + w * 0.09, top_y),
        pos2(cx + w * 0.42, bot_y - h * 0.10),
        pos2(cx - w * 0.42, bot_y - h * 0.10),
    ];
    painter.add(Shape::convex_polygon(cone_pts, VLC_ORANGE, Stroke::NONE));

    // Duas faixas reflexivas brancas horizontais do cone
    let stripe1_y0 = top_y + h * 0.25;
    let stripe1_y1 = top_y + h * 0.41;
    let stripe1 = vec![
        pos2(cx - w * 0.18, stripe1_y0),
        pos2(cx + w * 0.18, stripe1_y0),
        pos2(cx + w * 0.25, stripe1_y1),
        pos2(cx - w * 0.25, stripe1_y1),
    ];
    painter.add(Shape::convex_polygon(
        stripe1,
        Color32::from_rgb(245, 245, 248),
        Stroke::NONE,
    ));

    let stripe2_y0 = top_y + h * 0.56;
    let stripe2_y1 = top_y + h * 0.72;
    let stripe2 = vec![
        pos2(cx - w * 0.30, stripe2_y0),
        pos2(cx + w * 0.30, stripe2_y0),
        pos2(cx + w * 0.37, stripe2_y1),
        pos2(cx - w * 0.37, stripe2_y1),
    ];
    painter.add(Shape::convex_polygon(
        stripe2,
        Color32::from_rgb(245, 245, 248),
        Stroke::NONE,
    ));
}

/// Desenha o analisador de espectro animado no palco de áudio.
fn paint_audio_spectrum(ui: &mut egui::Ui, active: bool, volume: f32) {
    let (eq_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
    ui.painter()
        .rect_filled(eq_rect, Rounding::same(6.0), Color32::from_rgb(12, 12, 15));
    ui.painter()
        .rect_stroke(eq_rect, Rounding::same(6.0), Stroke::new(1.0_f32, Color32::from_rgb(38, 38, 45)));

    let bar_count = 40usize;
    let t = ui.input(|i| i.time);
    let gap = 3.0_f32;
    let bar_w = ((eq_rect.width() - 16.0) / bar_count as f32 - gap).max(3.0);

    for i in 0..bar_count {
        let phase = t * 5.8 + i as f64 * 0.38;
        let amp = if active {
            let center_env = 1.0 - ((i as f32 / (bar_count - 1) as f32 - 0.5) * 1.15).abs().min(0.7);
            let wave = ((phase.sin() * 0.5 + 0.5) * 0.6
                + ((phase * 1.9 + 0.9).cos() * 0.5 + 0.5) * 0.4) as f32;
            (0.14 + wave * 0.86 * center_env * volume.max(0.25)).clamp(0.08, 1.0)
        } else {
            0.09
        };

        let bh = (eq_rect.height() - 12.0) * amp;
        let x = eq_rect.left() + 8.0 + i as f32 * (bar_w + gap);
        let top = eq_rect.bottom() - 6.0 - bh;
        let r = Rect::from_min_max(pos2(x, top), pos2(x + bar_w, eq_rect.bottom() - 6.0));
        let col = if amp > 0.72 { VLC_GOLD } else { VLC_ORANGE };
        ui.painter().rect_filled(r, Rounding::same(1.5), col);

        // Pico luminoso superior
        let cap = Rect::from_min_max(pos2(x, (top - 3.0).max(eq_rect.top() + 3.0)), pos2(x + bar_w, top - 1.0));
        ui.painter().rect_filled(cap, Rounding::same(1.0), Color32::WHITE);
    }
}

/// Barra de busca laranja estilo VLC com *tooltip* do tempo exato sob o cursor.
fn paint_vlc_seekbar(
    ui: &mut egui::Ui,
    width: f32,
    current_secs: f64,
    duration_secs: f64,
    seeking_secs: &mut Option<f64>,
) -> Option<f64> {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 22.0), Sense::click_and_drag());
    let track_h = if resp.hovered() || resp.dragged() {
        7.0_f32
    } else {
        5.0_f32
    };
    let track_rect = Rect::from_center_size(rect.center(), vec2(rect.width(), track_h));

    // Fundo da trilha
    ui.painter()
        .rect_filled(track_rect, Rounding::same(track_h * 0.5), VLC_TRACK_BG);

    let frac = (current_secs / duration_secs.max(0.001)).clamp(0.0, 1.0) as f32;
    let fill_x = track_rect.left() + track_rect.width() * frac;
    let fill_rect = Rect::from_min_max(track_rect.min, pos2(fill_x, track_rect.max.y));
    ui.painter()
        .rect_filled(fill_rect, Rounding::same(track_h * 0.5), VLC_ORANGE);

    // Marcador circular (thumb)
    let knob_r = if resp.hovered() || resp.dragged() {
        7.5_f32
    } else {
        5.5_f32
    };
    let knob_center = pos2(fill_x, track_rect.center().y);
    ui.painter().circle_filled(knob_center, knob_r, VLC_ORANGE);
    ui.painter()
        .circle_stroke(knob_center, knob_r, Stroke::new(1.5_f32, Color32::WHITE));

    // Tooltip flutuante do tempo sob o mouse (estilo VLC)
    if let Some(pointer) = resp.hover_pos() {
        let hover_frac = ((pointer.x - track_rect.left()) / track_rect.width().max(1.0)).clamp(0.0, 1.0);
        let hover_secs = hover_frac as f64 * duration_secs;
        let label = format_duration(hover_secs);
        let tip_center = pos2(
            pointer.x.clamp(track_rect.left() + 24.0, track_rect.right() - 24.0),
            track_rect.top() - 14.0,
        );
        let tip_rect = Rect::from_center_size(tip_center, vec2(48.0, 18.0));
        ui.painter()
            .rect_filled(tip_rect, Rounding::same(4.0), Color32::from_rgb(18, 18, 22));
        ui.painter()
            .rect_stroke(tip_rect, Rounding::same(4.0), Stroke::new(1.0_f32, VLC_ORANGE));
        ui.painter().text(
            tip_center,
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(10.5),
            VLC_TEXT,
        );
    }

    let mut commit_secs: Option<f64> = None;
    if let Some(pointer) = resp.interact_pointer_pos() {
        let p_frac = ((pointer.x - track_rect.left()) / track_rect.width().max(1.0)).clamp(0.0, 1.0);
        let target = p_frac as f64 * duration_secs;
        if resp.dragged() {
            *seeking_secs = Some(target);
        } else if resp.clicked() {
            *seeking_secs = None;
            commit_secs = Some(target);
        }
    }
    if resp.drag_stopped() {
        if let Some(target) = seeking_secs.take() {
            commit_secs = Some(target);
        }
    }

    commit_secs
}

/// Rampa triangular clássica de volume do VLC (verde → laranja → vermelho).
fn paint_vlc_volume_wedge(ui: &mut egui::Ui, volume: f32, muted: bool) -> Option<f32> {
    let (rect, resp) = ui.allocate_exact_size(vec2(88.0, 26.0), Sense::click_and_drag());
    let bars = 15usize;
    let gap = 2.0_f32;
    let bar_w = ((rect.width() - (bars as f32 - 1.0) * gap) / bars as f32).max(2.5);
    let effective_vol = if muted { 0.0 } else { volume.clamp(0.0, 1.0) };

    for i in 0..bars {
        let ratio = (i + 1) as f32 / bars as f32;
        let max_h = 4.0 + (rect.height() - 6.0) * ratio;
        let x = rect.left() + i as f32 * (bar_w + gap);
        let bar_rect = Rect::from_min_max(
            pos2(x, rect.bottom() - 2.0 - max_h),
            pos2(x + bar_w, rect.bottom() - 2.0),
        );

        let lit = effective_vol >= (i as f32 / bars as f32) + 0.01;
        let color = if !lit {
            VLC_TRACK_BG
        } else if ratio <= 0.62 {
            VLC_VOL_GREEN
        } else if ratio <= 0.85 {
            VLC_ORANGE
        } else {
            VLC_VOL_RED
        };
        ui.painter().rect_filled(bar_rect, Rounding::same(1.0), color);
    }

    if resp.clicked() || resp.dragged() {
        if let Some(pointer) = resp.interact_pointer_pos() {
            let v = ((pointer.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
            return Some(v);
        }
    }
    None
}

/// Botão circular herói Play/Pause no laranja VLC com ícone vetorial nítido.
fn paint_play_pause_hero(ui: &mut egui::Ui, playing: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::click());
    let fill = if resp.hovered() {
        VLC_ORANGE_HOVER
    } else {
        VLC_ORANGE
    };
    ui.painter().circle_filled(rect.center(), 18.5, fill);

    let c = rect.center();
    if playing {
        // Duas barras verticais (Pause)
        let left_bar = Rect::from_center_size(pos2(c.x - 4.0, c.y), vec2(4.0, 13.0));
        let right_bar = Rect::from_center_size(pos2(c.x + 4.0, c.y), vec2(4.0, 13.0));
        ui.painter()
            .rect_filled(left_bar, Rounding::same(1.2), Color32::WHITE);
        ui.painter()
            .rect_filled(right_bar, Rounding::same(1.2), Color32::WHITE);
    } else {
        // Triângulo Play centralizado opticamente
        let pts = vec![
            pos2(c.x - 4.5, c.y - 7.5),
            pos2(c.x + 8.0, c.y),
            pos2(c.x - 4.5, c.y + 7.5),
        ];
        ui.painter()
            .add(Shape::convex_polygon(pts, Color32::WHITE, Stroke::NONE));
    }

    resp.on_hover_text(if playing {
        "Pausar (Espaço)"
    } else {
        "Reproduzir (Espaço)"
    })
}

enum TransportIcon {
    Prev,
    Stop,
    Next,
}

fn paint_transport_vector_btn(
    ui: &mut egui::Ui,
    icon: TransportIcon,
    active: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
    let bg = if active {
        VLC_ORANGE
    } else if resp.hovered() {
        VLC_BTN_HOVER
    } else {
        VLC_BTN
    };
    ui.painter().rect_filled(rect, Rounding::same(6.0), bg);
    let c = rect.center();
    let fg = Color32::WHITE;

    match icon {
        TransportIcon::Stop => {
            let sq = Rect::from_center_size(c, vec2(10.0, 10.0));
            ui.painter().rect_filled(sq, Rounding::same(1.5), fg);
        }
        TransportIcon::Prev => {
            let bar = Rect::from_center_size(pos2(c.x - 5.5, c.y), vec2(2.5, 11.0));
            ui.painter().rect_filled(bar, Rounding::same(0.8), fg);
            let tri = vec![
                pos2(c.x + 6.0, c.y - 5.5),
                pos2(c.x - 3.0, c.y),
                pos2(c.x + 6.0, c.y + 5.5),
            ];
            ui.painter().add(Shape::convex_polygon(tri, fg, Stroke::NONE));
        }
        TransportIcon::Next => {
            let bar = Rect::from_center_size(pos2(c.x + 5.5, c.y), vec2(2.5, 11.0));
            ui.painter().rect_filled(bar, Rounding::same(0.8), fg);
            let tri = vec![
                pos2(c.x - 6.0, c.y - 5.5),
                pos2(c.x + 3.0, c.y),
                pos2(c.x - 6.0, c.y + 5.5),
            ];
            ui.painter().add(Shape::convex_polygon(tri, fg, Stroke::NONE));
        }
    }

    resp
}

fn paint_speaker_btn(ui: &mut egui::Ui, muted: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), Sense::click());
    let bg = if resp.hovered() { VLC_BTN_HOVER } else { VLC_BTN };
    ui.painter().rect_filled(rect, Rounding::same(6.0), bg);

    let c = rect.center();
    let fg = if muted { VLC_VOL_RED } else { VLC_TEXT };

    // Corpo do alto-falante
    let box_r = Rect::from_min_max(pos2(c.x - 8.0, c.y - 3.5), pos2(c.x - 4.0, c.y + 3.5));
    ui.painter().rect_filled(box_r, Rounding::same(0.8), fg);
    let cone = vec![
        pos2(c.x - 4.5, c.y - 3.5),
        pos2(c.x + 0.5, c.y - 7.0),
        pos2(c.x + 0.5, c.y + 7.0),
        pos2(c.x - 4.5, c.y + 3.5),
    ];
    ui.painter().add(Shape::convex_polygon(cone, fg, Stroke::NONE));

    if muted {
        // X vermelho de silenciado
        let s = Stroke::new(1.8_f32, VLC_VOL_RED);
        ui.painter()
            .line_segment([pos2(c.x + 3.0, c.y - 4.0), pos2(c.x + 9.0, c.y + 4.0)], s);
        ui.painter()
            .line_segment([pos2(c.x + 9.0, c.y - 4.0), pos2(c.x + 3.0, c.y + 4.0)], s);
    } else {
        // Ondas sonoras
        let s = Stroke::new(1.5_f32, VLC_ORANGE);
        ui.painter().line_segment(
            [pos2(c.x + 3.5, c.y - 3.0), pos2(c.x + 4.5, c.y)],
            s,
        );
        ui.painter().line_segment(
            [pos2(c.x + 4.5, c.y), pos2(c.x + 3.5, c.y + 3.0)],
            s,
        );
        ui.painter().line_segment(
            [pos2(c.x + 6.5, c.y - 5.5), pos2(c.x + 8.5, c.y)],
            s,
        );
        ui.painter().line_segment(
            [pos2(c.x + 8.5, c.y), pos2(c.x + 6.5, c.y + 5.5)],
            s,
        );
    }

    resp
}

fn vlc_small_icon_btn(ui: &mut egui::Ui, width: f32, text: &str, active: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    let bg = if active {
        VLC_ORANGE
    } else if resp.hovered() {
        VLC_BTN_HOVER
    } else {
        VLC_BTN
    };
    ui.painter().rect_filled(rect, Rounding::same(6.0), bg);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(11.5),
        if active { Color32::WHITE } else { VLC_TEXT },
    );
    resp
}

fn vlc_pill_button(ui: &mut egui::Ui, text: &str, accent: bool) -> egui::Response {
    let btn = egui::Button::new(
        RichText::new(text)
            .size(11.5)
            .strong()
            .color(if accent { Color32::WHITE } else { VLC_TEXT }),
    )
    .fill(if accent { VLC_ORANGE } else { VLC_BTN })
    .stroke(Stroke::new(
        1.0_f32,
        if accent { VLC_ORANGE } else { VLC_BORDER },
    ))
    .rounding(Rounding::same(6.0));
    ui.add(btn)
}

fn pill_badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    Frame::none()
        .fill(bg)
        .rounding(Rounding::same(4.0))
        .inner_margin(Margin::symmetric(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.0).strong().color(fg));
        });
}
