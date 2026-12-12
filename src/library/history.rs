use super::favorites::Favorite;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::PathBuf;

const MAX_HISTORY: usize = 50;

#[derive(Default, Serialize, Deserialize)]
pub struct History {
    pub items: Vec<Favorite>,
}

fn storage_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));

    base.join("velune/history.json")
}

impl History {
    pub fn load() -> Self {
        let mut history: Self = std::fs::read(storage_path())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();

        history.items.truncate(MAX_HISTORY);
        history
    }

    pub fn record(&mut self, item: Favorite) {
        self.items.retain(|saved| saved.path != item.path);
        self.items.insert(0, item);
        self.items.truncate(MAX_HISTORY);
    }

    pub fn clear(&mut self) {
        self.items.clear();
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

    fn track(id: usize) -> Favorite {
        Favorite {
            path: format!("track-{id}"),
            title: format!("Track {id}"),
            artist: "Artist".into(),
            album: String::new(),
            duration: "3:00".into(),
        }
    }

    #[test]
    fn history_is_bounded() {
        let mut history = History::default();

        for id in 0..100 {
            history.record(track(id));
        }

        assert_eq!(history.items.len(), MAX_HISTORY);
        assert_eq!(history.items[0].path, "track-99");
    }

    #[test]
    fn replay_moves_track_to_front() {
        let mut history = History::default();

        history.record(track(1));
        history.record(track(2));
        history.record(track(1));

        assert_eq!(history.items.len(), 2);
        assert_eq!(history.items[0].path, "track-1");
    }
}
