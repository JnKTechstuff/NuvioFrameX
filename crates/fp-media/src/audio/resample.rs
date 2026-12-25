//! Converts decoded audio frames to interleaved f32 at 48 kHz.

use crate::decode::Frame;
use crate::{Error, Result, check};
use fp_ffmpeg_sys as ff;

/// The channels a [`Resampler`] gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layout {
    /// Down-mixed to stereo.
    Stereo,
    /// First-order ambisonics, kept as the source has them.
    Ambisonic,
    /// Surround, as 7.1 in FFmpeg's order ([`super::surround`]).
    Surround,
}

pub struct Resampler {
    swr: *mut ff::SwrContext,
    key: (i32, i32, i32, u64),
    out_layout: ff::AVChannelLayout,
    pub out_channels: u32,
    pub layout: Layout,
    /// The channel mask of the last frame converted (0 if it had none).
    pub source_mask: u64,
}

// SAFETY: used by the audio thread only.
unsafe impl Send for Resampler {}

impl Resampler {
    pub fn new(layout: Layout) -> Resampler {
        // SAFETY: zeroed layout is the documented "unset" state.
        let mut out_layout: ff::AVChannelLayout = unsafe { std::mem::zeroed() };
        let ch = match layout {
            Layout::Stereo => 2,
            Layout::Ambisonic => 4,
            Layout::Surround => super::surround::CHANNELS as u32,
        };
        // SAFETY: out_layout is an unset layout owned here.
        unsafe {
            if layout == Layout::Surround {
                ff::av_channel_layout_from_mask(&mut out_layout, super::surround::LAYOUT_MASK);
            } else {
                ff::av_channel_layout_default(&mut out_layout, ch as i32);
            }
        }
        Resampler {
            swr: std::ptr::null_mut(),
            key: (0, 0, 0, 0),
            out_layout,
            out_channels: ch,
            layout,
            source_mask: 0,
        }
    }

