use velune::providers::{MusicProvider, local::LocalProvider, youtube::YouTubeProvider};

#[test]
fn local_provider_is_available() {
    assert!(LocalProvider.available());
}

#[test]
fn youtube_requires_configuration() {
    assert_eq!(
        YouTubeProvider.available(),
        std::env::var("VELUNE_YOUTUBE_KEY").is_ok_and(|key| !key.trim().is_empty())
    );
}

#[test]
fn provider_names_are_correct() {
    assert_eq!(LocalProvider.name(), "Local music");
    assert_eq!(YouTubeProvider.name(), "YouTube Music");
}
