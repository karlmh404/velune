use serde::{Deserialize, Serialize};
use std::io;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Favorite {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: String,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Favorites {
    pub items: Vec<Favorite>,
}

fn storage_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));

    base.join("velune/favorites.json")
}

impl Favorites {
    pub fn load() -> Self {
        std::fs::read(storage_path())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn contains(&self, path: &str) -> bool {
        self.items.iter().any(|item| item.path == path)
    }

    pub fn toggle(&mut self, item: Favorite) -> bool {
        if let Some(index) = self.items.iter().position(|saved| saved.path == item.path) {
            self.items.remove(index);
            false
        } else {
            self.items.insert(0, item);
            true
        }
    }

    pub fn save(&self) -> io::Result<()> {
        let path = storage_path();

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let bytes = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;

        let temporary = path.with_extension("tmp");

        std::fs::write(&temporary, bytes)?;
        std::fs::rename(temporary, path)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_without_duplicates() {
        let mut favorites = Favorites::default();

        let item = Favorite {
            path: "test-track".into(),
            title: "Test".into(),
            artist: "Artist".into(),
            album: String::new(),
            duration: "3:00".into(),
        };

        assert!(favorites.toggle(item.clone()));
        assert!(favorites.contains("test-track"));
        assert!(!favorites.toggle(item));
        assert!(favorites.items.is_empty());
    }
}
