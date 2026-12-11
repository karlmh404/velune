use super::stream::Stream;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, SyncSender};

const CHUNK: usize = 512 * 1024;

type Chunk = (u64, io::Result<Vec<u8>>);

pub struct Reader {
    requests: SyncSender<u64>,
    responses: Mutex<Receiver<Chunk>>,
    pending: Option<u64>,
    buffer: Vec<u8>,
    start: u64,
    position: u64,
    length: u64,
}

impl Reader {
    pub fn open(url: &str) -> io::Result<Self> {
        let mut stream = Stream::open(url)?;
        let length = stream.len();

        let (requests, jobs) = mpsc::sync_channel::<u64>(1);
        let (results, responses) = mpsc::sync_channel::<Chunk>(1);

        std::thread::spawn(move || {
            while let Ok(offset) = jobs.recv() {
                let result = (|| {
                    stream.seek(SeekFrom::Start(offset))?;

                    let size = CHUNK.min(length.saturating_sub(offset) as usize);

                    let mut data = vec![0; size];
                    stream.read_exact(&mut data)?;

                    Ok(data)
                })();

                if results.send((offset, result)).is_err() {
                    break;
                }
            }
        });

        let mut reader = Self {
            requests,
            responses: Mutex::new(responses),
            pending: None,
            buffer: Vec::new(),
            start: 0,
            position: 0,
            length,
        };

        reader.request(0)?;

        Ok(reader)
    }

    pub fn len(&self) -> u64 {
        self.length
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    fn request(&mut self, offset: u64) -> io::Result<()> {
        if offset < self.length && self.pending.is_none() {
            self.requests.send(offset).map_err(io::Error::other)?;

            self.pending = Some(offset);
        }

        Ok(())
    }

    fn fill(&mut self) -> io::Result<()> {
        let offset = self.position / CHUNK as u64 * CHUNK as u64;

        if self.pending.is_some() && self.pending != Some(offset) {
            let _discarded = self
                .responses
                .get_mut()
                .map_err(|_| io::Error::other("Stream receiver unavailable"))?
                .recv()
                .map_err(io::Error::other)?;

            self.pending = None;
        }

        self.request(offset)?;

        let (start, data) = self
            .responses
            .get_mut()
            .map_err(|_| io::Error::other("Stream receiver unavailable"))?
            .recv()
            .map_err(io::Error::other)?;

        self.pending = None;
        self.buffer = data?;
        self.start = start;

        self.request(start + self.buffer.len() as u64)?;

        Ok(())
    }
}

impl Read for Reader {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() || self.position >= self.length {
            return Ok(0);
        }

        if self.position < self.start || self.position >= self.start + self.buffer.len() as u64 {
            self.fill()?;
        }

        let offset = (self.position - self.start) as usize;
        let count = output.len().min(self.buffer.len() - offset);

        output[..count].copy_from_slice(&self.buffer[offset..offset + count]);

        self.position += count as u64;

        Ok(count)
    }
}

impl Seek for Reader {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        self.position = match from {
            SeekFrom::Start(value) => Some(value),
            SeekFrom::Current(value) => self.position.checked_add_signed(value),
            SeekFrom::End(value) => self.length.checked_add_signed(value),
        }
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Invalid seek"))?;

        Ok(self.position)
    }
}
