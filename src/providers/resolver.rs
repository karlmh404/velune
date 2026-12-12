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
            "140/bestaudio[ext=m4a][acodec^=mp4a.40.2][protocol=https]",
            "--dump-single-json",
            "--simulate",
            "--",
            &url,
        ])
        .output()?;

    if !output.status.success() {
        return Err(io::Error::other("Media resolution failed"));
    }

    let data: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(io::Error::other)?;

    let url = data["url"]
        .as_str()
        .filter(|url| url.starts_with("https://"))
        .ok_or_else(|| io::Error::other("No compatible stream"))?;

    let mut headers = serde_json::Map::new();

    if let Some(values) = data["http_headers"].as_object() {
        for (name, value) in values {
            if matches!(
                name.to_ascii_lowercase().as_str(),
                "user-agent" | "accept" | "accept-language"
            ) && value.as_str().is_some_and(|v| !v.contains(['\r', '\n']))
            {
                headers.insert(name.clone(), value.clone());
            }
        }
    }

    Ok(serde_json::json!({
        "url": url,
        "headers": headers,
    })
    .to_string())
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

pub fn register(id: &str) -> io::Result<()> {
    if !valid_id(id) {
        return Err(io::Error::other("Invalid video ID"));
    }

    if authorized(id) {
        return Ok(());
    }

    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config"))
        })
        .ok_or_else(|| io::Error::other("Configuration directory unavailable"))?;

    let folder = base.join("velune");
    std::fs::create_dir_all(&folder)?;

    use std::io::Write;

    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join("authorized-tracks"))?;

    writeln!(file, "{id}")?;

    Ok(())
}
