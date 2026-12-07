//! Settings kept in `%APPDATA%\com.sendme.app\settings.json`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Window theme. `System` follows Windows' light/dark setting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Access key phones keep. Stays the same across restarts so paired
    /// phones and home-screen icons keep working.
    pub key: String,
    pub save_root: PathBuf,
    pub port: u16,
    /// Missing in files written before M3.
    #[serde(default)]
    pub theme: Theme,
}

impl Settings {
    fn fresh(default_save_root: PathBuf) -> Self {
        Self {
            key: sendme_core::auth::new_key(),
            save_root: default_save_root,
            port: sendme_core::DEFAULT_PORT,
            theme: Theme::System,
        }
    }

    /// Read the settings file, or create it with a new key.
    pub fn load_or_create(file: &Path, default_save_root: PathBuf) -> Self {
        let loaded = std::fs::read(file).ok().and_then(|bytes| serde_json::from_slice::<Settings>(&bytes).ok());
        match loaded {
            Some(settings) if settings.key.len() == 32 => settings,
            _ => {
                let settings = Self::fresh(default_save_root);
                let _ = settings.save(file);
                settings
            }
        }
    }

    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(file, json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_from_before_the_theme_setting_still_load() {
        let dir = std::env::temp_dir().join(format!("sendme-settings-{}", std::process::id()));
        let file = dir.join("settings.json");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, r#"{"key":"0123456789abcdef0123456789abcdef","saveRoot":"D:/x","port":47820}"#).unwrap();

        let settings = Settings::load_or_create(&file, PathBuf::from("C:/default"));
        assert_eq!(settings.key, "0123456789abcdef0123456789abcdef");
        assert_eq!(settings.save_root, PathBuf::from("D:/x"));
        assert_eq!(settings.theme, Theme::System);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
