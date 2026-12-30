//! Reprodutor nativo de Áudio e Vídeo do Burn baseado em Windows Media Foundation (`IMFPMediaPlayer`).
//!
//! Executa em uma thread STA dedicada com loop de mensagens Win32 leve, oferecendo:
//! - **Áudio integrado (MP3, WAV, FLAC, M4A, AAC, WMA, OGG):** reprodução direta
//!   controlada pela interface do Burn (Play/Pause, barra de tempo, volume, mudo e velocidade).
//! - **Vídeo acelerado por hardware (MP4, MOV, M4V, WMV, AVI, MKV, WEBM):** janela
//!   nativa instantânea (~40 ms) sincronizada com os controles do Burn, com suporte a
//!   tela cheia (`F` ou duplo clique), `Espaço` para pausar e `Esc` para fechar.

use std::path::Path;
use std::sync::{mpsc, Arc, Mutex};

/// Estado atual da reprodução consultado pela interface `egui` a 60 FPS.
#[derive(Debug, Clone)]
pub struct MediaSnapshot {
    /// Estado textual/lógico da reprodução.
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

    /// Avança exatamente 1 quadro no vídeo (atalho clássico `E` do VLC).
    pub fn frame_step(&self) {
        let _ = self.tx.send(MediaCmd::FrameStep);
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

#[cfg(target_os = "windows")]
mod win_player {
    use super::{MediaCmd, MediaSnapshot};
    use std::path::PathBuf;
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::{Duration, Instant};
    use windows::core::{PCWSTR, PROPVARIANT};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, GetMonitorInfoW,
        MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST, PAINTSTRUCT,
    };
    use windows::Win32::Media::MediaFoundation::{
        IMFPMediaPlayer, MFPCreateMediaPlayer, MFP_MEDIAPLAYER_STATE_PAUSED,
        MFP_MEDIAPLAYER_STATE_PLAYING, MFP_MEDIAPLAYER_STATE_STOPPED, MFP_OPTION_NONE,
        MFP_POSITIONTYPE_100NS,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetWindowLongPtrW,
        GetWindowPlacement, PeekMessageW, RegisterClassW, SetForegroundWindow, SetWindowLongPtrW,
        SetWindowPlacement, SetWindowPos, ShowWindow, TranslateMessage, CS_DBLCLKS, CS_HREDRAW,
        CS_VREDRAW, GWLP_USERDATA, GWL_STYLE, HWND_TOP, MSG, PM_REMOVE, SWP_FRAMECHANGED,
        SWP_NOOWNERZORDER, SW_RESTORE, SW_SHOW, WINDOWPLACEMENT, WM_CLOSE, WM_DESTROY, WM_KEYDOWN,
        WM_LBUTTONDBLCLK, WM_PAINT, WM_SIZE, WNDCLASSW, WS_EX_APPWINDOW, WS_OVERLAPPEDWINDOW,
        WS_POPUP, WS_VISIBLE,
    };

    const CLASS_NAME: &str = "BurnVideoPlayerWindowClass";
    const VK_ESCAPE_CODE: usize = 0x1B;
    const VK_SPACE_CODE: usize = 0x20;
    const VK_LEFT_CODE: usize = 0x25;
    const VK_UP_CODE: usize = 0x26;
    const VK_RIGHT_CODE: usize = 0x27;
    const VK_DOWN_CODE: usize = 0x28;
    const VK_E_CODE: usize = 0x45;
    const VK_F_CODE: usize = 0x46;
    const VK_M_CODE: usize = 0x4D;

    struct WindowState {
        player: Option<IMFPMediaPlayer>,
        should_close: bool,
        toggle_play_requested: bool,
        toggle_fs_requested: bool,
        frame_step_requested: bool,
        toggle_mute_requested: bool,
        seek_delta_secs: f64,
        volume_delta: f32,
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

        let mut win_state = Box::new(WindowState {
            player: None,
            should_close: false,
            toggle_play_requested: false,
            toggle_fs_requested: false,
            frame_step_requested: false,
            toggle_mute_requested: false,
            seek_delta_secs: 0.0,
            volume_delta: 0.0,
        });

        let hwnd = if is_video {
            match create_video_window(&title, &mut win_state) {
                Ok(h) => h,
                Err(err) => {
                    set_error(&snapshot, err);
                    unsafe { CoUninitialize() };
                    return;
                }
            }
        } else {
            HWND::default()
        };

        let wide_url = to_wide_null(&path.to_string_lossy());
        let mut player_opt: Option<IMFPMediaPlayer> = None;

        let create_res = unsafe {
            MFPCreateMediaPlayer(
                PCWSTR(wide_url.as_ptr()),
                true,
                MFP_OPTION_NONE,
                None,
                hwnd,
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
                if is_video && !hwnd.0.is_null() {
                    unsafe {
                        let _ = DestroyWindow(hwnd);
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
                if is_video && !hwnd.0.is_null() {
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                }
                unsafe { CoUninitialize() };
                return;
            }
        };

        let _ = unsafe { player.SetVolume(0.85) };
        win_state.player = Some(player.clone());

        let mut is_fullscreen = false;
        let mut saved_placement = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        let mut last_poll = Instant::now() - Duration::from_secs(1);

        loop {
            // Processa mensagens Win32 sem bloquear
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

            if win_state.toggle_play_requested {
                win_state.toggle_play_requested = false;
                toggle_play_pause(&player);
            }

            if win_state.toggle_fs_requested {
                win_state.toggle_fs_requested = false;
                if is_video && !hwnd.0.is_null() {
                    toggle_window_fullscreen(hwnd, &mut is_fullscreen, &mut saved_placement);
                    let _ = unsafe { player.UpdateVideo() };
                }
            }

            if win_state.frame_step_requested {
                win_state.frame_step_requested = false;
                let _ = unsafe { player.FrameStep() };
            }

            if win_state.toggle_mute_requested {
                win_state.toggle_mute_requested = false;
                if let Ok(cur) = unsafe { player.GetMute() } {
                    let _ = unsafe { player.SetMute(!cur.as_bool()) };
                }
            }

            if win_state.seek_delta_secs.abs() > 0.01 {
                let delta = win_state.seek_delta_secs;
                win_state.seek_delta_secs = 0.0;
                seek_relative(&player, delta);
            }

            if win_state.volume_delta.abs() > 0.001 {
                let delta = win_state.volume_delta;
                win_state.volume_delta = 0.0;
                if let Ok(cur) = unsafe { player.GetVolume() } {
                    let _ = unsafe { player.SetVolume((cur + delta).clamp(0.0, 1.0)) };
                }
            }

            // Processa comandos vindos da interface egui
            let mut close_now = false;
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    MediaCmd::Play => {
                        let _ = unsafe { player.Play() };
                    }
                    MediaCmd::Pause => {
                        let _ = unsafe { player.Pause() };
                    }
                    MediaCmd::TogglePlayPause => {
                        toggle_play_pause(&player);
                    }
                    MediaCmd::Stop => {
                        let _ = unsafe { player.Stop() };
                    }
                    MediaCmd::FrameStep => {
                        let _ = unsafe { player.FrameStep() };
                    }
                    MediaCmd::SeekSecs(secs) => {
                        let hns = (secs * 10_000_000.0) as i64;
                        let pv = PROPVARIANT::from(hns);
                        let _ = unsafe { player.SetPosition(&MFP_POSITIONTYPE_100NS, &pv) };
                    }
                    MediaCmd::SeekDelta(delta) => {
                        seek_relative(&player, delta);
                    }
                    MediaCmd::SetVolume(vol) => {
                        let _ = unsafe { player.SetVolume(vol) };
                    }
                    MediaCmd::SetMute(m) => {
                        let _ = unsafe { player.SetMute(m) };
                    }
                    MediaCmd::SetRate(rate) => {
                        let _ = unsafe { player.SetRate(rate) };
                    }
                    MediaCmd::ToggleFullscreen => {
                        if is_video && !hwnd.0.is_null() {
                            toggle_window_fullscreen(
                                hwnd,
                                &mut is_fullscreen,
                                &mut saved_placement,
                            );
                            let _ = unsafe { player.UpdateVideo() };
                        }
                    }
                    MediaCmd::BringToFront => {
                        if is_video && !hwnd.0.is_null() {
                            unsafe {
                                let _ = ShowWindow(hwnd, SW_RESTORE);
                                let _ = SetForegroundWindow(hwnd);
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

            // Atualiza snapshot de telemetria a cada ~60ms
            if last_poll.elapsed() >= Duration::from_millis(60) {
                last_poll = Instant::now();
                update_snapshot(&player, is_video, &snapshot);
            }

            std::thread::sleep(Duration::from_millis(16));
        }

        win_state.player = None;
        unsafe {
            let _ = player.Stop();
            let _ = player.Shutdown();
            if is_video && !hwnd.0.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(hwnd);
            }
            CoUninitialize();
        }

        if let Ok(mut s) = snapshot.lock() {
            s.playing = false;
            s.paused = false;
            s.closed = true;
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

    fn seek_relative(player: &IMFPMediaPlayer, delta_secs: f64) {
        let cur = unsafe { player.GetPosition(&MFP_POSITIONTYPE_100NS) }
            .ok()
            .and_then(|pv| i64::try_from(&pv).ok())
            .map(|hns| hns as f64 / 10_000_000.0)
            .unwrap_or(0.0);
        let dur = unsafe { player.GetDuration(&MFP_POSITIONTYPE_100NS) }
            .ok()
            .and_then(|pv| i64::try_from(&pv).ok())
            .map(|hns| hns as f64 / 10_000_000.0)
            .unwrap_or(f64::MAX);
        let target = (cur + delta_secs).clamp(0.0, dur.max(0.0));
        let pv = PROPVARIANT::from((target * 10_000_000.0) as i64);
        let _ = unsafe { player.SetPosition(&MFP_POSITIONTYPE_100NS, &pv) };
    }

    fn update_snapshot(
        player: &IMFPMediaPlayer,
        is_video: bool,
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

    fn create_video_window(title: &str, state: &mut WindowState) -> Result<HWND, String> {
        let class_wide = to_wide_null(CLASS_NAME);
        let title_wide = to_wide_null(&format!("Burn Video Player — {title}"));

        unsafe {
            let hinstance = GetModuleHandleW(PCWSTR::null())
                .map_err(|e| format!("Falha ao obter instância Win32: {e}"))?;

            let brush = CreateSolidBrush(windows::Win32::Foundation::COLORREF(0x0010_131A));
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
                lpfnWndProc: Some(video_wnd_proc),
                hInstance: hinstance.into(),
                hbrBackground: brush,
                lpszClassName: PCWSTR(class_wide.as_ptr()),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                WS_EX_APPWINDOW,
                PCWSTR(class_wide.as_ptr()),
                PCWSTR(title_wide.as_ptr()),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                140,
                90,
                960,
                560,
                HWND::default(),
                None,
                hinstance,
                None,
            )
            .map_err(|e| format!("Falha ao criar janela de vídeo: {e}"))?;

            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (state as *mut WindowState) as isize);
            let _ = ShowWindow(hwnd, SW_SHOW);
            Ok(hwnd)
        }
    }

    fn toggle_window_fullscreen(
        hwnd: HWND,
        is_fullscreen: &mut bool,
        saved_placement: &mut WINDOWPLACEMENT,
    ) {
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            if !*is_fullscreen {
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetWindowPlacement(hwnd, saved_placement).is_ok()
                    && GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi)
                        .as_bool()
                {
                    SetWindowLongPtrW(
                        hwnd,
                        GWL_STYLE,
                        ((style & !WS_OVERLAPPEDWINDOW.0) | WS_POPUP.0) as isize,
                    );
                    let r = mi.rcMonitor;
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_TOP,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                    );
                    *is_fullscreen = true;
                }
            } else {
                SetWindowLongPtrW(
                    hwnd,
                    GWL_STYLE,
                    ((style & !WS_POPUP.0) | WS_OVERLAPPEDWINDOW.0) as isize,
                );
                let _ = SetWindowPlacement(hwnd, saved_placement);
                let _ = SetWindowPos(
                    hwnd,
                    HWND::default(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOOWNERZORDER
                        | SWP_FRAMECHANGED
                        | windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
                        | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE
                        | windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
                );
                *is_fullscreen = false;
            }
        }
    }

    unsafe extern "system" fn video_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowState;
        if !ptr.is_null() {
            let state = &mut *ptr;
            match msg {
                WM_SIZE => {
                    if let Some(player) = &state.player {
                        let _ = player.UpdateVideo();
                    }
                    return LRESULT(0);
                }
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let hdc = BeginPaint(hwnd, &mut ps);
                    if let Some(player) = &state.player {
                        let _ = player.UpdateVideo();
                    } else {
                        let brush = CreateSolidBrush(windows::Win32::Foundation::COLORREF(0));
                        let rect: RECT = ps.rcPaint;
                        let _ = FillRect(hdc, &rect, brush);
                        let _ = DeleteObject(brush);
                    }
                    let _ = EndPaint(hwnd, &ps);
                    return LRESULT(0);
                }
                WM_LBUTTONDBLCLK => {
                    state.toggle_fs_requested = true;
                    return LRESULT(0);
                }
                WM_KEYDOWN => {
                    match wparam.0 {
                        VK_ESCAPE_CODE => {
                            state.should_close = true;
                            return LRESULT(0);
                        }
                        VK_SPACE_CODE => {
                            state.toggle_play_requested = true;
                            return LRESULT(0);
                        }
                        VK_F_CODE => {
                            state.toggle_fs_requested = true;
                            return LRESULT(0);
                        }
                        VK_E_CODE => {
                            state.frame_step_requested = true;
                            return LRESULT(0);
                        }
                        VK_M_CODE => {
                            state.toggle_mute_requested = true;
                            return LRESULT(0);
                        }
                        VK_LEFT_CODE => {
                            state.seek_delta_secs -= 10.0;
                            return LRESULT(0);
                        }
                        VK_RIGHT_CODE => {
                            state.seek_delta_secs += 10.0;
                            return LRESULT(0);
                        }
                        VK_UP_CODE => {
                            state.volume_delta += 0.05;
                            return LRESULT(0);
                        }
                        VK_DOWN_CODE => {
                            state.volume_delta -= 0.05;
                            return LRESULT(0);
                        }
                        _ => {}
                    }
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

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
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
