use std::io;
use std::process::Command;

pub fn valid_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn resolve(id: &str) -> io::Result<String> {
    if !valid_id(id) {
        return Err(io::Error::other("Invalid video ID"));
    }

    let url = format!("https://www.youtube.com/watch?v={id}");

    let output = Command::new("timeout")
        .args([
            "25s",
            "yt-dlp",
            "--ignore-config",
            "--no-playlist",
            "--js-runtimes",
            "node",
            "--socket-timeout",
            "10",
            "--no-cache-dir",
            "-f",
            "140",
            "--get-url",
            "--",
            &url,
        ])
        .output()?;

    if !output.status.success() {
        return Err(io::Error::other("Media resolution failed"));
    }

    let text = String::from_utf8_lossy(&output.stdout);

    let stream = text
        .lines()
        .find(|line| line.starts_with("https://"))
        .ok_or_else(|| io::Error::other("No compatible stream"))?;

    Ok(stream.to_owned())
}

pub fn authorized(id: &str) -> bool {
    if !valid_id(id) {
        return false;
    }

    let folder = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config"))
        });

    folder
        .and_then(|folder| std::fs::read_to_string(folder.join("velune/authorized-tracks")).ok())
        .is_some_and(|text| text.lines().any(|line| line.trim() == id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_video_ids() {
        assert!(valid_id("abcdefghijk"));
        assert!(!valid_id("../invalid"));
        assert!(!valid_id(""));
    }
}
