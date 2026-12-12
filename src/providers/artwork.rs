use crate::net::Client;
use std::io::Cursor;

pub struct Artwork {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub fn load(client: &mut Client, url: &str) -> Option<Artwork> {
    if !url.starts_with("https://yt3.googleusercontent.com/")
        && !url.starts_with("https://lh3.googleusercontent.com/")
        && !url.starts_with("https://i.ytimg.com/")
    {
        return None;
    }

    let bytes = client.get(url).ok()?;

    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;

    let mut limits = image::Limits::default();
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    limits.max_alloc = Some(8 * 1024 * 1024);

    reader.limits(limits);

    let image = reader.decode().ok()?.thumbnail(120, 120).into_rgba8();

    Some(Artwork {
        width: image.width(),
        height: image.height(),
        pixels: image.into_raw(),
    })
}

fn cache_folder() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(std::path::PathBuf::from)
                .map(|home| home.join(".cache"))
        })
        .map(|base| base.join("velune/artwork"))
}

fn cache_path(key: &str) -> Option<std::path::PathBuf> {
    use std::hash::{Hash, Hasher};

    let mut hash = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hash);

    Some(cache_folder()?.join(format!("{:016x}.png", hash.finish())))
}

pub fn cached(key: &str) -> Option<Artwork> {
    let path = cache_path(key)?;
    let bytes = std::fs::read(path).ok()?;

    if bytes.len() > 256 * 1024 {
        return None;
    }

    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;

    let mut limits = image::Limits::default();
    limits.max_image_width = Some(256);
    limits.max_image_height = Some(256);
    limits.max_alloc = Some(1024 * 1024);

    reader.limits(limits);

    let image = reader.decode().ok()?.into_rgba8();

    Some(Artwork {
        width: image.width(),
        height: image.height(),
        pixels: image.into_raw(),
    })
}

pub fn store(key: &str, artwork: &Artwork) {
    let Some(path) = cache_path(key) else {
        return;
    };

    let Some(folder) = path.parent() else {
        return;
    };

    if std::fs::create_dir_all(folder).is_err() {
        return;
    }

    let _ = image::save_buffer(
        &path,
        &artwork.pixels,
        artwork.width,
        artwork.height,
        image::ColorType::Rgba8,
    );

    if let Ok(entries) = std::fs::read_dir(folder) {
        let mut files = entries
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "png"))
            .collect::<Vec<_>>();

        if files.len() > 256 {
            files.sort_by_key(|entry| entry.metadata().and_then(|m| m.modified()).ok());

            let excess = files.len() - 256;

            for entry in files.into_iter().take(excess) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}
