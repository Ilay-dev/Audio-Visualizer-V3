use crate::dsp::{AudioAnalyzer, AudioFrame, DspParams};
use crate::i18n::{Language, tr};
use std::f32::consts::PI;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioSourceMode {
    SystemLoopback,
    Microphone,
    DemoBeat,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioSourceConfig {
    pub mode: AudioSourceMode,
    pub device_id: Option<String>,
}

impl Default for AudioSourceConfig {
    fn default() -> Self {
        Self {
            mode: AudioSourceMode::SystemLoopback,
            device_id: None,
        }
    }
}

pub enum AudioCommand {
    SetSource(AudioSourceConfig),
    RefreshDevices,
    Shutdown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioStatus {
    Initializing,
    DemoBeat,
    Active {
        mode: AudioSourceMode,
        device: String,
    },
    Disconnected(String),
    Error(String),
}

impl Default for AudioStatus {
    fn default() -> Self {
        Self::Initializing
    }
}

impl AudioStatus {
    pub fn format(&self, lang: Language) -> String {
        let s = tr(lang);
        match self {
            Self::Initializing => s.audio_init.to_string(),
            Self::DemoBeat => s.audio_demo_status.to_string(),
            Self::Active { mode, device } => {
                let prefix = match mode {
                    AudioSourceMode::SystemLoopback => s.audio_active_system,
                    AudioSourceMode::Microphone => s.audio_active_mic,
                    AudioSourceMode::DemoBeat => s.audio_demo_status,
                };
                format!("{prefix} ({device})")
            }
            Self::Disconnected(err) => format!("{}: {err}", s.audio_disconnected),
            Self::Error(err) => format!("{}: {err}", s.audio_error_prefix),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SharedAudioState {
    pub latest_frame: AudioFrame,
    pub devices_loopback: Vec<AudioDeviceInfo>,
    pub devices_mic: Vec<AudioDeviceInfo>,
    pub status: AudioStatus,
    pub is_connected: bool,
}

pub struct AudioEngine {
    cmd_tx: Sender<AudioCommand>,
    pub shared: Arc<Mutex<SharedAudioState>>,
    pub dsp_params: Arc<Mutex<DspParams>>,
    handle: Option<JoinHandle<()>>,
}

impl AudioEngine {
    pub fn start() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let shared = Arc::new(Mutex::new(SharedAudioState::default()));
        let dsp_params = Arc::new(Mutex::new(DspParams::default()));

        let shared_clone = Arc::clone(&shared);
        let params_clone = Arc::clone(&dsp_params);

        let handle = thread::Builder::new()
            .name("visualizer-v3-audio".into())
            .spawn(move || audio_thread_main(cmd_rx, shared_clone, params_clone))
            .expect("Failed to spawn audio thread");

        Self {
            cmd_tx,
            shared,
            dsp_params,
            handle: Some(handle),
        }
    }

    pub fn send(&self, cmd: AudioCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn shutdown(&mut self) {
        let _ = self.cmd_tx.send(AudioCommand::Shutdown);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

trait AudioBackend {
    fn enumerate(&mut self) -> (Vec<AudioDeviceInfo>, Vec<AudioDeviceInfo>);
    fn open_stream(
        &mut self,
        config: &AudioSourceConfig,
        loopback: &[AudioDeviceInfo],
        mic: &[AudioDeviceInfo],
    ) -> Result<AudioStatus, String>;
    fn has_active_stream(&self) -> bool;
    fn close_stream(&mut self);
    fn poll_stereo(&mut self, out_stereo: &mut Vec<f32>) -> Result<bool, String>;
    fn default_device_changed(&mut self, mode: AudioSourceMode) -> bool;
}

// ===========================================================================
// Windows Backend: WASAPI (System Loopback + Microphone)
// ===========================================================================
#[cfg(target_os = "windows")]
mod platform_backend {
    use super::*;
    use std::collections::VecDeque;
    use wasapi::{Device, DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};

    #[derive(Clone, Copy)]
    struct CaptureFormatSpec {
        block_align: usize,
        channels: usize,
        bits_per_sample: u16,
        is_float: bool,
    }

    struct ActiveCapture {
        client: wasapi::AudioClient,
        capture: wasapi::AudioCaptureClient,
        spec: CaptureFormatSpec,
        device_id: String,
    }

    pub struct PlatformAudioBackend {
        enumerator: Option<DeviceEnumerator>,
        active: Option<ActiveCapture>,
        sample_queue: VecDeque<u8>,
    }

    impl PlatformAudioBackend {
        pub fn new() -> Result<Self, String> {
            let _ = wasapi::initialize_mta();
            let enumerator = DeviceEnumerator::new().ok();
            Ok(Self {
                enumerator,
                active: None,
                sample_queue: VecDeque::with_capacity(32_768),
            })
        }
    }

    fn enumerate_devices(enumerator: &DeviceEnumerator, direction: Direction) -> Vec<AudioDeviceInfo> {
        let default_id = enumerator
            .get_default_device(direction)
            .ok()
            .and_then(|d| d.get_id().ok());

        let mut list = Vec::new();
        if let Ok(collection) = enumerator.get_device_collection(direction) {
            for dev_res in &collection {
                if let Ok(dev) = dev_res {
                    let Ok(id) = dev.get_id() else {
                        continue;
                    };
                    let name = dev
                        .get_friendlyname()
                        .unwrap_or_else(|_| "Audio Device".to_string());
                    let is_default = default_id.as_deref() == Some(id.as_str());
                    list.push(AudioDeviceInfo {
                        id,
                        name,
                        is_default,
                    });
                }
            }
        }
        list.sort_by(|a, b| b.is_default.cmp(&a.is_default).then_with(|| a.name.cmp(&b.name)));
        list
    }

    fn decode_sample(bytes: &[u8], bits: u16, is_float: bool) -> f32 {
        if is_float && bits == 32 && bytes.len() >= 4 {
            let v = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            if v.is_finite() { v } else { 0.0 }
        } else if !is_float && bits == 16 && bytes.len() >= 2 {
            i16::from_le_bytes([bytes[0], bytes[1]]) as f32 / 32768.0
        } else if !is_float && bits == 32 && bytes.len() >= 4 {
            i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f32 / 2_147_483_648.0
        } else {
            0.0
        }
    }

    fn decode_queue_to_stereo(
        queue: &mut VecDeque<u8>,
        spec: CaptureFormatSpec,
        out_stereo: &mut Vec<f32>,
    ) -> usize {
        let available_frames = queue.len() / spec.block_align.max(1);
        if available_frames == 0 {
            return 0;
        }

        let bytes_per_sample = (spec.bits_per_sample as usize / 8).max(1);
        out_stereo.clear();
        let mut frame_buf = [0u8; 64];
        let copy_len = spec.block_align.min(frame_buf.len());

        for _ in 0..available_frames {
            for b in &mut frame_buf[..copy_len] {
                *b = queue.pop_front().unwrap_or(0);
            }
            for _ in copy_len..spec.block_align {
                let _ = queue.pop_front();
            }

            let l = decode_sample(
                &frame_buf[0..bytes_per_sample.min(copy_len)],
                spec.bits_per_sample,
                spec.is_float,
            );
            let r = if spec.channels >= 2 && bytes_per_sample * 2 <= copy_len {
                decode_sample(
                    &frame_buf[bytes_per_sample..bytes_per_sample * 2],
                    spec.bits_per_sample,
                    spec.is_float,
                )
            } else {
                l
            };
            out_stereo.push(l);
            out_stereo.push(r);
        }

        available_frames
    }

    impl AudioBackend for PlatformAudioBackend {
        fn enumerate(&mut self) -> (Vec<AudioDeviceInfo>, Vec<AudioDeviceInfo>) {
            let Some(ref en) = self.enumerator else {
                return (Vec::new(), Vec::new());
            };
            (
                enumerate_devices(en, Direction::Render),
                enumerate_devices(en, Direction::Capture),
            )
        }

        fn open_stream(
            &mut self,
            config: &AudioSourceConfig,
            _loopback: &[AudioDeviceInfo],
            _mic: &[AudioDeviceInfo],
        ) -> Result<AudioStatus, String> {
            let Some(ref enumerator) = self.enumerator else {
                return Err("WASAPI DeviceEnumerator unavailable".to_string());
            };
            let dev_dir = match config.mode {
                AudioSourceMode::SystemLoopback => Direction::Render,
                AudioSourceMode::Microphone => Direction::Capture,
                AudioSourceMode::DemoBeat => return Err("DemoBeat uses synth".to_string()),
            };

            let device: Device = match &config.device_id {
                Some(id) if !id.is_empty() => enumerator
                    .get_device(id)
                    .or_else(|_| enumerator.get_default_device(dev_dir))
                    .map_err(|e| format!("Device not found: {e}"))?,
                _ => enumerator
                    .get_default_device(dev_dir)
                    .map_err(|e| format!("No default device: {e}"))?,
            };

            let dev_id = device.get_id().unwrap_or_default();
            let dev_name = device
                .get_friendlyname()
                .unwrap_or_else(|_| "Default Device".to_string());

            let mut audio_client = device
                .get_iaudioclient()
                .map_err(|e| format!("IAudioClient error: {e}"))?;

            let desired_format = WaveFormat::new(32, 32, SampleType::Float, 48000, 2, None);
            let mode = StreamMode::PollingShared {
                autoconvert: true,
                buffer_duration_hns: 400_000,
            };

            let spec = if audio_client
                .initialize_client(&desired_format, Direction::Capture, mode, None)
                .is_ok()
            {
                CaptureFormatSpec {
                    block_align: desired_format.get_blockalign() as usize,
                    channels: 2,
                    bits_per_sample: 32,
                    is_float: true,
                }
            } else {
                audio_client = device
                    .get_iaudioclient()
                    .map_err(|e| format!("IAudioClient fallback error: {e}"))?;
                let mix_fmt = audio_client
                    .get_mixformat()
                    .map_err(|e| format!("MixFormat error: {e}"))?;
                let native_mode = StreamMode::PollingShared {
                    autoconvert: false,
                    buffer_duration_hns: 400_000,
                };
                audio_client
                    .initialize_client(&mix_fmt, Direction::Capture, native_mode, None)
                    .map_err(|e| format!("Stream init error: {e}"))?;

                let is_float = matches!(mix_fmt.get_subformat(), Ok(SampleType::Float));
                CaptureFormatSpec {
                    block_align: (mix_fmt.get_blockalign() as usize).max(2),
                    channels: (mix_fmt.get_nchannels() as usize).max(1),
                    bits_per_sample: mix_fmt.get_bitspersample(),
                    is_float,
                }
            };

            let capture = audio_client
                .get_audiocaptureclient()
                .map_err(|e| format!("CaptureClient error: {e}"))?;
            audio_client
                .start_stream()
                .map_err(|e| format!("Stream start error: {e}"))?;

            self.active = Some(ActiveCapture {
                client: audio_client,
                capture,
                spec,
                device_id: dev_id,
            });
            self.sample_queue.clear();

            Ok(AudioStatus::Active {
                mode: config.mode,
                device: dev_name,
            })
        }

        fn has_active_stream(&self) -> bool {
            self.active.is_some()
        }

        fn close_stream(&mut self) {
            if let Some(cap) = self.active.take() {
                let _ = cap.client.stop_stream();
            }
            self.sample_queue.clear();
        }

        fn poll_stereo(&mut self, out_stereo: &mut Vec<f32>) -> Result<bool, String> {
            let Some(ref active) = self.active else {
                return Ok(false);
            };
            match active.capture.read_from_device_to_deque(&mut self.sample_queue) {
                Ok(_) => {
                    const MAX_QUEUE_BYTES: usize = 16_384;
                    if self.sample_queue.len() > MAX_QUEUE_BYTES {
                        let excess = self.sample_queue.len() - MAX_QUEUE_BYTES;
                        self.sample_queue.drain(..excess);
                    }
                    let frames = decode_queue_to_stereo(&mut self.sample_queue, active.spec, out_stereo);
                    Ok(frames > 0)
                }
                Err(err) => Err(format!("{err}")),
            }
        }

        fn default_device_changed(&mut self, mode: AudioSourceMode) -> bool {
            let (Some(en), Some(cur)) = (&self.enumerator, &self.active) else {
                return false;
            };
            let dir = match mode {
                AudioSourceMode::SystemLoopback => Direction::Render,
                AudioSourceMode::Microphone => Direction::Capture,
                AudioSourceMode::DemoBeat => return false,
            };
            if let Ok(def_dev) = en.get_default_device(dir) {
                if let Ok(def_id) = def_dev.get_id() {
                    return def_id != cur.device_id;
                }
            }
            false
        }
    }

    #[cfg(test)]
    pub fn backend_smoke_test() {
        let _ = wasapi::initialize_mta();
        let en = DeviceEnumerator::new().expect("DeviceEnumerator::new should succeed on Windows");
        let render = enumerate_devices(&en, Direction::Render);
        let capture = enumerate_devices(&en, Direction::Capture);
        println!(
            "WASAPI render devices: {}, capture devices: {}",
            render.len(),
            capture.len()
        );
    }
}

// ===========================================================================
// Linux Backend: PulseAudio / PipeWire-Pulse (System Monitor + Microphone)
// ===========================================================================
#[cfg(target_os = "linux")]
mod platform_backend {
    use super::*;
    use libpulse_binding::callbacks::ListResult;
    use libpulse_binding::context::{Context, FlagSet as ContextFlagSet, State as ContextState};
    use libpulse_binding::def::BufferAttr;
    use libpulse_binding::mainloop::standard::{IterateResult, Mainloop};
    use libpulse_binding::operation::{Operation, State as OpState};
    use libpulse_binding::sample::{Format, Spec};
    use libpulse_binding::stream::{FlagSet as StreamFlagSet, PeekResult, State as StreamState, Stream};
    use std::cell::RefCell;
    use std::rc::Rc;

    struct PulseSession {
        mainloop: Mainloop,
        context: Context,
    }

    impl Drop for PulseSession {
        fn drop(&mut self) {
            self.context.disconnect();
        }
    }

    pub struct PlatformAudioBackend {
        session: Option<PulseSession>,
        stream: Option<Stream>,
        raw_bytes: Vec<u8>,
        active_sink_default: Option<String>,
        active_source_default: Option<String>,
    }

    impl PlatformAudioBackend {
        pub fn new() -> Result<Self, String> {
            let mut backend = Self {
                session: None,
                stream: None,
                raw_bytes: Vec::with_capacity(32_768),
                active_sink_default: None,
                active_source_default: None,
            };
            let _ = backend.ensure_connected();
            Ok(backend)
        }

        fn ensure_connected(&mut self) -> Result<(), String> {
            if let Some(ref s) = self.session {
                if s.context.get_state() == ContextState::Ready {
                    return Ok(());
                }
            }
            self.stream = None;
            self.session = None;

            let mut mainloop =
                Mainloop::new().ok_or_else(|| "PulseAudio Mainloop init failed".to_string())?;
            let mut context = Context::new(&mainloop, "Visualizer v3")
                .ok_or_else(|| "PulseAudio Context init failed".to_string())?;
            context
                .connect(None, ContextFlagSet::NOFLAGS, None)
                .map_err(|e| format!("PulseAudio/PipeWire unavailable: {e}"))?;

            let start = Instant::now();
            loop {
                match context.get_state() {
                    ContextState::Ready => break,
                    ContextState::Failed | ContextState::Terminated => {
                        return Err("PulseAudio/PipeWire connection failed".to_string());
                    }
                    _ => {}
                }
                if start.elapsed() > Duration::from_millis(1500) {
                    return Err("PulseAudio/PipeWire connection timeout".to_string());
                }
                match mainloop.iterate(false) {
                    IterateResult::Success(0) => thread::sleep(Duration::from_millis(2)),
                    IterateResult::Success(_) => {}
                    IterateResult::Quit(_) | IterateResult::Err(_) => {
                        return Err("PulseAudio mainloop error".to_string());
                    }
                }
            }

            self.session = Some(PulseSession { mainloop, context });
            Ok(())
        }
    }

    fn wait_op<T: ?Sized>(mainloop: &mut Mainloop, mut op: Operation<T>, timeout: Duration) -> bool {
        let start = Instant::now();
        while op.get_state() == OpState::Running {
            if start.elapsed() >= timeout {
                op.cancel();
                return false;
            }
            match mainloop.iterate(false) {
                IterateResult::Success(0) => thread::sleep(Duration::from_millis(2)),
                IterateResult::Success(_) => {}
                IterateResult::Quit(_) | IterateResult::Err(_) => {
                    op.cancel();
                    return false;
                }
            }
        }
        true
    }

    fn query_defaults(session: &mut PulseSession) -> (Option<String>, Option<String>) {
        let res: Rc<RefCell<(Option<String>, Option<String>)>> =
            Rc::new(RefCell::new((None, None)));
        let res_cb = Rc::clone(&res);
        let op = session.context.introspect().get_server_info(move |info| {
            let mut guard = res_cb.borrow_mut();
            guard.0 = info.default_sink_name.as_ref().map(|s| s.to_string());
            guard.1 = info.default_source_name.as_ref().map(|s| s.to_string());
        });
        let _ = wait_op(&mut session.mainloop, op, Duration::from_millis(1200));
        let out = res.borrow().clone();
        out
    }

    impl AudioBackend for PlatformAudioBackend {
        fn enumerate(&mut self) -> (Vec<AudioDeviceInfo>, Vec<AudioDeviceInfo>) {
            if self.ensure_connected().is_err() {
                return (Vec::new(), Vec::new());
            }
            let Some(ref mut session) = self.session else {
                return (Vec::new(), Vec::new());
            };

            let (def_sink, def_source) = query_defaults(session);
            self.active_sink_default = def_sink.clone();
            self.active_source_default = def_source.clone();

            // 1. Sinks -> System Audio Monitor Sources
            let sinks: Rc<RefCell<Vec<AudioDeviceInfo>>> = Rc::new(RefCell::new(Vec::new()));
            let sinks_cb = Rc::clone(&sinks);
            let def_sink_cmp = def_sink.clone();
            let op_sinks = session
                .context
                .introspect()
                .get_sink_info_list(move |item| {
                    if let ListResult::Item(sink) = item {
                        if let Some(mon_name) = sink.monitor_source_name.as_ref() {
                            let sink_id = sink.name.as_deref().unwrap_or("");
                            let label = sink
                                .description
                                .as_deref()
                                .or(sink.name.as_deref())
                                .unwrap_or("Output Monitor")
                                .to_string();
                            let is_default = def_sink_cmp.as_deref() == Some(sink_id);
                            sinks_cb.borrow_mut().push(AudioDeviceInfo {
                                id: mon_name.to_string(),
                                name: label,
                                is_default,
                            });
                        }
                    }
                });
            let _ = wait_op(&mut session.mainloop, op_sinks, Duration::from_millis(1500));

            // 2. Hardware Sources (excluding monitor sources) -> Microphones
            let mics: Rc<RefCell<Vec<AudioDeviceInfo>>> = Rc::new(RefCell::new(Vec::new()));
            let mics_cb = Rc::clone(&mics);
            let def_source_cmp = def_source.clone();
            let op_sources = session
                .context
                .introspect()
                .get_source_info_list(move |item| {
                    if let ListResult::Item(src) = item {
                        if src.monitor_of_sink.is_some() {
                            return;
                        }
                        if let Some(src_name) = src.name.as_ref() {
                            let label = src
                                .description
                                .as_deref()
                                .unwrap_or(src_name.as_ref())
                                .to_string();
                            let is_default = def_source_cmp.as_deref() == Some(src_name.as_ref());
                            mics_cb.borrow_mut().push(AudioDeviceInfo {
                                id: src_name.to_string(),
                                name: label,
                                is_default,
                            });
                        }
                    }
                });
            let _ = wait_op(&mut session.mainloop, op_sources, Duration::from_millis(1500));

            let mut loopback_list = sinks.borrow().clone();
            let mut mic_list = mics.borrow().clone();
            loopback_list.sort_by(|a, b| b.is_default.cmp(&a.is_default).then_with(|| a.name.cmp(&b.name)));
            mic_list.sort_by(|a, b| b.is_default.cmp(&a.is_default).then_with(|| a.name.cmp(&b.name)));
            (loopback_list, mic_list)
        }

        fn open_stream(
            &mut self,
            config: &AudioSourceConfig,
            loopback: &[AudioDeviceInfo],
            mic: &[AudioDeviceInfo],
        ) -> Result<AudioStatus, String> {
            self.close_stream();
            self.ensure_connected()?;

            let (target_id, target_label): (Option<String>, String) = match config.mode {
                AudioSourceMode::DemoBeat => return Err("DemoBeat uses synth".to_string()),
                AudioSourceMode::SystemLoopback => {
                    if let Some(ref id) = config.device_id {
                        if !id.is_empty() {
                            let label = loopback
                                .iter()
                                .find(|d| &d.id == id)
                                .map(|d| d.name.clone())
                                .unwrap_or_else(|| id.clone());
                            (Some(id.clone()), label)
                        } else if let Some(def) = loopback.iter().find(|d| d.is_default).or_else(|| loopback.first()) {
                            (Some(def.id.clone()), def.name.clone())
                        } else {
                            (Some("@DEFAULT_MONITOR@".to_string()), "Default Monitor".to_string())
                        }
                    } else if let Some(def) = loopback.iter().find(|d| d.is_default).or_else(|| loopback.first()) {
                        (Some(def.id.clone()), def.name.clone())
                    } else {
                        (Some("@DEFAULT_MONITOR@".to_string()), "Default Monitor".to_string())
                    }
                }
                AudioSourceMode::Microphone => {
                    if let Some(ref id) = config.device_id {
                        if !id.is_empty() {
                            let label = mic
                                .iter()
                                .find(|d| &d.id == id)
                                .map(|d| d.name.clone())
                                .unwrap_or_else(|| id.clone());
                            (Some(id.clone()), label)
                        } else if let Some(def) = mic.iter().find(|d| d.is_default).or_else(|| mic.first()) {
                            (Some(def.id.clone()), def.name.clone())
                        } else {
                            (None, "Default Input".to_string())
                        }
                    } else if let Some(def) = mic.iter().find(|d| d.is_default).or_else(|| mic.first()) {
                        (Some(def.id.clone()), def.name.clone())
                    } else {
                        (None, "Default Input".to_string())
                    }
                }
            };

            let Some(ref mut session) = self.session else {
                return Err("PulseAudio session missing".to_string());
            };

            let spec = Spec {
                format: Format::F32le,
                channels: 2,
                rate: 48_000,
            };
            let mut stream = Stream::new(&mut session.context, "Visualizer v3 Audio", &spec, None)
                .ok_or_else(|| "PulseAudio Stream creation failed".to_string())?;

            let attr = BufferAttr {
                maxlength: u32::MAX,
                tlength: u32::MAX,
                prebuf: u32::MAX,
                minreq: u32::MAX,
                fragsize: 1024 * 8,
            };

            stream
                .connect_record(
                    target_id.as_deref(),
                    Some(&attr),
                    StreamFlagSet::ADJUST_LATENCY | StreamFlagSet::AUTO_TIMING_UPDATE,
                )
                .map_err(|e| format!("PulseAudio connect_record error: {e}"))?;

            let start = Instant::now();
            loop {
                match stream.get_state() {
                    StreamState::Ready => break,
                    StreamState::Failed | StreamState::Terminated => {
                        let _ = stream.disconnect();
                        return Err("PulseAudio stream failed to connect".to_string());
                    }
                    _ => {}
                }
                if start.elapsed() > Duration::from_millis(1500) {
                    let _ = stream.disconnect();
                    return Err("PulseAudio stream connect timeout".to_string());
                }
                match session.mainloop.iterate(false) {
                    IterateResult::Success(0) => thread::sleep(Duration::from_millis(2)),
                    IterateResult::Success(_) => {}
                    IterateResult::Quit(_) | IterateResult::Err(_) => {
                        let _ = stream.disconnect();
                        return Err("PulseAudio mainloop error".to_string());
                    }
                }
            }

            self.stream = Some(stream);
            self.raw_bytes.clear();

            Ok(AudioStatus::Active {
                mode: config.mode,
                device: target_label,
            })
        }

        fn has_active_stream(&self) -> bool {
            self.stream.is_some()
        }

        fn close_stream(&mut self) {
            if let Some(mut st) = self.stream.take() {
                let _ = st.disconnect();
            }
            self.raw_bytes.clear();
        }

        fn poll_stereo(&mut self, out_stereo: &mut Vec<f32>) -> Result<bool, String> {
            let (Some(ref mut session), Some(ref mut stream)) = (&mut self.session, &mut self.stream)
            else {
                return Ok(false);
            };

            for _ in 0..8 {
                match session.mainloop.iterate(false) {
                    IterateResult::Success(0) => break,
                    IterateResult::Success(_) => {}
                    IterateResult::Quit(_) | IterateResult::Err(_) => {
                        return Err("PulseAudio mainloop quit".to_string());
                    }
                }
            }

            if session.context.get_state() != ContextState::Ready {
                return Err("PulseAudio context disconnected".to_string());
            }
            if matches!(
                stream.get_state(),
                StreamState::Failed | StreamState::Terminated | StreamState::Unconnected
            ) {
                return Err("PulseAudio stream closed".to_string());
            }

            let mut read_budget = 0usize;
            while read_budget < 32_768 {
                enum Step {
                    Empty,
                    Hole,
                    Data,
                }
                let step = match stream.peek() {
                    Ok(PeekResult::Empty) => Step::Empty,
                    Ok(PeekResult::Hole(_)) => Step::Hole,
                    Ok(PeekResult::Data(bytes)) => {
                        read_budget += bytes.len();
                        self.raw_bytes.extend_from_slice(bytes);
                        Step::Data
                    }
                    Err(e) => return Err(format!("PulseAudio peek error: {e}")),
                };
                match step {
                    Step::Empty => break,
                    Step::Hole | Step::Data => {
                        if let Err(e) = stream.discard() {
                            return Err(format!("PulseAudio discard error: {e}"));
                        }
                    }
                }
            }

            const MAX_QUEUE_BYTES: usize = 16_384;
            if self.raw_bytes.len() > MAX_QUEUE_BYTES {
                let mut excess = self.raw_bytes.len() - MAX_QUEUE_BYTES;
                excess = (excess / 8) * 8;
                if excess > 0 {
                    self.raw_bytes.drain(..excess);
                }
            }

            let frames = self.raw_bytes.len() / 8;
            if frames == 0 {
                return Ok(false);
            }

            out_stereo.clear();
            let used = frames * 8;
            for chunk in self.raw_bytes[..used].chunks_exact(8) {
                let l = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                let r = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
                out_stereo.push(if l.is_finite() { l } else { 0.0 });
                out_stereo.push(if r.is_finite() { r } else { 0.0 });
            }
            self.raw_bytes.drain(..used);
            Ok(true)
        }

        fn default_device_changed(&mut self, mode: AudioSourceMode) -> bool {
            let Some(ref mut session) = self.session else {
                return false;
            };
            let (def_sink, def_source) = query_defaults(session);
            match mode {
                AudioSourceMode::SystemLoopback => {
                    def_sink.is_some() && def_sink != self.active_sink_default
                }
                AudioSourceMode::Microphone => {
                    def_source.is_some() && def_source != self.active_source_default
                }
                AudioSourceMode::DemoBeat => false,
            }
        }
    }

    #[cfg(test)]
    pub fn backend_smoke_test() {
        let mut backend = PlatformAudioBackend::new().expect("PulseAudio backend alloc");
        let (loopback, mic) = backend.enumerate();
        println!(
            "PulseAudio/PipeWire loopback devices: {}, mic devices: {}",
            loopback.len(),
            mic.len()
        );
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
mod platform_backend {
    use super::*;
    pub struct PlatformAudioBackend;
    impl PlatformAudioBackend {
        pub fn new() -> Result<Self, String> {
            Ok(Self)
        }
    }
    impl AudioBackend for PlatformAudioBackend {
        fn enumerate(&mut self) -> (Vec<AudioDeviceInfo>, Vec<AudioDeviceInfo>) {
            (Vec::new(), Vec::new())
        }
        fn open_stream(
            &mut self,
            _config: &AudioSourceConfig,
            _loopback: &[AudioDeviceInfo],
            _mic: &[AudioDeviceInfo],
        ) -> Result<AudioStatus, String> {
            Err("Unsupported platform".to_string())
        }
        fn has_active_stream(&self) -> bool {
            false
        }
        fn close_stream(&mut self) {}
        fn poll_stereo(&mut self, _out_stereo: &mut Vec<f32>) -> Result<bool, String> {
            Ok(false)
        }
        fn default_device_changed(&mut self, _mode: AudioSourceMode) -> bool {
            false
        }
    }
    #[cfg(test)]
    pub fn backend_smoke_test() {}
}

fn synthesize_demo_beat(frames: usize, demo_phase: &mut f64, out_stereo: &mut Vec<f32>) {
    out_stereo.clear();
    let beat_freq = 126.0 / 60.0;
    for i in 0..frames {
        let t = *demo_phase + i as f64 / 48_000.0;
        let beat_pos = (t * beat_freq).fract() as f32;
        let bar_beat = ((t * beat_freq).floor() as u64) % 4;

        let kick_env = (-beat_pos * 13.0).exp();
        let kick_freq = 48.0 + 110.0 * (-beat_pos * 24.0).exp();
        let kick = (2.0 * PI * kick_freq * beat_pos / beat_freq as f32).sin() * kick_env * 0.72;

        let hat_pos = (t * beat_freq * 2.0).fract() as f32;
        let hat_env = if hat_pos > 0.45 {
            (-((hat_pos - 0.45) * 40.0)).exp()
        } else {
            0.0
        };
        let noise = ((t * 19_381.0).sin() * 43_758.5453).fract() as f32 * 2.0 - 1.0;
        let hat = noise * hat_env * 0.22;

        let root = match bar_beat {
            0 => 55.0_f32,
            1 => 65.41,
            2 => 73.42,
            _ => 61.74,
        };
        let bass_sub = (2.0 * PI * root * t as f32).sin() * 0.28;
        let arp_mult = match ((t * beat_freq * 4.0) as u64) % 4 {
            0 => 4.0,
            1 => 5.0,
            2 => 6.0,
            _ => 8.0,
        };
        let synth = (2.0 * PI * root * arp_mult * t as f32).sin() * 0.16;

        let l = (kick + bass_sub + hat * 0.9 + synth).clamp(-1.0, 1.0);
        let r = (kick + bass_sub + hat * 1.1 + synth * 0.92).clamp(-1.0, 1.0);
        out_stereo.push(l);
        out_stereo.push(r);
    }
    *demo_phase = (*demo_phase + frames as f64 / 48_000.0) % 10_000.0;
}

fn audio_thread_main(
    cmd_rx: Receiver<AudioCommand>,
    shared: Arc<Mutex<SharedAudioState>>,
    dsp_params: Arc<Mutex<DspParams>>,
) {
    let mut backend = match platform_backend::PlatformAudioBackend::new() {
        Ok(b) => b,
        Err(err) => {
            if let Ok(mut s) = shared.lock() {
                s.status = AudioStatus::Error(err);
                s.is_connected = false;
            }
            return;
        }
    };

    let (mut devices_loopback, mut devices_mic) = backend.enumerate();
    if let Ok(mut s) = shared.lock() {
        s.devices_loopback = devices_loopback.clone();
        s.devices_mic = devices_mic.clone();
    }

    let mut analyzer = AudioAnalyzer::new();
    let mut config = AudioSourceConfig::default();
    let mut float_scratch: Vec<f32> = Vec::with_capacity(4096);
    let mut last_retry = Instant::now() - Duration::from_secs(5);
    let mut last_default_check = Instant::now();
    let mut last_tick = Instant::now();
    let mut demo_phase = 0.0_f64;

    loop {
        let mut force_reopen = false;
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                AudioCommand::Shutdown => {
                    backend.close_stream();
                    return;
                }
                AudioCommand::RefreshDevices => {
                    let (lb, mc) = backend.enumerate();
                    devices_loopback = lb;
                    devices_mic = mc;
                    if let Ok(mut s) = shared.lock() {
                        s.devices_loopback = devices_loopback.clone();
                        s.devices_mic = devices_mic.clone();
                    }
                }
                AudioCommand::SetSource(new_cfg) => {
                    if new_cfg != config {
                        config = new_cfg;
                        force_reopen = true;
                    }
                }
            }
        }

        let now = Instant::now();

        if !force_reopen
            && config.mode != AudioSourceMode::DemoBeat
            && config.device_id.is_none()
            && backend.has_active_stream()
            && now.duration_since(last_default_check) >= Duration::from_secs(2)
        {
            last_default_check = now;
            if backend.default_device_changed(config.mode) {
                let (lb, mc) = backend.enumerate();
                devices_loopback = lb;
                devices_mic = mc;
                if let Ok(mut s) = shared.lock() {
                    s.devices_loopback = devices_loopback.clone();
                    s.devices_mic = devices_mic.clone();
                }
                force_reopen = true;
            }
        }

        if force_reopen {
            backend.close_stream();
            last_retry = now - Duration::from_secs(5);
        }

        let dt = (now - last_tick).as_secs_f32().clamp(0.002, 0.05);
        last_tick = now;

        if config.mode == AudioSourceMode::DemoBeat {
            if backend.has_active_stream() {
                backend.close_stream();
            }
            let frames = ((dt * 48_000.0) as usize).clamp(128, 2400);
            synthesize_demo_beat(frames, &mut demo_phase, &mut float_scratch);
            analyzer.push_stereo_interleaved(&float_scratch);

            if let Ok(mut s) = shared.lock() {
                s.is_connected = true;
                s.status = AudioStatus::DemoBeat;
            }
        } else {
            if !backend.has_active_stream() && now.duration_since(last_retry) >= Duration::from_secs(1)
            {
                last_retry = now;
                let (lb, mc) = backend.enumerate();
                devices_loopback = lb;
                devices_mic = mc;
                if let Ok(mut s) = shared.lock() {
                    s.devices_loopback = devices_loopback.clone();
                    s.devices_mic = devices_mic.clone();
                }
                match backend.open_stream(&config, &devices_loopback, &devices_mic) {
                    Ok(status) => {
                        if let Ok(mut s) = shared.lock() {
                            s.is_connected = true;
                            s.status = status;
                        }
                    }
                    Err(err) => {
                        if let Ok(mut s) = shared.lock() {
                            s.is_connected = false;
                            s.status = AudioStatus::Error(err);
                        }
                    }
                }
            }

            let mut got_frames = false;
            let mut stream_dead = false;
            if backend.has_active_stream() {
                match backend.poll_stereo(&mut float_scratch) {
                    Ok(true) => {
                        got_frames = true;
                        analyzer.push_stereo_interleaved(&float_scratch);
                    }
                    Ok(false) => {}
                    Err(err) => {
                        stream_dead = true;
                        if let Ok(mut s) = shared.lock() {
                            s.is_connected = false;
                            s.status = AudioStatus::Disconnected(err);
                        }
                    }
                }
            }

            if stream_dead {
                backend.close_stream();
            } else if !got_frames {
                let silent_frames = (dt * 48_000.0) as usize;
                analyzer.push_silence(silent_frames);
            }
        }

        let params = dsp_params.lock().map(|p| *p).unwrap_or_default();
        let frame = analyzer.analyze(dt, params);
        if let Ok(mut s) = shared.lock() {
            s.latest_frame = frame;
        }

        // 12ms poll (~83 Hz) keeps CPU light on dual-core / low-end laptops
        thread::sleep(Duration::from_millis(12));
    }
}

pub fn self_test_audio() -> Result<String, String> {
    let mut engine = AudioEngine::start();

    // Wait briefly for initial device enumeration
    let init_deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Ok(s) = engine.shared.lock() {
            if !matches!(s.status, AudioStatus::Initializing) {
                break;
            }
        }
        if Instant::now() >= init_deadline {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }

    let (lb_count, mic_count, init_connected, init_status) = {
        let s = engine
            .shared
            .lock()
            .map_err(|_| "Shared audio mutex poisoned".to_string())?;
        (
            s.devices_loopback.len(),
            s.devices_mic.len(),
            s.is_connected,
            s.status.format(Language::English),
        )
    };

    #[cfg(target_os = "linux")]
    {
        let pulse_expected = std::env::var("PULSE_SERVER").is_ok()
            || std::env::var("XDG_RUNTIME_DIR")
                .map(|d| std::path::Path::new(&d).join("pulse").join("native").exists())
                .unwrap_or(false);
        if pulse_expected && lb_count == 0 {
            return Err(format!(
                "PulseAudio/PipeWire daemon detected but 0 loopback monitors enumerated (status={init_status})"
            ));
        }
        if pulse_expected && !init_connected {
            return Err(format!(
                "PulseAudio/PipeWire daemon detected but SystemLoopback failed to connect (status={init_status})"
            ));
        }
    }

    // Switch to DemoBeat and confirm non-zero live DSP output
    engine.send(AudioCommand::SetSource(AudioSourceConfig {
        mode: AudioSourceMode::DemoBeat,
        device_id: None,
    }));

    let demo_deadline = Instant::now() + Duration::from_millis(1200);
    let mut demo_rms = 0.0_f32;
    let mut demo_ok = false;
    while Instant::now() < demo_deadline {
        if let Ok(s) = engine.shared.lock() {
            demo_rms = s.latest_frame.rms;
            if s.is_connected
                && demo_rms > 0.01
                && s.latest_frame.bands.iter().all(|v| v.is_finite())
            {
                demo_ok = true;
                break;
            }
        }
        thread::sleep(Duration::from_millis(20));
    }
    if !demo_ok {
        return Err(format!("DemoBeat verification failed (rms={demo_rms:.4})"));
    }

    // Switch back to SystemLoopback to verify non-blocking stream teardown / reopen
    engine.send(AudioCommand::SetSource(AudioSourceConfig {
        mode: AudioSourceMode::SystemLoopback,
        device_id: None,
    }));
    thread::sleep(Duration::from_millis(200));

    let shut_start = Instant::now();
    engine.shutdown();
    let shut_ms = shut_start.elapsed().as_millis();
    if shut_ms > 1500 {
        return Err(format!("Audio shutdown took too long: {shut_ms}ms"));
    }

    Ok(format!(
        "Audio OK | loopback={lb_count}, mic={mic_count}, init_connected={init_connected} ({init_status}) | demo_rms={demo_rms:.3} | shutdown={shut_ms}ms"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_audio_enumeration_smoke_test() {
        platform_backend::backend_smoke_test();
    }

    #[test]
    fn demo_beat_synthesizer_produces_bounded_stereo() {
        let mut phase = 0.0_f64;
        let mut out = Vec::new();
        synthesize_demo_beat(1024, &mut phase, &mut out);
        assert_eq!(out.len(), 2048);
        assert!(out.iter().all(|v| v.is_finite() && *v >= -1.0 && *v <= 1.0));
        let peak = out.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.1, "expected audible demo signal, got peak={peak}");
    }
}
