use std::time::Instant;
use velune::{net::Client, providers::youtube::YouTubeProvider};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let query = std::env::args().skip(1).collect::<Vec<_>>().join(" ");

    let key = std::env::var("VELUNE_YOUTUBE_KEY").map_err(|_| "Missing VELUNE_YOUTUBE_KEY")?;

    let mut client = Client::new()?;
    let start = Instant::now();

    let tracks = YouTubeProvider::search(&mut client, &query, &key)?;

    for track in &tracks {
        println!("{} - {}", track.title, track.artist);
    }

    println!("\n{} results in {:.2?}", tracks.len(), start.elapsed());

    Ok(())
}
