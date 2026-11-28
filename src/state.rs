use crate::audio::{AudioSourceConfig, AudioSourceMode};
use crate::dsp::{AudioFrame, DspParams};
use crate::i18n::{Language, tr};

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
        self.name_for(Language::German)
    }

    pub fn name_for(self, lang: Language) -> &'static str {
        match (self, lang) {
            (Self::AuroraVeil, Language::German) => "Aurora Schleier",
            (Self::AuroraVeil, Language::English) => "Aurora Veil",
            (Self::LiquidSilk, Language::German) => "Flüssige Seide",
            (Self::LiquidSilk, Language::English) => "Liquid Silk",
            (Self::ZenHorizon, Language::German) => "Zen Horizont",
            (Self::ZenHorizon, Language::English) => "Zen Horizon",
            (Self::StarWarp, Language::German) => "Sternenwarp",
            (Self::StarWarp, Language::English) => "Star Warp",
            (Self::NeonSpectrum, Language::German) => "Neon Spektrum",
            (Self::NeonSpectrum, Language::English) => "Neon Spectrum",
            (Self::BassReactor, Language::German) => "Bass Reaktor",
            (Self::BassReactor, Language::English) => "Bass Reactor",
            (Self::CyberTunnel, Language::German) => "Cyber Tunnel",
            (Self::CyberTunnel, Language::English) => "Cyber Tunnel",
            (Self::KaleidoscopePrism, Language::German) => "Kaleidoskop Prisma",
            (Self::KaleidoscopePrism, Language::English) => "Kaleidoscope Prism",
            (Self::ClubLasers, Language::German) => "Club Laser Show",
            (Self::ClubLasers, Language::English) => "Club Laser Show",
            (Self::PlasmaStorm, Language::German) => "Plasma Gewitter",
            (Self::PlasmaStorm, Language::English) => "Plasma Storm",
            (Self::SynthwaveGrid, Language::German) => "Synthwave Grid",
            (Self::SynthwaveGrid, Language::English) => "Synthwave Grid",
            (Self::CosmicMandala, Language::German) => "Kosmos Mandala",
            (Self::CosmicMandala, Language::English) => "Cosmic Mandala",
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
    pub fn label_for(self, lang: Language) -> &'static str {
        let s = tr(lang);
        match self {
            Self::Subtle => s.view_subtle,
            Self::Atmospheric => s.view_atmospheric,
            Self::Party => s.view_party,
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
    pub fn label_for(self, lang: Language) -> &'static str {
        let s = tr(lang);
        match self {
            Self::All => s.filter_all,
            Self::SubtleOnly => s.filter_subtle,
            Self::PartyOnly => s.filter_party,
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
    pub fn label_for(self, lang: Language) -> &'static str {
        let s = tr(lang);
        match self {
            Self::Low35 => s.scale_35,
            Self::Low50 => s.scale_50,
            Self::Balanced75 => s.scale_75,
            Self::Native100 => s.scale_100,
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
    pub fn label_for(self, lang: Language) -> &'static str {
        let s = tr(lang);
        match self {
            Self::VSync => s.fps_vsync,
            Self::Cap60 => s.fps_60,
            Self::Eco30 => s.fps_30,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ColorPalette {
    pub name_de: &'static str,
    pub name_en: &'static str,
    pub bg: [f32; 3],
    pub primary: [f32; 3],
    pub secondary: [f32; 3],
    pub accent: [f32; 3],
    pub highlight: [f32; 3],
}

impl ColorPalette {
    pub fn name_for(&self, lang: Language) -> &'static str {
        match lang {
            Language::German => self.name_de,
            Language::English => self.name_en,
        }
    }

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
        name_de: "Mitternachts-Ozean",
        name_en: "Midnight Ocean",
        bg: [0.015, 0.025, 0.055],
        primary: [0.06, 0.45, 0.85],
        secondary: [0.04, 0.82, 0.88],
        accent: [0.22, 0.94, 0.78],
        highlight: [0.78, 0.96, 1.0],
    },
    ColorPalette {
        name_de: "Aurora Borealis",
        name_en: "Aurora Borealis",
        bg: [0.01, 0.03, 0.035],
        primary: [0.05, 0.78, 0.48],
        secondary: [0.08, 0.86, 0.82],
        accent: [0.56, 0.28, 0.94],
        highlight: [0.75, 1.0, 0.90],
    },
    ColorPalette {
        name_de: "Warmer Sonnenuntergang",
        name_en: "Warm Sunset",
        bg: [0.04, 0.015, 0.02],
        primary: [0.92, 0.34, 0.12],
        secondary: [0.98, 0.62, 0.16],
        accent: [0.88, 0.18, 0.48],
        highlight: [1.0, 0.90, 0.65],
    },
    ColorPalette {
        name_de: "Cyberpunk Neon",
        name_en: "Cyberpunk Neon",
        bg: [0.025, 0.01, 0.045],
        primary: [0.96, 0.12, 0.68],
        secondary: [0.08, 0.90, 0.98],
        accent: [0.58, 0.16, 0.98],
        highlight: [0.98, 0.86, 1.0],
    },
    ColorPalette {
        name_de: "Acid Rave",
        name_en: "Acid Rave",
        bg: [0.02, 0.012, 0.04],
        primary: [0.55, 0.98, 0.08],
        secondary: [0.05, 0.92, 0.86],
        accent: [0.72, 0.12, 0.98],
        highlight: [0.94, 1.0, 0.72],
    },
    ColorPalette {
        name_de: "Sonnensturm",
        name_en: "Solar Storm",
        bg: [0.035, 0.01, 0.01],
        primary: [0.92, 0.12, 0.16],
        secondary: [1.0, 0.48, 0.06],
        accent: [1.0, 0.82, 0.18],
        highlight: [1.0, 0.96, 0.85],
    },
    ColorPalette {
        name_de: "Synthwave 84",
        name_en: "Synthwave 84",
        bg: [0.03, 0.01, 0.06],
        primary: [1.0, 0.16, 0.56],
        secondary: [0.52, 0.18, 0.96],
        accent: [0.10, 0.88, 0.94],
        highlight: [1.0, 0.84, 0.32],
    },
    ColorPalette {
        name_de: "Minimal Eisweiß",
        name_en: "Minimal Ice White",
        bg: [0.01, 0.012, 0.018],
        primary: [0.35, 0.48, 0.65],
        secondary: [0.68, 0.78, 0.90],
        accent: [0.50, 0.84, 1.0],
        highlight: [0.96, 0.98, 1.0],
    },
    ColorPalette {
        name_de: "Festival Prisma",
        name_en: "Festival Prism",
        bg: [0.02, 0.015, 0.035],
        primary: [1.0, 0.20, 0.45],
        secondary: [0.10, 0.92, 0.65],
        accent: [0.22, 0.55, 1.0],
        highlight: [1.0, 0.92, 0.45],
    },
    ColorPalette {
        name_de: "Samt & Rose",
        name_en: "Velvet & Rose",
        bg: [0.03, 0.012, 0.025],
        primary: [0.88, 0.32, 0.52],
        secondary: [0.64, 0.36, 0.84],
        accent: [0.96, 0.64, 0.52],
        highlight: [1.0, 0.88, 0.92],
    },
];

#[derive(Clone, Copy, Debug)]
pub struct Preset {
    pub name_de: &'static str,
    pub name_en: &'static str,
    pub desc_de: &'static str,
    pub desc_en: &'static str,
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

impl Preset {
    pub fn name_for(&self, lang: Language) -> &'static str {
        match lang {
            Language::German => self.name_de,
            Language::English => self.name_en,
        }
    }

    pub fn desc_for(&self, lang: Language) -> &'static str {
        match lang {
            Language::German => self.desc_de,
            Language::English => self.desc_en,
        }
    }
}

pub const PRESETS: [Preset; 18] = [
    // --- SUBTIL / CHILL (5) ---
    Preset {
        name_de: "Nordlicht Lounge",
        name_en: "Aurora Lounge",
        desc_de: "Sanfte Polarlichter für entspannte Stimmung",
        desc_en: "Gentle polar lights for relaxed vibes",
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
        name_de: "Seidene Welle",
        name_en: "Silk Wave",
        desc_de: "Ruhige Oszilloskop-Linien mit edler Spiegelung",
        desc_en: "Calm oscilloscope waves with smooth reflection",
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
        name_de: "Lava Traum",
        name_en: "Lava Dream",
        desc_de: "Fließende warme Seide für den Hintergrund",
        desc_en: "Flowing warm silk suited for ambient backgrounds",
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
        name_de: "Tiefsee Drift",
        name_en: "Deep Sea Drift",
        desc_de: "Hypnotischer Ozean-Schleier im Dunkeln",
        desc_en: "Hypnotic deep ocean veil in the dark",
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
        name_de: "Samt Horizont",
        name_en: "Velvet Horizon",
        desc_de: "Weiche Rose-Wellen für Cocktail- & Chill-Abende",
        desc_en: "Soft rose waves for lounge & chill evenings",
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
        name_de: "Sternenreise",
        name_en: "Starlight Voyage",
        desc_de: "3D-Sternenfeld mit Warp-Schub bei Bass-Drops",
        desc_en: "3D starfield with warp boost on bass drops",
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
        name_de: "Irideszent Flow",
        name_en: "Iridescent Flow",
        desc_de: "Schillerndes Flüssig-Plasma mit weichen Übergängen",
        desc_en: "Shimmering liquid plasma with smooth transitions",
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
        name_de: "Kosmos Geometrie",
        name_en: "Cosmic Geometry",
        desc_de: "Rotierendes Sternen-Mandala mit harmonischen Ringen",
        desc_en: "Rotating star mandala with harmonic rings",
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
        name_de: "Midnight Drive",
        name_en: "Midnight Drive",
        desc_de: "80er Retro-Horizont mit Live-Bergpanorama",
        desc_en: "80s retro horizon with audio-reactive mountains",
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
        name_de: "Mainstage Equalizer",
        name_en: "Mainstage Equalizer",
        desc_de: "Gespiegeltes 64-Band Neon-Spektrum für die Wand",
        desc_en: "Mirrored 64-band neon spectrum built for big screens",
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
        name_de: "Bass Reaktor",
        name_en: "Bass Reactor",
        desc_de: "Pulsierender Energiekern mit Kick-Schockwellen",
        desc_en: "Pulsing energy core with kick shockwaves",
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
        name_de: "Hyper Tunnel",
        name_en: "Hyper Tunnel",
        desc_de: "Endloser 3D-Neon-Tunnel im Takt der Musik",
        desc_en: "Endless 3D neon tunnel synced to the beat",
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
        name_de: "Acid Rave Prisma",
        name_en: "Acid Rave Prism",
        desc_de: "Hypnotisches 10-fach Kaleidoskop in UV-Farben",
        desc_en: "Hypnotic 10-fold kaleidoscope in vivid UV tones",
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
        name_de: "Club Laser Arena",
        name_en: "Club Laser Arena",
        desc_de: "Volumetrische Laserstrahlen durch Club-Nebel",
        desc_en: "Volumetric laser beams slicing through club haze",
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
        name_de: "Plasma Gewitter",
        name_en: "Plasma Storm",
        desc_de: "Elektrische Energie-Orbs mit knisternden Blitzen",
        desc_en: "Electric energy orbs with crackling lightning arcs",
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
        name_de: "Festival Spektrum",
        name_en: "Festival Spectrum",
        desc_de: "Regenbogen-Equalizer mit voller Party-Leuchtkraft",
        desc_en: "Rainbow equalizer with full festival intensity",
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
        name_de: "Solar Flare Warp",
        name_en: "Solar Flare Warp",
        desc_de: "Feuriger Warp-Flug durch goldene Sternennebel",
        desc_en: "Fiery warp flight through golden star nebulae",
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
        name_de: "Neon Mandala Drop",
        name_en: "Neon Mandala Drop",
        desc_de: "Leuchtende heilige Geometrie für Electro & Techno",
        desc_en: "Glowing sacred geometry built for electro & techno",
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
    pub language: Language,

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
            language: Language::default(),
            audio_config: AudioSourceConfig {
                mode: AudioSourceMode::SystemLoopback,
                device_id: None,
            },
            dsp_params: DspParams {
                gain: 1.0,
                smoothing: 0.62,
                bass_boost: initial.bass_boost,
                agc_enabled: true,
                mic_mode: false,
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
            self.beat_time =
                (self.beat_time + dt * (self.speed + frame.bass * 1.4 * self.reactivity)) % TIME_WRAP;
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
            assert!(!preset.name_de.is_empty() && !preset.name_en.is_empty());
            assert!(!preset.desc_de.is_empty() && !preset.desc_en.is_empty());
        }
        for pal in PALETTES {
            assert!(!pal.name_de.is_empty() && !pal.name_en.is_empty());
        }
        for mode in VisualizerMode::ALL {
            assert!(!mode.name_for(Language::German).is_empty());
            assert!(!mode.name_for(Language::English).is_empty());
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
