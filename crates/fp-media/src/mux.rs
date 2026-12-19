//! Streams separate video and audio tracks into a non-seekable Matroska input.
//! No transcoding or trailer file is needed. The buffer retains a small window
//! for the demuxer's probing reads.

use crate::decode::Packet;
use crate::input::Input;
use crate::{Result, check, q2d};
use fp_core::ByteSource;
use fp_ffmpeg_sys as ff;
use std::collections::VecDeque;
use std::ffi::{c_int, c_void};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

const BUFFER_LIMIT: usize = 32 << 20;
const HISTORY: u64 = 2 << 20;

#[derive(Default)]
struct BufferState {
    bytes: VecDeque<u8>,
    start: u64,
    read_to: u64,
    done: bool,
    error: Option<String>,
}

#[derive(Default)]
struct Buffer {
    state: Mutex<BufferState>,
    changed: Condvar,
    cancel: Arc<AtomicBool>,
}

impl Buffer {
    fn lock(&self) -> MutexGuard<'_, BufferState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

struct Stream {
    buffer: Arc<Buffer>,
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.buffer.cancel.store(true, Ordering::Release);
        self.buffer.changed.notify_all();
    }
}

impl ByteSource for Stream {
    fn size(&self) -> Option<u64> {
        None
    }

    fn streamed(&self) -> bool {
        true
    }

    fn remote(&self) -> bool {
        true
    }

    fn describe(&self) -> String {
        "Cinema video and audio stream".into()
    }

    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let mut state = self.buffer.lock();
        loop {
            if offset < state.start {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "Cinema stream has passed this position",
                ));
            }
            state.read_to = state.read_to.max(offset);
            let index = (offset - state.start) as usize;
            if index < state.bytes.len() {
                let n = out.len().min(state.bytes.len() - index);
                for (dst, src) in out[..n].iter_mut().zip(state.bytes.iter().skip(index)) {
                    *dst = *src;
                }
                state.read_to = state.read_to.max(offset + n as u64);
                let discard = state
                    .read_to
                    .saturating_sub(HISTORY)
                    .saturating_sub(state.start)
                    .min(state.bytes.len() as u64) as usize;
                state.bytes.drain(..discard);
                state.start += discard as u64;
                self.buffer.changed.notify_all();
                return Ok(n);
            }
            self.buffer.changed.notify_all();
            if state.done {
                return match &state.error {
                    Some(error) => Err(io::Error::other(error.clone())),
                    None => Ok(0),
                };
            }
            state = self
                .buffer
                .changed
                .wait(state)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
}

/// Starts a streaming, lossless remux. The returned source owns cancellation
/// of the worker when the player closes it.
pub fn stream(
    video: Arc<dyn ByteSource>,
    audio: Arc<dyn ByteSource>,
) -> io::Result<Arc<dyn ByteSource>> {
    let buffer = Arc::new(Buffer::default());
    let worker = buffer.clone();
    std::thread::Builder::new()
        .name("cinema-mux".into())
        .spawn(move || {
            let result = remux(video, audio, &worker);
            let mut state = worker.lock();
            state.done = true;
            if let Err(error) = result
                && !worker.cancel.load(Ordering::Acquire)
            {
                log::warn!("Cinema stream merge failed: {error}");
                state.error = Some(error.to_string());
            }
            worker.changed.notify_all();
        })?;
    Ok(Arc::new(Stream { buffer }))
}

unsafe extern "C" fn write_buffer(opaque: *mut c_void, data: *const u8, size: c_int) -> c_int {
    if size <= 0 {
        return 0;
    }
    // SAFETY: the worker retains Buffer until the output context is freed,
    // and FFmpeg provides a readable slice of size bytes for this callback.
    let buffer = unsafe { &*(opaque as *const Buffer) };
    // SAFETY: FFmpeg supplied a readable buffer of exactly size bytes.
    let data = unsafe { std::slice::from_raw_parts(data, size as usize) };
    let mut state = buffer.lock();
    while state.bytes.len() + data.len() > BUFFER_LIMIT && !buffer.cancel.load(Ordering::Acquire) {
        state = buffer
            .changed
            .wait(state)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
    }
    if buffer.cancel.load(Ordering::Acquire) {
        return -1;
    }
    state.bytes.extend(data);
    buffer.changed.notify_all();
    size
}

