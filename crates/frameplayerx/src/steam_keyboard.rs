//! SteamVR's keyboard runs in a separate OpenVR client so its initialization
//! cannot change the application's OpenXR session.
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

#[derive(Default)]
pub struct Bridge {
    attempted: Option<egui::Id>,
    child: Option<Child>,
    messages: Option<Receiver<String>>,
}

impl Bridge {
    pub fn active(&self) -> bool {
        self.child.is_some()
    }

    pub fn update(&mut self, field: Option<egui::Id>) -> Option<String> {
        if field != self.attempted {
            self.stop();
            self.attempted = field;
            if field.is_some() {
                self.child = std::env::current_exe().ok().and_then(|exe| {
                    Command::new(exe)
                        .arg("--steam-keyboard-helper")
                        .stdin(Stdio::null())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::null())
                        .spawn()
                        .map_err(|e| log::warn!("Steam keyboard helper: {e}"))
                        .ok()
                });
                if let Some(stdout) = self.child.as_mut().and_then(|child| child.stdout.take()) {
                    let (tx, rx) = mpsc::channel();
                    std::thread::spawn(move || {
                        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                            if let Some(text) = submitted_text(&line)
                                && tx.send(text).is_err()
                            {
                                break;
                            }
                        }
                    });
                    self.messages = Some(rx);
                }
            }
        }
        let mut latest = None;
        if let Some(messages) = &self.messages {
            loop {
                match messages.try_recv() {
                    Ok(text) => latest = Some(text),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.messages = None;
                        if let Some(mut child) = self.child.take() {
                            if let Ok(Some(status)) = child.try_wait()
                                && !status.success()
                            {
                                log::warn!("SteamVR keyboard helper exited {status}");
                            }
                            let _ = child.wait();
                        }
                        break;
                    }
                }
            }
        }
        latest
    }

    fn stop(&mut self) {
        self.messages = None;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn submitted_text(output: &str) -> Option<String> {
    output
        .lines()
        .find_map(|line| line.strip_prefix("NUVIO_KEYBOARD_RESULT:"))
        .and_then(|json| serde_json::from_str(json).ok())
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Runs only in the helper process. Stdout carries the submitted text.
pub fn helper() -> i32 {
    use openvr_sys as vr;
    // SAFETY: OpenVR owns the checked function tables until shutdown. The
    // event and text buffers remain valid for each synchronous call.
    unsafe {
        let mut error: vr::EVRInitError = 0;
        vr::VR_InitInternal(&mut error, 2);
        if error != 0 {
            return 1;
        }
        let result = (|| {
            let overlay = vr::VR_GetGenericInterface(c"FnTable:IVROverlay_028".as_ptr(), &mut error)
                as *const vr::VR_IVROverlay_FnTable;
            if error != 0 || overlay.is_null() {
                return 1;
            }
            let system = vr::VR_GetGenericInterface(c"FnTable:IVRSystem_026".as_ptr(), &mut error)
                as *const vr::VR_IVRSystem_FnTable;
            if error != 0 || system.is_null() {
                return 1;
            }
            let Some(poll_global) = (*system).PollNextEvent else {
                return 1;
            };
            let (Some(create), Some(destroy), Some(show)) = (
                (*overlay).CreateOverlay,
                (*overlay).DestroyOverlay,
                (*overlay).ShowKeyboardForOverlay,
            ) else {
                return 1;
            };
            let mut key = format!("nuvioframex.keyboard.{}\0", std::process::id()).into_bytes();
            let mut name = *b"NuvioFrameX keyboard\0";
            let mut handle = 0;
            if create(
                key.as_mut_ptr().cast(),
                name.as_mut_ptr().cast(),
                &mut handle,
            ) != 0
            {
                return 1;
            }
            let mut description = *b"Text input\0";
            let mut existing: [std::ffi::c_char; 1] = [0; 1];
            let result = show(
                handle,
                0,
                0,
                3, // Modal and minimal: deliver input immediately.
                description.as_mut_ptr().cast(),
                4096,
                existing.as_mut_ptr(),
                0,
            );
            if result != 0 {
                destroy(handle);
                return 1;
            }
            let mut event: vr::VREvent_t = std::mem::zeroed();
            let mut value = String::new();
            for _ in 0..18_000 {
                let global_event =
                    poll_global(&mut event, std::mem::size_of::<vr::VREvent_t>() as u32)
                        && matches!(event.eventType, 1201 | 1202 | 1204)
                        && event.data.keyboard.overlayHandle == handle;
                if global_event {
                    match event.eventType {
                        1201 => {
                            let bytes = event.data.keyboard.cNewInput.map(|c| c as u8);
                            apply_keyboard_input(&mut value, &bytes);
                            if let Ok(json) = serde_json::to_string(&value) {
                                println!("NUVIO_KEYBOARD_RESULT:{json}");
                                let _ = std::io::stdout().flush();
                            }
                        }
                        1202 | 1204 => {
                            if !value.is_empty()
                                && let Ok(json) = serde_json::to_string(&value)
                            {
                                println!("NUVIO_KEYBOARD_RESULT:{json}");
                                let _ = std::io::stdout().flush();
                            }
                            destroy(handle);
                            return 0;
                        }
                        _ => {}
                    }
                } else {
                    std::thread::sleep(Duration::from_millis(17));
                }
            }
            destroy(handle);
            1
        })();
        vr::VR_ShutdownInternal();
        result
    }
}

fn apply_keyboard_input(value: &mut String, bytes: &[u8]) {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    if let Ok(text) = std::str::from_utf8(&bytes[..end]) {
        for c in text.chars() {
            match c {
                '\u{8}' | '\u{7f}' => {
                    value.pop();
                }
                c if !c.is_control() => value.push(c),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{apply_keyboard_input, submitted_text};

    #[test]
    fn keyboard_input_handles_unicode_and_backspace() {
        let mut value = String::new();
        apply_keyboard_input(&mut value, "é\0".as_bytes());
        apply_keyboard_input(&mut value, b"\x08a\0");
        assert_eq!(value, "a");
    }

    #[test]
    fn reads_submitted_text_even_with_runtime_output() {
        assert_eq!(
            submitted_text("runtime message\nNUVIO_KEYBOARD_RESULT:\"hello\"\n"),
            Some("hello".into())
        );
        assert_eq!(submitted_text("keyboard closed"), None);
    }
}
