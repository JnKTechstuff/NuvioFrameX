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
        .map_err(|_| {
            "Could not read the system clipboard. Copy the key again and retry.".to_owned()
        })?;
    checked_text(text)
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
