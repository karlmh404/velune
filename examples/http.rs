use std::time::Instant;
use velune::net::Client;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut client = Client::new()?;

    for _ in 0..5 {
        let start = Instant::now();

        let body = client.get("https://music.youtube.com/robots.txt")?;

        println!(
            "{} bytes in {:.2} ms",
            body.len(),
            start.elapsed().as_secs_f64() * 1000.0
        );
    }

    Ok(())
}
