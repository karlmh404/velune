use super::{MusicProvider, Source, Track};
use crate::net::Client;
use serde::Deserialize;

pub struct YouTubeProvider;

#[derive(Deserialize)]
struct SearchResponse {
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    id: VideoId,
    snippet: Snippet,
}

#[derive(Deserialize)]
struct VideoId {
    #[serde(rename = "videoId")]
    video_id: String,
}

#[derive(Deserialize)]
struct Snippet {
    title: String,

    #[serde(rename = "channelTitle")]
    channel_title: String,
}

impl MusicProvider for YouTubeProvider {
    fn name(&self) -> &'static str {
        "YouTube Music"
    }

    fn available(&self) -> bool {
        std::env::var("VELUNE_YOUTUBE_KEY").is_ok_and(|key| !key.trim().is_empty())
    }
}

impl YouTubeProvider {
    pub fn search(
        client: &mut Client,
        query: &str,
        key: &str,
    ) -> Result<Vec<Track>, Box<dyn std::error::Error>> {
        let query = query.trim();

        if query.is_empty() {
            return Ok(Vec::new());
        }

        let url = format!(
            "https://www.googleapis.com/youtube/v3/search\
            ?part=snippet&type=video&videoCategoryId=10\
            &maxResults=20&q={}&key={}",
            encode(query),
            encode(key),
        );

        let body = client.get(&url)?;
        parse(&body)
    }
}

fn encode(value: &str) -> String {
    let mut result = String::new();

    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                result.push(byte as char);
            }
            _ => {
                use std::fmt::Write;
                let _ = write!(result, "%{byte:02X}");
            }
        }
    }

    result
}

fn parse(body: &[u8]) -> Result<Vec<Track>, Box<dyn std::error::Error>> {
    let response: SearchResponse = serde_json::from_slice(body)?;

    Ok(response
        .items
        .into_iter()
        .map(|item| {
            let id = item.id.video_id;

            Track {
                uri: format!("https://music.youtube.com/watch?v={id}"),
                id,
                title: item.snippet.title,
                artist: item.snippet.channel_title,
                duration_secs: None,
                source: Source::YouTube,
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_query() {
        assert_eq!(encode("AC/DC & Queen"), "AC%2FDC%20%26%20Queen");
    }

    #[test]
    fn parse_tracks() {
        let body = br#"{
            "items": [{
                "id": {"videoId": "abc123"},
                "snippet": {
                    "title": "Test song",
                    "channelTitle": "Test artist"
                }
            }]
        }"#;

        let tracks = parse(body).unwrap();

        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].id, "abc123");
        assert_eq!(tracks[0].title, "Test song");
        assert_eq!(tracks[0].source, Source::YouTube);
    }

    #[test]
    fn empty_results() {
        assert!(parse(br#"{"items":[]}"#).unwrap().is_empty());
    }
}
