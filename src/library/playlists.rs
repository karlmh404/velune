use super::favorites::Favorite;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub name: String,
    pub tracks: Vec<Favorite>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Playlists {
    pub items: Vec<Playlist>,
}

fn path() -> io::Result<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|home| home.join(".config"))
        })
        .ok_or_else(|| io::Error::other("Config unavailable"))?;

    Ok(base.join("velune/playlists.json"))
}

impl Playlists {
    pub fn load() -> Self {
        path()
            .ok()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    pub fn create(&mut self, name: &str) -> bool {
        let name = name.trim();

        if name.is_empty()
            || name.chars().count() > 80
            || self.items.iter().any(|p| p.name.eq_ignore_ascii_case(name))
        {
            return false;
        }

        self.items.push(Playlist {
            name: name.into(),
            tracks: Vec::new(),
        });

        true
    }

    pub fn add(&mut self, index: usize, track: Favorite) -> bool {
        let Some(playlist) = self.items.get_mut(index) else {
            return false;
        };

        if playlist.tracks.iter().any(|t| t.path == track.path) {
            return false;
        }

        playlist.tracks.push(track);
        true
    }

    pub fn remove(&mut self, index: usize, track: usize) -> bool {
        let Some(playlist) = self.items.get_mut(index) else {
            return false;
        };

        if track >= playlist.tracks.len() {
            return false;
        }

        playlist.tracks.remove(track);
        true
    }

    pub fn save(&self) -> io::Result<()> {
        let path = path()?;

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let temporary = path.with_extension("tmp");

        std::fs::write(&temporary, serde_json::to_vec_pretty(self)?)?;

        std::fs::rename(temporary, path)
    }
}
