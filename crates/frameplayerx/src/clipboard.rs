//! Clipboard reads run on a worker so the VR interface stays responsive.

const MAX_TEXT_BYTES: usize = 64 * 1024;

fn checked_text(text: String) -> Result<String, String> {
    if text.len() > MAX_TEXT_BYTES {
        Err("Clipboard text is too large.".into())
    } else if text.trim().is_empty() {
        Err("Clipboard is empty.".into())
    } else {
        Ok(text)
    }
}

/// On SteamOS the game compositor may have a separate clipboard. Try KDE's
/// clipboard service on the desktop session when it is available.
#[cfg(target_os = "linux")]
fn desktop_clipboard() -> Option<String> {
    use std::process::Command;

    let output = Command::new("busctl")
        .args([
            "--user",
            "--timeout=3s",
            "--json=short",
            "call",
            "org.kde.klipper",
            "/klipper",
            "org.kde.klipper.klipper",
            "getClipboardContents",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let reply: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    if reply["type"] != "s" {
        return None;
    }
    reply["data"][0].as_str().map(str::to_owned)
}

/// Read a Wayland clipboard in a fresh process. Gamescope can give the
/// player a different display from the browser's desktop compositor.
#[cfg(target_os = "linux")]
fn other_wayland_clipboard(accept: fn(&str) -> bool) -> Option<String> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    use std::process::{Command, Stdio};

    let runtime = std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    let owner = std::fs::metadata(&runtime).ok()?.uid();
    let mut sockets: Vec<_> = std::fs::read_dir(&runtime)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| {
            entry.file_name().to_string_lossy().starts_with("wayland-")
                && entry.file_type().is_ok_and(|t| t.is_socket())
                && entry.metadata().is_ok_and(|m| m.uid() == owner)
        })
        .map(|entry| entry.path())
        .collect();
    sockets.sort();
    let executable = std::env::current_exe().ok()?;
    for socket in sockets {
        let output = Command::new(&executable)
            .arg("--clipboard-reader")
            .env("WAYLAND_DISPLAY", socket)
            .env_remove("WAYLAND_SOCKET")
            .env_remove("DISPLAY")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        if let Ok(output) = output
            && output.status.success()
            && let Ok(text) = String::from_utf8(output.stdout)
            && let Ok(text) = checked_text(text)
            && accept(&text)
        {
            log::info!("Clipboard read from a Wayland desktop session");
            return Some(text);
        }
    }
    None
}

/// Runs before application initialization, with a timeout for an unresponsive
/// compositor. Clipboard data goes only to the parent's pipe.
#[cfg(target_os = "linux")]
pub fn reader_process() -> i32 {
    use std::io::Write;

    let _ = std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(3));
        std::process::exit(1);
    });
    let Ok(text) = arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text()) else {
        return 1;
    };
    let Ok(text) = checked_text(text) else {
        return 1;
    };
    i32::from(std::io::stdout().write_all(text.as_bytes()).is_err())
}

pub fn read_text() -> Result<String, String> {
    read_matching(|_| true)
}

/// Prefer a valid key when different compositor sessions have different
/// clipboard contents.
pub fn read_tmdb_key() -> Result<String, String> {
    read_matching(crate::app::valid_tmdb_credential)
}

fn read_matching(accept: fn(&str) -> bool) -> Result<String, String> {
    let native = arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.get_text())
        .inspect_err(|error| {
            let reason = match error {
                arboard::Error::ContentNotAvailable => "no text available",
                arboard::Error::ClipboardNotSupported => "unsupported",
                arboard::Error::ClipboardOccupied => "occupied",
                arboard::Error::ConversionFailure => "conversion failed",
                _ => "backend unavailable",
            };
            log::warn!("Clipboard read failed: {reason}");
        })
        .ok()
        .and_then(|text| checked_text(text).ok())
        .filter(|text| accept(text));
    if let Some(text) = native {
        return Ok(text);
    }
    #[cfg(target_os = "linux")]
    if let Some(text) = other_wayland_clipboard(accept).or_else(desktop_clipboard)
        && let Ok(text) = checked_text(text)
        && accept(&text)
    {
        return Ok(text);
    }
    Err("No matching text found in the system clipboard. Copy the key again and retry.".into())
}

/// An explicit file import also works in sessions without a clipboard bridge.
pub fn key_file() -> std::path::PathBuf {
    fp_core::dirs::config_dir().join("tmdb-api-key.txt")
}

pub fn import_key() -> Result<String, String> {
    use std::io::Read;

    let file = std::fs::File::open(key_file())
        .map_err(|_| "Could not open tmdb-api-key.txt in the FramePlayerX config folder.")?;
    let mut text = String::new();
    file.take((MAX_TEXT_BYTES + 1) as u64)
        .read_to_string(&mut text)
        .map_err(|_| "Could not read the key file as text.")?;
    let text = checked_text(text)?;
    if !crate::app::valid_tmdb_credential(&text) {
        return Err("The key file must contain a valid TMDb key or read token.".into());
    }
    Ok(text.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_and_oversized_text() {
        assert!(checked_text("  ".into()).is_err());
        assert!(checked_text("x".repeat(MAX_TEXT_BYTES + 1)).is_err());
        assert_eq!(checked_text(" key ".into()).unwrap(), " key ");
    }
}
