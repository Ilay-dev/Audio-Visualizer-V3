use crate::audio::{AudioSourceConfig, AudioSourceMode};
use crate::dsp::{AudioFrame, DspParams};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum VisualizerMode {
    AuroraVeil = 0,
    LiquidSilk = 1,
    ZenHorizon = 2,
    StarWarp = 3,
    NeonSpectrum = 4,
    BassReactor = 5,
    CyberTunnel = 6,
    KaleidoscopePrism = 7,
    ClubLasers = 8,
    PlasmaStorm = 9,
    SynthwaveGrid = 10,
    CosmicMandala = 11,
}

impl VisualizerMode {
    pub const ALL: [Self; 12] = [
        Self::AuroraVeil,
        Self::LiquidSilk,
        Self::ZenHorizon,
        Self::StarWarp,
        Self::NeonSpectrum,
        Self::BassReactor,
        Self::CyberTunnel,
        Self::KaleidoscopePrism,
        Self::ClubLasers,
        Self::PlasmaStorm,
        Self::SynthwaveGrid,
        Self::CosmicMandala,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::AuroraVeil => "Aurora Schleier",
            Self::LiquidSilk => "Flüssige Seide",
            Self::ZenHorizon => "Zen Horizont",
            Self::StarWarp => "Sternenwarp",
            Self::NeonSpectrum => "Neon Spektrum",
            Self::BassReactor => "Bass Reaktor",
            Self::CyberTunnel => "Cyber Tunnel",
            Self::KaleidoscopePrism => "Kaleidoskop Prisma",
            Self::ClubLasers => "Club Laser Show",
            Self::PlasmaStorm => "Plasma Gewitter",
            Self::SynthwaveGrid => "Synthwave Grid",
            Self::CosmicMandala => "Kosmos Mandala",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetCategory {
    Subtle,
    Atmospheric,
    Party,
}

impl PresetCategory {
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Subtle => "Subtil / Chill",
            Self::Atmospheric => "Stimmungsvoll",
            Self::Party => "Party / Energie",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoCycleFilter {
    All,
    SubtleOnly,
    PartyOnly,
}

impl AutoCycleFilter {
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Alle Presets",
            Self::SubtleOnly => "Nur Subtil",
            Self::PartyOnly => "Nur Party",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderScale {
    Low35,
    Low50,
    Balanced75,
    Native100,
}

impl RenderScale {
    pub fn factor(self) -> f32 {
        match self {
            Self::Low35 => 0.35,
            Self::Low50 => 0.50,
            Self::Balanced75 => 0.75,
            Self::Native100 => 1.00,
        }
    }

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Low35 => "35% (Low-End)",
            Self::Low50 => "50% (Laptop Spar)",
            Self::Balanced75 => "75% (Optimal)",
            Self::Native100 => "100% (Nativ)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FpsMode {
    VSync,
    Cap60,
    Eco30,
}

impl FpsMode {
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::VSync => "VSync",
            Self::Cap60 => "60 FPS",
            Self::Eco30 => "30 FPS (Akku)",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ColorPalette {
    pub name: &'static str,
    pub bg: [f32; 3],
    pub primary: [f32; 3],
    pub secondary: [f32; 3],
    pub accent: [f32; 3],
    pub highlight: [f32; 3],
}

impl ColorPalette {
    pub fn as_vec4_array(&self) -> [[f32; 4]; 5] {
        [
            [self.bg[0], self.bg[1], self.bg[2], 1.0],
            [self.primary[0], self.primary[1], self.primary[2], 1.0],
            [self.secondary[0], self.secondary[1], self.secondary[2], 1.0],
            [self.accent[0], self.accent[1], self.accent[2], 1.0],
            [self.highlight[0], self.highlight[1], self.highlight[2], 1.0],
        ]
    }
}

pub const PALETTES: [ColorPalette; 10] = [
    ColorPalette {
        name: "Mitternachts-Ozean",
        bg: [0.015, 0.025, 0.055],
        primary: [0.06, 0.45, 0.85],
        secondary: [0.04, 0.82, 0.88],
        accent: [0.22, 0.94, 0.78],
        highlight: [0.78, 0.96, 1.0],
    },
    ColorPalette {
        name: "Aurora Borealis",
        bg: [0.01, 0.03, 0.035],
        primary: [0.05, 0.78, 0.48],
        secondary: [0.08, 0.86, 0.82],
        accent: [0.56, 0.28, 0.94],
        highlight: [0.75, 1.0, 0.90],
    },
    ColorPalette {
        name: "Warmer Sonnenuntergang",
        bg: [0.04, 0.015, 0.02],
        primary: [0.92, 0.34, 0.12],
        secondary: [0.98, 0.62, 0.16],
        accent: [0.88, 0.18, 0.48],
        highlight: [1.0, 0.90, 0.65],
    },
    ColorPalette {
        name: "Cyberpunk Neon",
        bg: [0.025, 0.01, 0.045],
        primary: [0.96, 0.12, 0.68],
        secondary: [0.08, 0.90, 0.98],
        accent: [0.58, 0.16, 0.98],
        highlight: [0.98, 0.86, 1.0],
    },
    ColorPalette {
        name: "Acid Rave",
        bg: [0.02, 0.012, 0.04],
        primary: [0.55, 0.98, 0.08],
        secondary: [0.05, 0.92, 0.86],
        accent: [0.72, 0.12, 0.98],
        highlight: [0.94, 1.0, 0.72],
    },
    ColorPalette {
        name: "Sonnensturm",
        bg: [0.035, 0.01, 0.01],
        primary: [0.92, 0.12, 0.16],
        secondary: [1.0, 0.48, 0.06],
        accent: [1.0, 0.82, 0.18],
        highlight: [1.0, 0.96, 0.85],
    },
    ColorPalette {
        name: "Synthwave 84",
        bg: [0.03, 0.01, 0.06],
        primary: [1.0, 0.16, 0.56],
        secondary: [0.52, 0.18, 0.96],
        accent: [0.10, 0.88, 0.94],
        highlight: [1.0, 0.84, 0.32],
    },
    ColorPalette {
        name: "Minimal Eisweiß",
        bg: [0.01, 0.012, 0.018],
        primary: [0.35, 0.48, 0.65],
        secondary: [0.68, 0.78, 0.90],
        accent: [0.50, 0.84, 1.0],
        highlight: [0.96, 0.98, 1.0],
    },
    ColorPalette {
        name: "Festival Prisma",
        bg: [0.02, 0.015, 0.035],
        primary: [1.0, 0.20, 0.45],
        secondary: [0.10, 0.92, 0.65],
        accent: [0.22, 0.55, 1.0],
        highlight: [1.0, 0.92, 0.45],
    },
    ColorPalette {
        name: "Samt & Rose",
        bg: [0.03, 0.012, 0.025],
        primary: [0.88, 0.32, 0.52],
        secondary: [0.64, 0.36, 0.84],
        accent: [0.96, 0.64, 0.52],
        highlight: [1.0, 0.88, 0.92],
    },
];

#[derive(Clone, Copy, Debug)]
pub struct Preset {
    pub name: &'static str,
    pub description: &'static str,
    pub category: PresetCategory,
    #[allow(dead_code)]
    pub energy_level: u8,
    pub mode: VisualizerMode,
    pub palette: usize,
    pub speed: f32,
    pub reactivity: f32,
    pub brightness: f32,
    pub glow: f32,
    pub trail_decay: f32,
    pub bass_boost: f32,
}

pub const PRESETS: [Preset; 18] = [
    // --- SUBTIL / CHILL (5) ---
    Preset {
        name: "Nordlicht Lounge",
        description: "Sanfte Polarlichter für entspannte Stimmung",
        category: PresetCategory::Subtle,
        energy_level: 1,
        mode: VisualizerMode::AuroraVeil,
        palette: 1,
        speed: 0.55,
        reactivity: 0.75,
        brightness: 0.88,
        glow: 0.70,
        trail_decay: 0.72,
        bass_boost: 1.0,
    },
    Preset {
        name: "Seidene Welle",
        description: "Ruhige Oszilloskop-Linien mit edler Spiegelung",
        category: PresetCategory::Subtle,
        energy_level: 1,
        mode: VisualizerMode::ZenHorizon,
        palette: 7,
        speed: 0.65,
        reactivity: 0.85,
        brightness: 0.85,
        glow: 0.65,
        trail_decay: 0.62,
        bass_boost: 1.05,
    },
    Preset {
        name: "Lava Traum",
        description: "Fließende warme Seide für den Hintergrund",
        category: PresetCategory::Subtle,
        energy_level: 1,
        mode: VisualizerMode::LiquidSilk,
        palette: 2,
        speed: 0.48,
        reactivity: 0.78,
        brightness: 0.90,
        glow: 0.72,
        trail_decay: 0.78,
        bass_boost: 1.0,
    },
    Preset {
        name: "Tiefsee Drift",
        description: "Hypnotischer Ozean-Schleier im Dunkeln",
        category: PresetCategory::Subtle,
        energy_level: 1,
        mode: VisualizerMode::AuroraVeil,
        palette: 0,
        speed: 0.50,
        reactivity: 0.80,
        brightness: 0.85,
        glow: 0.75,
        trail_decay: 0.74,
        bass_boost: 1.05,
    },
    Preset {
        name: "Samt Horizont",
        description: "Weiche Rose-Wellen für Cocktail- & Chill-Abende",
        category: PresetCategory::Subtle,
        energy_level: 1,
        mode: VisualizerMode::ZenHorizon,
        palette: 9,
        speed: 0.60,
        reactivity: 0.82,
        brightness: 0.88,
        glow: 0.72,
        trail_decay: 0.68,
        bass_boost: 1.0,
    },
    // --- STIMMUNGSVOLL / MEDIUM (4) ---
    Preset {
        name: "Sternenreise",
        description: "3D-Sternenfeld mit Warp-Schub bei Bass-Drops",
        category: PresetCategory::Atmospheric,
        energy_level: 2,
        mode: VisualizerMode::StarWarp,
        palette: 0,
        speed: 0.90,
        reactivity: 1.05,
        brightness: 1.0,
        glow: 0.95,
        trail_decay: 0.76,
        bass_boost: 1.18,
    },
    Preset {
        name: "Irideszent Flow",
        description: "Schillerndes Flüssig-Plasma mit weichen Übergängen",
        category: PresetCategory::Atmospheric,
        energy_level: 2,
        mode: VisualizerMode::LiquidSilk,
        palette: 8,
        speed: 0.82,
        reactivity: 1.05,
        brightness: 0.98,
        glow: 0.88,
        trail_decay: 0.74,
        bass_boost: 1.15,
    },
    Preset {
        name: "Kosmos Geometrie",
        description: "Rotierendes Sternen-Mandala mit harmonischen Ringen",
        category: PresetCategory::Atmospheric,
        energy_level: 2,
        mode: VisualizerMode::CosmicMandala,
        palette: 1,
        speed: 0.85,
        reactivity: 1.08,
        brightness: 1.0,
        glow: 0.95,
        trail_decay: 0.68,
        bass_boost: 1.15,
    },
    Preset {
        name: "Midnight Drive",
        description: "80er Retro-Horizont mit Live-Bergpanorama",
        category: PresetCategory::Atmospheric,
        energy_level: 2,
        mode: VisualizerMode::SynthwaveGrid,
        palette: 6,
        speed: 0.95,
        reactivity: 1.05,
        brightness: 1.02,
        glow: 0.92,
        trail_decay: 0.52,
        bass_boost: 1.20,
    },
    // --- PARTY / ENERGIE (9) ---
    Preset {
        name: "Mainstage Equalizer",
        description: "Gespiegeltes 64-Band Neon-Spektrum für die Wand",
        category: PresetCategory::Party,
        energy_level: 3,
        mode: VisualizerMode::NeonSpectrum,
        palette: 3,
        speed: 1.15,
        reactivity: 1.28,
        brightness: 1.10,
        glow: 1.18,
        trail_decay: 0.58,
        bass_boost: 1.30,
    },
    Preset {
        name: "Bass Reaktor",
        description: "Pulsierender Energiekern mit Kick-Schockwellen",
        category: PresetCategory::Party,
        energy_level: 3,
        mode: VisualizerMode::BassReactor,
        palette: 5,
        speed: 1.15,
        reactivity: 1.32,
        brightness: 1.12,
        glow: 1.22,
        trail_decay: 0.64,
        bass_boost: 1.38,
    },
    Preset {
        name: "Hyper Tunnel",
        description: "Endloser 3D-Neon-Tunnel im Takt der Musik",
        category: PresetCategory::Party,
        energy_level: 3,
        mode: VisualizerMode::CyberTunnel,
        palette: 3,
        speed: 1.28,
        reactivity: 1.30,
        brightness: 1.10,
        glow: 1.15,
        trail_decay: 0.68,
        bass_boost: 1.32,
    },
    Preset {
        name: "Acid Rave Prisma",
        description: "Hypnotisches 10-fach Kaleidoskop in UV-Farben",
        category: PresetCategory::Party,
        energy_level: 3,
        mode: VisualizerMode::KaleidoscopePrism,
        palette: 4,
        speed: 1.22,
        reactivity: 1.32,
        brightness: 1.10,
        glow: 1.20,
        trail_decay: 0.66,
        bass_boost: 1.28,
    },
    Preset {
        name: "Club Laser Arena",
        description: "Volumetrische Laserstrahlen durch Club-Nebel",
        category: PresetCategory::Party,
        energy_level: 3,
        mode: VisualizerMode::ClubLasers,
        palette: 4,
        speed: 1.30,
        reactivity: 1.35,
        brightness: 1.12,
        glow: 1.25,
        trail_decay: 0.62,
        bass_boost: 1.30,
    },
    Preset {
        name: "Plasma Gewitter",
        description: "Elektrische Energie-Orbs mit knisternden Blitzen",
        category: PresetCategory::Party,
        energy_level: 3,
        mode: VisualizerMode::PlasmaStorm,
        palette: 8,
        speed: 1.20,
        reactivity: 1.30,
        brightness: 1.10,
        glow: 1.22,
        trail_decay: 0.66,
        bass_boost: 1.28,
    },
    Preset {
        name: "Festival Spektrum",
        description: "Regenbogen-Equalizer mit voller Party-Leuchtkraft",
        category: PresetCategory::Party,
        energy_level: 3,
        mode: VisualizerMode::NeonSpectrum,
        palette: 8,
        speed: 1.18,
        reactivity: 1.30,
        brightness: 1.12,
        glow: 1.20,
        trail_decay: 0.56,
        bass_boost: 1.32,
    },
    Preset {
        name: "Solar Flare Warp",
        description: "Feuriger Warp-Flug durch goldene Sternennebel",
        category: PresetCategory::Party,
        energy_level: 3,
        mode: VisualizerMode::StarWarp,
        palette: 5,
        speed: 1.35,
        reactivity: 1.35,
        brightness: 1.12,
        glow: 1.18,
        trail_decay: 0.74,
        bass_boost: 1.35,
    },
    Preset {
        name: "Neon Mandala Drop",
        description: "Leuchtende heilige Geometrie für Electro & Techno",
        category: PresetCategory::Party,
        energy_level: 3,
        mode: VisualizerMode::CosmicMandala,
        palette: 6,
        speed: 1.25,
        reactivity: 1.32,
        brightness: 1.10,
        glow: 1.20,
        trail_decay: 0.64,
        bass_boost: 1.30,
    },
];

pub struct AppState {
    // Audio settings
    pub audio_config: AudioSourceConfig,
    pub dsp_params: DspParams,

    // Active visual state + crossfade
    pub selected_preset: Option<usize>,
    pub active_mode: VisualizerMode,
    pub prev_mode: VisualizerMode,
    pub active_palette: usize,
    pub prev_palette: usize,
    pub transition: f32,

    // Visual tuning
    pub speed: f32,
    pub reactivity: f32,
    pub brightness: f32,
    pub glow: f32,
    pub trail_decay: f32,
    pub hue_shift: f32,

    // Show / Party controls
    pub auto_cycle_enabled: bool,
    pub auto_cycle_interval_secs: f32,
    pub auto_cycle_filter: AutoCycleFilter,
    pub auto_cycle_timer: f32,
    pub paused: bool,

    // Laptop / Low-End performance settings
    pub render_scale: RenderScale,
    pub fps_mode: FpsMode,
    pub low_end_mode: bool,

    // Runtime timing & telemetry
    pub viz_time: f32,
    pub beat_time: f32,
    pub fps_estimate: f32,
    pub last_audio_frame: AudioFrame,
}

impl Default for AppState {
    fn default() -> Self {
        let initial = PRESETS[9]; // Mainstage Equalizer default
        Self {
            audio_config: AudioSourceConfig {
                mode: AudioSourceMode::SystemLoopback,
                device_id: None,
            },
            dsp_params: DspParams {
                gain: 1.0,
                smoothing: 0.62,
                bass_boost: initial.bass_boost,
                agc_enabled: true,
            },
            selected_preset: Some(9),
            active_mode: initial.mode,
            prev_mode: initial.mode,
            active_palette: initial.palette,
            prev_palette: initial.palette,
            transition: 1.0,
            speed: initial.speed,
            reactivity: initial.reactivity,
            brightness: initial.brightness,
            glow: initial.glow,
            trail_decay: initial.trail_decay,
            hue_shift: 0.0,
            auto_cycle_enabled: false,
            auto_cycle_interval_secs: 45.0,
            auto_cycle_filter: AutoCycleFilter::All,
            auto_cycle_timer: 0.0,
            paused: false,
            render_scale: RenderScale::Balanced75,
            fps_mode: FpsMode::VSync,
            low_end_mode: false,
            viz_time: 0.0,
            beat_time: 0.0,
            fps_estimate: 60.0,
            last_audio_frame: AudioFrame::default(),
        }
    }
}

impl AppState {
    pub fn apply_preset(&mut self, index: usize) {
        let Some(p) = PRESETS.get(index) else {
            return;
        };
        if self.active_mode != p.mode || self.active_palette != p.palette {
            self.prev_mode = self.active_mode;
            self.prev_palette = self.active_palette;
            self.transition = 0.0;
        }
        self.selected_preset = Some(index);
        self.active_mode = p.mode;
        self.active_palette = p.palette;
        self.speed = p.speed;
        self.reactivity = p.reactivity;
        self.brightness = p.brightness;
        self.glow = p.glow;
        self.trail_decay = p.trail_decay;
        self.dsp_params.bass_boost = p.bass_boost;
        self.auto_cycle_timer = 0.0;
    }

    pub fn set_mode(&mut self, mode: VisualizerMode) {
        if self.active_mode != mode {
            self.prev_mode = self.active_mode;
            self.prev_palette = self.active_palette;
            self.active_mode = mode;
            self.transition = 0.0;
        }
        self.selected_preset = None;
    }

    pub fn set_palette(&mut self, palette_idx: usize) {
        let clamped = palette_idx.min(PALETTES.len() - 1);
        if self.active_palette != clamped {
            self.prev_mode = self.active_mode;
            self.prev_palette = self.active_palette;
            self.active_palette = clamped;
            self.transition = 0.0;
        }
        self.selected_preset = None;
    }

    pub fn step_preset(&mut self, delta: isize) {
        let candidates = self.filtered_cycle_indices();
        if candidates.is_empty() {
            return;
        }
        let next_idx = match self
            .selected_preset
            .and_then(|cur| candidates.iter().position(|&idx| idx == cur))
        {
            Some(pos) => {
                let len = candidates.len() as isize;
                let next = (pos as isize + delta).rem_euclid(len) as usize;
                candidates[next]
            }
            None => candidates[0],
        };
        self.apply_preset(next_idx);
    }

    fn filtered_cycle_indices(&self) -> Vec<usize> {
        PRESETS
            .iter()
            .enumerate()
            .filter(|(_, p)| match self.auto_cycle_filter {
                AutoCycleFilter::All => true,
                AutoCycleFilter::SubtleOnly => p.category == PresetCategory::Subtle,
                AutoCycleFilter::PartyOnly => p.category == PresetCategory::Party,
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn tick(&mut self, dt: f32, frame: &AudioFrame) {
        let dt = dt.clamp(0.0005, 0.1);
        self.last_audio_frame = frame.clone();

        if !self.paused {
            const TIME_WRAP: f32 = 1024.0 * std::f32::consts::TAU;
            self.viz_time = (self.viz_time + dt * self.speed) % TIME_WRAP;
            self.beat_time = (self.beat_time + dt * (self.speed + frame.bass * 1.4 * self.reactivity)) % TIME_WRAP;
        }

        if self.transition < 1.0 {
            self.transition = (self.transition + dt / 1.15).min(1.0);
        }

        if self.auto_cycle_enabled && !self.paused {
            self.auto_cycle_timer += dt;
            if self.auto_cycle_timer >= self.auto_cycle_interval_secs {
                self.auto_cycle_timer = 0.0;
                self.step_preset(1);
            }
        }
    }

    pub fn smooth_transition(&self) -> f32 {
        let t = self.transition.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_and_palettes_are_valid() {
        assert_eq!(PRESETS.len(), 18);
        assert_eq!(PALETTES.len(), 10);
        for preset in PRESETS {
            assert!(preset.palette < PALETTES.len());
            assert!((1..=3).contains(&preset.energy_level));
            assert!(preset.speed > 0.0 && preset.brightness > 0.0);
        }
    }

    #[test]
    fn long_session_time_wrap_stays_bounded() {
        let mut s = AppState::default();
        let f = AudioFrame::default();
        for _ in 0..150_000 {
            s.tick(0.05, &f);
        }
        assert!(s.viz_time.is_finite() && s.viz_time >= 0.0 && s.viz_time < 7000.0);
        assert!(s.beat_time.is_finite() && s.beat_time >= 0.0 && s.beat_time < 7000.0);
    }
}
