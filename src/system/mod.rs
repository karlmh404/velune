use std::io;
use std::path::PathBuf;
use std::process::Command;

pub fn pick_music(folder: bool) -> io::Result<Option<PathBuf>> {
    let mut command = Command::new("zenity");

    command.arg("--file-selection");

    if folder {
        command.args(["--directory", "--title=Choose music folder"]);
    } else {
        command.args([
            "--title=Open music",
            "--file-filter=Music | *.mp3 *.flac *.wav *.m4a *.aac *.ogg",
            "--file-filter=All files | *",
        ]);
    }

    let output = command.output()?;

    if output.status.code() == Some(1) {
        return Ok(None);
    }

    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }

    let path = String::from_utf8(output.stdout).map_err(io::Error::other)?;

    Ok(Some(PathBuf::from(path.trim_end_matches('\n'))))
}
