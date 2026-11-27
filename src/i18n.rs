use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    German,
    English,
}

impl Default for Language {
    fn default() -> Self {
        Self::German
    }
}

pub struct Strings {
    pub viz_window_title: &'static str,
    pub close_visualizer: &'static str,
    pub start_visualizer: &'static str,
    pub exit_fullscreen: &'static str,
    pub enter_fullscreen: &'static str,
    pub send_to_display: &'static str,
    pub monitor_window: &'static str,
    pub monitor_fullscreen: &'static str,
    pub section_presets: &'static str,
    pub nav_all: &'static str,
    pub nav_subtle: &'static str,
    pub nav_atmospheric: &'static str,
    pub nav_party: &'static str,
    pub nav_custom: &'static str,
    pub section_audio: &'static str,
    pub audio_system: &'static str,
    pub audio_mic: &'static str,
    pub audio_demo: &'static str,
    pub default_device: &'static str,
    pub slider_sensitivity: &'static str,
    pub slider_brightness: &'static str,
    pub settings: &'static str,

    pub view_all: &'static str,
    pub view_subtle: &'static str,
    pub view_atmospheric: &'static str,
    pub view_party: &'static str,
    pub view_custom: &'static str,
    pub auto_cycle: &'static str,
    pub skip_next: &'static str,
    pub pause: &'static str,
    pub resume: &'static str,

    pub viz_mode_header: &'static str,
    pub palette_header: &'static str,
    pub fine_tuning_header: &'static str,
    pub slider_speed: &'static str,
    pub slider_reactivity: &'static str,
    pub slider_glow: &'static str,
    pub slider_trail: &'static str,
    pub slider_hue: &'static str,

    pub tab_audio: &'static str,
    pub tab_performance: &'static str,
    pub tab_display_keys: &'static str,
    pub agc_label: &'static str,
    pub bass_boost: &'static str,
    pub smoothing: &'static str,
    pub refresh_devices: &'static str,

    pub low_end_label: &'static str,
    pub render_res_header: &'static str,
    pub scale_35: &'static str,
    pub scale_50: &'static str,
    pub scale_75: &'static str,
    pub scale_100: &'static str,
    pub fps_header: &'static str,
    pub fps_vsync: &'static str,
    pub fps_60: &'static str,
    pub fps_30: &'static str,
    pub auto_filter_header: &'static str,
    pub filter_all: &'static str,
    pub filter_subtle: &'static str,
    pub filter_party: &'static str,
    pub done: &'static str,

    pub shortcuts: [(&'static str, &'static str); 4],

    pub audio_init: &'static str,
    pub audio_demo_status: &'static str,
    pub audio_active_system: &'static str,
    pub audio_active_mic: &'static str,
    pub audio_disconnected: &'static str,
    pub audio_error_prefix: &'static str,
}

const DE: Strings = Strings {
    viz_window_title: "Visualizer v3 [F = Vollbild]",
    close_visualizer: "Visualizer schließen",
    start_visualizer: "Visualizer starten",
    exit_fullscreen: "Vollbild beenden",
    enter_fullscreen: "Vollbild (F)",
    send_to_display: "Auf Beamer senden ▾",
    monitor_window: "Fenster",
    monitor_fullscreen: "Direkt Vollbild",
    section_presets: "PRESETS",
    nav_all: "Alle",
    nav_subtle: "Subtil",
    nav_atmospheric: "Stimmungsvoll",
    nav_party: "Party",
    nav_custom: "Eigener Mix",
    section_audio: "AUDIO",
    audio_system: "System",
    audio_mic: "Mikro",
    audio_demo: "Demo",
    default_device: "Standardgerät",
    slider_sensitivity: "Empfindlichkeit",
    slider_brightness: "Helligkeit",
    settings: "Einstellungen",

    view_all: "Alle Presets",
    view_subtle: "Subtil & Chill",
    view_atmospheric: "Stimmungsvoll",
    view_party: "Party & Energie",
    view_custom: "Eigener Mix",
    auto_cycle: "Auto-Wechsel",
    skip_next: "Nächstes",
    pause: "Pause",
    resume: "Weiter",

    viz_mode_header: "VISUALIZER-MODUS",
    palette_header: "FARBPALETTE (VISUALIZER)",
    fine_tuning_header: "FEINTUNING",
    slider_speed: "Geschwindigkeit",
    slider_reactivity: "Reaktivität",
    slider_glow: "Glow",
    slider_trail: "Nachleuchten",
    slider_hue: "Farbton-Shift",

    tab_audio: "Audio",
    tab_performance: "Performance",
    tab_display_keys: "Beamer & Tasten",
    agc_label: "Auto-Gain (AGC) für konstanten Party-Pegel",
    bass_boost: "Bass-Boost",
    smoothing: "Glättung",
    refresh_devices: "Audiogeräte neu einlesen",

    low_end_label: "Low-End Modus (reduziert Shader-Last für schwache PCs)",
    render_res_header: "RENDER-AUFLÖSUNG (BEAMER-FENSTER)",
    scale_35: "35% (Low-End)",
    scale_50: "50% (Spar)",
    scale_75: "75% (Optimal)",
    scale_100: "100%",
    fps_header: "BILDRATE",
    fps_vsync: "VSync",
    fps_60: "60 FPS",
    fps_30: "30 FPS (Akku)",
    auto_filter_header: "AUTO-WECHSEL FILTER",
    filter_all: "Alle",
    filter_subtle: "Nur Subtil",
    filter_party: "Nur Party",
    done: "Fertig",

    shortcuts: [
        ("F / F11 / Doppelklick", "Vollbild auf aktuellem Monitor ein/aus"),
        ("ESC", "Vollbild beenden"),
        ("Leertaste", "Pause / Weiter"),
        ("Pfeil Links / Rechts", "Preset wechseln"),
    ],

    audio_init: "Initialisiere Audio...",
    audio_demo_status: "Demo-Beat (126 BPM)",
    audio_active_system: "Aktiv: System-Audio",
    audio_active_mic: "Aktiv: Mikrofon",
    audio_disconnected: "Audio-Verbindung getrennt",
    audio_error_prefix: "Audio-Fehler",
};

