use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    pub language: Option<Language>,
}

pub fn config_file_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.trim().is_empty() {
                return PathBuf::from(appdata)
                    .join("Visualizer-v3")
                    .join("config.json");
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            if !profile.trim().is_empty() {
                return PathBuf::from(profile)
                    .join(".visualizer-v3")
                    .join("config.json");
            }
        }
        PathBuf::from("visualizer-v3-config.json")
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.trim().is_empty() {
                return PathBuf::from(xdg).join("visualizer-v3").join("config.json");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                return PathBuf::from(home)
                    .join(".config")
                    .join("visualizer-v3")
                    .join("config.json");
            }
        }
        PathBuf::from(".visualizer-v3-config.json")
    }
}

pub fn load_config_from(path: &Path) -> AppConfig {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return AppConfig::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_config_to(path: &Path, cfg: &AppConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config dir {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    std::fs::write(path, json)
        .map_err(|e| format!("Failed to write config {}: {e}", path.display()))
}

pub fn load_config() -> AppConfig {
    load_config_from(&config_file_path())
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    save_config_to(&config_file_path(), cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_config_triggers_setup_and_roundtrips_both_languages() {
        let dir = std::env::temp_dir().join(format!("visualizer_v3_cfg_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("config.json");

        assert_eq!(load_config_from(&path), AppConfig { language: None });

        for lang in [Language::German, Language::English] {
            let cfg = AppConfig {
                language: Some(lang),
            };
            save_config_to(&path, &cfg).expect("save_config_to should succeed");
            assert_eq!(load_config_from(&path), cfg);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
