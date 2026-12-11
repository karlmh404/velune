use super::MusicProvider;

pub struct LocalProvider;

impl MusicProvider for LocalProvider {
    fn name(&self) -> &'static str {
        "Local music"
    }

    fn available(&self) -> bool {
        true
    }
}
