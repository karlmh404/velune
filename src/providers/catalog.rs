use std::error::Error;
use ytmapi_rs::YtMusic;

pub async fn inspect(query: &str) -> Result<(), Box<dyn Error>> {
    let yt = YtMusic::new_unauthenticated().await?;

    println!("=== SONGS ===");

    for song in yt.search_songs(query).await?.iter().take(6) {
        println!("{song:#?}");
    }

    println!("=== ARTISTS ===");

    for artist in yt.search_artists(query).await?.iter().take(3) {
        println!("{artist:#?}");
    }

    println!("=== ALBUMS ===");

    for album in yt.search_albums(query).await?.iter().take(4) {
        println!("{album:#?}");
    }

    Ok(())
}

use ytmapi_rs::common::YoutubeID;

#[derive(Debug, Clone)]
pub struct CatalogItem {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub detail: String,
    pub artwork: String,
    pub kind: String,
}

pub async fn search(query: &str, category: i32) -> Result<Vec<CatalogItem>, Box<dyn Error>> {
    let yt = YtMusic::new_unauthenticated().await?;

    let mut results = Vec::new();

    match category {
        1 => {
            for album in yt.search_albums(query).await?.into_iter().take(24) {
                results.push(CatalogItem {
                    id: album.album_id.get_raw().to_owned(),
                    title: album.title,
                    subtitle: album.artist,
                    detail: album.year,
                    artwork: album
                        .thumbnails
                        .iter()
                        .min_by_key(|t| t.width.abs_diff(120))
                        .map(|t| t.url.clone())
                        .unwrap_or_default(),
                    kind: "album".into(),
                });
            }
        }
        2 => {
            for artist in yt.search_artists(query).await?.into_iter().take(24) {
                results.push(CatalogItem {
                    id: artist.browse_id.get_raw().to_owned(),
                    title: artist.artist,
                    subtitle: artist.subscribers.unwrap_or_default(),
                    detail: String::new(),
                    artwork: artist
                        .thumbnails
                        .iter()
                        .min_by_key(|t| t.width.abs_diff(120))
                        .map(|t| t.url.clone())
                        .unwrap_or_default(),
                    kind: "artist".into(),
                });
            }
        }
        _ => {
            for song in yt.search_songs(query).await?.into_iter().take(24) {
                results.push(CatalogItem {
                    id: song.video_id.get_raw().to_owned(),
                    title: song.title,
                    subtitle: song.artist,
                    detail: song.duration,
                    artwork: song
                        .thumbnails
                        .iter()
                        .min_by_key(|t| t.width.abs_diff(120))
                        .map(|t| t.url.clone())
                        .unwrap_or_default(),
                    kind: "song".into(),
                });
            }
        }
    }

    Ok(results)
}
