use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::PathBuf;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub dark_mode: bool,
    pub music_folder: String,
    pub volume: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark_mode: false,
            music_folder: String::new(),
            volume: 35.0,
        }
    }
}

fn path() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|home| home.join(".config"))
        })?;

    Some(dir.join("velune/settings.json"))
}

impl Settings {
    pub fn load() -> Self {
        path()
            .and_then(|path| fs::read(path).ok())
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        let path = path().ok_or_else(|| io::Error::other("Config directory unavailable"))?;

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let data = serde_json::to_vec_pretty(self)?;
        let temp = path.with_extension("tmp");

        fs::write(&temp, data)?;
        fs::rename(temp, path)
    }
}
