//! Surround sound (5.1, 6.1, 7.1) rendered to stereo as virtual speakers
//! around the listener, for the head's orientation, so the speakers stay in
//! place in the room as the viewer turns.
//!
//! Each speaker reaches each ear through a spherical head model (Brown and
//! Duda, "A structural model for binaural sound synthesis", 1998): a delay
//! for the extra path around the head, and a one-pole, one-zero filter for
//! the head's shadow, which takes high frequencies from the far ear and adds
//! some at the near one. A sphere has no outer ears, so a speaker in front
//! and its mirror image behind sound alike until the head turns; turning
//! moves them towards opposite ears, which is what tells them apart.

use super::ambisonic::{Quat, rotate_inverse};

/// The channels the resampler gives, in FFmpeg's 7.1 order:
/// FL, FR, FC, LFE, BL, BR, SL, SR.
pub const CHANNELS: usize = 8;
/// FFmpeg's channel mask for that layout (`AV_CH_LAYOUT_7POINT1`).
pub const LAYOUT_MASK: u64 = FL | FR | FC | LFE | BL | BR | SL | SR;

const FL: u64 = 1 << 0;
const FR: u64 = 1 << 1;
const FC: u64 = 1 << 2;
const LFE: u64 = 1 << 3;
const BL: u64 = 1 << 4;
const BR: u64 = 1 << 5;
const BC: u64 = 1 << 8;
const SL: u64 = 1 << 9;
const SR: u64 = 1 << 10;

/// Head radius (m) and the speed of sound (m/s).
const HEAD_RADIUS: f32 = 0.0875;
const SOUND_SPEED: f32 = 343.0;
/// The head shadow's least high-frequency gain, and the angle from the ear
/// where it falls (Brown and Duda's values).
const SHADOW_MIN: f32 = 0.1;
const SHADOW_MIN_ANGLE: f32 = 150.0 * std::f32::consts::PI / 180.0;
/// Each channel's level in the mix: FFmpeg's down-mix to stereo, so the
/// rendered sound is as loud as the down-mix was. Like it, the LFE channel
/// is left out.
const GAINS: [f32; CHANNELS] = [
    1.0,
    1.0,
    std::f32::consts::FRAC_1_SQRT_2,
    0.0,
    std::f32::consts::FRAC_1_SQRT_2,
    std::f32::consts::FRAC_1_SQRT_2,
    std::f32::consts::FRAC_1_SQRT_2,
    std::f32::consts::FRAC_1_SQRT_2,
];
/// Samples each speaker keeps for the delays: more than the longest,
/// `HEAD_RADIUS / SOUND_SPEED * (1 + π/2)`, 32 samples at 48 kHz.
const HISTORY: usize = 64;

/// Where each channel's speaker is, in degrees to the left of straight
/// ahead, for a source with channel mask `source`. 5.1 puts its pair of
/// surrounds at ±110° whether FFmpeg calls them side or back channels; 7.1
/// has both pairs, sides at ±100° and backs at ±145°.
fn azimuths(source: u64) -> [f32; CHANNELS] {
    let sides = source & (SL | SR) != 0;
    let backs = source & (BL | BR | BC) != 0;
    let (side, back) = match (sides, backs) {
        (true, true) => (100.0, 145.0),
        _ => (110.0, 110.0),
    };
    [30.0, -30.0, 0.0, 0.0, back, -back, side, -side]
}

/// How sound from a speaker reaches one ear.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Path {
    /// Delay in samples.
    delay: f32,
    /// The head shadow's high-frequency gain, `SHADOW_MIN` to 2.
    shadow: f32,
}

impl Path {
    /// For a speaker `angle` radians from the ear's axis (0: facing the ear).
    fn new(angle: f32, rate: f32) -> Path {
        use std::f32::consts::FRAC_PI_2;
        let around = if angle < FRAC_PI_2 {
            1.0 - angle.cos()
        } else {
            1.0 + angle - FRAC_PI_2
        };
        let s = SHADOW_MIN;
        Path {
            delay: HEAD_RADIUS / SOUND_SPEED * around * rate,
            shadow: (1.0 + s / 2.0)
                + (1.0 - s / 2.0) * (angle / SHADOW_MIN_ANGLE * std::f32::consts::PI).cos(),
        }
    }
}

/// One ear's head-shadow filter state.
#[derive(Clone, Copy, Debug, Default)]
struct Shadow {
    x1: f32,
    y1: f32,
}