struct Output {
    format: *mut ff::AVFormatContext,
    io: *mut ff::AVIOContext,
}

impl Output {
    fn new(buffer: &Buffer) -> Result<Self> {
        let mut output = Self {
            format: std::ptr::null_mut(),
            io: std::ptr::null_mut(),
        };
        // SAFETY: FFmpeg allocates the context and AVIO buffer, which Output owns.
        unsafe {
            check(
                ff::avformat_alloc_output_context2(
                    &mut output.format,
                    std::ptr::null(),
                    c"matroska".as_ptr(),
                    std::ptr::null(),
                ),
                "create cinema muxer",
            )?;
            if output.format.is_null() {
                return Err(crate::Error::Unsupported(
                    "Matroska muxer unavailable".into(),
                ));
            }
            let bytes = ff::av_malloc(64 << 10) as *mut u8;
            if bytes.is_null() {
                return Err(crate::Error::Unsupported(
                    "Cannot allocate cinema mux buffer".into(),
                ));
            }
            output.io = ff::avio_alloc_context(
                bytes,
                64 << 10,
                1,
                buffer as *const Buffer as *mut c_void,
                None,
                Some(write_buffer),
                None,
            );
            if output.io.is_null() {
                ff::av_free(bytes as *mut c_void);
                return Err(crate::Error::Unsupported(
                    "Cannot allocate cinema mux I/O".into(),
                ));
            }
            (*output.format).pb = output.io;
            (*output.format).flags |= ff::AVFMT_FLAG_CUSTOM_IO as c_int;
        }
        Ok(output)
    }

    fn add_stream(&mut self, input: &Input, index: usize) -> Result<()> {
        // SAFETY: the selected input stream lives for this call and the
        // output context owns the new stream and its codec parameters.
        unsafe {
            let source = *input.streams()[index];
            let stream = ff::avformat_new_stream(self.format, std::ptr::null());
            if stream.is_null() {
                return Err(crate::Error::Unsupported(
                    "Cannot create cinema stream".into(),
                ));
            }
            check(
                ff::avcodec_parameters_copy((*stream).codecpar, source.codecpar),
                "copy cinema stream",
            )?;
            (*(*stream).codecpar).codec_tag = 0;
            (*stream).time_base = source.time_base;
        }
        Ok(())
    }

    fn header(&mut self) -> Result<()> {
        // SAFETY: options are owned locally and freed after the header call.
        unsafe {
            let mut options = std::ptr::null_mut();
            ff::av_dict_set(&mut options, c"live".as_ptr(), c"1".as_ptr(), 0);
            ff::av_dict_set(
                &mut options,
                c"cluster_time_limit".as_ptr(),
                c"500".as_ptr(),
                0,
            );
            let result = ff::avformat_write_header(self.format, &mut options);
            ff::av_dict_free(&mut options);
            check(result, "write cinema header")?;
        }
        Ok(())
    }

    fn write(&mut self, packet: &Packet, input: &Input, index: usize, output: usize) -> Result<()> {
        // SAFETY: packet and stream parameters remain valid until FFmpeg
        // consumes the packet. Both time bases belong to open contexts.
        unsafe {
            let src = (*input.streams()[index]).time_base;
            let dst = (**(*self.format).streams.add(output)).time_base;
            let p = &mut *packet.as_ptr();
            let origin = (input.origin() / q2d(src)) as i64;
            if p.pts != ff::AV_NOPTS_VALUE {
                p.pts -= origin;
            }
            if p.dts != ff::AV_NOPTS_VALUE {
                p.dts -= origin;
            }
            ff::av_packet_rescale_ts(packet.as_ptr(), src, dst);
            p.stream_index = output as c_int;
            p.pos = -1;
            check(
                ff::av_interleaved_write_frame(self.format, packet.as_ptr()),
                "write cinema packet",
            )?;
            ff::avio_flush(self.io);
        }
        Ok(())
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // SAFETY: the format and custom I/O are separately owned here.
        unsafe {
            if !self.format.is_null() {
                ff::avformat_free_context(self.format);
            }
            if !self.io.is_null() {
                ff::av_freep(&mut (*self.io).buffer as *mut *mut u8 as *mut c_void);
                ff::avio_context_free(&mut self.io);
            }
        }
    }
}

