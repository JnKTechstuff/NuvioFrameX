//! SteamVR's keyboard runs in a separate OpenVR client so its initialization
//! cannot change the application's OpenXR session.
use std::io::Read;
use std::mem::size_of_val;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

#[derive(Default)]
pub struct Bridge {
    attempted: Option<egui::Id>,
    child: Option<Child>,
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
            }
        }
        let status = self.child.as_mut()?.try_wait().ok()??;
        let mut child = self.child.take()?;
        if !status.success() {
            log::warn!("SteamVR keyboard unavailable, helper exited {status}");
            return None;
        }
        let mut text = String::new();
        child
            .stdout
            .take()?
            .take(16_384)
            .read_to_string(&mut text)
            .ok()?;
        submitted_text(&text)
    }

    fn stop(&mut self) {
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
    use std::ffi::CStr;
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
            let (Some(create), Some(destroy), Some(show), Some(get_text), Some(poll)) = (
                (*overlay).CreateOverlay,
                (*overlay).DestroyOverlay,
                (*overlay).ShowKeyboardForOverlay,
                (*overlay).GetKeyboardText,
                (*overlay).PollNextOverlayEvent,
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
                2,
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
            for _ in 0..18_000 {
                if poll(handle, &mut event, size_of_val(&event) as u32) {
                    match event.eventType {
                        1202 => {
                            let mut buf: [std::ffi::c_char; 16385] = [0; 16385];
                            get_text(buf.as_mut_ptr(), buf.len() as u32);
                            buf[16384] = 0;
                            let value = CStr::from_ptr(buf.as_ptr()).to_string_lossy();
                            if let Ok(json) = serde_json::to_string(&*value) {
                                println!("NUVIO_KEYBOARD_RESULT:{json}");
                                destroy(handle);
                                return 0;
                            }
                            return 1;
                        }
                        1200 | 1204 => {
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

#[cfg(test)]
mod tests {
    use super::submitted_text;

    #[test]
    fn reads_submitted_text_even_with_runtime_output() {
        assert_eq!(
            submitted_text("runtime message\nNUVIO_KEYBOARD_RESULT:\"hello\"\n"),
            Some("hello".into())
        );
        assert_eq!(submitted_text("keyboard closed"), None);
    }
}
