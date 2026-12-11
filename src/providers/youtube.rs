use super::MusicProvider;

pub struct YouTubeProvider;

impl MusicProvider for YouTubeProvider {
    fn name(&self) -> &'static str {
        "YouTube Music"
    }

    fn available(&self) -> bool {
        false
    }
}
