use std::error::Error;
use std::time::{Duration, Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let query = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "Kanye West".to_owned());

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;

    let start = Instant::now();

    runtime.block_on(async {
        tokio::time::timeout(
            Duration::from_secs(30),
            velune::providers::catalog::inspect(&query),
        )
        .await?
    })?;

    println!("\nCompleted in {:?}", start.elapsed());

    Ok(())
}