/// Renders interleaved [`CHANNELS`]-channel frames to interleaved stereo.
pub struct Virtualizer {
    rate: f32,
    azimuths: [f32; CHANNELS],
    source: u64,
    /// Each speaker's recent samples, a ring written at `pos`.
    history: [[f32; HISTORY]; CHANNELS],
    pos: usize,
    /// Each speaker's paths to the left and right ears as last rendered,
    /// `None` until the first render.
    paths: Option<[[Path; 2]; CHANNELS]>,
    shadows: [[Shadow; 2]; CHANNELS],
    /// The filter's coefficients that don't change with the angle.
    beta: f32,
    k: f32,
}

impl Virtualizer {
    pub fn new(rate: u32) -> Virtualizer {
        Virtualizer {
            rate: rate as f32,
            azimuths: azimuths(0),
            source: u64::MAX,
            history: [[0.0; HISTORY]; CHANNELS],
            pos: 0,
            paths: None,
            shadows: [[Shadow::default(); 2]; CHANNELS],
            beta: 2.0 * SOUND_SPEED / HEAD_RADIUS,
            k: 2.0 * rate as f32,
        }
    }

    /// Forgets the sound so far, as after a skip.
    pub fn reset(&mut self) {
        self.history = [[0.0; HISTORY]; CHANNELS];
        self.shadows = [[Shadow::default(); 2]; CHANNELS];
        self.paths = None;
    }

    /// Each speaker's paths to the ears with the head at `head`.
    fn paths(&self, head: Quat) -> [[Path; 2]; CHANNELS] {
        self.azimuths.map(|deg| {
            let (sin, cos) = deg.to_radians().sin_cos();
            // The speaker's direction in OpenXR axes (X right, Z back), then
            // as the head sees it.
            let v = rotate_inverse(head, [-sin, 0.0, -cos]);
            // The left ear faces -X, the right +X.
            [-v[0], v[0]].map(|c| Path::new(c.clamp(-1.0, 1.0).acos(), self.rate))
        })
    }

