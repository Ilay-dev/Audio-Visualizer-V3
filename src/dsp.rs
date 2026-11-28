use rustfft::{num_complex::Complex, Fft, FftPlanner};
use std::f32::consts::PI;
use std::sync::Arc;

pub const SAMPLE_RATE: f32 = 48_000.0;
pub const FFT_SIZE: usize = 2048;
pub const NUM_BANDS: usize = 64;
pub const WAVEFORM_SIZE: usize = 128;

#[derive(Clone, Copy, Debug)]
pub struct DspParams {
    pub gain: f32,
    pub smoothing: f32,
    pub bass_boost: f32,
    pub agc_enabled: bool,
    pub mic_mode: bool,
}

impl Default for DspParams {
    fn default() -> Self {
        Self {
            gain: 1.0,
            smoothing: 0.62,
            bass_boost: 1.15,
            agc_enabled: true,
            mic_mode: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct AudioFrame {
    pub bands: [f32; NUM_BANDS],
    pub waveform: [f32; WAVEFORM_SIZE],
    pub sub_bass: f32,
    pub bass: f32,
    pub low_mid: f32,
    pub mid: f32,
    pub high_mid: f32,
    pub treble: f32,
    pub rms: f32,
    pub peak: f32,
    pub beat_pulse: f32,
    pub beat_count: f32,
    pub stereo_balance: f32,
}

impl Default for AudioFrame {
    fn default() -> Self {
        Self {
            bands: [0.0; NUM_BANDS],
            waveform: [0.0; WAVEFORM_SIZE],
            sub_bass: 0.0,
            bass: 0.0,
            low_mid: 0.0,
            mid: 0.0,
            high_mid: 0.0,
            treble: 0.0,
            rms: 0.0,
            peak: 0.0,
            beat_pulse: 0.0,
            beat_count: 0.0,
            stereo_balance: 0.0,
        }
    }
}

pub struct AudioAnalyzer {
    fft: Arc<dyn Fft<f32>>,
    hann_window: Vec<f32>,
    ring_mono: Vec<f32>,
    ring_pos: usize,
    left_energy_acc: f32,
    right_energy_acc: f32,
    energy_samples: usize,
    fft_buf: Vec<Complex<f32>>,
    magnitudes: Vec<f32>,
    prev_magnitudes: Vec<f32>,
    band_ranges: Vec<(usize, usize, f32)>,
    smoothed_bands: [f32; NUM_BANDS],
    agc_envelope: f32,
    flux_avg: f32,
    bass_avg: f32,
    beat_cooldown: f32,
    beat_pulse: f32,
    beat_count: f32,
    smoothed_energies: [f32; 6],
    smoothed_rms: f32,
    smoothed_peak: f32,
    smoothed_balance: f32,
    dc_prev_in: f32,
    dc_prev_out: f32,
    prev_mic_mode: bool,
}

impl AudioAnalyzer {
    pub fn new() -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);

        let hann_window: Vec<f32> = (0..FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE as f32 - 1.0)).cos()))
            .collect();

        // Precompute 64 logarithmically spaced bands from 28 Hz to 16,000 Hz
        let min_freq = 28.0_f32;
        let max_freq = 16_000.0_f32;
        let bin_hz = SAMPLE_RATE / FFT_SIZE as f32;
        let max_bin = FFT_SIZE / 2 - 1;
        let mut band_ranges = Vec::with_capacity(NUM_BANDS);

        for b in 0..NUM_BANDS {
            let t0 = b as f32 / NUM_BANDS as f32;
            let t1 = (b + 1) as f32 / NUM_BANDS as f32;
            let f0 = min_freq * (max_freq / min_freq).powf(t0);
            let f1 = min_freq * (max_freq / min_freq).powf(t1);
            let mut b0 = (f0 / bin_hz).floor() as usize;
            let mut b1 = (f1 / bin_hz).ceil() as usize;
            b0 = b0.clamp(1, max_bin);
            b1 = b1.clamp(b0 + 1, max_bin + 1);
            // Gentle +3 dB/octave pink-noise tilt compensation so highs stay lively
            let center_f = (f0 * f1).sqrt();
            let tilt = (center_f / 120.0).max(0.5).powf(0.28);
            band_ranges.push((b0, b1, tilt));
        }

        Self {
            fft,
            hann_window,
            ring_mono: vec![0.0; FFT_SIZE],
            ring_pos: 0,
            left_energy_acc: 0.0,
            right_energy_acc: 0.0,
            energy_samples: 0,
            fft_buf: vec![Complex::new(0.0, 0.0); FFT_SIZE],
            magnitudes: vec![0.0; FFT_SIZE / 2],
            prev_magnitudes: vec![0.0; FFT_SIZE / 2],
            band_ranges,
            smoothed_bands: [0.0; NUM_BANDS],
            agc_envelope: 0.08,
            flux_avg: 0.0,
            bass_avg: 0.0,
            beat_cooldown: 0.0,
            beat_pulse: 0.0,
            beat_count: 0.0,
            smoothed_energies: [0.0; 6],
            smoothed_rms: 0.0,
            smoothed_peak: 0.0,
            smoothed_balance: 0.0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            prev_mic_mode: false,
        }
    }

    #[inline]
    fn push_dc_blocked_mono(&mut self, mono: f32) {
        // 1-pole DC blocker (~19 Hz at 48 kHz) keeps laptop mic DC bias from blinding AGC
        const DC_R: f32 = 0.9975;
        let filtered = mono - self.dc_prev_in + DC_R * self.dc_prev_out;
        let clean = if filtered.is_finite() {
            filtered.clamp(-4.0, 4.0)
        } else {
            0.0
        };
        self.dc_prev_in = mono;
        self.dc_prev_out = clean;
        self.ring_mono[self.ring_pos] = clean;
        self.ring_pos = (self.ring_pos + 1) % FFT_SIZE;
    }

    pub fn push_stereo_interleaved(&mut self, samples: &[f32]) {
        for frame in samples.chunks_exact(2) {
            let l = if frame[0].is_finite() { frame[0] } else { 0.0 };
            let r = if frame[1].is_finite() { frame[1] } else { 0.0 };
            let mono = 0.5 * (l + r);
            self.push_dc_blocked_mono(mono);

            self.left_energy_acc += l * l;
            self.right_energy_acc += r * r;
            self.energy_samples += 1;
        }
    }

    #[allow(dead_code)]
    pub fn push_mono(&mut self, samples: &[f32]) {
        for &s in samples {
            let v = if s.is_finite() { s } else { 0.0 };
            self.push_dc_blocked_mono(v);
            self.left_energy_acc += v * v;
            self.right_energy_acc += v * v;
            self.energy_samples += 1;
        }
    }

    pub fn push_silence(&mut self, frames: usize) {
        let count = frames.min(FFT_SIZE);
        for _ in 0..count {
            self.ring_mono[self.ring_pos] = 0.0;
            self.ring_pos = (self.ring_pos + 1) % FFT_SIZE;
        }
    }

    pub fn analyze(&mut self, dt: f32, params: DspParams) -> AudioFrame {
        let dt = dt.clamp(0.001, 0.1);

        // Copy chronological ring buffer + apply Hann window + compute time-domain RMS/peak
        let mut sum_sq = 0.0_f32;
        let mut raw_peak = 0.0_f32;
        for i in 0..FFT_SIZE {
            let idx = (self.ring_pos + i) % FFT_SIZE;
            let s = self.ring_mono[idx];
            sum_sq += s * s;
            raw_peak = raw_peak.max(s.abs());
            self.fft_buf[i] = Complex::new(s * self.hann_window[i], 0.0);
        }

        let raw_rms = (sum_sq / FFT_SIZE as f32).sqrt();

        // Stereo balance
        if self.energy_samples > 0 {
            let l_rms = (self.left_energy_acc / self.energy_samples as f32).sqrt();
            let r_rms = (self.right_energy_acc / self.energy_samples as f32).sqrt();
            let total = l_rms + r_rms + 1e-6;
            let target_bal = ((r_rms - l_rms) / total).clamp(-1.0, 1.0);
            self.smoothed_balance = self.smoothed_balance * 0.85 + target_bal * 0.15;
            self.left_energy_acc = 0.0;
            self.right_energy_acc = 0.0;
            self.energy_samples = 0;
        }

        // Run FFT
        self.fft.process(&mut self.fft_buf);

        let norm_scale = 2.0 / (FFT_SIZE as f32 * 0.5);
        for i in 0..(FFT_SIZE / 2) {
            self.prev_magnitudes[i] = self.magnitudes[i];
            self.magnitudes[i] = self.fft_buf[i].norm() * norm_scale;
        }

        // Compute raw 64 log bands
        let mut raw_bands = [0.0_f32; NUM_BANDS];
        let mut band_max = 0.0_f32;
        for (b_idx, &(b0, b1, tilt)) in self.band_ranges.iter().enumerate() {
            let mut sum = 0.0_f32;
            let mut peak_bin = 0.0_f32;
            for k in b0..b1 {
                let m = self.magnitudes[k];
                sum += m;
                peak_bin = peak_bin.max(m);
            }
            let avg = sum / (b1 - b0) as f32;
            // Blend avg and peak so narrow synth lines and wide drums both register clearly
            let val = (avg * 0.55 + peak_bin * 0.45) * tilt;
            raw_bands[b_idx] = val;
            band_max = band_max.max(val);
        }

        if params.mic_mode && !self.prev_mic_mode {
            self.agc_envelope = self.agc_envelope.min(0.010);
        }
        self.prev_mic_mode = params.mic_mode;

        // Auto-Gain Control (handles both loud loopback & quiet built-in laptop microphones)
        let (agc_floor, agc_max_gain, manual_base_gain, beat_min_rms, silence_gate, release_hz) =
            if params.mic_mode {
                (0.0020_f32, 120.0_f32, 20.0_f32, 0.0003_f32, 0.00015_f32, 2.0_f32)
            } else {
                (0.035_f32, 16.0_f32, 2.2_f32, 0.002_f32, 0.0005_f32, 0.32_f32)
            };

        let agc_scale = if params.agc_enabled {
            let target_env = band_max.max(raw_rms * 1.8);
            if target_env > self.agc_envelope {
                // Fast attack
                let a = 1.0 - (-dt * 10.0).exp();
                self.agc_envelope += (target_env - self.agc_envelope) * a;
            } else {
                let r = 1.0 - (-dt * release_hz).exp();
                self.agc_envelope += (target_env.max(agc_floor) - self.agc_envelope) * r;
            }
            (0.55 / self.agc_envelope.max(agc_floor)).clamp(0.35, agc_max_gain)
        } else {
            manual_base_gain
        };

        let gate_scale = if raw_rms < silence_gate {
            (raw_rms / silence_gate).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let effective_gain = agc_scale * gate_scale * params.gain.clamp(0.1, 4.0);
        let bass_boost = params.bass_boost.clamp(0.3, 2.5);
        let smooth = params.smoothing.clamp(0.0, 0.94);

        // Apply gain, soft compression curve, bass boost, and asymmetric attack/release smoothing
        let mut shaped_bands = [0.0_f32; NUM_BANDS];
        for b in 0..NUM_BANDS {
            let mut v = raw_bands[b] * effective_gain;
            if b < 18 {
                let weight = 1.0 - (b as f32 / 18.0);
                v *= 1.0 + (bass_boost - 1.0) * weight;
            }
            // Soft log-like visual compression: keeps detail at low volume without hard clipping
            let compressed = (v * 1.45).ln_1p() / 1.35;
            let target = compressed.clamp(0.0, 1.4);

            let cur = self.smoothed_bands[b];
            let next = if target > cur {
                let attack = (1.0 - smooth * 0.55).clamp(0.35, 0.95);
                cur + (target - cur) * attack
            } else {
                let release = (1.0 - smooth * 0.88).clamp(0.06, 0.65);
                cur + (target - cur) * release
            };
            self.smoothed_bands[b] = if next.is_finite() { next.clamp(0.0, 1.4) } else { 0.0 };
            shaped_bands[b] = self.smoothed_bands[b];
        }

        // 6 Frequency energy zones
        let avg_slice = |start: usize, end: usize| -> f32 {
            let s = start.min(NUM_BANDS);
            let e = end.min(NUM_BANDS);
            if e <= s {
                return 0.0;
            }
            let sum: f32 = shaped_bands[s..e].iter().sum();
            (sum / (e - s) as f32).clamp(0.0, 1.4)
        };

        let raw_energies = [
            avg_slice(0, 6),   // sub_bass (~28..75 Hz)
            avg_slice(6, 15),  // bass (~75..220 Hz)
            avg_slice(15, 26), // low_mid (~220..650 Hz)
            avg_slice(26, 40), // mid (~650..2.2 kHz)
            avg_slice(40, 52), // high_mid (~2.2..6.5 kHz)
            avg_slice(52, 64), // treble (~6.5..16 kHz)
        ];

        for i in 0..6 {
            let target = raw_energies[i];
            let cur = self.smoothed_energies[i];
            let coeff = if target > cur { 0.65 } else { (1.0 - smooth * 0.78).clamp(0.10, 0.65) };
            self.smoothed_energies[i] = cur + (target - cur) * coeff;
        }

        // Spectral flux + low-end kick beat detection
        let mut flux = 0.0_f32;
        for k in 1..140 {
            let diff = self.magnitudes[k] - self.prev_magnitudes[k];
            if diff > 0.0 {
                flux += diff;
            }
        }
        flux *= effective_gain * 0.08;
        let low_energy = (self.smoothed_energies[0] * 0.55 + self.smoothed_energies[1] * 0.45).max(0.0);

        let avg_alpha = 1.0 - (-dt * 1.8).exp();
        self.flux_avg += (flux - self.flux_avg) * avg_alpha;
        self.bass_avg += (low_energy - self.bass_avg) * avg_alpha;

        self.beat_cooldown = (self.beat_cooldown - dt).max(0.0);
        let flux_hit = flux > (self.flux_avg * 1.55 + 0.14);
        let bass_hit = low_energy > (self.bass_avg * 1.32 + 0.18);

        if self.beat_cooldown <= 0.0 && (flux_hit || bass_hit) && raw_rms > beat_min_rms {
            self.beat_pulse = 1.0;
            self.beat_count += 1.0;
            self.beat_cooldown = 0.16;
        } else {
            self.beat_pulse *= (-dt * 8.5).exp();
        }

        // Smooth RMS & Peak
        let scaled_rms = (raw_rms * effective_gain * 1.1).clamp(0.0, 1.4);
        let scaled_peak = (raw_peak * effective_gain * 0.85).clamp(0.0, 1.4);
        self.smoothed_rms = self.smoothed_rms * 0.7 + scaled_rms * 0.3;
        self.smoothed_peak = self.smoothed_peak.max(scaled_peak) * 0.94 + scaled_peak * 0.06;

        // Zero-crossing stabilized 128-sample waveform
        let mut start_offset = 0usize;
        let search_limit = FFT_SIZE / 2;
        for i in 1..search_limit {
            let prev = self.ring_mono[(self.ring_pos + i - 1) % FFT_SIZE];
            let curr = self.ring_mono[(self.ring_pos + i) % FFT_SIZE];
            if prev < 0.0 && curr >= 0.0 {
                start_offset = i;
                break;
            }
        }

        let mut waveform = [0.0_f32; WAVEFORM_SIZE];
        let step = (FFT_SIZE / 2) / WAVEFORM_SIZE; // 8 samples per point -> ~21 ms window
        let wave_gain = (effective_gain * 0.75).clamp(0.3, 6.0);
        for i in 0..WAVEFORM_SIZE {
            let base = start_offset + i * step;
            let mut acc = 0.0_f32;
            for j in 0..step {
                acc += self.ring_mono[(self.ring_pos + base + j) % FFT_SIZE];
            }
            let s = (acc / step as f32) * wave_gain;
            waveform[i] = (s.tanh()).clamp(-1.0, 1.0);
        }

        AudioFrame {
            bands: shaped_bands,
            waveform,
            sub_bass: self.smoothed_energies[0],
            bass: self.smoothed_energies[1],
            low_mid: self.smoothed_energies[2],
            mid: self.smoothed_energies[3],
            high_mid: self.smoothed_energies[4],
            treble: self.smoothed_energies[5],
            rms: self.smoothed_rms,
            peak: self.smoothed_peak,
            beat_pulse: self.beat_pulse,
            beat_count: self.beat_count,
            stereo_balance: self.smoothed_balance,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generate_sine(freq_hz: f32, amp: f32, frames: usize) -> Vec<f32> {
        let mut out = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let t = i as f32 / SAMPLE_RATE;
            let v = (2.0 * PI * freq_hz * t).sin() * amp;
            out.push(v);
            out.push(v);
        }
        out
    }

    #[test]
    fn silence_produces_zero_without_nans() {
        let mut analyzer = AudioAnalyzer::new();
        analyzer.push_silence(FFT_SIZE);
        let frame = analyzer.analyze(1.0 / 60.0, DspParams::default());
        assert!(frame.rms < 1e-4);
        assert!(frame.bass < 1e-4);
        assert!(frame.bands.iter().all(|v| v.is_finite() && *v >= 0.0));
        assert!(frame.waveform.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn bass_sine_peaks_in_bass_and_treble_sine_peaks_in_high_mid() {
        let mut analyzer = AudioAnalyzer::new();
        let bass_sig = generate_sine(100.0, 0.5, FFT_SIZE);
        analyzer.push_stereo_interleaved(&bass_sig);
        let mut frame = analyzer.analyze(1.0 / 60.0, DspParams { agc_enabled: false, ..Default::default() });
        for _ in 0..8 {
            analyzer.push_stereo_interleaved(&bass_sig);
            frame = analyzer.analyze(1.0 / 60.0, DspParams { agc_enabled: false, ..Default::default() });
        }
        assert!(frame.bass > frame.high_mid * 3.0, "bass={} high_mid={}", frame.bass, frame.high_mid);

        let mut high_analyzer = AudioAnalyzer::new();
        let high_sig = generate_sine(4000.0, 0.5, FFT_SIZE);
        let mut high_frame = AudioFrame::default();
        for _ in 0..10 {
            high_analyzer.push_stereo_interleaved(&high_sig);
            high_frame = high_analyzer.analyze(1.0 / 60.0, DspParams { agc_enabled: false, ..Default::default() });
        }
        assert!(
            high_frame.high_mid > high_frame.bass * 3.0,
            "high_mid={} bass={}",
            high_frame.high_mid,
            high_frame.bass
        );
    }

    #[test]
    fn kick_impulse_triggers_beat_detection() {
        let mut analyzer = AudioAnalyzer::new();
        let silence = vec![0.0_f32; FFT_SIZE * 2];
        for _ in 0..4 {
            analyzer.push_stereo_interleaved(&silence);
            analyzer.analyze(1.0 / 60.0, DspParams::default());
        }
        let kick = generate_sine(65.0, 0.9, FFT_SIZE);
        analyzer.push_stereo_interleaved(&kick);
        let frame = analyzer.analyze(1.0 / 60.0, DspParams::default());
        assert!(frame.beat_count >= 1.0, "expected beat_count >= 1, got {}", frame.beat_count);
        assert!(frame.beat_pulse > 0.5, "expected beat_pulse > 0.5, got {}", frame.beat_pulse);
    }

    #[test]
    fn extreme_nan_inf_clipping_inputs_stay_finite_and_bounded() {
        let mut analyzer = AudioAnalyzer::new();
        let garbage = vec![f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 100.0, -100.0, 0.5];
        for _ in 0..400 {
            analyzer.push_stereo_interleaved(&garbage);
        }
        let frame = analyzer.analyze(1.0 / 60.0, DspParams::default());
        assert!(frame.bands.iter().all(|v| v.is_finite() && *v >= 0.0 && *v <= 1.5));
        assert!(frame.waveform.iter().all(|v| v.is_finite() && *v >= -1.0 && *v <= 1.0));
        assert!(frame.rms.is_finite() && frame.bass.is_finite() && frame.beat_pulse.is_finite());
    }

    #[test]
    fn quiet_dc_biased_microphone_signal_produces_strong_output() {
        let mut analyzer = AudioAnalyzer::new();
        let params = DspParams {
            mic_mode: true,
            ..Default::default()
        };
        let base_sig = generate_sine(180.0, 0.005, FFT_SIZE);
        let biased: Vec<f32> = base_sig.into_iter().map(|s| s + 0.03).collect();
        let mut frame = AudioFrame::default();
        for _ in 0..16 {
            analyzer.push_stereo_interleaved(&biased);
            frame = analyzer.analyze(1.0 / 60.0, params);
        }
        let max_band = frame.bands.iter().copied().fold(0.0_f32, f32::max);
        assert!(frame.rms > 0.15, "expected mic rms > 0.15, got {}", frame.rms);
        assert!(max_band > 0.25, "expected mic peak band > 0.25, got {}", max_band);
        assert!(frame.bands.iter().all(|v| v.is_finite()));
    }
}
