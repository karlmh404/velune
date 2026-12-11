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
    let path = std::env::args_os()
        .nth(1)
        .ok_or("Usage: play <audio file>")?;

    println!("Before playback");
    memory();

    let start = Instant::now();

    let player = Player::new()?;
    player.volume(0.35);
    player.play(path)?;

    println!("Player initialized in {:.2?}", start.elapsed());

    std::thread::sleep(Duration::from_secs(3));

    println!("\nDuring playback");
    memory();

    player.wait();

    println!("\nPlayback finished");

    Ok(())
}
