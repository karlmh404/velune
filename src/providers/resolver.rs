use std::io;
use std::process::Command;

pub fn valid_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

type CachedStream = (std::time::Instant, String);

static STREAM_CACHE: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, CachedStream>>,
> = std::sync::OnceLock::new();

type ResolutionLock = std::sync::Arc<std::sync::Mutex<()>>;

static RESOLUTION_LOCKS: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, std::sync::Weak<std::sync::Mutex<()>>>>,
> = std::sync::OnceLock::new();

pub fn resolve(id: &str) -> io::Result<String> {
    if !valid_id(id) {
        return Err(io::Error::other("Invalid video ID"));
    }

    let locks =
        RESOLUTION_LOCKS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));

    let lock: ResolutionLock = {
        let mut locks = locks
            .lock()
            .map_err(|_| io::Error::other("Resolver lock unavailable"))?;
        locks.retain(|_, entry| entry.strong_count() > 0);

        if let Some(lock) = locks.get(id).and_then(|entry| entry.upgrade()) {
            lock
        } else {
            let lock = std::sync::Arc::new(std::sync::Mutex::new(()));
            locks.insert(id.to_owned(), std::sync::Arc::downgrade(&lock));
            lock
        }
    };

    let _guard = lock
        .lock()
        .map_err(|_| io::Error::other("Resolver lock unavailable"))?;

    let cache =
        STREAM_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));

    if let Ok(mut entries) = cache.lock() {
        entries.retain(|_, (time, _)| time.elapsed() < std::time::Duration::from_secs(120));

        if let Some((_, stream)) = entries.get(id) {
            eprintln!("[Playback] Stream cache hit");
            return Ok(stream.clone());
        }
    }

    let started = std::time::Instant::now();
    let stream = resolve_fresh(id)?;

    eprintln!(
        "[Playback] Media resolved in {:.2}s",
        started.elapsed().as_secs_f32()
    );

    if let Ok(mut entries) = cache.lock() {
        if entries.len() >= 16 {
            entries.clear();
        }

        entries.insert(id.to_owned(), (std::time::Instant::now(), stream.clone()));
    }

    Ok(stream)
}

fn resolve_fresh(id: &str) -> io::Result<String> {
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

static PREFETCH_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn prefetch(id: String) {
    use std::sync::atomic::Ordering;

    if !valid_id(&id) {
        return;
    }

    if PREFETCH_BUSY.swap(true, Ordering::AcqRel) {
        return;
    }

    std::thread::spawn(move || {
        struct Reset;

        impl Drop for Reset {
            fn drop(&mut self) {
                PREFETCH_BUSY.store(false, std::sync::atomic::Ordering::Release);
            }
        }

        let _reset = Reset;
        let _ = resolve(&id);
    });
}
