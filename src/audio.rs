use crate::dsp::{AudioAnalyzer, AudioFrame, DspParams};
use std::collections::VecDeque;
use std::f32::consts::PI;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use wasapi::{Device, DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};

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

#[derive(Clone, Debug)]
pub struct SharedAudioState {
    pub latest_frame: AudioFrame,
    pub devices_loopback: Vec<AudioDeviceInfo>,
    pub devices_mic: Vec<AudioDeviceInfo>,
    pub status_text: String,
    pub is_connected: bool,
}

impl Default for SharedAudioState {
    fn default() -> Self {
        Self {
            latest_frame: AudioFrame::default(),
            devices_loopback: Vec::new(),
            devices_mic: Vec::new(),
            status_text: "Initialisiere Audio...".to_string(),
            is_connected: false,
        }
    }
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

fn enumerate_devices(enumerator: &DeviceEnumerator, direction: Direction) -> Vec<AudioDeviceInfo> {
    let default_id = enumerator
        .get_default_device(direction)
        .ok()
        .and_then(|d| d.get_id().ok());

    let mut list = Vec::new();
    if let Ok(collection) = enumerator.get_device_collection(direction) {
        for dev_res in &collection {
            if let Ok(dev) = dev_res {
                let id = match dev.get_id() {
                    Ok(id) => id,
                    Err(_) => continue,
                };
                let name = dev
                    .get_friendlyname()
                    .unwrap_or_else(|_| "Unbekanntes Audiogerät".to_string());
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

fn update_device_lists(enumerator: &DeviceEnumerator, shared: &Arc<Mutex<SharedAudioState>>) {
    let loopback = enumerate_devices(enumerator, Direction::Render);
    let mic = enumerate_devices(enumerator, Direction::Capture);
    if let Ok(mut s) = shared.lock() {
        s.devices_loopback = loopback;
        s.devices_mic = mic;
    }
}

fn open_wasapi_client(
    enumerator: &DeviceEnumerator,
    config: &AudioSourceConfig,
) -> Result<(ActiveCapture, String), String> {
    let (dev_dir, label_prefix) = match config.mode {
        AudioSourceMode::SystemLoopback => (Direction::Render, "System-Audio"),
        AudioSourceMode::Microphone => (Direction::Capture, "Mikrofon"),
        AudioSourceMode::DemoBeat => return Err("DemoBeat uses synth".to_string()),
    };

    let device: Device = match &config.device_id {
        Some(id) if !id.is_empty() => enumerator
            .get_device(id)
            .or_else(|_| enumerator.get_default_device(dev_dir))
            .map_err(|e| format!("Gerät nicht gefunden: {e}"))?,
        _ => enumerator
            .get_default_device(dev_dir)
            .map_err(|e| format!("Kein Standard-{label_prefix}-Gerät: {e}"))?,
    };

    let dev_id = device.get_id().unwrap_or_default();
    let dev_name = device
        .get_friendlyname()
        .unwrap_or_else(|_| "Standardgerät".to_string());

    let mut audio_client = device
        .get_iaudioclient()
        .map_err(|e| format!("IAudioClient Fehler: {e}"))?;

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
        // Fallback for older drivers / mono microphones: query native mix format
        audio_client = device
            .get_iaudioclient()
            .map_err(|e| format!("IAudioClient Fallback Fehler: {e}"))?;
        let mix_fmt = audio_client
            .get_mixformat()
            .map_err(|e| format!("MixFormat Fehler: {e}"))?;
        let native_mode = StreamMode::PollingShared {
            autoconvert: false,
            buffer_duration_hns: 400_000,
        };
        audio_client
            .initialize_client(&mix_fmt, Direction::Capture, native_mode, None)
            .map_err(|e| format!("Stream-Initialisierung fehlgeschlagen: {e}"))?;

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
        .map_err(|e| format!("CaptureClient Fehler: {e}"))?;

    audio_client
        .start_stream()
        .map_err(|e| format!("Stream-Start fehlgeschlagen: {e}"))?;

    let status = format!("Aktiv: {label_prefix} ({dev_name})");
    Ok((
        ActiveCapture {
            client: audio_client,
            capture,
            spec,
            device_id: dev_id,
        },
        status,
    ))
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

        let l = decode_sample(&frame_buf[0..bytes_per_sample.min(copy_len)], spec.bits_per_sample, spec.is_float);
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

fn audio_thread_main(
    cmd_rx: Receiver<AudioCommand>,
    shared: Arc<Mutex<SharedAudioState>>,
    dsp_params: Arc<Mutex<DspParams>>,
) {
    let _ = wasapi::initialize_mta();
    let enumerator = DeviceEnumerator::new().ok();

    if let Some(ref en) = enumerator {
        update_device_lists(en, &shared);
    }

    let mut analyzer = AudioAnalyzer::new();
    let mut config = AudioSourceConfig::default();
    let mut active_stream: Option<ActiveCapture> = None;
    let mut sample_queue: VecDeque<u8> = VecDeque::with_capacity(32_768);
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
                    if let Some(cap) = active_stream.take() {
                        let _ = cap.client.stop_stream();
                    }
                    return;
                }
                AudioCommand::RefreshDevices => {
                    if let Some(ref en) = enumerator {
                        update_device_lists(en, &shared);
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

        // Detect default Windows audio device hot-swapping (HDMI Beamer / Bluetooth)
        if !force_reopen
            && config.mode != AudioSourceMode::DemoBeat
            && config.device_id.is_none()
            && now.duration_since(last_default_check) >= Duration::from_secs(2)
        {
            last_default_check = now;
            if let (Some(en), Some(cur)) = (&enumerator, &active_stream) {
                let dir = match config.mode {
                    AudioSourceMode::SystemLoopback => Direction::Render,
                    AudioSourceMode::Microphone => Direction::Capture,
                    AudioSourceMode::DemoBeat => Direction::Render,
                };
                if let Ok(def_dev) = en.get_default_device(dir) {
                    if let Ok(def_id) = def_dev.get_id() {
                        if def_id != cur.device_id {
                            update_device_lists(en, &shared);
                            force_reopen = true;
                        }
                    }
                }
            }
        }

        if force_reopen {
            if let Some(cap) = active_stream.take() {
                let _ = cap.client.stop_stream();
            }
            sample_queue.clear();
            last_retry = now - Duration::from_secs(5);
        }

        let dt = (now - last_tick).as_secs_f32().clamp(0.002, 0.05);
        last_tick = now;

        if config.mode == AudioSourceMode::DemoBeat {
            if let Some(cap) = active_stream.take() {
                let _ = cap.client.stop_stream();
            }
            let frames = ((dt * 48_000.0) as usize).clamp(128, 2400);
            float_scratch.clear();
            let beat_freq = 126.0 / 60.0;
            for i in 0..frames {
                let t = demo_phase + i as f64 / 48_000.0;
                let beat_pos = (t * beat_freq).fract() as f32;
                let bar_beat = ((t * beat_freq).floor() as u64) % 4;

                let kick_env = (-beat_pos * 13.0).exp();
                let kick_freq = 48.0 + 110.0 * (-beat_pos * 24.0).exp();
                let kick = (2.0 * PI * kick_freq * beat_pos / beat_freq as f32).sin() * kick_env * 0.72;

                let hat_pos = (t * beat_freq * 2.0).fract() as f32;
                let hat_env = if hat_pos > 0.45 { (-((hat_pos - 0.45) * 40.0)).exp() } else { 0.0 };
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
                float_scratch.push(l);
                float_scratch.push(r);
            }
            demo_phase = (demo_phase + frames as f64 / 48_000.0) % 10_000.0;
            analyzer.push_stereo_interleaved(&float_scratch);

            if let Ok(mut s) = shared.lock() {
                s.is_connected = true;
                s.status_text = "Demo-Beat (126 BPM)".to_string();
            }
        } else {
            if active_stream.is_none() && now.duration_since(last_retry) >= Duration::from_secs(1) {
                last_retry = now;
                if let Some(ref en) = enumerator {
                    match open_wasapi_client(en, &config) {
                        Ok((cap, status)) => {
                            active_stream = Some(cap);
                            if let Ok(mut s) = shared.lock() {
                                s.is_connected = true;
                                s.status_text = status;
                            }
                        }
                        Err(err) => {
                            if let Ok(mut s) = shared.lock() {
                                s.is_connected = false;
                                s.status_text = err;
                            }
                        }
                    }
                } else if let Ok(mut s) = shared.lock() {
                    s.is_connected = false;
                    s.status_text = "WASAPI DeviceEnumerator nicht verfügbar".to_string();
                }
            }

            let mut got_frames = false;
            let mut stream_dead = false;
            if let Some(ref active) = active_stream {
                match active.capture.read_from_device_to_deque(&mut sample_queue) {
                    Ok(_) => {
                        // Drop stale audio backlog on CPU stutter/sleep-wake so latency stays <100ms
                        const MAX_QUEUE_BYTES: usize = 16_384;
                        if sample_queue.len() > MAX_QUEUE_BYTES {
                            let excess = sample_queue.len() - MAX_QUEUE_BYTES;
                            sample_queue.drain(..excess);
                        }
                        if decode_queue_to_stereo(&mut sample_queue, active.spec, &mut float_scratch) > 0 {
                            got_frames = true;
                            analyzer.push_stereo_interleaved(&float_scratch);
                        }
                    }
                    Err(err) => {
                        stream_dead = true;
                        if let Ok(mut s) = shared.lock() {
                            s.is_connected = false;
                            s.status_text = format!("Audio-Verbindung getrennt: {err}");
                        }
                    }
                }
            }

            if stream_dead {
                if let Some(cap) = active_stream.take() {
                    let _ = cap.client.stop_stream();
                }
                sample_queue.clear();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasapi_enumeration_smoke_test() {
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
