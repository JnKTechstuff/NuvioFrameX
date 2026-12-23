//! The library's metadata worker, implemented with FFmpeg through fp-media.

use crate::services::Opener;
use fp_core::format::{DetectedFormat, Evidence};
use fp_core::halves::{self, Halves};
use fp_core::{Projection, StereoLayout, VideoFormat};
use fp_library::{MediaProber, MediaRecord, ProbeInfo, RgbaImage, ThumbnailCrop};
use fp_media::thumb::{Crop, Grabber};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct FfmpegProber {
    pub opener: Arc<Opener>,
    /// Set while a video plays and when quitting: probes stop at the next
    /// read and the video stays pending. Thumbnails are decoded in
    /// software, and a 10-bit 4K file over SMB would otherwise take the
    /// CPU and the network from playback for minutes (and quitting waited
    /// for it).
    pub busy: Arc<AtomicBool>,
    /// The video probed last, still open for its thumbnail: the worker
    /// asks for it right after the probe.
    open: Mutex<Option<(String, Grabber)>>,
}

impl FfmpegProber {
    pub fn new(opener: Arc<Opener>, busy: Arc<AtomicBool>) -> FfmpegProber {
        FfmpegProber {
            opener,
            busy,
            open: Mutex::new(None),
        }
    }

    /// Maps an error, as cancelled when `busy` caused it.
    fn err(&self, e: impl std::fmt::Display) -> fp_library::Error {
        if self.busy.load(Ordering::Acquire) {
            fp_library::Error::Cancelled
        } else {
            fp_library::Error::Probe(e.to_string())
        }
    }

    fn check(&self) -> fp_library::Result<()> {
        if self.busy.load(Ordering::Acquire) {
            Err(fp_library::Error::Cancelled)
        } else {
            Ok(())
        }
    }

    fn grabber(&self, location: &str) -> fp_library::Result<Grabber> {
        background();
        let src = self.opener.open(location).map_err(|e| self.err(e))?;
        Grabber::open(src, location, self.busy.clone()).map_err(|e| self.err(e))
    }

    /// Keeps `location` open for what is asked of it next.
    fn keep(&self, location: &str, grabber: Grabber) {
        *self
            .open
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some((location.to_string(), grabber));
    }

    /// `location` open for thumbnails: as its probe left it, or anew.
    fn take(&self, location: &str) -> fp_library::Result<Grabber> {
        let open = self
            .open
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        match open {
            Some((at, g)) if at == location => Ok(g),
            _ => self.grabber(location),
        }
    }
}

/// Lowers the calling thread's priority, once: thumbnails are background
/// work, and the interface and the audio come first.
pub(crate) fn background() {
    thread_local! {
        static LOWERED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if LOWERED.replace(true) {
        return;
    }
    #[cfg(target_os = "linux")]
    // SAFETY: a plain call; Linux keeps a nice value per thread, and 0 is
    // the calling one.
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
    }
}

/// The part of a frame a thumbnail of a video in `crop`'s format shows.
pub(crate) fn crop(crop: ThumbnailCrop) -> Crop {
    match crop {
        ThumbnailCrop::LeftEye => Crop::LeftHalf,
        ThumbnailCrop::LeftEyeStretched => Crop::LeftHalfStretched,
        ThumbnailCrop::TopEye => Crop::TopHalf,
        ThumbnailCrop::TopEyeStretched => Crop::TopHalfStretched,
        ThumbnailCrop::Full => Crop::Full,
    }
}

/// The format the picture of a video `length` seconds long shows, by a few
/// of its keyframes. None when they don't tell, or when its metadata does.
/// Of one whose metadata only says its eyes are side by side, whether they
/// are YouTube's VR180 ones.
pub(crate) fn format_by_picture(
    grabber: &mut Grabber,
    length: f64,
) -> fp_media::Result<Option<DetectedFormat>> {
    let info = grabber.info();
    let hints = info.hints;
    let Some((width, height)) = info
        .video_stream()
        // The eyes of these two aren't halves of the frame decoded here.
        .filter(|v| !v.mvc && !v.mv_hevc)
        .map(fp_media::StreamInfo::display_size)
        .filter(|_| hints.projection.is_none() && length > 0.0)
    else {
        return Ok(None);
    };
    let mut halves = Halves::default();
    for at in halves::POSITIONS {
        let p = grabber.grab(at * length, halves::PICTURE, halves::PICTURE, Crop::Full)?;
        halves.look(&p.pixels, p.width as usize, p.height as usize);
        if hints.stereo.is_none() {
            if let Some(format) = halves.format(width, height) {
                return Ok(Some(DetectedFormat {
                    format,
                    evidence: Evidence::Picture,
                }));
            }
        } else if let Some(vr180) = halves.youtube_vr180() {
            return Ok(vr180.then(|| DetectedFormat {
                format: VideoFormat {
                    eyes_swapped: hints.eyes_swapped,
                    ..VideoFormat::new(Projection::EQUIRECT_180, StereoLayout::SideBySide)
                },
                // The file's own word on the eyes, completed.
                evidence: Evidence::Metadata,
            }));
        }
    }
    Ok(None)
}

impl MediaProber for FfmpegProber {
    fn probe(&self, location: &str) -> fp_library::Result<ProbeInfo> {
        self.check()?;
        let g = self.grabber(location)?;
        let info = g.info();
        let v = info.video_stream();
        let (width, height) = v.map(fp_media::StreamInfo::display_size).unwrap_or((0, 0));
        let probed = ProbeInfo {
            duration: (info.duration > 0.0).then_some(info.duration),
            width,
            height,
            video_codec: v.map(|v| v.codec.clone()),
            hints: info.hints,
        };
        self.keep(location, g);
        Ok(probed)
    }

    fn format_by_picture(&self, location: &str) -> fp_library::Result<Option<DetectedFormat>> {
        self.check()?;
        let mut g = self.take(location)?;
        let length = g.info().duration;
        let format = format_by_picture(&mut g, length).map_err(|e| self.err(e))?;
        self.keep(location, g);
        Ok(format)
    }

    fn thumbnail(
        &self,
        location: &str,
        at_seconds: f64,
        max_width: u32,
        max_height: u32,
        crop: ThumbnailCrop,
    ) -> fp_library::Result<RgbaImage> {
        self.check()?;
        let img = self
            .take(location)?
            .grab(at_seconds, max_width, max_height, self::crop(crop))
            .map_err(|e| self.err(e))?;
        Ok(RgbaImage {
            width: img.width,
            height: img.height,
            pixels: img.pixels,
        })
    }

    fn known_by(&self, video: &MediaRecord) -> fp_library::Result<Option<Vec<String>>> {
        use fp_sources::Error as E;
        self.check()?;
        background();
        match crate::follow::known_by(&self.opener, &video.source_id, &video.location, &self.busy) {
            Ok(known_by) => Ok(Some(known_by)),
            Err(_) if self.busy.load(Ordering::Acquire) => Err(fp_library::Error::Cancelled),
            // Asking again would give the same answer.
            Err(E::NotFound(_) | E::Unsupported(_) | E::InvalidLocation { .. }) => {
                Ok(Some(Vec::new()))
            }
            Err(e) => {
                log::debug!("what {} is known by: {e}", video.location);
                Ok(None)
            }
        }
    }
}
