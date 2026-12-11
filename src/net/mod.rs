use curl::easy::{Easy, HttpVersion};
use std::fmt;
use std::time::Duration;

const MAX_BODY: usize = 4 * 1024 * 1024;

#[derive(Debug)]
pub enum Error {
    Curl(curl::Error),
    Status(u32),
    BodyTooLarge,
    InvalidUrl,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Curl(e) => write!(f, "{e}"),
            Self::Status(code) => write!(f, "HTTP {code}"),
            Self::BodyTooLarge => write!(f, "Response too large"),
            Self::InvalidUrl => write!(f, "HTTPS required"),
        }
    }
}

impl std::error::Error for Error {}

impl From<curl::Error> for Error {
    fn from(error: curl::Error) -> Self {
        Self::Curl(error)
    }
}

pub struct Client {
    handle: Easy,
}

impl Client {
    pub fn new() -> Result<Self, Error> {
        let mut handle = Easy::new();

        handle.http_version(HttpVersion::V2TLS)?;
        handle.connect_timeout(Duration::from_secs(5))?;
        handle.timeout(Duration::from_secs(15))?;
        handle.tcp_nodelay(true)?;
        handle.accept_encoding("")?;
        handle.useragent("Velune/0.1")?;
        handle.follow_location(false)?;
        handle.ssl_verify_peer(true)?;
        handle.ssl_verify_host(true)?;

        Ok(Self { handle })
    }

    pub fn get(&mut self, url: &str) -> Result<Vec<u8>, Error> {
        if !url.starts_with("https://") {
            return Err(Error::InvalidUrl);
        }

        self.handle.url(url)?;
        self.handle.get(true)?;

        let mut body = Vec::new();
        let mut too_large = false;

        let result = {
            let mut transfer = self.handle.transfer();

            transfer.write_function(|data| {
                if !append(&mut body, data, MAX_BODY) {
                    too_large = true;
                    return Ok(0);
                }

                Ok(data.len())
            })?;

            transfer.perform()
        };

        if too_large {
            return Err(Error::BodyTooLarge);
        }

        result?;

        let status = self.handle.response_code()?;

        if !(200..300).contains(&status) {
            return Err(Error::Status(status));
        }

        Ok(body)
    }
}

fn append(body: &mut Vec<u8>, data: &[u8], limit: usize) -> bool {
    if data.len() > limit.saturating_sub(body.len()) {
        return false;
    }

    body.extend_from_slice(data);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_http() {
        let mut client = Client::new().unwrap();

        assert!(matches!(
            client.get("http://example.com"),
            Err(Error::InvalidUrl)
        ));
    }

    #[test]
    fn accepts_https() {
        assert!(Client::new().is_ok());
    }

    #[test]
    fn response_limit() {
        let mut body = Vec::new();

        assert!(append(&mut body, &[1, 2], 4));
        assert!(append(&mut body, &[3, 4], 4));
        assert!(!append(&mut body, &[5], 4));
        assert_eq!(body, vec![1, 2, 3, 4]);
    }
}
