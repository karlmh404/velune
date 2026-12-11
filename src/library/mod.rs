use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const MAX_TRACKS: usize = 20_000;

#[derive(Debug, Clone)]
pub struct Song {
    pub title: String,
    pub path: PathBuf,
}

pub fn supported(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "mp3" | "flac" | "wav" | "m4a" | "aac"
            )
        })
}

pub fn scan(root: &Path) -> io::Result<Vec<Song>> {
    let mut songs = Vec::new();
    let mut folders = vec![root.to_path_buf()];

    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)?.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };

            let path = entry.path();

            if kind.is_symlink() {
                continue;
            }

            if kind.is_dir() {
                folders.push(path);
                continue;
            }

            if !kind.is_file() || !supported(&path) {
                continue;
            }

            let Some(title) = path.file_stem().and_then(|name| name.to_str()) else {
                continue;
            };

            if path.to_str().is_none() {
                continue;
            }

            songs.push(Song {
                title: title.to_owned(),
                path,
            });

            if songs.len() >= MAX_TRACKS {
                break;
            }
        }

        if songs.len() >= MAX_TRACKS {
            break;
        }
    }

    songs.sort_unstable_by(|a, b| a.title.cmp(&b.title).then_with(|| a.path.cmp(&b.path)));

    Ok(songs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_formats() {
        assert!(supported(Path::new("song.mp3")));
        assert!(supported(Path::new("song.FLAC")));
        assert!(supported(Path::new("song.wav")));
        assert!(supported(Path::new("song.m4a")));
        assert!(!supported(Path::new("image.png")));
        assert!(!supported(Path::new("README")));
    }

    #[test]
    fn missing_folder() {
        assert!(scan(Path::new("/nonexistent-velune-library")).is_err());
    }
}
