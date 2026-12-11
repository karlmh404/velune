use velune::providers::{MusicProvider, local::LocalProvider, youtube::YouTubeProvider};

#[test]
fn local_provider_is_available() {
    assert!(LocalProvider.available());
}

#[test]
fn youtube_requires_configuration() {
    assert!(!YouTubeProvider.available());
}

#[test]
fn provider_names_are_correct() {
    assert_eq!(LocalProvider.name(), "Local music");
    assert_eq!(YouTubeProvider.name(), "YouTube Music");
}