    /// Renders `frames`, interleaved in the order of [`CHANNELS`], from a
    /// source with FFmpeg channel mask `source`, for the head at `head`.
    /// The ears' paths move smoothly from the last call's to this one's.
    pub fn render(&mut self, frames: &[f32], source: u64, head: Quat) -> Vec<f32> {
        if source != self.source {
            self.source = source;
            self.azimuths = azimuths(source);
        }
        let to = self.paths(head);
        let from = self.paths.unwrap_or(to);
        self.paths = Some(to);
        let frames = frames.as_chunks::<CHANNELS>().0;
        let n = frames.len() as f32;
        let (beta, k) = (self.beta, self.k);
        let norm = 1.0 / (beta + k);
        let a1 = (beta - k) * norm;
        let mut out = vec![0.0; frames.len() * 2];
        for (i, frame) in frames.iter().enumerate() {
            let t = (i + 1) as f32 / n;
            self.pos = (self.pos + 1) % HISTORY;
            for ch in 0..CHANNELS {
                let gain = GAINS[ch];
                self.history[ch][self.pos] = frame[ch] * gain;
                if gain == 0.0 {
                    continue;
                }
                for ear in 0..2 {
                    let (a, b) = (from[ch][ear], to[ch][ear]);
                    let delay = a.delay + (b.delay - a.delay) * t;
                    let shadow = a.shadow + (b.shadow - a.shadow) * t;
                    // Linear interpolation between the two samples around
                    // the fractional delay.
                    let whole = delay.floor();
                    let frac = delay - whole;
                    let at = (self.pos + HISTORY - whole as usize) % HISTORY;
                    let before = (at + HISTORY - 1) % HISTORY;
                    let h = &self.history[ch];
                    let x = h[at] + (h[before] - h[at]) * frac;
                    // Bilinear transform of (β + α s) / (β + s).
                    let b0 = (beta + shadow * k) * norm;
                    let b1 = (beta - shadow * k) * norm;
                    let f = &mut self.shadows[ch][ear];
                    let y = b0 * x + b1 * f.x1 - a1 * f.y1;
                    f.x1 = x;
                    f.y1 = y;
                    out[i * 2 + ear] += y;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::ambisonic::{IDENTITY, yaw};

    const RATE: u32 = 48_000;
    const FIVE_ONE: u64 = FL | FR | FC | LFE | SL | SR;

    /// `seconds` of a 1 kHz tone on channel `ch` alone.
    fn tone(ch: usize, seconds: f32) -> Vec<f32> {
        let n = (RATE as f32 * seconds) as usize;
        let mut v = vec![0.0; n * CHANNELS];
        for i in 0..n {
            v[i * CHANNELS + ch] = (i as f32 * 1000.0 * std::f32::consts::TAU / RATE as f32).sin();
        }
        v
    }

    /// Root-mean-square level of each ear, after the first 10 ms.
    fn levels(stereo: &[f32]) -> (f32, f32) {
        let frames = &stereo.as_chunks::<2>().0[480..];
        let rms = |e: usize| {
            (frames.iter().map(|f| f[e] * f[e]).sum::<f32>() / frames.len() as f32).sqrt()
        };
        (rms(0), rms(1))
    }

    fn render(ch: usize, head: Quat) -> (f32, f32) {
        let mut v = Virtualizer::new(RATE);
        levels(&v.render(&tone(ch, 0.1), FIVE_ONE, head))
    }

    #[test]
    fn centre_is_centred() {
        let (l, r) = render(2, IDENTITY);
        assert!((l - r).abs() < 1e-4, "{l} {r}");
    }

    #[test]
    fn front_left_is_louder_left() {
        let (l, r) = render(0, IDENTITY);
        assert!(l > r * 1.1, "{l} {r}");
    }

    #[test]
    fn front_left_reaches_the_left_ear_first() {
        let mut v = Virtualizer::new(RATE);
        let mut click = vec![0.0; 64 * CHANNELS];
        click[0] = 1.0;
        let out = v.render(&click, FIVE_ONE, IDENTITY);
        let first = |e: usize| {
            out.as_chunks::<2>()
                .0
                .iter()
                .position(|f| f[e].abs() > 1e-3)
                .unwrap()
        };
        assert!(first(0) < first(1), "{} {}", first(0), first(1));
    }

    #[test]
    fn turning_left_brings_front_left_to_the_middle() {
        let (l, r) = render(0, yaw(30f32.to_radians()));
        assert!((l - r).abs() < 1e-3, "{l} {r}");
    }

    #[test]
    fn turning_moves_front_and_back_apart() {
        // Head turned 90° left: the centre is now on the right, and the
        // left surround (110° left) just left of straight ahead.
        let turned = yaw(90f32.to_radians());
        let (l, r) = render(2, turned);
        assert!(r > l * 1.5, "centre {l} {r}");
        let (l, r) = render(6, turned);
        assert!(l > r, "left surround {l} {r}");
    }

    #[test]
    fn lfe_is_left_out_like_the_downmix() {
        assert_eq!(render(3, IDENTITY), (0.0, 0.0));
    }

    #[test]
    fn centre_is_as_loud_as_in_the_downmix() {
        // The down-mix puts the centre at -3 dB in each ear; for a centred
        // speaker the shadow takes a little of the treble off both ears.
        let mut v = Virtualizer::new(RATE);
        let mut steady = vec![0.0; 4800 * CHANNELS];
        for f in steady.chunks_mut(CHANNELS) {
            f[2] = 1.0;
        }
        let out = v.render(&steady, FIVE_ONE, IDENTITY);
        let last = &out[out.len() - 2..];
        for &e in last {
            assert!(
                (e - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3,
                "{last:?}"
            );
        }
    }

    #[test]
    fn rendering_in_parts_is_seamless() {
        let input = tone(0, 0.02);
        let whole = Virtualizer::new(RATE).render(&input, FIVE_ONE, IDENTITY);
        let mut v = Virtualizer::new(RATE);
        let half = input.len() / 2;
        let mut parts = v.render(&input[..half], FIVE_ONE, IDENTITY);
        parts.extend(v.render(&input[half..], FIVE_ONE, IDENTITY));
        for (a, b) in whole.iter().zip(&parts) {
            assert!((a - b).abs() < 1e-6);
        }
    }

    #[test]
    fn turning_quickly_does_not_click() {
        // A tone while the head turns 90° in 20 ms: no step between samples
        // much bigger than the tone's own.
        let mut v = Virtualizer::new(RATE);
        let input = tone(0, 0.04);
        let half = input.len() / 2;
        let mut out = v.render(&input[..half], FIVE_ONE, IDENTITY);
        out.extend(v.render(&input[half..], FIVE_ONE, yaw(-90f32.to_radians())));
        let steepest = out
            .as_chunks::<2>()
            .0
            .windows(2)
            .map(|w| (w[1][0] - w[0][0]).abs().max((w[1][1] - w[0][1]).abs()))
            .fold(0.0, f32::max);
        // A 1 kHz sine at 48 kHz steps at most 0.13 a sample; the near ear's
        // treble boost can double that.
        assert!(steepest < 0.3, "{steepest}");
    }

    #[test]
    fn seven_one_places_sides_and_backs_apart() {
        let a = azimuths(LAYOUT_MASK);
        assert_eq!((a[6], a[4]), (100.0, 145.0));
        let a = azimuths(FIVE_ONE);
        assert_eq!((a[6], a[4]), (110.0, 110.0));
        let a = azimuths(FL | FR | FC | LFE | BL | BR);
        assert_eq!(a[4], 110.0);
    }
}
