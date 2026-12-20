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

pub fn read_text() -> Result<String, String> {
    #[cfg(target_os = "linux")]
    if let Some(text) = desktop_clipboard()
        && !text.trim().is_empty()
    {
        return checked_text(text);
    }

    let text = arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.get_text())
        .map_err(|error| {
            let reason = match error {
                arboard::Error::ContentNotAvailable => "no text available",
                arboard::Error::ClipboardNotSupported => "unsupported",
                arboard::Error::ClipboardOccupied => "occupied",
                arboard::Error::ConversionFailure => "conversion failed",
                _ => "backend unavailable",
            };
            log::warn!("Clipboard read failed: {reason}");
            "System clipboard unavailable. Use Import key file in settings.".to_owned()
        })?;
    checked_text(text)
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
