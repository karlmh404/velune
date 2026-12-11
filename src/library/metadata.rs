use lofty::{
    config::ParseOptions,
    file::{AudioFile, TaggedFileExt},
    probe::Probe,
    tag::Accessor,
};
use std::io::Cursor;
use std::path::Path;

#[derive(Default, Debug, Clone)]
pub struct Metadata {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: u64,
}

pub fn read(path: &Path) -> Metadata {
    let mut result = Metadata {
        title: path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Unknown track")
            .to_owned(),
        ..Default::default()
    };

    let Ok(file) = Probe::open(path).and_then(|probe| {
        probe
            .options(ParseOptions::new().read_cover_art(false))
            .read()
    }) else {
        return result;
    };

    result.duration = file.properties().duration().as_secs();

    if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
        if let Some(title) = tag.title() {
            if !title.trim().is_empty() {
                result.title = title.into_owned();
            }
        }

        result.artist = tag
            .artist()
            .map(|value| value.into_owned())
            .unwrap_or_default();

        result.album = tag
            .album()
            .map(|value| value.into_owned())
            .unwrap_or_default();
    }

    result
}

pub struct Cover {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub fn cover(path: &Path) -> Option<Cover> {
    let file = Probe::open(path)
        .ok()?
        .options(ParseOptions::new().read_properties(false))
        .read()
        .ok()?;

    let picture = file
        .tags()
        .iter()
        .flat_map(|tag| tag.pictures())
        .find(|picture| !picture.data().is_empty())?;

    if picture.data().len() > 8 * 1024 * 1024 {
        return None;
    }

    let mut reader = image::ImageReader::new(Cursor::new(picture.data()))
        .with_guessed_format()
        .ok()?;

    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);

    reader.limits(limits);

    let image = reader.decode().ok()?.thumbnail(256, 256).into_rgba8();

    Some(Cover {
        width: image.width(),
        height: image.height(),
        pixels: image.into_raw(),
    })
}
