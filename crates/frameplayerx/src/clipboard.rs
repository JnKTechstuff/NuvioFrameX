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
    use std::io::{BufRead, BufReader, Read, Write};
    use std::num::NonZeroU32;
    use std::os::unix::net::UnixStream;
    use zbus::message::{Message, PrimaryHeader, Type};

    fn reply(reader: &mut impl Read, serial: NonZeroU32) -> Option<Message> {
        for _ in 0..64 {
            let mut bytes = vec![0; 16];
            reader.read_exact(&mut bytes).ok()?;
            let (_, len) = PrimaryHeader::parse_with_len(&bytes).ok()?;
            if !(16..=1024 * 1024).contains(&len) {
                return None;
            }
            bytes.resize(len, 0);
            reader.read_exact(&mut bytes[16..]).ok()?;
            let message = Message::from_parts(bytes, &mut Vec::new()).ok()?;
            if message.header().reply_serial() == Some(serial) {
                return (message.message_type() != Type::Error).then_some(message);
            }
        }
        None
    }

    let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").ok();
    let path = address
        .as_deref()
        .and_then(|a| {
            a.split(';')
                .find_map(|part| part.strip_prefix("unix:path="))
        })
        .and_then(|p| p.split(',').next())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            Some(std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("bus"))
        })?;
    let mut stream = UnixStream::connect(path).ok()?;
    let timeout = Some(std::time::Duration::from_secs(2));
    stream.set_read_timeout(timeout).ok()?;
    stream.set_write_timeout(timeout).ok()?;
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    // SAFETY: getuid only reads the current process's user ID.
    let uid = unsafe { libc::getuid() }.to_string();
    let uid: String = uid.bytes().map(|b| format!("{b:02x}")).collect();
    write!(stream, "\0AUTH EXTERNAL {uid}\r\n").ok()?;
    let mut answer = String::new();
    reader.read_line(&mut answer).ok()?;
    if !answer.starts_with("OK ") {
        return None;
    }
    write!(stream, "BEGIN\r\n").ok()?;
    let hello = Message::method_call("/org/freedesktop/DBus", "Hello")
        .destination("org.freedesktop.DBus")
        .interface("org.freedesktop.DBus")
        .build(&())
        .ok()?;
    stream.write_all(hello.data().bytes()).ok()?;
    reply(&mut reader, hello.primary_header().serial_num())?;
    let call = Message::method_call("/klipper", "getClipboardContents")
        .destination("org.kde.klipper")
        .interface("org.kde.klipper.klipper")
        .build(&())
        .ok()?;
    stream.write_all(call.data().bytes()).ok()?;
    reply(&mut reader, call.primary_header().serial_num())?
        .body()
        .deserialize::<String>()
        .ok()
}

/// Read a Wayland clipboard in a fresh process. Gamescope can give the
/// player a different display from the browser's desktop compositor.
#[cfg(target_os = "linux")]
fn other_wayland_clipboard() -> Option<String> {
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
        {
            log::info!("Clipboard read from a Wayland desktop session");
            return Some(text);
        }
    }
    None
}

/// Arboard chooses Wayland when it can initialize it. Retry X11 separately
/// when that connection cannot read the clipboard.
#[cfg(target_os = "linux")]
fn x11_clipboard() -> Option<String> {
    use std::process::{Command, Stdio};

    std::env::var_os("DISPLAY")?;
    let output = Command::new(std::env::current_exe().ok()?)
        .arg("--clipboard-reader")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    checked_text(String::from_utf8(output.stdout).ok()?).ok()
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
        .and_then(|text| checked_text(text).ok());
    if let Some(text) = native {
        return Ok(text);
    }
    #[cfg(target_os = "linux")]
    if let Some(text) = desktop_clipboard()
        .and_then(|text| checked_text(text).ok())
        .or_else(x11_clipboard)
        .or_else(other_wayland_clipboard)
    {
        return Ok(text);
    }
    Err("Could not read the system clipboard.".into())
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
