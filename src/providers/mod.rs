pub mod artwork;
pub mod audius;
pub mod catalog;
pub mod local;
pub mod resolver;
pub mod youtube;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Local,
    YouTube,
    Audius,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub duration_secs: Option<u64>,
    pub source: Source,
    pub uri: String,
}

pub trait MusicProvider {
    fn name(&self) -> &'static str;
    fn available(&self) -> bool;
}
