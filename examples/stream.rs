use std::fs;
use std::time::{Duration, Instant};
use velune::audio::Player;

fn memory() {
    if let Ok(data) = fs::read_to_string("/proc/self/smaps_rollup") {
        for line in data.lines() {
            if line.starts_with("Pss:")
                || line.starts_with("Rss:")
                || line.starts_with("Private_Dirty:")
            {
                println!("{line}");
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Before playback");
    memory();

    let player = Player::new()?;
    player.volume(0.35);

    let start = Instant::now();

    let url = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "https://www.soundhelix.com/examples/mp3/SoundHelix-Song-1.mp3".into());

    player.play_url(&url)?;

    println!("Initialized in {:?}", start.elapsed());
    println!("Duration: {:?}", player.duration());

    std::thread::sleep(Duration::from_secs(5));

    println!("\nDuring playback");
    println!("Position: {:?}", player.position());
    memory();

    println!("\nSeeking to 8 seconds");
    player.seek(Duration::from_secs(8))?;

    std::thread::sleep(Duration::from_secs(5));

    println!("Position: {:?}", player.position());
    memory();

    player.stop();

    Ok(())
}