const EN: Strings = Strings {
    viz_window_title: "Visualizer v3 [F = Fullscreen]",
    close_visualizer: "Close Visualizer",
    start_visualizer: "Start Visualizer",
    exit_fullscreen: "Exit Fullscreen",
    enter_fullscreen: "Fullscreen (F)",
    send_to_display: "Send to Display ▾",
    monitor_window: "Window",
    monitor_fullscreen: "Fullscreen",
    section_presets: "PRESETS",
    nav_all: "All",
    nav_subtle: "Subtle",
    nav_atmospheric: "Atmospheric",
    nav_party: "Party",
    nav_custom: "Custom Mix",
    section_audio: "AUDIO",
    audio_system: "System",
    audio_mic: "Mic",
    audio_demo: "Demo",
    default_device: "Default Device",
    slider_sensitivity: "Sensitivity",
    slider_brightness: "Brightness",
    settings: "Settings",

    view_all: "All Presets",
    view_subtle: "Subtle & Chill",
    view_atmospheric: "Atmospheric",
    view_party: "Party & Energy",
    view_custom: "Custom Mix",
    auto_cycle: "Auto-Cycle",
    skip_next: "Next",
    pause: "Pause",
    resume: "Resume",

    viz_mode_header: "VISUALIZER MODE",
    palette_header: "COLOR PALETTE (VISUALIZER)",
    fine_tuning_header: "FINE TUNING",
    slider_speed: "Speed",
    slider_reactivity: "Reactivity",
    slider_glow: "Glow",
    slider_trail: "Trail Decay",
    slider_hue: "Hue Shift",

    tab_audio: "Audio",
    tab_performance: "Performance",
    tab_display_keys: "Display & Keys",
    agc_label: "Auto-Gain (AGC) for consistent party levels",
    bass_boost: "Bass Boost",
    smoothing: "Smoothing",
    refresh_devices: "Refresh Audio Devices",

    low_end_label: "Low-End Mode (reduces shader load for older PCs)",
    render_res_header: "RENDER RESOLUTION (PROJECTOR)",
    scale_35: "35% (Low-End)",
    scale_50: "50% (Eco)",
    scale_75: "75% (Balanced)",
    scale_100: "100%",
    fps_header: "FRAME RATE",
    fps_vsync: "VSync",
    fps_60: "60 FPS",
    fps_30: "30 FPS (Battery)",
    auto_filter_header: "AUTO-CYCLE FILTER",
    filter_all: "All",
    filter_subtle: "Subtle Only",
    filter_party: "Party Only",
    done: "Done",

    shortcuts: [
        ("F / F11 / Double-Click", "Toggle fullscreen on current monitor"),
        ("ESC", "Exit fullscreen"),
        ("Spacebar", "Pause / Resume"),
        ("Left / Right Arrow", "Switch preset"),
    ],

    audio_init: "Initializing audio...",
    audio_demo_status: "Demo Beat (126 BPM)",
    audio_active_system: "Active: System Audio",
    audio_active_mic: "Active: Microphone",
    audio_disconnected: "Audio stream disconnected",
    audio_error_prefix: "Audio error",
};

pub fn tr(lang: Language) -> &'static Strings {
    match lang {
        Language::German => &DE,
        Language::English => &EN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_translations_populated_and_distinct() {
        let de = tr(Language::German);
        let en = tr(Language::English);
        assert!(!de.start_visualizer.is_empty() && !en.start_visualizer.is_empty());
        assert_ne!(de.start_visualizer, en.start_visualizer);
        assert_ne!(de.settings, en.settings);
        assert_ne!(de.refresh_devices, en.refresh_devices);
        assert_ne!(de.skip_next, de.resume);
        assert_ne!(en.skip_next, en.resume);
        for (k, d) in de.shortcuts.iter().chain(en.shortcuts.iter()) {
            assert!(!k.is_empty() && !d.is_empty());
        }
    }
}
