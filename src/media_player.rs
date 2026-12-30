//! Reprodutor nativo de Áudio e Vídeo do Burn baseado em Windows Media Foundation (`IMFPMediaPlayer`).
//!
//! Executa em uma thread STA dedicada com loop de mensagens Win32 leve, oferecendo:
//! - **Áudio integrado (MP3, WAV, FLAC, M4A, AAC, WMA, OGG):** reprodução direta
//!   controlada pelo deck VLC na interface do Burn.
//! - **Vídeo unificado estilo VLC (MP4, MOV, M4V, WMV, AVI, MKV, WEBM):** janela
//!   nativa instantânea (~40 ms) com o vídeo acelerado por hardware na área superior
//!   e a **barra de controles completa no esquema VLC embutida diretamente na base
//!   da própria janela do vídeo** (seekbar laranja com tooltip, Play/Pause circular,
//!   `-10s`/`+10s`, Stop, Loop, Velocidade, `+1Q`, rampa triangular de volume VLC e
//!   Tela Cheia).

use std::path::Path;
use std::sync::{mpsc, Arc, Mutex};

/// Estado atual da reprodução consultado pela interface `egui` a 60 FPS.
#[derive(Debug, Clone)]
pub struct MediaSnapshot {
    pub playing: bool,
    pub paused: bool,
    pub stopped: bool,
    pub closed: bool,
    /// Posição atual em segundos.
    pub position_secs: f64,
    /// Duração total em segundos (0.0 enquanto carrega).
    pub duration_secs: f64,
    /// Volume normalizado (`0.0` a `1.0`).
    pub volume: f32,
    /// Áudio silenciado.
    pub muted: bool,
    /// Velocidade de reprodução (`0.5` a `2.0`).
    pub rate: f32,
    /// Resolução nativa do vídeo (quando aplicável).
    pub video_size: Option<(i32, i32)>,
    /// Erro de carregamento ou codec não suportado no Windows.
    pub error: Option<String>,
}

impl Default for MediaSnapshot {
    fn default() -> Self {
        Self {
            playing: false,
            paused: false,
            stopped: false,
            closed: false,
            position_secs: 0.0,
            duration_secs: 0.0,
            volume: 0.85,
            muted: false,
            rate: 1.0,
            video_size: None,
            error: None,
        }
    }
}

/// Comandos enviados pela interface do Burn para a thread do player.
#[derive(Debug)]
enum MediaCmd {
    Play,
    Pause,
    TogglePlayPause,
    Stop,
    FrameStep,
    FrameStepBack,
    SeekSecs(f64),
    SeekDelta(f64),
    SetVolume(f32),
    SetMute(bool),
    SetRate(f32),
    ToggleFullscreen,
    BringToFront,
    Close,
}

/// Controlador seguro de uma sessão de áudio ou vídeo em execução.
///
/// Ao ser descartado (`Drop`), encerra automaticamente a reprodução e libera
/// os recursos COM/Win32 sem deixar áudio tocando em segundo plano.
pub struct MediaPlayerController {
    tx: mpsc::Sender<MediaCmd>,
    snapshot: Arc<Mutex<MediaSnapshot>>,
    pub is_video: bool,
}

impl MediaPlayerController {
    /// Inicia a reprodução imediata de um arquivo de áudio ou vídeo.
    pub fn open(path: &Path, title: String, is_video: bool) -> Self {
        let (tx, rx) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(MediaSnapshot::default()));
        let path_buf = path.to_path_buf();
        let snap_clone = Arc::clone(&snapshot);

        #[cfg(target_os = "windows")]
        {
            std::thread::Builder::new()
                .name("burn-media-player".to_string())
                .spawn(move || {
                    win_player::run_player_thread(path_buf, title, is_video, rx, snap_clone);
                })
                .ok();
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = (path_buf, title, rx);
            if let Ok(mut s) = snap_clone.lock() {
                s.error = Some("Reprodutor Media Foundation disponível apenas no Windows.".into());
            }
        }

        Self {
            tx,
            snapshot,
            is_video,
        }
    }

    /// Retorna um retrato instantâneo do estado atual da reprodução.
    pub fn snapshot(&self) -> MediaSnapshot {
        self.snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    pub fn play(&self) {
        let _ = self.tx.send(MediaCmd::Play);
    }

    pub fn pause(&self) {
        let _ = self.tx.send(MediaCmd::Pause);
    }

    pub fn toggle_play_pause(&self) {
        let _ = self.tx.send(MediaCmd::TogglePlayPause);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(MediaCmd::Stop);
    }

    /// Avança exatamente 1 quadro no vídeo (atalho `E` ou `.`).
    pub fn frame_step(&self) {
        let _ = self.tx.send(MediaCmd::FrameStep);
    }

    /// Volta aproximadamente 1 quadro no vídeo (atalho `,`).
    pub fn frame_step_back(&self) {
        let _ = self.tx.send(MediaCmd::FrameStepBack);
    }

    pub fn seek_secs(&self, secs: f64) {
        let _ = self.tx.send(MediaCmd::SeekSecs(secs.max(0.0)));
    }

    /// Desloca a reprodução em segundos relativos (ex.: `-10.0` ou `+10.0`).
    pub fn seek_delta(&self, delta_secs: f64) {
        let _ = self.tx.send(MediaCmd::SeekDelta(delta_secs));
    }

    pub fn set_volume(&self, vol: f32) {
        let _ = self.tx.send(MediaCmd::SetVolume(vol.clamp(0.0, 1.0)));
    }

    pub fn set_mute(&self, muted: bool) {
        let _ = self.tx.send(MediaCmd::SetMute(muted));
    }

    pub fn set_rate(&self, rate: f32) {
        let _ = self.tx.send(MediaCmd::SetRate(rate.clamp(0.5, 2.0)));
    }

    pub fn toggle_fullscreen(&self) {
        let _ = self.tx.send(MediaCmd::ToggleFullscreen);
    }

    /// Traz a janela de vídeo para o primeiro plano.
    pub fn bring_to_front(&self) {
        let _ = self.tx.send(MediaCmd::BringToFront);
    }

    pub fn close(&self) {
        let _ = self.tx.send(MediaCmd::Close);
    }
}

impl Drop for MediaPlayerController {
    fn drop(&mut self) {
        let _ = self.tx.send(MediaCmd::Close);
    }
}

/// Verifica se a extensão (em minúsculas) é suportada pelo reprodutor de áudio nativo.
pub fn is_playable_audio(ext_lower: &str) -> bool {
    matches!(
        ext_lower,
        "mp3" | "wav" | "flac" | "m4a" | "aac" | "wma" | "ogg" | "opus"
    )
}

/// Verifica se a extensão (em minúsculas) é suportada pelo reprodutor de vídeo nativo.
pub fn is_playable_video(ext_lower: &str) -> bool {
    matches!(
        ext_lower,
        "mp4" | "m4v" | "mov" | "wmv" | "avi" | "mkv" | "webm" | "mpg" | "mpeg"
    )
}

/// Formata segundos em `MM:SS` ou `HH:MM:SS` para exibição na barra de tempo.
pub fn format_duration(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "00:00".to_string();
    }
    let total = secs as u64;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let seconds = total % 60;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// Formata duração com precisão de centésimos (`MM:SS.cc`) para inspeção quadro a quadro.
pub fn format_duration_precise(secs: f64) -> String {
    if !secs.is_finite() || secs <= 0.0 {
        return "00:00.00".to_string();
    }
    let total_cs = (secs * 100.0).round() as u64;
    let cs = total_cs % 100;
    let total = total_cs / 100;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let seconds = total % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}.{cs:02}")
    } else {
        format!("{minutes:02}:{seconds:02}.{cs:02}")
    }
}

