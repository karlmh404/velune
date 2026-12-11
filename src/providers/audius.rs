use super::{MusicProvider, Source, Track};
use crate::net::Client;
use serde::Deserialize;

const BASE: &str = "https://api.audius.co/v1";

pub struct AudiusProvider;

#[derive(Deserialize)]
struct SearchResponse {
    data: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    title: String,
    duration: Option<u64>,
    user: Artist,

    #[serde(default)]
    is_streamable: bool,

    #[serde(default)]
    is_stream_gated: bool,

    #[serde(default)]
    is_available: bool,

    access: Option<Access>,
}

#[derive(Deserialize)]
struct Artist {
    name: String,
}

#[derive(Deserialize)]
struct Access {
    stream: bool,
}

impl MusicProvider for AudiusProvider {
    fn name(&self) -> &'static str {
        "Audius"
    }

    fn available(&self) -> bool {
        true
    }
}

impl AudiusProvider {
    pub fn search(
        client: &mut Client,
        query: &str,
    ) -> Result<Vec<Track>, Box<dyn std::error::Error>> {
        let query = query.trim();

        if query.is_empty() {
            return Ok(Vec::new());
        }

        let url = format!(
            "{BASE}/tracks/search?query={}&app_name=Velune&limit=20",
            encode(query)
        );

        parse(&client.get(&url)?)
    }

    pub fn stream_url(id: &str) -> Option<String> {
        if id.is_empty() || id.len() > 64 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return None;
        }

        Some(format!("{BASE}/tracks/{id}/stream?app_name=Velune"))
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
        .data
        .into_iter()
        .filter(|item| {
            item.is_available
                && item.is_streamable
                && !item.is_stream_gated
                && item.access.as_ref().is_some_and(|a| a.stream)
        })
        .filter_map(|item| {
            let uri = AudiusProvider::stream_url(&item.id)?;

            Some(Track {
                id: item.id,
                title: item.title,
                artist: item.user.name,
                duration_secs: item.duration,
                source: Source::Audius,
                uri,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_ids() {
        assert!(AudiusProvider::stream_url("../test").is_none());
        assert!(AudiusProvider::stream_url("").is_none());
        assert!(AudiusProvider::stream_url("80mlZM9").is_some());
    }

    #[test]
    fn parses_public_tracks() {
        let body = br#"{
            "data": [{
                "id": "80mlZM9",
                "title": "Test song",
                "duration": 243,
                "user": {"name": "Test artist"},
                "is_available": true,
                "is_streamable": true,
                "is_stream_gated": false,
                "access": {"stream": true}
            }]
        }"#;

        let tracks = parse(body).unwrap();

        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].duration_secs, Some(243));
        assert_eq!(tracks[0].source, Source::Audius);
    }

    #[test]
    fn excludes_gated_tracks() {
        let body = br#"{
            "data": [{
                "id": "abc123",
                "title": "Restricted song",
                "duration": 100,
                "user": {"name": "Artist"},
                "is_available": true,
                "is_streamable": true,
                "is_stream_gated": true,
                "access": {"stream": false}
            }]
        }"#;

        assert!(parse(body).unwrap().is_empty());
    }
}
