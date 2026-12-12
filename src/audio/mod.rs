pub mod prefetch;
pub mod prepared;
pub mod queue;
pub mod stream;
use rodio::Source;
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink};
use std::error::Error;
use std::fs::File;
use std::path::Path;
use std::time::Duration;

pub struct Player {
    _stream: OutputStream,
    sink: Sink,
    duration: std::cell::Cell<Option<Duration>>,
}

impl Player {
    pub fn new() -> Result<Self, Box<dyn Error>> {
        let stream = OutputStreamBuilder::open_default_stream()?;
        let sink = Sink::connect_new(stream.mixer());

        Ok(Self {
            _stream: stream,
            sink,
            duration: std::cell::Cell::new(None),
        })
    }

    pub fn play(&self, path: impl AsRef<Path>) -> Result<(), Box<dyn Error>> {
        let file = File::open(path)?;
        let source = Decoder::try_from(file)?;

        self.duration.set(source.total_duration());
        self.sink.clear();
        self.sink.append(source);
        self.sink.play();

        Ok(())
    }

    pub fn prepare_url(url: &str) -> Result<Decoder<prefetch::Reader>, Box<dyn Error>> {
        let started = std::time::Instant::now();
        let stream = prefetch::Reader::open(url)?;

        eprintln!(
            "[Playback] Initial buffer: {:.2}s",
            started.elapsed().as_secs_f32()
        );

        let length = stream.len();

        let source = Decoder::builder()
            .with_data(stream)
            .with_byte_len(length)
            .with_seekable(true)
            .build()?;

        eprintln!(
            "[Playback] Decoder ready: {:.2}s",
            started.elapsed().as_secs_f32()
        );

        Ok(source)
    }

    pub fn play_prepared(&self, source: Decoder<prefetch::Reader>) {
        self.duration.set(source.total_duration());
        self.sink.clear();
        self.sink.append(source);
        self.sink.play();
    }

    pub fn play_url(&self, url: &str) -> Result<(), Box<dyn Error>> {
        let source = Self::prepare_url(url)?;
        self.play_prepared(source);
        Ok(())
    }

    pub fn pause(&self) {
        self.sink.pause();
    }

    pub fn resume(&self) {
        self.sink.play();
    }

    pub fn stop(&self) {
        self.sink.stop();
    }

    pub fn volume(&self, value: f32) {
        self.sink.set_volume(value.clamp(0.0, 1.0));
    }

    pub fn duration(&self) -> Option<Duration> {
        self.duration.get()
    }

    pub fn position(&self) -> Duration {
        self.sink.get_pos()
    }

    pub fn seek(&self, position: Duration) -> Result<(), Box<dyn Error>> {
        self.sink.try_seek(position)?;
        Ok(())
    }

    pub fn is_paused(&self) -> bool {
        self.sink.is_paused()
    }

    pub fn is_empty(&self) -> bool {
        self.sink.empty()
    }

    pub fn wait(&self) {
        self.sink.sleep_until_end();
    }
}
