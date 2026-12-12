use curl::easy::{Easy, HttpVersion};
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Mutex;
use std::time::Duration;

const BUFFER_SIZE: usize = 512 * 1024;

pub struct Stream {
    handle: Mutex<Easy>,
    buffer: Vec<u8>,
    start: u64,
    position: u64,
    length: u64,
    etag: Option<String>,
    redirects: u8,
    request_headers: Vec<(String, String)>,
}

impl Stream {
    pub fn open(url: &str) -> io::Result<Self> {
        let mut request_headers = Vec::new();

        let metadata = if url.starts_with('{') {
            Some(serde_json::from_str::<serde_json::Value>(url).map_err(io::Error::other)?)
        } else {
            None
        };

        let url = if let Some(data) = &metadata {
            if let Some(headers) = data["headers"].as_object() {
                for (name, value) in headers {
                    if let Some(value) = value.as_str()
                        && matches!(
                            name.to_ascii_lowercase().as_str(),
                            "user-agent" | "accept" | "accept-language"
                        )
                        && !value.contains(['\r', '\n'])
                    {
                        request_headers.push((name.clone(), value.to_owned()));
                    }
                }
            }

            data["url"]
                .as_str()
                .ok_or_else(|| io::Error::other("Missing media URL"))?
        } else {
            url
        };

        if !url.starts_with("https://") {
            return Err(io::Error::other("HTTPS required"));
        }

        let mut handle = Easy::new();

        handle.url(url).map_err(io::Error::other)?;
        handle
            .http_version(HttpVersion::V2TLS)
            .map_err(io::Error::other)?;
        handle
            .connect_timeout(Duration::from_secs(5))
            .map_err(io::Error::other)?;
        handle
            .timeout(Duration::from_secs(10))
            .map_err(io::Error::other)?;
        handle.ssl_verify_peer(true).map_err(io::Error::other)?;
        handle.ssl_verify_host(true).map_err(io::Error::other)?;
        handle.follow_location(false).map_err(io::Error::other)?;
        handle.max_redirections(5).map_err(io::Error::other)?;

        handle.useragent("Velune/0.1").map_err(io::Error::other)?;

        let mut stream = Self {
            handle: Mutex::new(handle),
            buffer: Vec::with_capacity(BUFFER_SIZE),
            start: 0,
            position: 0,
            length: 0,
            etag: None,
            redirects: 0,
            request_headers,
        };

        stream.fill()?;

        Ok(stream)
    }

    pub fn len(&self) -> u64 {
        self.length
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    fn fill(&mut self) -> io::Result<()> {
        let start = self.position;
        let mut end = start.saturating_add(BUFFER_SIZE as u64 - 1);

        if self.length > 0 {
            end = end.min(self.length - 1);
        }

        let handle = self
            .handle
            .get_mut()
            .map_err(|_| io::Error::other("Stream unavailable"))?;

        handle
            .range(&format!("{start}-{end}"))
            .map_err(io::Error::other)?;

        let mut headers = curl::easy::List::new();

        for (name, value) in &self.request_headers {
            headers
                .append(&format!("{name}: {value}"))
                .map_err(io::Error::other)?;
        }

        headers
            .append("Accept-Encoding: identity")
            .map_err(io::Error::other)?;

        if let Some(etag) = &self.etag {
            headers
                .append(&format!("If-Range: {etag}"))
                .map_err(io::Error::other)?;
        }

        handle.http_headers(headers).map_err(io::Error::other)?;

        self.buffer.clear();

        let mut content_range = None;
        let mut etag = None;

        {
            let buffer = &mut self.buffer;
            let mut transfer = handle.transfer();

            transfer
                .header_function(|data| {
                    if let Ok(line) = std::str::from_utf8(data) {
                        if line.starts_with("HTTP/") {
                            content_range = None;
                            etag = None;
                        }

                        if let Some((name, value)) = line.split_once(':') {
                            if name.eq_ignore_ascii_case("content-range") {
                                content_range = Some(value.trim().to_owned());
                            }

                            if name.eq_ignore_ascii_case("etag") {
                                etag = Some(value.trim().to_owned());
                            }
                        }
                    }

                    true
                })
                .map_err(io::Error::other)?;

            transfer
                .write_function(|data| {
                    if data.len() > BUFFER_SIZE - buffer.len() {
                        return Ok(0);
                    }

                    buffer.extend_from_slice(data);
                    Ok(data.len())
                })
                .map_err(io::Error::other)?;

            transfer.perform().map_err(io::Error::other)?;
        }

        let status = handle.response_code().map_err(io::Error::other)?;

        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            if self.redirects >= 5 {
                return Err(io::Error::other("Too many redirects"));
            }

            let url = handle
                .redirect_url()
                .map_err(io::Error::other)?
                .ok_or_else(|| io::Error::other("Missing redirect"))?
                .to_owned();

            if !url.starts_with("https://") {
                return Err(io::Error::other("Unsafe redirect"));
            }

            handle.url(&url).map_err(io::Error::other)?;
            self.redirects += 1;

            return self.fill();
        }

        self.redirects = 0;

        if status != 206 {
            return Err(io::Error::other(format!(
                "Expected HTTP 206, received {status}"
            )));
        }

        let (first, last, total) = content_range
            .as_deref()
            .and_then(parse_range)
            .ok_or_else(|| io::Error::other("Invalid content range"))?;

        if first != start
            || last != end.min(total - 1)
            || last - first + 1 != self.buffer.len() as u64
            || (self.length != 0 && self.length != total)
        {
            return Err(io::Error::other("Invalid stream response"));
        }

        if let Some(previous) = &self.etag
            && etag.as_ref() != Some(previous)
        {
            return Err(io::Error::other("Stream changed"));
        }

        self.etag = etag.filter(|value| !value.starts_with("W/"));
        self.length = total;
        self.start = start;

        Ok(())
    }
}

impl Read for Stream {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() || self.position >= self.length {
            return Ok(0);
        }

        if self.position < self.start || self.position >= self.start + self.buffer.len() as u64 {
            if let Err(error) = self.fill() {
                self.buffer.clear();
                return Err(error);
            }
        }

        let offset = (self.position - self.start) as usize;
        let count = output.len().min(self.buffer.len() - offset);

        output[..count].copy_from_slice(&self.buffer[offset..offset + count]);

        self.position += count as u64;

        Ok(count)
    }
}

impl Seek for Stream {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let position = match from {
            SeekFrom::Start(value) => Some(value),
            SeekFrom::Current(value) => self.position.checked_add_signed(value),
            SeekFrom::End(value) => self.length.checked_add_signed(value),
        };

        self.position =
            position.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Invalid seek"))?;

        Ok(self.position)
    }
}

fn parse_range(value: &str) -> Option<(u64, u64, u64)> {
    let value = value.strip_prefix("bytes ")?;
    let (range, total) = value.split_once('/')?;
    let (first, last) = range.split_once('-')?;

    let first = first.parse::<u64>().ok()?;
    let last = last.parse::<u64>().ok()?;
    let total = total.parse::<u64>().ok()?;

    (first <= last && last < total).then_some((first, last, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_range() {
        assert_eq!(parse_range("bytes 0-511/1024"), Some((0, 511, 1024)));
    }

    #[test]
    fn invalid_ranges() {
        assert!(parse_range("bytes 512-0/1024").is_none());
        assert!(parse_range("bytes 0-1024/1024").is_none());
        assert!(parse_range("bytes 0-511/*").is_none());
        assert!(parse_range("bytes 0-0/0").is_none());
    }
}