#[cfg(target_os = "windows")]
mod win_player {
    use super::{format_duration, format_duration_precise, MediaCmd, MediaSnapshot};
    use std::path::PathBuf;
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::{Duration, Instant};
    use windows::core::{implement, PCWSTR, PROPVARIANT};
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
    };
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
        CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect,
        GetMonitorInfoW, InvalidateRect, LineTo, MonitorFromWindow, MoveToEx, Polygon, RoundRect,
        SelectObject, SetBkMode, SetTextColor, DT_CENTER, DT_LEFT, DT_RIGHT, DT_SINGLELINE,
        DT_VCENTER, HGDIOBJ, MONITORINFO, MONITOR_DEFAULTTONEAREST, PAINTSTRUCT, PS_SOLID, SRCCOPY,
        TRANSPARENT,
    };
    use windows::Win32::Media::MediaFoundation::{
        IMFPMediaPlayer, IMFPMediaPlayerCallback, IMFPMediaPlayerCallback_Impl,
        MFPCreateMediaPlayer, MFP_EVENT_HEADER, MFP_EVENT_TYPE_FRAME_STEP, MFP_EVENT_TYPE_PAUSE,
        MFP_EVENT_TYPE_POSITION_SET, MFP_MEDIAPLAYER_STATE_PAUSED, MFP_MEDIAPLAYER_STATE_PLAYING,
        MFP_MEDIAPLAYER_STATE_STOPPED, MFP_OPTION_NONE, MFP_POSITIONTYPE_100NS,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
        GetCursorPos, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect, LoadCursorW,
        LoadIconW, LoadImageW, MoveWindow, PeekMessageW, RegisterClassW, SendMessageW,
        SetForegroundWindow, SetWindowLongPtrW, SetWindowPlacement, SetWindowPos, ShowWindow,
        TranslateMessage, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, GWL_STYLE, HWND_TOP,
        ICON_BIG, ICON_SMALL, IDC_ARROW, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, MSG, PM_REMOVE,
        SWP_FRAMECHANGED, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SW_RESTORE,
        SW_SHOW, WINDOWPLACEMENT, WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN,
        WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETICON,
        WM_SIZE, WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_APPWINDOW,
        WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
    };

    const PARENT_CLASS: &str = "BurnVlcHostWindowClass";
    const VIDEO_CHILD_CLASS: &str = "BurnVlcVideoChildClass";
    const BAR_HEIGHT: i32 = 86;
    /// Duração inicial padrão de 1 quadro (24 fps = 41,67 ms), calibrada dinamicamente
    /// conforme os passos executados no vídeo aberto.
    const DEFAULT_FRAME_DUR_SECS: f64 = 1.0 / 24.0;

    /// Eventos assíncronos recebidos pelo `IMFPMediaPlayerCallback` na thread STA.
    #[derive(Default)]
    struct CallbackEvents {
        pause_done: bool,
        step_done: bool,
        step_failed: bool,
        pos_done: bool,
    }

    #[implement(IMFPMediaPlayerCallback)]
    struct BurnMfpCallback {
        events: Arc<Mutex<CallbackEvents>>,
    }

    impl IMFPMediaPlayerCallback_Impl for BurnMfpCallback_Impl {
        fn OnMediaPlayerEvent(&self, peventheader: *const MFP_EVENT_HEADER) {
            if peventheader.is_null() {
                return;
            }
            let (ev_type, hr) = unsafe { ((*peventheader).eEventType, (*peventheader).hrEvent) };
            if let Ok(mut ev) = self.events.lock() {
                if ev_type == MFP_EVENT_TYPE_PAUSE {
                    ev.pause_done = true;
                } else if ev_type == MFP_EVENT_TYPE_FRAME_STEP {
                    ev.step_done = true;
                    ev.step_failed = hr.is_err();
                } else if ev_type == MFP_EVENT_TYPE_POSITION_SET {
                    ev.pos_done = true;
                }
            }
        }
    }

    #[derive(Clone, Copy, PartialEq)]
    enum FrameOp {
        Idle,
        WaitingPause { started: Instant },
        WaitingForward { started: Instant, before_pos: f64 },
        WaitingBackward { started: Instant, before_pos: f64, retries: u8 },
    }

    const VK_ESCAPE_CODE: usize = 0x1B;
    const VK_SPACE_CODE: usize = 0x20;
    const VK_LEFT_CODE: usize = 0x25;
    const VK_UP_CODE: usize = 0x26;
    const VK_RIGHT_CODE: usize = 0x27;
    const VK_DOWN_CODE: usize = 0x28;
    const VK_E_CODE: usize = 0x45;
    const VK_F_CODE: usize = 0x46;
    const VK_L_CODE: usize = 0x4C;
    const VK_M_CODE: usize = 0x4D;
    const VK_S_CODE: usize = 0x53;
    const VK_F11_CODE: usize = 0x7A;
    const VK_OEM_COMMA_CODE: usize = 0xBC;
    const VK_OEM_PERIOD_CODE: usize = 0xBE;

    // Cores RGB -> COLORREF (0x00BBGGRR)
    const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
        COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
    }

    const COL_DECK_BG: COLORREF = rgb(28, 28, 32);
    const COL_BORDER: COLORREF = rgb(60, 60, 68);
    const COL_ORANGE: COLORREF = rgb(255, 136, 0);
    const COL_ORANGE_HOVER: COLORREF = rgb(255, 162, 48);
    const COL_BTN: COLORREF = rgb(46, 46, 52);
    const COL_BTN_HOVER: COLORREF = rgb(68, 68, 78);
    const COL_TRACK_BG: COLORREF = rgb(64, 64, 74);
    const COL_TEXT: COLORREF = rgb(242, 242, 246);
    const COL_MUTED: COLORREF = rgb(162, 162, 174);
    const COL_WHITE: COLORREF = rgb(255, 255, 255);
    const COL_GREEN: COLORREF = rgb(76, 196, 108);
    const COL_RED: COLORREF = rgb(239, 68, 68);
    const COL_TIP_BG: COLORREF = rgb(16, 16, 20);

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum DragTarget {
        None,
        Seek,
        Volume,
    }

    /// Retângulos clicáveis da barra VLC embutida na janela de vídeo (coordenadas relativas à janela pai).
    struct BarLayout {
        bar: RECT,
        seek: RECT,
        right_time: RECT,
        play_btn: RECT,
        back10_btn: RECT,
        stop_btn: RECT,
        fwd10_btn: RECT,
        loop_btn: RECT,
        rate_dec_btn: RECT,
        rate_reset_btn: RECT,
        rate_inc_btn: RECT,
        fps_group: RECT,
        fps_prev_btn: RECT,
        fps_label: RECT,
        fps_next_btn: RECT,
        mute_btn: RECT,
        vol_wedge: RECT,
        fs_btn: RECT,
    }

    impl BarLayout {
        fn compute(client_w: i32, client_h: i32) -> Self {
            let bar_top = (client_h - BAR_HEIGHT).max(0);
            let bar = rect(0, bar_top, client_w, client_h);

            // Linha 1: Tempo esq (com centésimos quando pausado) | Seekbar laranja | Tempo dir
            let seek_y0 = bar_top + 10;
            let seek_y1 = bar_top + 32;
            let seek = rect(78, seek_y0, (client_w - 72).max(170), seek_y1);
            let right_time = rect((client_w - 66).max(174), seek_y0, client_w - 8, seek_y1);

            // Linha 2: Botões de transporte à esquerda, Volume + Tela Cheia à direita
            let row_y = bar_top + 42;
            let btn_h = 34;

            let play_btn = rect(14, row_y - 2, 52, row_y + 36);
            let back10_btn = rect(60, row_y + 2, 100, row_y + btn_h - 2);
            let stop_btn = rect(106, row_y + 2, 138, row_y + btn_h - 2);
            let fwd10_btn = rect(144, row_y + 2, 184, row_y + btn_h - 2);

            let loop_btn = rect(196, row_y + 2, 244, row_y + btn_h - 2);
            let rate_dec_btn = rect(252, row_y + 2, 276, row_y + btn_h - 2);
            let rate_reset_btn = rect(278, row_y + 2, 326, row_y + btn_h - 2);
            let rate_inc_btn = rect(328, row_y + 2, 352, row_y + btn_h - 2);

            // Controle agrupado: | ( - ) FPS ( + ) |
            let fps_group = rect(362, row_y + 1, 466, row_y + btn_h - 1);
            let fps_prev_btn = rect(365, row_y + 3, 393, row_y + btn_h - 3);
            let fps_label = rect(394, row_y + 3, 434, row_y + btn_h - 3);
            let fps_next_btn = rect(435, row_y + 3, 463, row_y + btn_h - 3);

            let fs_btn = rect(client_w - 48, row_y + 2, client_w - 14, row_y + btn_h - 2);
            let vol_wedge = rect(client_w - 188, row_y + 3, client_w - 96, row_y + btn_h - 3);
            let mute_btn = rect(client_w - 224, row_y + 2, client_w - 194, row_y + btn_h - 2);

            Self {
                bar,
                seek,
                right_time,
                play_btn,
                back10_btn,
                stop_btn,
                fwd10_btn,
                loop_btn,
                rate_dec_btn,
                rate_reset_btn,
                rate_inc_btn,
                fps_group,
                fps_prev_btn,
                fps_label,
                fps_next_btn,
                mute_btn,
                vol_wedge,
                fs_btn,
            }
        }
    }

    struct WindowState {
        parent_hwnd: HWND,
        video_hwnd: HWND,
        player: Option<IMFPMediaPlayer>,
        should_close: bool,
        is_fullscreen: bool,
        fs_bar_visible: bool,
        fs_last_hover: Option<Instant>,
        loop_enabled: bool,
        loop_rearm: bool,
        show_remaining_time: bool,

        // Estado espelhado para pintura imediata da barra VLC
        playing: bool,
        position_secs: f64,
        duration_secs: f64,
        volume: f32,
        muted: bool,
        rate: f32,

        // Interação do mouse
        hover_pt: Option<POINT>,
        drag_target: DragTarget,

        // Flags de ações enfileiradas pela WndProc para o loop principal
        toggle_play_requested: bool,
        stop_requested: bool,
        toggle_fs_requested: bool,
        pending_frame_steps: i32,
        frame_op: FrameOp,
        frame_dur_secs: f64,
        last_was_paused_step: bool,
        toggle_mute_requested: bool,
        seek_abs_secs: Option<f64>,
        seek_delta_secs: f64,
        volume_set: Option<f32>,
        volume_delta: f32,
        rate_set: Option<f32>,
    }

    pub fn run_player_thread(
        path: PathBuf,
        title: String,
        is_video: bool,
        rx: mpsc::Receiver<MediaCmd>,
        snapshot: Arc<Mutex<MediaSnapshot>>,
    ) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }

        let cb_events = Arc::new(Mutex::new(CallbackEvents::default()));
        let cb: IMFPMediaPlayerCallback = BurnMfpCallback {
            events: Arc::clone(&cb_events),
        }
        .into();

        let mut win_state = Box::new(WindowState {
            parent_hwnd: HWND::default(),
            video_hwnd: HWND::default(),
            player: None,
            should_close: false,
            is_fullscreen: false,
            fs_bar_visible: false,
            fs_last_hover: None,
            loop_enabled: false,
            loop_rearm: true,
            show_remaining_time: false,
            playing: true,
            position_secs: 0.0,
            duration_secs: 0.0,
            volume: 0.85,
            muted: false,
            rate: 1.0,
            hover_pt: None,
            drag_target: DragTarget::None,
            toggle_play_requested: false,
            stop_requested: false,
            toggle_fs_requested: false,
            pending_frame_steps: 0,
            frame_op: FrameOp::Idle,
            frame_dur_secs: DEFAULT_FRAME_DUR_SECS,
            last_was_paused_step: false,
            toggle_mute_requested: false,
            seek_abs_secs: None,
            seek_delta_secs: 0.0,
            volume_set: None,
            volume_delta: 0.0,
            rate_set: None,
        });

        let (parent_hwnd, video_hwnd) = if is_video {
            let size_bytes = std::fs::metadata(&path).ok().map(|m| m.len());
            let location = path
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            let window_title = super::format_video_window_title(&title, size_bytes, &location);
            match create_unified_vlc_window(&window_title, &mut win_state) {
                Ok(pair) => pair,
                Err(err) => {
                    set_error(&snapshot, err);
                    unsafe { CoUninitialize() };
                    return;
                }
            }
        } else {
            (HWND::default(), HWND::default())
        };

        win_state.parent_hwnd = parent_hwnd;
        win_state.video_hwnd = video_hwnd;

        let wide_url = to_wide_null(&path.to_string_lossy());
        let mut player_opt: Option<IMFPMediaPlayer> = None;

        // Passa o `video_hwnd` filho + callback de eventos assíncronos do Media Foundation
        let create_res = unsafe {
            MFPCreateMediaPlayer(
                PCWSTR(wide_url.as_ptr()),
                true,
                MFP_OPTION_NONE,
                &cb,
                video_hwnd,
                Some(&mut player_opt),
            )
        };

        let player = match (create_res, player_opt) {
            (Ok(()), Some(p)) => p,
            (Err(e), _) => {
                set_error(
                    &snapshot,
                    format!(
                        "Formato/codec não suportado pelo Windows Media Foundation ({e}). Use 'Abrir no Windows'."
                    ),
                );
                if is_video && !parent_hwnd.0.is_null() {
                    unsafe {
                        let _ = DestroyWindow(parent_hwnd);
                    }
                }
                unsafe { CoUninitialize() };
                return;
            }
            (Ok(()), None) => {
                set_error(
                    &snapshot,
                    "Não foi possível inicializar o reprodutor nativo.".into(),
                );
                if is_video && !parent_hwnd.0.is_null() {
                    unsafe {
                        let _ = DestroyWindow(parent_hwnd);
                    }
                }
                unsafe { CoUninitialize() };
                return;
            }
        };

        let _ = unsafe { player.SetVolume(0.85) };
        win_state.player = Some(player.clone());

        let mut saved_placement = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        let mut last_poll = Instant::now() - Duration::from_secs(1);

        loop {
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            if win_state.should_close {
                break;
            }

            // Ações vindas da barra VLC embutida / teclado na janela de vídeo
            if win_state.toggle_play_requested {
                win_state.toggle_play_requested = false;
                win_state.pending_frame_steps = 0;
                win_state.frame_op = FrameOp::Idle;
                win_state.last_was_paused_step = false;
                toggle_play_pause(&player);
            }
            if win_state.stop_requested {
                win_state.stop_requested = false;
                win_state.pending_frame_steps = 0;
                win_state.frame_op = FrameOp::Idle;
                win_state.last_was_paused_step = false;
                let _ = unsafe { player.Stop() };
            }
            if win_state.toggle_fs_requested {
                win_state.toggle_fs_requested = false;
                if is_video && !parent_hwnd.0.is_null() {
                    toggle_window_fullscreen(
                        parent_hwnd,
                        video_hwnd,
                        &mut win_state.is_fullscreen,
                        &mut win_state.fs_bar_visible,
                        &mut saved_placement,
                    );
                    let _ = unsafe { player.UpdateVideo() };
                }
            }
            if win_state.toggle_mute_requested {
                win_state.toggle_mute_requested = false;
                if let Ok(cur) = unsafe { player.GetMute() } {
                    let next = !cur.as_bool();
                    let _ = unsafe { player.SetMute(next) };
                    win_state.muted = next;
                }
            }
            if let Some(abs) = win_state.seek_abs_secs.take() {
                win_state.pending_frame_steps = 0;
                win_state.frame_op = FrameOp::Idle;
                win_state.last_was_paused_step = false;
                let pv = PROPVARIANT::from((abs.max(0.0) * 10_000_000.0) as i64);
                let _ = unsafe { player.SetPosition(&MFP_POSITIONTYPE_100NS, &pv) };
                win_state.position_secs = abs;
            }
            if win_state.seek_delta_secs.abs() > 0.01 {
                let delta = win_state.seek_delta_secs;
                win_state.seek_delta_secs = 0.0;
                win_state.pending_frame_steps = 0;
                win_state.frame_op = FrameOp::Idle;
                win_state.last_was_paused_step = false;
                seek_relative(&player, delta);
            }
            if let Some(vol) = win_state.volume_set.take() {
                let clamped = vol.clamp(0.0, 1.0);
                let muted = clamped <= 0.005;
                let _ = unsafe { player.SetMute(muted) };
                let _ = unsafe { player.SetVolume(clamped) };
                win_state.volume = clamped;
                win_state.muted = muted;
            }
            if win_state.volume_delta.abs() > 0.001 {
                let delta = win_state.volume_delta;
                win_state.volume_delta = 0.0;
                let next = (win_state.volume + delta).clamp(0.0, 1.0);
                let _ = unsafe { player.SetMute(false) };
                let _ = unsafe { player.SetVolume(next) };
                win_state.volume = next;
                win_state.muted = false;
            }
            if let Some(r) = win_state.rate_set.take() {
                let clamped = r.clamp(0.5, 2.0);
                let _ = unsafe { player.SetRate(clamped) };
                win_state.rate = clamped;
            }

            // Comandos vindos da janela principal do Burn (egui)
            let mut close_now = false;
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    MediaCmd::Play => {
                        win_state.pending_frame_steps = 0;
                        win_state.frame_op = FrameOp::Idle;
                        win_state.last_was_paused_step = false;
                        let _ = unsafe { player.Play() };
                    }
                    MediaCmd::Pause => {
                        win_state.pending_frame_steps = 0;
                        win_state.frame_op = FrameOp::Idle;
                        win_state.last_was_paused_step = false;
                        let _ = unsafe { player.Pause() };
                    }
                    MediaCmd::TogglePlayPause => {
                        win_state.pending_frame_steps = 0;
                        win_state.frame_op = FrameOp::Idle;
                        win_state.last_was_paused_step = false;
                        toggle_play_pause(&player);
                    }
                    MediaCmd::Stop => {
                        win_state.pending_frame_steps = 0;
                        win_state.frame_op = FrameOp::Idle;
                        win_state.last_was_paused_step = false;
                        let _ = unsafe { player.Stop() };
                    }
                    MediaCmd::FrameStep => {
                        win_state.pending_frame_steps =
                            win_state.pending_frame_steps.saturating_add(1);
                    }
                    MediaCmd::FrameStepBack => {
                        win_state.pending_frame_steps =
                            win_state.pending_frame_steps.saturating_sub(1);
                    }
                    MediaCmd::SeekSecs(secs) => {
                        win_state.pending_frame_steps = 0;
                        win_state.frame_op = FrameOp::Idle;
                        win_state.last_was_paused_step = false;
                        let pv = PROPVARIANT::from((secs * 10_000_000.0) as i64);
                        let _ = unsafe { player.SetPosition(&MFP_POSITIONTYPE_100NS, &pv) };
                    }
                    MediaCmd::SeekDelta(delta) => {
                        win_state.pending_frame_steps = 0;
                        win_state.frame_op = FrameOp::Idle;
                        win_state.last_was_paused_step = false;
                        seek_relative(&player, delta);
                    }
                    MediaCmd::SetVolume(vol) => {
                        let _ = unsafe { player.SetVolume(vol) };
                        win_state.volume = vol;
                    }
                    MediaCmd::SetMute(m) => {
                        let _ = unsafe { player.SetMute(m) };
                        win_state.muted = m;
                    }
                    MediaCmd::SetRate(rate) => {
                        let _ = unsafe { player.SetRate(rate) };
                        win_state.rate = rate;
                    }
                    MediaCmd::ToggleFullscreen => {
                        if is_video && !parent_hwnd.0.is_null() {
                            toggle_window_fullscreen(
                                parent_hwnd,
                                video_hwnd,
                                &mut win_state.is_fullscreen,
                                &mut win_state.fs_bar_visible,
                                &mut saved_placement,
                            );
                            let _ = unsafe { player.UpdateVideo() };
                        }
                    }
                    MediaCmd::BringToFront => {
                        if is_video && !parent_hwnd.0.is_null() {
                            unsafe {
                                let _ = ShowWindow(parent_hwnd, SW_RESTORE);
                                let _ = SetForegroundWindow(parent_hwnd);
                            }
                        }
                    }
                    MediaCmd::Close => {
                        close_now = true;
                        break;
                    }
                }
            }

            if close_now {
                break;
            }

            // Máquina de estados sincronizada de avanço/retrocesso quadro a quadro (| (-) FPS (+) |)
            if is_video {
                let bar_dirty =
                    process_frame_steps(&player, &mut win_state, &cb_events);
                if bar_dirty
                    && (!win_state.is_fullscreen || win_state.fs_bar_visible)
                    && !parent_hwnd.0.is_null()
                {
                    invalidate_bar(parent_hwnd);
                }
            }

            // Telemetria + Loop + Redesenho suave da barra VLC embutida (a cada 60ms)
            if last_poll.elapsed() >= Duration::from_millis(60) {
                last_poll = Instant::now();
                update_snapshot(&player, is_video, &mut win_state, &snapshot);

                if win_state.loop_enabled && win_state.duration_secs > 1.0 {
                    if win_state.position_secs >= win_state.duration_secs - 0.35
                        && win_state.loop_rearm
                    {
                        win_state.loop_rearm = false;
                        let pv = PROPVARIANT::from(0i64);
                        let _ = unsafe { player.SetPosition(&MFP_POSITIONTYPE_100NS, &pv) };
                        let _ = unsafe { player.Play() };
                    } else if win_state.position_secs < win_state.duration_secs * 0.5 {
                        win_state.loop_rearm = true;
                    }
                }

                // Em Tela Cheia: mostra a barra VLC automaticamente ao levar o mouse para a borda inferior
                if is_video && win_state.is_fullscreen && !parent_hwnd.0.is_null() {
                    update_fullscreen_bar_visibility(parent_hwnd, video_hwnd, &player, &mut win_state);
                }

                if is_video && (!win_state.is_fullscreen || win_state.fs_bar_visible) && !parent_hwnd.0.is_null() {
                    invalidate_bar(parent_hwnd);
                }
            }

            std::thread::sleep(Duration::from_millis(16));
        }

        win_state.player = None;
        unsafe {
            let _ = player.Stop();
            let _ = player.Shutdown();
            if is_video && !parent_hwnd.0.is_null() {
                SetWindowLongPtrW(parent_hwnd, GWLP_USERDATA, 0);
                if !video_hwnd.0.is_null() {
                    SetWindowLongPtrW(video_hwnd, GWLP_USERDATA, 0);
                }
                let _ = DestroyWindow(parent_hwnd);
            }
            CoUninitialize();
        }

        if let Ok(mut s) = snapshot.lock() {
            s.playing = false;
            s.paused = false;
            s.closed = true;
        }
    }

    fn invalidate_bar(hwnd: HWND) {
        unsafe {
            let mut rc = RECT::default();
            if GetClientRect(hwnd, &mut rc).is_ok() {
                let bar_rc = rect(0, (rc.bottom - BAR_HEIGHT).max(0), rc.right, rc.bottom);
                let _ = InvalidateRect(hwnd, Some(&bar_rc), false);
            }
        }
    }

    fn toggle_play_pause(player: &IMFPMediaPlayer) {
        if let Ok(state) = unsafe { player.GetState() } {
            if state == MFP_MEDIAPLAYER_STATE_PLAYING {
                let _ = unsafe { player.Pause() };
            } else {
                let _ = unsafe { player.Play() };
            }
        }
    }

    fn get_player_pos(player: &IMFPMediaPlayer) -> f64 {
        unsafe { player.GetPosition(&MFP_POSITIONTYPE_100NS) }
            .ok()
            .and_then(|pv| i64::try_from(&pv).ok())
            .map(|hns| (hns as f64 / 10_000_000.0).max(0.0))
            .unwrap_or(0.0)
    }

    fn seek_relative(player: &IMFPMediaPlayer, delta_secs: f64) {
        let cur = get_player_pos(player);
        let dur = unsafe { player.GetDuration(&MFP_POSITIONTYPE_100NS) }
            .ok()
            .and_then(|pv| i64::try_from(&pv).ok())
            .map(|hns| hns as f64 / 10_000_000.0)
            .unwrap_or(f64::MAX);
        let target = (cur + delta_secs).clamp(0.0, dur.max(0.0));
        let pv = PROPVARIANT::from((target * 10_000_000.0) as i64);
        let _ = unsafe { player.SetPosition(&MFP_POSITIONTYPE_100NS, &pv) };
    }

    /// Executa passos quadro a quadro (`+` / `-`) sincronizados com os eventos assíncronos
    /// do Media Foundation (`MFP_EVENT_TYPE_PAUSE`, `MFP_EVENT_TYPE_FRAME_STEP`, `MFP_EVENT_TYPE_POSITION_SET`),
    /// garantindo pausa limpa antes do passo, calibração automática da duração de 1 quadro e
    /// retrocesso exato (compensando o arredondamento para cima do `SetPosition` no MFPlay).
    fn process_frame_steps(
        player: &IMFPMediaPlayer,
        win_state: &mut WindowState,
        cb_events: &Arc<Mutex<CallbackEvents>>,
    ) -> bool {
        let mut bar_dirty = false;

        // 1. Verifica conclusão da operação assíncrona em andamento
        match win_state.frame_op {
            FrameOp::Idle => {}
            FrameOp::WaitingPause { started } => {
                let done = cb_events.lock().map(|ev| ev.pause_done).unwrap_or(false)
                    || unsafe { player.GetState() }
                        .map(|st| st == MFP_MEDIAPLAYER_STATE_PAUSED)
                        .unwrap_or(false)
                    || started.elapsed() >= Duration::from_millis(450);
                if done {
                    win_state.playing = false;
                    win_state.frame_op = FrameOp::Idle;
                    win_state.last_was_paused_step = false;
                    bar_dirty = true;
                }
            }
            FrameOp::WaitingForward { started, before_pos } => {
                let (done, failed) = cb_events
                    .lock()
                    .map(|ev| (ev.step_done, ev.step_failed))
                    .unwrap_or((false, false));
                if done || started.elapsed() >= Duration::from_millis(1200) {
                    if failed {
                        // Fallback para codecs que não implementam FrameStep nativo
                        let target = (before_pos + win_state.frame_dur_secs * 1.1)
                            .min(win_state.duration_secs.max(before_pos + 1.0));
                        if let Ok(mut ev) = cb_events.lock() {
                            ev.pos_done = false;
                        }
                        let pv = PROPVARIANT::from((target * 10_000_000.0) as i64);
                        let _ = unsafe { player.SetPosition(&MFP_POSITIONTYPE_100NS, &pv) };
                        win_state.frame_op = FrameOp::WaitingBackward {
                            started: Instant::now(),
                            before_pos,
                            retries: 2,
                        };
                    } else {
                        let after = get_player_pos(player);
                        let dt = after - before_pos;
                        if win_state.last_was_paused_step && (0.008..=0.120).contains(&dt) {
                            win_state.frame_dur_secs = dt;
                        }
                        win_state.position_secs = after;
                        win_state.playing = false;
                        win_state.last_was_paused_step = true;
                        win_state.frame_op = FrameOp::Idle;
                        let _ = unsafe { player.UpdateVideo() };
                        bar_dirty = true;
                    }
                }
            }
            FrameOp::WaitingBackward {
                started,
                before_pos,
                retries,
            } => {
                let done = cb_events.lock().map(|ev| ev.pos_done).unwrap_or(false)
                    || started.elapsed() >= Duration::from_millis(1600);
                if done {
                    let after = get_player_pos(player);
                    let _ = unsafe { player.UpdateVideo() };
                    // Se o MFPlay arredondou de volta para o mesmo quadro (ex.: vídeo < 24fps),
                    // amplia o passo automaticamente e tenta novamente uma vez.
                    if after >= before_pos - 0.002 && before_pos > 0.05 && retries < 2 {
                        win_state.frame_dur_secs = (win_state.frame_dur_secs * 1.5).min(0.25);
                        let target = (before_pos - win_state.frame_dur_secs * 1.5).max(0.0);
                        if let Ok(mut ev) = cb_events.lock() {
                            ev.pos_done = false;
                        }
                        let pv = PROPVARIANT::from((target * 10_000_000.0) as i64);
                        let _ = unsafe { player.SetPosition(&MFP_POSITIONTYPE_100NS, &pv) };
                        win_state.frame_op = FrameOp::WaitingBackward {
                            started: Instant::now(),
                            before_pos,
                            retries: retries + 1,
                        };
                    } else {
                        win_state.position_secs = after;
                        win_state.playing = false;
                        win_state.last_was_paused_step = true;
                        win_state.frame_op = FrameOp::Idle;
                        bar_dirty = true;
                    }
                }
            }
        }

        // 2. Se livre e há passos pendentes, dispara o próximo passo limpo
        if win_state.frame_op == FrameOp::Idle && win_state.pending_frame_steps != 0 {
            let is_playing = unsafe { player.GetState() }
                .map(|st| st == MFP_MEDIAPLAYER_STATE_PLAYING)
                .unwrap_or(win_state.playing);

            if is_playing {
                if let Ok(mut ev) = cb_events.lock() {
                    ev.pause_done = false;
                }
                let _ = unsafe { player.Pause() };
                win_state.playing = false;
                win_state.frame_op = FrameOp::WaitingPause {
                    started: Instant::now(),
                };
                return true;
            }

            let before_pos = get_player_pos(player);
            if win_state.pending_frame_steps > 0 {
                win_state.pending_frame_steps -= 1;
                if let Ok(mut ev) = cb_events.lock() {
                    ev.step_done = false;
                    ev.step_failed = false;
                }
                match unsafe { player.FrameStep() } {
                    Ok(()) => {
                        win_state.frame_op = FrameOp::WaitingForward {
                            started: Instant::now(),
                            before_pos,
                        };
                    }
                    Err(_) => {
                        let target = (before_pos + win_state.frame_dur_secs * 1.1)
                            .min(win_state.duration_secs.max(before_pos + 1.0));
                        if let Ok(mut ev) = cb_events.lock() {
                            ev.pos_done = false;
                        }
                        let pv = PROPVARIANT::from((target * 10_000_000.0) as i64);
                        let _ = unsafe { player.SetPosition(&MFP_POSITIONTYPE_100NS, &pv) };
                        win_state.frame_op = FrameOp::WaitingBackward {
                            started: Instant::now(),
                            before_pos,
                            retries: 2,
                        };
                    }
                }
                bar_dirty = true;
            } else {
                // Agrupa cliques rápidos de retrocesso em 1 único seek preciso para (N + 0.5) quadros antes:
                // como o MFPlay retorna o primeiro quadro com PTS >= target, recuar (N + 0.5) * frame_dur
                // cai exatamente N quadros antes (1 clique = 1 quadro exato).
                let steps_back = (-win_state.pending_frame_steps) as f64;
                win_state.pending_frame_steps = 0;
                let offset = (steps_back + 0.5) * win_state.frame_dur_secs;
                let target = (before_pos - offset).max(0.0);
                if let Ok(mut ev) = cb_events.lock() {
                    ev.pos_done = false;
                }
                let pv = PROPVARIANT::from((target * 10_000_000.0) as i64);
                let _ = unsafe { player.SetPosition(&MFP_POSITIONTYPE_100NS, &pv) };
                win_state.frame_op = FrameOp::WaitingBackward {
                    started: Instant::now(),
                    before_pos,
                    retries: 0,
                };
                bar_dirty = true;
            }
        }

        bar_dirty
    }

    fn update_snapshot(
        player: &IMFPMediaPlayer,
        is_video: bool,
        win_state: &mut WindowState,
        snapshot: &Arc<Mutex<MediaSnapshot>>,
    ) {
        let state = unsafe { player.GetState() }.ok();
        let pos_secs = unsafe { player.GetPosition(&MFP_POSITIONTYPE_100NS) }
            .ok()
            .and_then(|pv| i64::try_from(&pv).ok())
            .map(|hns| (hns as f64 / 10_000_000.0).max(0.0));
        let dur_secs = unsafe { player.GetDuration(&MFP_POSITIONTYPE_100NS) }
            .ok()
            .and_then(|pv| i64::try_from(&pv).ok())
            .map(|hns| (hns as f64 / 10_000_000.0).max(0.0));
        let volume = unsafe { player.GetVolume() }.ok();
        let muted = unsafe { player.GetMute() }.ok().map(|b| b.as_bool());
        let rate = unsafe { player.GetRate() }.ok();

        let video_size = if is_video {
            let mut sz = SIZE::default();
            if unsafe { player.GetNativeVideoSize(Some(&mut sz), None) }.is_ok()
                && sz.cx > 0
                && sz.cy > 0
            {
                Some((sz.cx, sz.cy))
            } else {
                None
            }
        } else {
            None
        };

        if let Some(st) = state {
            win_state.playing = st == MFP_MEDIAPLAYER_STATE_PLAYING;
        }
        if let Some(p) = pos_secs {
            if win_state.drag_target != DragTarget::Seek && win_state.frame_op == FrameOp::Idle {
                win_state.position_secs = p;
            }
        }
        if let Some(d) = dur_secs {
            if d > 0.0 {
                win_state.duration_secs = d;
            }
        }
        if let Some(v) = volume {
            if win_state.drag_target != DragTarget::Volume {
                win_state.volume = v;
            }
        }
        if let Some(m) = muted {
            win_state.muted = m;
        }
        if let Some(r) = rate {
            win_state.rate = r;
        }

        if let Ok(mut s) = snapshot.lock() {
            if let Some(st) = state {
                s.playing = st == MFP_MEDIAPLAYER_STATE_PLAYING;
                s.paused = st == MFP_MEDIAPLAYER_STATE_PAUSED;
                s.stopped = st == MFP_MEDIAPLAYER_STATE_STOPPED;
            }
            if let Some(p) = pos_secs {
                s.position_secs = p;
            }
            if let Some(d) = dur_secs {
                if d > 0.0 {
                    s.duration_secs = d;
                }
            }
            if let Some(v) = volume {
                s.volume = v;
            }
            if let Some(m) = muted {
                s.muted = m;
            }
            if let Some(r) = rate {
                s.rate = r;
            }
            if video_size.is_some() {
                s.video_size = video_size;
            }
        }
    }

    fn set_error(snapshot: &Arc<Mutex<MediaSnapshot>>, msg: String) {
        if let Ok(mut s) = snapshot.lock() {
            s.error = Some(msg);
            s.playing = false;
        }
    }

    fn create_unified_vlc_window(
        window_title: &str,
        state: &mut WindowState,
    ) -> Result<(HWND, HWND), String> {
        let parent_class = to_wide_null(PARENT_CLASS);
        let child_class = to_wide_null(VIDEO_CHILD_CLASS);
        let title_wide = to_wide_null(window_title);

        unsafe {
            let hinstance = GetModuleHandleW(PCWSTR::null())
                .map_err(|e| format!("Falha ao obter instância Win32: {e}"))?;
            let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
            // Carrega o ícone oficial do Burn embutido como recurso ID 1 no burn.exe
            let app_icon = LoadIconW(hinstance, PCWSTR(1 as *const u16)).unwrap_or_default();

            let parent_wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
                lpfnWndProc: Some(parent_wnd_proc),
                hInstance: hinstance.into(),
                hIcon: app_icon,
                hCursor: cursor,
                hbrBackground: CreateSolidBrush(COL_DECK_BG),
                lpszClassName: PCWSTR(parent_class.as_ptr()),
                ..Default::default()
            };
            let _ = RegisterClassW(&parent_wc);

            let child_wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
                lpfnWndProc: Some(video_child_proc),
                hInstance: hinstance.into(),
                hCursor: cursor,
                hbrBackground: CreateSolidBrush(rgb(10, 10, 12)),
                lpszClassName: PCWSTR(child_class.as_ptr()),
                ..Default::default()
            };
            let _ = RegisterClassW(&child_wc);

            let parent_hwnd = CreateWindowExW(
                WS_EX_APPWINDOW,
                PCWSTR(parent_class.as_ptr()),
                PCWSTR(title_wide.as_ptr()),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_VISIBLE,
                120,
                70,
                980,
                630,
                HWND::default(),
                None,
                hinstance,
                None,
            )
            .map_err(|e| format!("Falha ao criar janela do player: {e}"))?;

            // Aplica ícone (grande e pequeno) + barra de título escura na cor exata do player VLC (#1C1C20)
            if !app_icon.0.is_null() {
                SendMessageW(parent_hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(app_icon.0 as isize));
            }
            if let Ok(small_ico) = LoadImageW(
                hinstance,
                PCWSTR(1 as *const u16),
                IMAGE_ICON,
                16,
                16,
                LR_SHARED | LR_DEFAULTSIZE,
            ) {
                SendMessageW(
                    parent_hwnd,
                    WM_SETICON,
                    WPARAM(ICON_SMALL as usize),
                    LPARAM(small_ico.0 as isize),
                );
            }
            apply_dark_titlebar(parent_hwnd);

            let mut rc = RECT::default();
            let _ = GetClientRect(parent_hwnd, &mut rc);
            let video_h = (rc.bottom - BAR_HEIGHT).max(100);

            let video_hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(child_class.as_ptr()),
                PCWSTR::null(),
                WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
                0,
                0,
                rc.right.max(200),
                video_h,
                parent_hwnd,
                None,
                hinstance,
                None,
            )
            .map_err(|e| format!("Falha ao criar viewport de vídeo: {e}"))?;

            let ptr = (state as *mut WindowState) as isize;
            SetWindowLongPtrW(parent_hwnd, GWLP_USERDATA, ptr);
            SetWindowLongPtrW(video_hwnd, GWLP_USERDATA, ptr);

            let _ = ShowWindow(parent_hwnd, SW_SHOW);
            let _ = SetForegroundWindow(parent_hwnd);
            Ok((parent_hwnd, video_hwnd))
        }
    }

    /// Estiliza a barra de título do Windows 10/11 para combinar exatamente com o layout escuro do player.
    unsafe fn apply_dark_titlebar(hwnd: HWND) {
        let dark_mode: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark_mode as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let caption_color: u32 = COL_DECK_BG.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            (&caption_color as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let text_color: u32 = COL_TEXT.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR,
            (&text_color as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let border_color: u32 = COL_BORDER.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border_color as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
    }

    fn toggle_window_fullscreen(
        parent_hwnd: HWND,
        video_hwnd: HWND,
        is_fullscreen: &mut bool,
        fs_bar_visible: &mut bool,
        saved_placement: &mut WINDOWPLACEMENT,
    ) {
        unsafe {
            let style = GetWindowLongPtrW(parent_hwnd, GWL_STYLE) as u32;
            if !*is_fullscreen {
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetWindowPlacement(parent_hwnd, saved_placement).is_ok()
                    && GetMonitorInfoW(
                        MonitorFromWindow(parent_hwnd, MONITOR_DEFAULTTONEAREST),
                        &mut mi,
                    )
                    .as_bool()
                {
                    *is_fullscreen = true;
                    *fs_bar_visible = false;
                    SetWindowLongPtrW(
                        parent_hwnd,
                        GWL_STYLE,
                        ((style & !WS_OVERLAPPEDWINDOW.0) | WS_POPUP.0) as isize,
                    );
                    let r = mi.rcMonitor;
                    let w = r.right - r.left;
                    let h = r.bottom - r.top;
                    let _ = SetWindowPos(
                        parent_hwnd,
                        HWND_TOP,
                        r.left,
                        r.top,
                        w,
                        h,
                        SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                    );
                    let _ = MoveWindow(video_hwnd, 0, 0, w, h, true);
                    let _ = SetFocus(parent_hwnd);
                }
            } else {
                *is_fullscreen = false;
                *fs_bar_visible = false;
                SetWindowLongPtrW(
                    parent_hwnd,
                    GWL_STYLE,
                    ((style & !WS_POPUP.0) | WS_OVERLAPPEDWINDOW.0) as isize,
                );
                let _ = SetWindowPlacement(parent_hwnd, saved_placement);
                let _ = SetWindowPos(
                    parent_hwnd,
                    HWND::default(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOOWNERZORDER
                        | SWP_FRAMECHANGED
                        | SWP_NOMOVE
                        | SWP_NOSIZE
                        | SWP_NOZORDER,
                );
                let mut rc = RECT::default();
                if GetClientRect(parent_hwnd, &mut rc).is_ok() {
                    let vh = (rc.bottom - BAR_HEIGHT).max(80);
                    let _ = MoveWindow(video_hwnd, 0, 0, rc.right, vh, true);
                }
                let _ = SetFocus(parent_hwnd);
                invalidate_bar(parent_hwnd);
            }
        }
    }

    /// Exibe a barra de controles VLC automaticamente em Tela Cheia quando o mouse
    /// se aproxima da borda inferior da tela, ocultando após 1,5s fora dela.
    fn update_fullscreen_bar_visibility(
        parent_hwnd: HWND,
        video_hwnd: HWND,
        player: &IMFPMediaPlayer,
        state: &mut WindowState,
    ) {
        unsafe {
            let mut cur = POINT::default();
            let mut wr = RECT::default();
            if GetCursorPos(&mut cur).is_err() || GetWindowRect(parent_hwnd, &mut wr).is_err() {
                return;
            }
            let near_bottom = cur.x >= wr.left
                && cur.x <= wr.right
                && cur.y >= wr.bottom - (BAR_HEIGHT + 12)
                && cur.y <= wr.bottom;

            if near_bottom || state.drag_target != DragTarget::None {
                state.fs_last_hover = Some(Instant::now());
            }

            let want_visible = near_bottom
                || state.drag_target != DragTarget::None
                || state
                    .fs_last_hover
                    .map(|t| t.elapsed() < Duration::from_millis(1500))
                    .unwrap_or(false);

            if want_visible != state.fs_bar_visible {
                state.fs_bar_visible = want_visible;
                let mut rc = RECT::default();
                if GetClientRect(parent_hwnd, &mut rc).is_ok() {
                    let vh = if want_visible {
                        (rc.bottom - BAR_HEIGHT).max(80)
                    } else {
                        rc.bottom
                    };
                    let _ = MoveWindow(video_hwnd, 0, 0, rc.right, vh, true);
                    let _ = player.UpdateVideo();
                    invalidate_bar(parent_hwnd);
                }
            }
        }
    }

    /// WndProc do viewport filho de vídeo (encaminha atalhos e duplo clique para a janela pai).
    unsafe extern "system" fn video_child_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowState;
        if !ptr.is_null() {
            let state = &mut *ptr;
            match msg {
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let hdc = BeginPaint(hwnd, &mut ps);
                    if let Some(player) = &state.player {
                        let _ = player.UpdateVideo();
                    } else {
                        let brush = CreateSolidBrush(rgb(10, 10, 12));
                        let _ = FillRect(hdc, &ps.rcPaint, brush);
                        let _ = DeleteObject(brush);
                    }
                    let _ = EndPaint(hwnd, &ps);
                    return LRESULT(0);
                }
                WM_LBUTTONDOWN => {
                    let _ = SetFocus(state.parent_hwnd);
                    return LRESULT(0);
                }
                WM_LBUTTONDBLCLK => {
                    state.toggle_fs_requested = true;
                    return LRESULT(0);
                }
                WM_KEYDOWN => {
                    handle_keydown(state, wparam.0);
                    return LRESULT(0);
                }
                _ => {}
            }
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    /// WndProc da janela principal unificada (gerencia redimensionamento, barra VLC GDI e mouse).
    unsafe extern "system" fn parent_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowState;
        if !ptr.is_null() {
            let state = &mut *ptr;
            match msg {
                WM_ERASEBKGND => return LRESULT(1),
                WM_SIZE => {
                    let mut rc = RECT::default();
                    if GetClientRect(hwnd, &mut rc).is_ok() {
                        let show_bar = !state.is_fullscreen || state.fs_bar_visible;
                        let vh = if show_bar {
                            (rc.bottom - BAR_HEIGHT).max(80)
                        } else {
                            rc.bottom
                        };
                        if !state.video_hwnd.0.is_null() {
                            let _ = MoveWindow(state.video_hwnd, 0, 0, rc.right, vh, true);
                        }
                        if let Some(player) = &state.player {
                            let _ = player.UpdateVideo();
                        }
                        if show_bar {
                            invalidate_bar(hwnd);
                        }
                    }
                    return LRESULT(0);
                }
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let hdc = BeginPaint(hwnd, &mut ps);
                    let mut rc = RECT::default();
                    if GetClientRect(hwnd, &mut rc).is_ok()
                        && (!state.is_fullscreen || state.fs_bar_visible)
                    {
                        paint_vlc_control_bar(hdc, rc.right, rc.bottom, state);
                    }
                    let _ = EndPaint(hwnd, &ps);
                    return LRESULT(0);
                }
                WM_LBUTTONDOWN => {
                    let _ = SetFocus(hwnd);
                    let pt = lparam_point(lparam);
                    let mut rc = RECT::default();
                    if GetClientRect(hwnd, &mut rc).is_ok()
                        && (!state.is_fullscreen || state.fs_bar_visible)
                    {
                        let layout = BarLayout::compute(rc.right, rc.bottom);
                        handle_bar_mouse_down(hwnd, state, &layout, pt);
                        invalidate_bar(hwnd);
                    }
                    return LRESULT(0);
                }
                WM_MOUSEMOVE => {
                    let pt = lparam_point(lparam);
                    state.hover_pt = Some(pt);
                    let mut rc = RECT::default();
                    if GetClientRect(hwnd, &mut rc).is_ok()
                        && (!state.is_fullscreen || state.fs_bar_visible)
                    {
                        let layout = BarLayout::compute(rc.right, rc.bottom);
                        match state.drag_target {
                            DragTarget::Seek => {
                                let secs = seek_from_x(&layout.seek, pt.x, state.duration_secs);
                                state.position_secs = secs;
                                state.seek_abs_secs = Some(secs);
                            }
                            DragTarget::Volume => {
                                let v = volume_from_x(&layout.vol_wedge, pt.x);
                                state.volume = v;
                                state.muted = v <= 0.005;
                                state.volume_set = Some(v);
                            }
                            DragTarget::None => {}
                        }
                        invalidate_bar(hwnd);
                    }
                    return LRESULT(0);
                }
                WM_LBUTTONUP => {
                    if state.drag_target != DragTarget::None {
                        state.drag_target = DragTarget::None;
                        let _ = ReleaseCapture();
                        invalidate_bar(hwnd);
                    }
                    return LRESULT(0);
                }
                WM_LBUTTONDBLCLK => {
                    let pt = lparam_point(lparam);
                    let mut rc = RECT::default();
                    if GetClientRect(hwnd, &mut rc).is_ok() {
                        if pt.y < rc.bottom - BAR_HEIGHT {
                            state.toggle_fs_requested = true;
                        } else if !state.is_fullscreen || state.fs_bar_visible {
                            // Cliques rápidos nos botões da barra (ex.: (-) / (+) FPS) devem contar como cliques normais
                            let layout = BarLayout::compute(rc.right, rc.bottom);
                            handle_bar_mouse_down(hwnd, state, &layout, pt);
                            invalidate_bar(hwnd);
                        }
                    }
                    return LRESULT(0);
                }
                WM_KEYDOWN => {
                    handle_keydown(state, wparam.0);
                    return LRESULT(0);
                }
                WM_CLOSE | WM_DESTROY => {
                    state.should_close = true;
                    return LRESULT(0);
                }
                _ => {}
            }
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    fn handle_keydown(state: &mut WindowState, vk: usize) {
        match vk {
            VK_ESCAPE_CODE => {
                // Em Tela Cheia, Esc sai da tela cheia (padrão VLC); só fecha em modo janela.
                if state.is_fullscreen {
                    state.toggle_fs_requested = true;
                } else {
                    state.should_close = true;
                }
            }
            VK_SPACE_CODE => state.toggle_play_requested = true,
            VK_S_CODE => state.stop_requested = true,
            VK_F_CODE | VK_F11_CODE => state.toggle_fs_requested = true,
            VK_E_CODE | VK_OEM_PERIOD_CODE => {
                state.pending_frame_steps = state.pending_frame_steps.saturating_add(1);
            }
            VK_OEM_COMMA_CODE => {
                state.pending_frame_steps = state.pending_frame_steps.saturating_sub(1);
            }
            VK_M_CODE => state.toggle_mute_requested = true,
            VK_L_CODE => state.loop_enabled = !state.loop_enabled,
            VK_LEFT_CODE => state.seek_delta_secs -= 10.0,
            VK_RIGHT_CODE => state.seek_delta_secs += 10.0,
            VK_UP_CODE => state.volume_delta += 0.05,
            VK_DOWN_CODE => state.volume_delta -= 0.05,
            _ => {}
        }
    }

    unsafe fn handle_bar_mouse_down(
        hwnd: HWND,
        state: &mut WindowState,
        layout: &BarLayout,
        pt: POINT,
    ) {
        if hit(&layout.seek, pt) {
            state.drag_target = DragTarget::Seek;
            SetCapture(hwnd);
            let secs = seek_from_x(&layout.seek, pt.x, state.duration_secs);
            state.position_secs = secs;
            state.seek_abs_secs = Some(secs);
        } else if hit(&layout.right_time, pt) {
            state.show_remaining_time = !state.show_remaining_time;
        } else if hit(&layout.play_btn, pt) {
            state.toggle_play_requested = true;
        } else if hit(&layout.back10_btn, pt) {
            state.seek_delta_secs -= 10.0;
        } else if hit(&layout.stop_btn, pt) {
            state.stop_requested = true;
        } else if hit(&layout.fwd10_btn, pt) {
            state.seek_delta_secs += 10.0;
        } else if hit(&layout.loop_btn, pt) {
            state.loop_enabled = !state.loop_enabled;
        } else if hit(&layout.rate_dec_btn, pt) {
            state.rate_set = Some((state.rate - 0.25).clamp(0.5, 2.0));
        } else if hit(&layout.rate_reset_btn, pt) {
            state.rate_set = Some(1.0);
        } else if hit(&layout.rate_inc_btn, pt) {
            state.rate_set = Some((state.rate + 0.25).clamp(0.5, 2.0));
        } else if hit(&layout.fps_prev_btn, pt) {
            state.pending_frame_steps = state.pending_frame_steps.saturating_sub(1);
        } else if hit(&layout.fps_next_btn, pt) {
            state.pending_frame_steps = state.pending_frame_steps.saturating_add(1);
        } else if hit(&layout.fps_label, pt) {
            state.toggle_play_requested = true;
        } else if hit(&layout.mute_btn, pt) {
            state.toggle_mute_requested = true;
        } else if hit(&layout.vol_wedge, pt) {
            state.drag_target = DragTarget::Volume;
            SetCapture(hwnd);
            let v = volume_from_x(&layout.vol_wedge, pt.x);
            state.volume = v;
            state.muted = v <= 0.005;
            state.volume_set = Some(v);
        } else if hit(&layout.fs_btn, pt) {
            state.toggle_fs_requested = true;
        }
    }

    /// Pinta a barra de controles completa estilo VLC na base da janela de vídeo com double-buffer GDI (0 flicker).
    unsafe fn paint_vlc_control_bar(
        hdc: windows::Win32::Graphics::Gdi::HDC,
        client_w: i32,
        client_h: i32,
        state: &WindowState,
    ) {
        if client_w <= 0 || client_h <= 0 {
            return;
        }
        let layout = BarLayout::compute(client_w, client_h);
        let bar_top = layout.bar.top;
        let bar_h = layout.bar.bottom - layout.bar.top;
        if bar_h <= 0 {
            return;
        }

        // Double-buffer offscreen
        let mem_dc = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, client_w, bar_h);
        let old_bmp = SelectObject(mem_dc, HGDIOBJ(bmp.0));

        // Shift vertical para desenhar em coordenadas locais [0..bar_h]
        let y_off = -bar_top;

        // Fundo da barra + borda superior sutil
        let bg_brush = CreateSolidBrush(COL_DECK_BG);
        let local_bar = rect(0, 0, client_w, bar_h);
        let _ = FillRect(mem_dc, &local_bar, bg_brush);
        let _ = DeleteObject(bg_brush);

        let top_line = rect(0, 0, client_w, 1);
        let border_brush = CreateSolidBrush(COL_BORDER);
        let _ = FillRect(mem_dc, &top_line, border_brush);
        let _ = DeleteObject(border_brush);

        let font_ui = create_ui_font(15, 600, "Segoe UI");
        let font_mono = create_ui_font(14, 600, "Consolas");
        let old_font = SelectObject(mem_dc, HGDIOBJ(font_mono.0));
        let _ = SetBkMode(mem_dc, TRANSPARENT);

        let hover = state.hover_pt;

        // 1. Timestamps + Seekbar Laranja VLC (mostra centésimos quando pausado para ver cada frame!)
        let pos_str = if !state.playing {
            format_duration_precise(state.position_secs)
        } else {
            format_duration(state.position_secs)
        };
        let mut left_t_rc = rect(8, 10, 74, 32);
        draw_text(
            mem_dc,
            &pos_str,
            &mut left_t_rc,
            if !state.playing { COL_ORANGE_HOVER } else { COL_TEXT },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let dur = state.duration_secs.max(0.1);
        let right_str = if state.show_remaining_time && state.duration_secs > 0.0 {
            format!("-{}", format_duration((state.duration_secs - state.position_secs).max(0.0)))
        } else {
            format_duration(state.duration_secs)
        };
        let mut right_t_rc = shift_y(layout.right_time, y_off);
        draw_text(
            mem_dc,
            &right_str,
            &mut right_t_rc,
            COL_MUTED,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );

        let seek_loc = shift_y(layout.seek, y_off);
        let seek_cy = (seek_loc.top + seek_loc.bottom) / 2;
        let seek_hovered = hover.map(|p| hit(&layout.seek, p)).unwrap_or(false)
            || state.drag_target == DragTarget::Seek;
        let track_half = if seek_hovered { 4 } else { 3 };

        fill_round_rect(
            mem_dc,
            rect(seek_loc.left, seek_cy - track_half, seek_loc.right, seek_cy + track_half),
            6,
            COL_TRACK_BG,
            COL_TRACK_BG,
        );

        let frac = (state.position_secs / dur).clamp(0.0, 1.0);
        let fill_x = seek_loc.left + ((seek_loc.right - seek_loc.left) as f64 * frac) as i32;
        if fill_x > seek_loc.left {
            fill_round_rect(
                mem_dc,
                rect(seek_loc.left, seek_cy - track_half, fill_x, seek_cy + track_half),
                6,
                COL_ORANGE,
                COL_ORANGE,
            );
        }

        // Marcador circular do seekbar
        let kr = if seek_hovered { 7 } else { 5 };
        draw_circle(mem_dc, fill_x, seek_cy, kr, COL_ORANGE, COL_WHITE, 2);

        // Tooltip flutuante do tempo sob o cursor
        if let Some(hp) = hover {
            if hit(&layout.seek, hp) {
                let h_secs = seek_from_x(&layout.seek, hp.x, state.duration_secs);
                let tip_txt = format_duration(h_secs);
                let tx = hp.x.clamp(seek_loc.left + 26, seek_loc.right - 26);
                let mut tip_rc = rect(tx - 24, 1, tx + 24, 16);
                fill_round_rect(mem_dc, tip_rc, 4, COL_TIP_BG, COL_ORANGE);
                draw_text(
                    mem_dc,
                    &tip_txt,
                    &mut tip_rc,
                    COL_TEXT,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
        }

        // 2. Botões da linha inferior
        SelectObject(mem_dc, HGDIOBJ(font_ui.0));

        // Botão circular herói Play/Pause (Laranja VLC)
        let play_loc = shift_y(layout.play_btn, y_off);
        let play_hov = hover.map(|p| hit(&layout.play_btn, p)).unwrap_or(false);
        let pcx = (play_loc.left + play_loc.right) / 2;
        let pcy = (play_loc.top + play_loc.bottom) / 2;
        draw_circle(
            mem_dc,
            pcx,
            pcy,
            18,
            if play_hov { COL_ORANGE_HOVER } else { COL_ORANGE },
            if play_hov { COL_ORANGE_HOVER } else { COL_ORANGE },
            1,
        );
        if state.playing {
            let wb = CreateSolidBrush(COL_WHITE);
            let _ = FillRect(mem_dc, &rect(pcx - 6, pcy - 7, pcx - 2, pcy + 7), wb);
            let _ = FillRect(mem_dc, &rect(pcx + 2, pcy - 7, pcx + 6, pcy + 7), wb);
            let _ = DeleteObject(wb);
        } else {
            let tri = [
                POINT { x: pcx - 4, y: pcy - 7 },
                POINT { x: pcx + 8, y: pcy },
                POINT { x: pcx - 4, y: pcy + 7 },
            ];
            fill_polygon(mem_dc, &tri, COL_WHITE);
        }

        draw_vlc_btn(mem_dc, shift_y(layout.back10_btn, y_off), "-10s", false, hover_in(&layout.back10_btn, hover));

        // Stop (quadrado vetorial)
        let stop_loc = shift_y(layout.stop_btn, y_off);
        let stop_bg = if hover_in(&layout.stop_btn, hover) { COL_BTN_HOVER } else { COL_BTN };
        fill_round_rect(mem_dc, stop_loc, 6, stop_bg, COL_BORDER);
        let scx = (stop_loc.left + stop_loc.right) / 2;
        let scy = (stop_loc.top + stop_loc.bottom) / 2;
        let wb = CreateSolidBrush(COL_WHITE);
        let _ = FillRect(mem_dc, &rect(scx - 5, scy - 5, scx + 5, scy + 5), wb);
        let _ = DeleteObject(wb);

        draw_vlc_btn(mem_dc, shift_y(layout.fwd10_btn, y_off), "+10s", false, hover_in(&layout.fwd10_btn, hover));
        draw_vlc_btn(mem_dc, shift_y(layout.loop_btn, y_off), "Loop", state.loop_enabled, hover_in(&layout.loop_btn, hover));

        draw_vlc_btn(mem_dc, shift_y(layout.rate_dec_btn, y_off), "-", false, hover_in(&layout.rate_dec_btn, hover));
        let rate_str = format!("{:.2}x", state.rate);
        draw_vlc_btn(
            mem_dc,
            shift_y(layout.rate_reset_btn, y_off),
            &rate_str,
            (state.rate - 1.0).abs() > 0.05,
            hover_in(&layout.rate_reset_btn, hover),
        );
        draw_vlc_btn(mem_dc, shift_y(layout.rate_inc_btn, y_off), "+", false, hover_in(&layout.rate_inc_btn, hover));
        // Grupo estilizado: | ( - ) FPS ( + ) |
        let grp_loc = shift_y(layout.fps_group, y_off);
        fill_round_rect(mem_dc, grp_loc, 8, rgb(22, 22, 26), COL_BORDER);
        draw_vlc_btn(
            mem_dc,
            shift_y(layout.fps_prev_btn, y_off),
            "-",
            false,
            hover_in(&layout.fps_prev_btn, hover),
        );
        let mut fps_lbl_rc = shift_y(layout.fps_label, y_off);
        draw_text(
            mem_dc,
            "FPS",
            &mut fps_lbl_rc,
            if state.frame_op != FrameOp::Idle {
                COL_WHITE
            } else {
                COL_ORANGE
            },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        draw_vlc_btn(
            mem_dc,
            shift_y(layout.fps_next_btn, y_off),
            "+",
            false,
            hover_in(&layout.fps_next_btn, hover),
        );

        // Mute (alto-falante vetorial)
        let mute_loc = shift_y(layout.mute_btn, y_off);
        let mute_bg = if hover_in(&layout.mute_btn, hover) { COL_BTN_HOVER } else { COL_BTN };
        fill_round_rect(mem_dc, mute_loc, 6, mute_bg, COL_BORDER);
        paint_gdi_speaker(mem_dc, mute_loc, state.muted || state.volume <= 0.01);

        // Rampa triangular clássica de volume VLC (15 barras verde -> laranja -> vermelho)
        let vol_loc = shift_y(layout.vol_wedge, y_off);
        let bars = 15i32;
        let gap = 2i32;
        let bw = ((vol_loc.right - vol_loc.left - (bars - 1) * gap) / bars).max(3);
        let eff_vol = if state.muted { 0.0 } else { state.volume.clamp(0.0, 1.0) };
        for i in 0..bars {
            let ratio = (i + 1) as f32 / bars as f32;
            let bh = 4 + (((vol_loc.bottom - vol_loc.top) - 4) as f32 * ratio) as i32;
            let x = vol_loc.left + i * (bw + gap);
            let lit = eff_vol >= (i as f32 / bars as f32) + 0.01;
            let col = if !lit {
                COL_TRACK_BG
            } else if ratio <= 0.62 {
                COL_GREEN
            } else if ratio <= 0.85 {
                COL_ORANGE
            } else {
                COL_RED
            };
            let b = CreateSolidBrush(col);
            let _ = FillRect(mem_dc, &rect(x, vol_loc.bottom - bh, x + bw, vol_loc.bottom), b);
            let _ = DeleteObject(b);
        }

        // Percentual do volume
        SelectObject(mem_dc, HGDIOBJ(font_mono.0));
        let pct_str = format!(
            "{:>3}%",
            if state.muted {
                0
            } else {
                (state.volume * 100.0).round() as i32
            }
        );
        let mut pct_rc = rect(vol_loc.right + 4, vol_loc.top, layout.fs_btn.left - 6, vol_loc.bottom);
        draw_text(
            mem_dc,
            &pct_str,
            &mut pct_rc,
            if state.muted { COL_RED } else { COL_TEXT },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // Botão Tela Cheia (cantos vetoriais [ ])
        let fs_loc = shift_y(layout.fs_btn, y_off);
        let fs_bg = if hover_in(&layout.fs_btn, hover) { COL_ORANGE } else { COL_BTN };
        fill_round_rect(mem_dc, fs_loc, 6, fs_bg, COL_BORDER);
        paint_gdi_fullscreen_icon(mem_dc, fs_loc);

        // Blit final atômico (zero flicker)
        let _ = BitBlt(hdc, 0, bar_top, client_w, bar_h, mem_dc, 0, 0, SRCCOPY);

        SelectObject(mem_dc, old_font);
        SelectObject(mem_dc, old_bmp);
        let _ = DeleteObject(font_ui);
        let _ = DeleteObject(font_mono);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem_dc);
    }

    unsafe fn paint_gdi_speaker(
        hdc: windows::Win32::Graphics::Gdi::HDC,
        r: RECT,
        muted: bool,
    ) {
        let cx = (r.left + r.right) / 2;
        let cy = (r.top + r.bottom) / 2;
        let fg = if muted { COL_RED } else { COL_TEXT };

        let b = CreateSolidBrush(fg);
        let _ = FillRect(hdc, &rect(cx - 8, cy - 3, cx - 4, cy + 3), b);
        let _ = DeleteObject(b);

        let cone = [
            POINT { x: cx - 5, y: cy - 3 },
            POINT { x: cx + 1, y: cy - 7 },
            POINT { x: cx + 1, y: cy + 7 },
            POINT { x: cx - 5, y: cy + 3 },
        ];
        fill_polygon(hdc, &cone, fg);

        if muted {
            let pen = CreatePen(PS_SOLID, 2, COL_RED);
            let old = SelectObject(hdc, HGDIOBJ(pen.0));
            let _ = MoveToEx(hdc, cx + 4, cy - 4, None);
            let _ = LineTo(hdc, cx + 10, cy + 4);
            let _ = MoveToEx(hdc, cx + 10, cy - 4, None);
            let _ = LineTo(hdc, cx + 4, cy + 4);
            SelectObject(hdc, old);
            let _ = DeleteObject(pen);
        } else {
            let pen = CreatePen(PS_SOLID, 2, COL_ORANGE);
            let old = SelectObject(hdc, HGDIOBJ(pen.0));
            let _ = MoveToEx(hdc, cx + 5, cy - 4, None);
            let _ = LineTo(hdc, cx + 7, cy);
            let _ = LineTo(hdc, cx + 5, cy + 4);
            SelectObject(hdc, old);
            let _ = DeleteObject(pen);
        }
    }

    unsafe fn paint_gdi_fullscreen_icon(hdc: windows::Win32::Graphics::Gdi::HDC, r: RECT) {
        let cx = (r.left + r.right) / 2;
        let cy = (r.top + r.bottom) / 2;
        let pen = CreatePen(PS_SOLID, 2, COL_WHITE);
        let old = SelectObject(hdc, HGDIOBJ(pen.0));
        // 4 cantos de tela cheia
        let _ = MoveToEx(hdc, cx - 7, cy - 2, None);
        let _ = LineTo(hdc, cx - 7, cy - 6);
        let _ = LineTo(hdc, cx - 3, cy - 6);

        let _ = MoveToEx(hdc, cx + 3, cy - 6, None);
        let _ = LineTo(hdc, cx + 7, cy - 6);
        let _ = LineTo(hdc, cx + 7, cy - 2);

        let _ = MoveToEx(hdc, cx - 7, cy + 2, None);
        let _ = LineTo(hdc, cx - 7, cy + 6);
        let _ = LineTo(hdc, cx - 3, cy + 6);

        let _ = MoveToEx(hdc, cx + 3, cy + 6, None);
        let _ = LineTo(hdc, cx + 7, cy + 6);
        let _ = LineTo(hdc, cx + 7, cy + 2);

        SelectObject(hdc, old);
        let _ = DeleteObject(pen);
    }

    unsafe fn draw_vlc_btn(
        hdc: windows::Win32::Graphics::Gdi::HDC,
        mut r: RECT,
        label: &str,
        active: bool,
        hovered: bool,
    ) {
        let bg = if active {
            COL_ORANGE
        } else if hovered {
            COL_BTN_HOVER
        } else {
            COL_BTN
        };
        let border = if active { COL_ORANGE } else { COL_BORDER };
        fill_round_rect(hdc, r, 6, bg, border);
        draw_text(
            hdc,
            label,
            &mut r,
            if active { COL_WHITE } else { COL_TEXT },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }

    unsafe fn fill_round_rect(
        hdc: windows::Win32::Graphics::Gdi::HDC,
        r: RECT,
        radius: i32,
        fill: COLORREF,
        stroke: COLORREF,
    ) {
        let brush = CreateSolidBrush(fill);
        let pen = CreatePen(PS_SOLID, 1, stroke);
        let old_b = SelectObject(hdc, HGDIOBJ(brush.0));
        let old_p = SelectObject(hdc, HGDIOBJ(pen.0));
        let _ = RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        let _ = DeleteObject(brush);
        let _ = DeleteObject(pen);
    }

    unsafe fn draw_circle(
        hdc: windows::Win32::Graphics::Gdi::HDC,
        cx: i32,
        cy: i32,
        radius: i32,
        fill: COLORREF,
        stroke: COLORREF,
        stroke_w: i32,
    ) {
        let brush = CreateSolidBrush(fill);
        let pen = CreatePen(PS_SOLID, stroke_w, stroke);
        let old_b = SelectObject(hdc, HGDIOBJ(brush.0));
        let old_p = SelectObject(hdc, HGDIOBJ(pen.0));
        let _ = Ellipse(hdc, cx - radius, cy - radius, cx + radius, cy + radius);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        let _ = DeleteObject(brush);
        let _ = DeleteObject(pen);
    }

    unsafe fn fill_polygon(
        hdc: windows::Win32::Graphics::Gdi::HDC,
        pts: &[POINT],
        fill: COLORREF,
    ) {
        let brush = CreateSolidBrush(fill);
        let pen = CreatePen(PS_SOLID, 1, fill);
        let old_b = SelectObject(hdc, HGDIOBJ(brush.0));
        let old_p = SelectObject(hdc, HGDIOBJ(pen.0));
        let _ = Polygon(hdc, pts);
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        let _ = DeleteObject(brush);
        let _ = DeleteObject(pen);
    }

    unsafe fn draw_text(
        hdc: windows::Win32::Graphics::Gdi::HDC,
        text: &str,
        rc: &mut RECT,
        color: COLORREF,
        flags: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
    ) {
        let _ = SetTextColor(hdc, color);
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let _ = DrawTextW(hdc, &mut wide, rc, flags);
    }

    unsafe fn create_ui_font(
        height: i32,
        weight: i32,
        face: &str,
    ) -> windows::Win32::Graphics::Gdi::HFONT {
        let wide = to_wide_null(face);
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1,
            0,
            0,
            5, // CLEARTYPE_QUALITY
            0,
            PCWSTR(wide.as_ptr()),
        )
    }

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    fn shift_y(r: RECT, dy: i32) -> RECT {
        RECT {
            left: r.left,
            top: r.top + dy,
            right: r.right,
            bottom: r.bottom + dy,
        }
    }

    fn hit(r: &RECT, pt: POINT) -> bool {
        pt.x >= r.left && pt.x <= r.right && pt.y >= r.top && pt.y <= r.bottom
    }

    fn hover_in(r: &RECT, hover: Option<POINT>) -> bool {
        hover.map(|p| hit(r, p)).unwrap_or(false)
    }

    fn lparam_point(lparam: LPARAM) -> POINT {
        let raw = lparam.0 as u32;
        POINT {
            x: (raw & 0xFFFF) as i16 as i32,
            y: ((raw >> 16) & 0xFFFF) as i16 as i32,
        }
    }

    fn seek_from_x(seek_rc: &RECT, x: i32, duration_secs: f64) -> f64 {
        let w = (seek_rc.right - seek_rc.left).max(1) as f64;
        let frac = ((x - seek_rc.left) as f64 / w).clamp(0.0, 1.0);
        frac * duration_secs.max(0.0)
    }

    fn volume_from_x(vol_rc: &RECT, x: i32) -> f32 {
        let w = (vol_rc.right - vol_rc.left).max(1) as f32;
        ((x - vol_rc.left) as f32 / w).clamp(0.0, 1.0)
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

/// Formata o título exibido na barra superior da janela do Burn Player:
/// `| Burn Player — <Nome do arquivo> | <Tamanho> | <Local>`
pub fn format_video_window_title(name: &str, size_bytes: Option<u64>, location: &str) -> String {
    let size_part = size_bytes
        .map(crate::format::format_size)
        .unwrap_or_else(|| "—".to_string());
    let loc_trimmed = location.trim();
    if loc_trimmed.is_empty() {
        format!("| Burn Player — {name} | {size_part}")
    } else {
        format!("| Burn Player — {name} | {size_part} | {loc_trimmed}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_durations_cleanly() {
        assert_eq!(format_duration(0.0), "00:00");
        assert_eq!(format_duration(65.0), "01:05");
        assert_eq!(format_duration(3661.0), "01:01:01");
        assert_eq!(format_duration(-5.0), "00:00");
        assert_eq!(format_duration_precise(0.0), "00:00.00");
        assert_eq!(format_duration_precise(2.125), "00:02.13");
        assert_eq!(format_duration_precise(3661.5), "1:01:01.50");
    }

    #[test]
    fn formats_video_window_title_with_size_and_location() {
        assert_eq!(
            format_video_window_title(
                "SDRSampleAccessibility.mkv",
                Some(1_572_864),
                r"D:\Videos\Testes"
            ),
            r"| Burn Player — SDRSampleAccessibility.mkv | 1,5 MB | D:\Videos\Testes"
        );
        assert_eq!(
            format_video_window_title("clipe.mp4", None, ""),
            "| Burn Player — clipe.mp4 | —"
        );
    }

    #[test]
    fn classifies_audio_and_video_extensions() {
        assert!(is_playable_audio("mp3"));
        assert!(is_playable_audio("flac"));
        assert!(is_playable_audio("wav"));
        assert!(!is_playable_audio("mp4"));

        assert!(is_playable_video("mp4"));
        assert!(is_playable_video("mkv"));
        assert!(is_playable_video("mov"));
        assert!(!is_playable_video("mp3"));
    }
}
