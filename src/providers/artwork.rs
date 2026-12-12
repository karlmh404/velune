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