    /// Converts one frame, appending samples to `out`.
    pub fn convert(&mut self, frame: &Frame, out: &mut Vec<f32>) -> Result<()> {
        if frame.as_ptr().is_null() {
            return Ok(());
        }
        // SAFETY: frame is a decoded audio frame; swr is (re)created to match it.
        unsafe {
            let f = &*frame.as_ptr();
            if f.nb_samples <= 0 || f.sample_rate <= 0 || f.ch_layout.nb_channels <= 0 {
                return Ok(());
            }
            if self.out_channels == f.ch_layout.nb_channels as u32
                && f.ch_layout.order == ff::AV_CHANNEL_ORDER_AMBISONIC
                && self.out_layout.order != ff::AV_CHANNEL_ORDER_AMBISONIC
            {
                ff::av_channel_layout_uninit(&mut self.out_layout);
                ff::av_channel_layout_copy(&mut self.out_layout, &f.ch_layout);
                ff::swr_free(&mut self.swr);
            }
            let key = (
                f.format,
                f.sample_rate,
                f.ch_layout.nb_channels,
                f.ch_layout.u.mask,
            );
            if self.swr.is_null() || key != self.key {
                ff::swr_free(&mut self.swr);
                // A surround source whose channels aren't named is taken to
                // have the usual ones for its count, so they can be placed.
                let mut in_layout: ff::AVChannelLayout = std::mem::zeroed();
                if self.layout == Layout::Surround
                    && f.ch_layout.order != ff::AV_CHANNEL_ORDER_NATIVE
                {
                    ff::av_channel_layout_default(&mut in_layout, f.ch_layout.nb_channels);
                } else {
                    check(
                        ff::av_channel_layout_copy(&mut in_layout, &f.ch_layout),
                        "audio layout",
                    )?;
                }
                self.source_mask = if in_layout.order == ff::AV_CHANNEL_ORDER_NATIVE {
                    in_layout.u.mask
                } else {
                    0
                };
                let mut swr = std::ptr::null_mut();
                let made = check(
                    ff::swr_alloc_set_opts2(
                        &mut swr,
                        &self.out_layout,
                        ff::AV_SAMPLE_FMT_FLT,
                        super::RATE as i32,
                        &in_layout,
                        f.format,
                        f.sample_rate,
                        0,
                        std::ptr::null_mut(),
                    ),
                    "audio resampler",
                );
                ff::av_channel_layout_uninit(&mut in_layout);
                made?;
                check(ff::swr_init(swr), "audio resampler init")?;
                self.swr = swr;
                self.key = key;
            }
            let max_out = ff::swr_get_out_samples(self.swr, f.nb_samples).max(0) as usize + 32;
            let ch = self.out_channels as usize;
            let start = out.len();
            out.resize(start + max_out * ch, 0.0);
            let dst = out[start..].as_mut_ptr() as *mut u8;
            let n = ff::swr_convert(
                self.swr,
                &dst,
                max_out as i32,
                f.extended_data as *mut *const u8,
                f.nb_samples,
            );
            if n < 0 {
                out.truncate(start);
                return Err(Error::Ffmpeg {
                    context: "resample",
                    code: n,
                    message: ff::err_to_string(n),
                });
            }
            out.truncate(start + n as usize * ch);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        // SAFETY: frees our context; recreated lazily.
        unsafe { ff::swr_free(&mut self.swr) };
    }
}

impl Drop for Resampler {
    fn drop(&mut self) {
        // SAFETY: frees our own state.
        unsafe {
            ff::swr_free(&mut self.swr);
            ff::av_channel_layout_uninit(&mut self.out_layout);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::surround;

    /// 48 kHz planar float frame of `mask`'s channels, `n` samples, with
    /// channel `ch` (in the layout's order) at 0.5 and the others silent.
    fn frame(mask: u64, n: i32, ch: usize) -> Frame {
        let f = Frame::new();
        // SAFETY: a freshly allocated frame, given a layout and buffers
        // before its planes are written.
        unsafe {
            let p = &mut *f.as_ptr();
            p.format = ff::AV_SAMPLE_FMT_FLTP;
            p.sample_rate = 48_000;
            p.nb_samples = n;
            ff::av_channel_layout_from_mask(&mut p.ch_layout, mask);
            assert_eq!(ff::av_frame_get_buffer(p, 0), 0);
            for c in 0..p.ch_layout.nb_channels as usize {
                let plane =
                    std::slice::from_raw_parts_mut(*p.extended_data.add(c) as *mut f32, n as usize);
                plane.fill(if c == ch { 0.5 } else { 0.0 });
            }
        }
        f
    }

    /// The level of each output channel once the resampler has settled.
    fn levels(layout: Layout, mask: u64, ch: usize) -> Vec<f32> {
        let mut r = Resampler::new(layout);
        let mut out = Vec::new();
        for _ in 0..4 {
            r.convert(&frame(mask, 1024, ch), &mut out).unwrap();
        }
        let n = r.out_channels as usize;
        out[out.len() - n..].to_vec()
    }

    const FIVE_ONE_SIDE: u64 = 0x60f; // FL FR FC LFE SL SR
    const FIVE_ONE_BACK: u64 = 0x3f; // FL FR FC LFE BL BR

    #[test]
    fn surround_keeps_each_channel_in_its_place() {
        // 5.1 (side): FL FR FC LFE SL SR → 7.1: FL FR FC LFE BL BR SL SR.
        for (from, to) in [(0, 0), (1, 1), (2, 2), (3, 3), (4, 6), (5, 7)] {
            let got = levels(Layout::Surround, FIVE_ONE_SIDE, from);
            for (c, &v) in got.iter().enumerate() {
                let want = if c == to { 0.5 } else { 0.0 };
                assert!((v - want).abs() < 1e-3, "{from} → {got:?}");
            }
        }
        // 5.1 (back) surrounds land on the back pair.
        let got = levels(Layout::Surround, FIVE_ONE_BACK, 4);
        assert!((got[4] - 0.5).abs() < 1e-3, "{got:?}");
    }

    #[test]
    fn surround_remembers_the_source_channels() {
        let mut r = Resampler::new(Layout::Surround);
        let mut out = Vec::new();
        r.convert(&frame(FIVE_ONE_SIDE, 256, 0), &mut out).unwrap();
        assert_eq!(r.source_mask, FIVE_ONE_SIDE);
        assert_eq!(r.out_channels as usize, surround::CHANNELS);
    }

    #[test]
    fn our_downmix_is_ffmpegs() {
        // Each channel on its own, through FFmpeg's down-mix and through
        // ours after the surround layout: the same stereo.
        const SEVEN_ONE: u64 = surround::LAYOUT_MASK;
        for (mask, channels) in [(FIVE_ONE_SIDE, 6), (FIVE_ONE_BACK, 6), (SEVEN_ONE, 8)] {
            for ch in 0..channels {
                let theirs = levels(Layout::Stereo, mask, ch);
                let ours = surround::downmix(
                    &levels(Layout::Surround, mask, ch),
                    &[1.0; surround::CHANNELS],
                );
                for (a, b) in theirs.iter().zip(&ours) {
                    assert!((a - b).abs() < 1e-5, "{mask:x} {ch}: {theirs:?} {ours:?}");
                }
            }
        }
    }

    #[test]
    fn stereo_still_down_mixes() {
        // The front left channel stays on the left.
        let got = levels(Layout::Stereo, FIVE_ONE_SIDE, 0);
        assert!(
            (got[0] - 0.5).abs() < 1e-3 && got[1].abs() < 1e-3,
            "{got:?}"
        );
    }
}