fn next(input: &mut Input, index: usize) -> Result<Option<Packet>> {
    let packet = Packet::new();
    loop {
        if !input.read(packet.as_ptr())? {
            return Ok(None);
        }
        if packet.stream_index() == index {
            return Ok(Some(packet));
        }
        // SAFETY: read just filled this owned packet.
        unsafe { ff::av_packet_unref(packet.as_ptr()) };
    }
}

fn packet_time(packet: &Packet, input: &Input, index: usize) -> f64 {
    // SAFETY: packet and input stream are valid while selecting the next packet.
    unsafe {
        let p = &*packet.as_ptr();
        let ts = if p.dts == ff::AV_NOPTS_VALUE {
            p.pts
        } else {
            p.dts
        };
        if ts == ff::AV_NOPTS_VALUE {
            return f64::NEG_INFINITY;
        }
        ts as f64 * q2d((*input.streams()[index]).time_base) - input.origin()
    }
}

fn remux(video: Arc<dyn ByteSource>, audio: Arc<dyn ByteSource>, buffer: &Buffer) -> Result<()> {
    let mut video = Input::open(video, "cinema-video", buffer.cancel.clone())?;
    let mut audio = Input::open(audio, "cinema-audio", buffer.cancel.clone())?;
    let vi = video
        .best_stream(ff::AVMEDIA_TYPE_VIDEO)
        .ok_or(crate::Error::NoStream("video"))?;
    let ai = audio
        .best_stream(ff::AVMEDIA_TYPE_AUDIO)
        .ok_or(crate::Error::NoStream("audio"))?;
    let mut output = Output::new(buffer)?;
    output.add_stream(&video, vi)?;
    output.add_stream(&audio, ai)?;
    output.header()?;
    let mut vp = next(&mut video, vi)?;
    let mut ap = next(&mut audio, ai)?;
    while !buffer.cancel.load(Ordering::Acquire) && (vp.is_some() || ap.is_some()) {
        let take_video = match (&vp, &ap) {
            (Some(v), Some(a)) => packet_time(v, &video, vi) <= packet_time(a, &audio, ai),
            (Some(_), None) => true,
            _ => false,
        };
        if take_video {
            output.write(vp.as_ref().unwrap(), &video, vi, 0)?;
            vp = next(&mut video, vi)?;
        } else {
            output.write(ap.as_ref().unwrap(), &audio, ai, 1)?;
            ap = next(&mut audio, ai)?;
        }
    }
    if !buffer.cancel.load(Ordering::Acquire) {
        // SAFETY: header was written and the output is still open.
        unsafe {
            check(ff::av_write_trailer(output.format), "finish cinema stream")?;
            ff::avio_flush(output.io);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fp_core::source::FileSource;

    #[test]
    fn merges_video_and_audio_without_a_file() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/h264_aac_180_LR.mp4");
        let video = Arc::new(FileSource::open(&path).unwrap());
        let audio = Arc::new(FileSource::open(&path).unwrap());
        let merged = stream(video, audio).unwrap();
        let mut bytes = Vec::new();
        let mut block = [0; 8192];
        loop {
            let n = merged.read_at(bytes.len() as u64, &mut block).unwrap();
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&block[..n]);
        }
        let input = Input::open(
            Arc::new(fp_core::source::MemorySource(bytes)),
            "merged.mkv",
            Arc::new(AtomicBool::new(false)),
        )
        .unwrap();
        assert!(input.best_stream(ff::AVMEDIA_TYPE_VIDEO).is_some());
        assert!(input.best_stream(ff::AVMEDIA_TYPE_AUDIO).is_some());
    }
}
