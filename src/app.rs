use crate::audio::{AudioCommand, AudioEngine, AudioSourceConfig, AudioSourceMode, SharedAudioState};
use crate::config::{AppConfig, load_config, save_config};
use crate::i18n::{Language, tr};
use crate::renderer::{GpuContext, UiWindowSurface, VisualizerRenderer};
use crate::state::{AppState, FpsMode};
use crate::ui::{
    MonitorDesc, UiActions, UiState, apply_theme, configure_fonts, draw_control_panel,
    draw_language_setup_screen,
};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
#[cfg(target_os = "linux")]
use winit::platform::wayland::WindowAttributesExtWayland;
#[cfg(target_os = "linux")]
use winit::platform::x11::WindowAttributesExtX11;
use winit::window::{Fullscreen, Icon, Theme, Window, WindowAttributes, WindowId};

const ICON_32_RGBA: &[u8] = include_bytes!("../assets/icon_32x32.rgba");

#[derive(Clone, Debug, Default)]
pub struct LaunchOptions {
    pub force_setup: bool,
    pub lang_override: Option<Language>,
    pub smoke_ui: bool,
}

fn load_app_icon() -> Option<Icon> {
    Icon::from_rgba(ICON_32_RGBA.to_vec(), 32, 32).ok()
}

#[cfg(target_os = "windows")]
fn apply_win11_rounded_corners(window: &Window) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            dw_attribute: u32,
            pv_attribute: *const u32,
            cb_attribute: u32,
        ) -> i32;
    }
    if let Ok(handle) = window.window_handle() {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            // DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUND = 2
            let pref: u32 = 2;
            unsafe {
                let _ = DwmSetWindowAttribute(win32.hwnd.get(), 33, &pref, 4);
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_win11_rounded_corners(_window: &Window) {}

#[cfg(target_os = "linux")]
fn apply_linux_window_class(attrs: WindowAttributes, instance: &str) -> WindowAttributes {
    let attrs = WindowAttributesExtX11::with_name(attrs, "visualizer-v3", instance);
    WindowAttributesExtWayland::with_name(attrs, "visualizer-v3", instance)
}

#[cfg(not(target_os = "linux"))]
fn apply_linux_window_class(attrs: WindowAttributes, _instance: &str) -> WindowAttributes {
    attrs
}

pub struct PulseStageApp {
    audio_engine: AudioEngine,
    state: AppState,
    ui_state: UiState,
    app_icon: Option<Icon>,
    smoke_ui: bool,
    smoke_frames: u32,

    gpu: Option<GpuContext>,

    // Window 1: Control Panel (frameless custom top bar)
    ctrl_window: Option<Arc<Window>>,
    ctrl_surface: Option<UiWindowSurface>,
    egui_ctx: egui::Context,
    egui_state: Option<egui_winit::State>,
    ctrl_dirty: bool,

    // Window 2: Visualizer (launched dynamically)
    viz_window: Option<Arc<Window>>,
    viz_renderer: Option<VisualizerRenderer>,
    viz_last_mouse_move: Instant,
    viz_cursor_hidden: bool,
    viz_last_left_click: Option<Instant>,

    last_tick_time: Instant,
    last_ctrl_redraw: Instant,
    last_viz_redraw: Instant,
}

impl PulseStageApp {
    pub fn new(launch: LaunchOptions) -> Self {
        let egui_ctx = egui::Context::default();
        configure_fonts(&egui_ctx);
        apply_theme(&egui_ctx);

        let mut state = AppState::default();
        let mut ui_state = UiState::default();

        if launch.smoke_ui {
            ui_state.setup_pending = true;
            state.language = Language::German;
        } else if launch.force_setup {
            let cfg = load_config();
            state.language = cfg.language.unwrap_or(Language::German);
            ui_state.setup_pending = true;
        } else if let Some(lang) = launch.lang_override {
            state.language = lang;
            ui_state.setup_pending = false;
        } else {
            let cfg = load_config();
            if let Some(lang) = cfg.language {
                state.language = lang;
                ui_state.setup_pending = false;
            } else {
                state.language = Language::German;
                ui_state.setup_pending = true;
            }
        }
        ui_state.setup_selected_lang = state.language;

        let now = Instant::now();
        Self {
            audio_engine: AudioEngine::start(),
            state,
            ui_state,
            app_icon: load_app_icon(),
            smoke_ui: launch.smoke_ui,
            smoke_frames: 0,
            gpu: None,
            ctrl_window: None,
            ctrl_surface: None,
            egui_ctx,
            egui_state: None,
            ctrl_dirty: true,
            viz_window: None,
            viz_renderer: None,
            viz_last_mouse_move: now,
            viz_cursor_hidden: false,
            viz_last_left_click: None,
            last_tick_time: now,
            last_ctrl_redraw: now,
            last_viz_redraw: now,
        }
    }

    fn collect_monitors(&self, event_loop: &ActiveEventLoop) -> Vec<MonitorDesc> {
        let lang = self.state.language;
        event_loop
            .available_monitors()
            .enumerate()
            .map(|(index, m)| {
                let size = m.size();
                let name = m.name().unwrap_or_else(|| match lang {
                    Language::German => format!("Monitor {}", index + 1),
                    Language::English => format!("Display {}", index + 1),
                });
                MonitorDesc {
                    index,
                    label: format!("{} ({}×{})", name, size.width, size.height),
                }
            })
            .collect()
    }

    fn open_visualizer(&mut self, event_loop: &ActiveEventLoop) {
        if self.viz_window.is_some() {
            if let Some(ref w) = self.viz_window {
                w.focus_window();
            }
            return;
        }
        let Some(ref gpu) = self.gpu else {
            return;
        };

        let title = tr(self.state.language).viz_window_title;
        let mut attrs = WindowAttributes::default()
            .with_title(title)
            .with_inner_size(LogicalSize::new(1280.0, 720.0))
            .with_min_inner_size(LogicalSize::new(480.0, 320.0))
            .with_theme(Some(Theme::Dark));
        attrs = apply_linux_window_class(attrs, "visualizer-stage");
        if let Some(ref icon) = self.app_icon {
            attrs = attrs.with_window_icon(Some(icon.clone()));
        }

        if let Ok(win) = event_loop.create_window(attrs) {
            let win = Arc::new(win);
            let sz = win.inner_size();
            match VisualizerRenderer::new(
                gpu,
                Arc::clone(&win),
                sz.width,
                sz.height,
                self.state.render_scale,
                self.state.fps_mode,
            ) {
                Ok(renderer) => {
                    self.viz_window = Some(win);
                    self.viz_renderer = Some(renderer);
                    self.viz_last_mouse_move = Instant::now();
                    self.viz_cursor_hidden = false;
                    self.last_viz_redraw = Instant::now() - Duration::from_millis(50);
                }
                Err(err) => {
                    eprintln!("Visualizer creation error: {err}");
                }
            }
        }
    }

    fn close_visualizer(&mut self) {
        self.viz_renderer = None;
        self.viz_window = None;
        self.viz_cursor_hidden = false;
    }

    fn is_viz_fullscreen(&self) -> bool {
        self.viz_window
            .as_ref()
            .is_some_and(|w| w.fullscreen().is_some())
    }

    fn toggle_viz_fullscreen(&mut self) {
        if let Some(ref w) = self.viz_window {
            if w.fullscreen().is_some() {
                w.set_fullscreen(None);
                w.set_cursor_visible(true);
                self.viz_cursor_hidden = false;
            } else {
                w.set_fullscreen(Some(Fullscreen::Borderless(None)));
                self.viz_last_mouse_move = Instant::now();
            }
        }
    }

    fn exit_viz_fullscreen(&mut self) {
        if let Some(ref w) = self.viz_window {
            if w.fullscreen().is_some() {
                w.set_fullscreen(None);
                w.set_cursor_visible(true);
                self.viz_cursor_hidden = false;
            }
        }
    }

    fn send_viz_to_monitor(
        &mut self,
        event_loop: &ActiveEventLoop,
        monitor_idx: usize,
        fullscreen: bool,
    ) {
        let Some(ref w) = self.viz_window else {
            return;
        };
        let monitors: Vec<_> = event_loop.available_monitors().collect();
        let Some(target) = monitors.get(monitor_idx) else {
            return;
        };

        if w.fullscreen().is_some() {
            w.set_fullscreen(None);
        }
        let mpos = target.position();
        let msize = target.size();
        let win_sz = w.outer_size();
        let x = mpos.x + ((msize.width as i32 - win_sz.width as i32) / 2).max(0);
        let y = mpos.y + ((msize.height as i32 - win_sz.height as i32) / 2).max(0);
        w.set_outer_position(PhysicalPosition::new(x, y));

        if fullscreen {
            w.set_fullscreen(Some(Fullscreen::Borderless(Some(target.clone()))));
            self.viz_last_mouse_move = Instant::now();
        }
    }

    fn handle_ui_actions(&mut self, event_loop: &ActiveEventLoop, actions: UiActions) {
        if let Some(lang) = actions.confirm_language {
            self.state.language = lang;
            self.ui_state.setup_pending = false;
            if !self.smoke_ui {
                let _ = save_config(&AppConfig {
                    language: Some(lang),
                });
            }
            if let Some(ref w) = self.viz_window {
                w.set_title(tr(lang).viz_window_title);
            }
            self.ctrl_dirty = true;
        }
        if actions.win_close {
            self.close_visualizer();
            self.audio_engine.shutdown();
            event_loop.exit();
            return;
        }
        if actions.win_minimize {
            if let Some(ref w) = self.ctrl_window {
                w.set_minimized(true);
            }
        }
        if actions.win_toggle_maximize {
            if let Some(ref w) = self.ctrl_window {
                w.set_maximized(!w.is_maximized());
            }
        }
        if actions.win_drag {
            if let Some(ref w) = self.ctrl_window {
                let _ = w.drag_window();
            }
        }
        if let Some(dir) = actions.win_resize {
            if let Some(ref w) = self.ctrl_window {
                let _ = w.drag_resize_window(dir);
            }
        }
        if actions.toggle_visualizer {
            if self.viz_window.is_some() {
                self.close_visualizer();
            } else {
                self.open_visualizer(event_loop);
            }
        }
        if actions.toggle_fullscreen {
            self.toggle_viz_fullscreen();
        }
        if let Some((idx, fs)) = actions.send_to_monitor {
            self.send_viz_to_monitor(event_loop, idx, fs);
        }
        if actions.refresh_devices {
            self.audio_engine.send(AudioCommand::RefreshDevices);
        }
        if actions.audio_source_changed {
            self.audio_engine
                .send(AudioCommand::SetSource(self.state.audio_config.clone()));
        }
    }

    fn render_ctrl(&mut self, event_loop: &ActiveEventLoop) {
        let Some(win) = self.ctrl_window.clone() else {
            return;
        };
        if win.is_minimized() == Some(true) {
            return;
        }
        let sz = win.inner_size();
        if sz.width == 0 || sz.height == 0 {
            return;
        }

        let monitors = self.collect_monitors(event_loop);
        let audio_snapshot: SharedAudioState = self
            .audio_engine
            .shared
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();

        let viz_open = self.viz_window.is_some();
        let viz_fs = self.is_viz_fullscreen();
        let is_maximized = win.is_maximized();
        let gpu_name = self
            .gpu
            .as_ref()
            .map(|g| g.adapter_name.clone())
            .unwrap_or_default();

        let Some(egui_state) = self.egui_state.as_mut() else {
            return;
        };

        let raw_input = egui_state.take_egui_input(&win);
        let mut actions = UiActions::default();
        let full_output = self.egui_ctx.run_ui(raw_input, |ui| {
            if self.ui_state.setup_pending {
                actions = draw_language_setup_screen(ui, &mut self.ui_state, is_maximized);
            } else {
                actions = draw_control_panel(
                    ui,
                    &mut self.state,
                    &mut self.ui_state,
                    &audio_snapshot,
                    viz_open,
                    viz_fs,
                    is_maximized,
                    &monitors,
                    &gpu_name,
                );
            }
        });

        egui_state.handle_platform_output(&win, full_output.platform_output.clone());

        if let (Some(gpu), Some(surf)) = (&self.gpu, &mut self.ctrl_surface) {
            let ppp = win.scale_factor() as f32;
            if let Err(true) = surf.render(gpu, &self.egui_ctx, full_output, ppp) {
                let sz = win.inner_size();
                surf.resize(gpu, sz.width, sz.height);
            }
        }

        self.state.dsp_params.mic_mode = self.state.audio_config.mode == AudioSourceMode::Microphone;
        if let Ok(mut params) = self.audio_engine.dsp_params.lock() {
            *params = self.state.dsp_params;
        }
        self.handle_ui_actions(event_loop, actions);
        self.last_ctrl_redraw = Instant::now();
        self.ctrl_dirty = false;
    }

    fn render_viz(&mut self) {
        let (Some(gpu), Some(ren), Some(win)) =
            (&self.gpu, &mut self.viz_renderer, &self.viz_window)
        else {
            return;
        };
        if win.is_minimized() == Some(true) {
            return;
        }
        let sz = win.inner_size();
        if sz.width == 0 || sz.height == 0 {
            return;
        }

        let now = Instant::now();
        let viz_dt = (now - self.last_viz_redraw).as_secs_f32().clamp(0.001, 0.25);
        let inst_fps = (1.0 / viz_dt).clamp(1.0, 240.0);
        self.state.fps_estimate = self.state.fps_estimate * 0.88 + inst_fps * 0.12;

        ren.sync_settings(gpu, self.state.render_scale, self.state.fps_mode);
        if let Err(true) = ren.render(gpu, &self.state) {
            ren.resize(gpu, sz.width, sz.height);
        }
        self.last_viz_redraw = Instant::now();
    }

    fn advance_tick(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_tick_time).as_secs_f32().clamp(0.0005, 0.1);
        self.last_tick_time = now;

        let frame = self
            .audio_engine
            .shared
            .lock()
            .map(|s| s.latest_frame.clone())
            .unwrap_or_default();
        self.state.tick(dt, &frame);

        if self.is_viz_fullscreen()
            && !self.viz_cursor_hidden
            && now.duration_since(self.viz_last_mouse_move) > Duration::from_secs_f32(1.5)
        {
            if let Some(ref w) = self.viz_window {
                w.set_cursor_visible(false);
                self.viz_cursor_hidden = true;
            }
        }
    }

    fn viz_interval(&self) -> Duration {
        match self.state.fps_mode {
            FpsMode::VSync | FpsMode::Cap60 => Duration::from_micros(16_000),
            FpsMode::Eco30 => Duration::from_micros(33_000),
        }
    }
}

impl ApplicationHandler for PulseStageApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.ctrl_window.is_some() {
            return;
        }

        let mut attrs = WindowAttributes::default()
            .with_title("Visualizer v3")
            .with_decorations(false)
            .with_inner_size(LogicalSize::new(1040.0, 680.0))
            .with_min_inner_size(LogicalSize::new(780.0, 520.0))
            .with_theme(Some(Theme::Dark));
        attrs = apply_linux_window_class(attrs, "visualizer-control");
        if let Some(ref icon) = self.app_icon {
            attrs = attrs.with_window_icon(Some(icon.clone()));
        }

        let ctrl_win = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("Failed to create control window"),
        );
        apply_win11_rounded_corners(&ctrl_win);

        let display_handle = Box::new(event_loop.owned_display_handle());
        let (gpu, surface) = GpuContext::new_with_window(Arc::clone(&ctrl_win), display_handle)
            .expect("Failed to initialize GPU");
        let sz = ctrl_win.inner_size();
        let ctrl_surface = UiWindowSurface::new(&gpu, surface, sz.width, sz.height);

        let egui_state = egui_winit::State::new(
            self.egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &*ctrl_win,
            Some(ctrl_win.scale_factor() as f32),
            Some(Theme::Dark),
            None,
        );

        self.gpu = Some(gpu);
        self.ctrl_window = Some(ctrl_win);
        self.ctrl_surface = Some(ctrl_surface);
        self.egui_state = Some(egui_state);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let is_ctrl = self
            .ctrl_window
            .as_ref()
            .is_some_and(|w| w.id() == window_id);
        let is_viz = self
            .viz_window
            .as_ref()
            .is_some_and(|w| w.id() == window_id);

        if is_ctrl {
            if let (Some(win), Some(egui_state)) = (&self.ctrl_window, &mut self.egui_state) {
                let resp = egui_state.on_window_event(win, &event);
                if resp.repaint {
                    self.ctrl_dirty = true;
                }
            }

            match event {
                WindowEvent::CloseRequested => {
                    self.close_visualizer();
                    self.audio_engine.shutdown();
                    event_loop.exit();
                }
                WindowEvent::Resized(size) => {
                    if let (Some(gpu), Some(surf)) = (&self.gpu, &mut self.ctrl_surface) {
                        surf.resize(gpu, size.width, size.height);
                    }
                    self.ctrl_dirty = true;
                }
                WindowEvent::RedrawRequested => {
                    self.advance_tick();
                    self.render_ctrl(event_loop);
                    if self.viz_window.is_some()
                        && Instant::now().duration_since(self.last_viz_redraw) >= self.viz_interval()
                    {
                        self.render_viz();
                    }
                }
                _ => {}
            }
        } else if is_viz {
            match event {
                WindowEvent::CloseRequested => {
                    self.close_visualizer();
                    self.ctrl_dirty = true;
                }
                WindowEvent::Resized(size) => {
                    if let (Some(gpu), Some(ren)) = (&self.gpu, &mut self.viz_renderer) {
                        ren.resize(gpu, size.width, size.height);
                    }
                    self.render_viz();
                }
                WindowEvent::KeyboardInput { event, .. } => {
                    if event.state == ElementState::Pressed && !event.repeat {
                        if let PhysicalKey::Code(code) = event.physical_key {
                            match code {
                                KeyCode::KeyF | KeyCode::F11 => self.toggle_viz_fullscreen(),
                                KeyCode::Escape => self.exit_viz_fullscreen(),
                                KeyCode::Space => self.state.paused = !self.state.paused,
                                KeyCode::ArrowRight => self.state.step_preset(1),
                                KeyCode::ArrowLeft => self.state.step_preset(-1),
                                _ => {}
                            }
                            self.ctrl_dirty = true;
                        }
                    }
                }
                WindowEvent::CursorMoved { .. } => {
                    self.viz_last_mouse_move = Instant::now();
                    if self.viz_cursor_hidden {
                        if let Some(ref w) = self.viz_window {
                            w.set_cursor_visible(true);
                        }
                        self.viz_cursor_hidden = false;
                    }
                }
                WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    button: MouseButton::Left,
                    ..
                } => {
                    let now = Instant::now();
                    if let Some(prev) = self.viz_last_left_click {
                        if now.duration_since(prev) <= Duration::from_millis(380) {
                            self.toggle_viz_fullscreen();
                            self.viz_last_left_click = None;
                            return;
                        }
                    }
                    self.viz_last_left_click = Some(now);
                }
                WindowEvent::RedrawRequested => {
                    self.advance_tick();
                    self.render_viz();
                }
                _ => {}
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.advance_tick();

        if self.smoke_ui && self.ctrl_window.is_some() {
            self.smoke_frames += 1;
            if self.smoke_frames == 6 {
                // Transition Setup Screen -> English Main UI (no user config written)
                self.ui_state.setup_pending = false;
                self.state.language = Language::English;
                self.ctrl_dirty = true;
            } else if self.smoke_frames == 10 {
                // Switch to DemoBeat and launch Window 2 Visualizer
                self.state.audio_config = AudioSourceConfig {
                    mode: AudioSourceMode::DemoBeat,
                    device_id: None,
                };
                self.audio_engine
                    .send(AudioCommand::SetSource(self.state.audio_config.clone()));
                self.open_visualizer(event_loop);
                assert!(
                    self.viz_window.is_some() && self.viz_renderer.is_some(),
                    "Smoke UI failed to create second Visualizer window"
                );
                self.ctrl_dirty = true;
            } else if self.smoke_frames >= 22 && !event_loop.exiting() {
                let gpu_name = self
                    .gpu
                    .as_ref()
                    .map(|g| g.adapter_name.clone())
                    .unwrap_or_default();
                println!(
                    "Smoke UI OK on {gpu_name} (Setup -> English Control Window -> Dual-Window Visualizer)"
                );
                self.close_visualizer();
                self.audio_engine.shutdown();
                event_loop.exit();
                return;
            }
        }

        let now = Instant::now();
        let viz_int = self.viz_interval();

        if self.viz_window.is_some() && now.duration_since(self.last_viz_redraw) >= viz_int {
            self.render_viz();
        }

        let ctrl_elapsed = now.duration_since(self.last_ctrl_redraw);
        let ctrl_due = (self.ctrl_dirty && ctrl_elapsed >= Duration::from_millis(8))
            || ctrl_elapsed >= Duration::from_millis(33);
        if self.ctrl_window.is_some() && ctrl_due {
            self.render_ctrl(event_loop);
        }

        let next_viz = if self.viz_window.is_some() {
            self.last_viz_redraw + viz_int
        } else {
            now + Duration::from_millis(33)
        };
        let next_ctrl = if self.ctrl_dirty {
            self.last_ctrl_redraw + Duration::from_millis(8)
        } else {
            self.last_ctrl_redraw + Duration::from_millis(33)
        };

        event_loop.set_control_flow(ControlFlow::WaitUntil(next_viz.min(next_ctrl)));
    }
}

pub fn run_app(launch: LaunchOptions) {
    let event_loop = EventLoop::new().expect("Failed to create winit EventLoop");
    let mut app = PulseStageApp::new(launch);
    event_loop
        .run_app(&mut app)
        .expect("Event loop terminated with error");
}
