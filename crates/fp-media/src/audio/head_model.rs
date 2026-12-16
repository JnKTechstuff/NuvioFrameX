//! How sound from one direction reaches each ear, from a spherical head
//! (Brown and Duda, "A structural model for binaural sound synthesis",
//! 1998): a delay for the extra path around the head, and a one-pole,
//! one-zero filter for the head's shadow, which takes high frequencies from
//! the far ear and adds some at the near one.
//!
//! A sphere has no outer ears, so a sound in front and its mirror image
//! behind reach the ears alike until the head turns; turning moves them
//! towards opposite ears, which is what tells them apart.

/// Head radius (m) and the speed of sound (m/s).
const HEAD_RADIUS: f32 = 0.0875;
const SOUND_SPEED: f32 = 343.0;
/// The head shadow's least high-frequency gain, and the angle from the ear
/// where it falls (Brown and Duda's values).
const SHADOW_MIN: f32 = 0.1;
const SHADOW_MIN_ANGLE: f32 = 150.0 * std::f32::consts::PI / 180.0;
/// Samples each source keeps for the delays: more than the longest,
/// `HEAD_RADIUS / SOUND_SPEED * (1 + π/2)`, 32 samples at 48 kHz.
const HISTORY: usize = 64;

/// Where a sound comes from for the head, and how loud it is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Unit vector towards the sound in the head's axes (OpenXR: X right,
    /// Y up, Z back).
    pub direction: [f32; 3],
    pub gain: f32,
}

/// How sound reaches one ear.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Path {
    /// Delay in samples.
    delay: f32,
    /// The head shadow's high-frequency gain, `SHADOW_MIN` to 2.
    shadow: f32,
}

impl Path {
    /// For a sound `angle` radians from the ear's axis (0: facing the ear).
    fn new(angle: f32, rate: f32) -> Path {
        use std::f32::consts::{FRAC_PI_2, PI};
        let around = if angle < FRAC_PI_2 {
            1.0 - angle.cos()
        } else {
            1.0 + angle - FRAC_PI_2
        };
        let s = SHADOW_MIN;
        Path {
            delay: HEAD_RADIUS / SOUND_SPEED * around * rate,
            shadow: (1.0 + s / 2.0) + (1.0 - s / 2.0) * (angle / SHADOW_MIN_ANGLE * PI).cos(),
        }
    }

    /// Both ears' paths for a sound from `direction`.
    fn ears(direction: [f32; 3], rate: f32) -> [Path; 2] {
        // The left ear faces -X, the right +X.
        [-direction[0], direction[0]].map(|c| Path::new(c.clamp(-1.0, 1.0).acos(), rate))
    }
}

/// One source's recent samples and its ears' filter states.
#[derive(Clone, Copy)]
struct Source {
    /// A ring written at `pos`.
    history: [f32; HISTORY],
    pos: usize,
    /// Each ear's last input and output.
    shadows: [(f32, f32); 2],
}

impl Default for Source {
    fn default() -> Self {
        Source {
            history: [0.0; HISTORY],
            pos: 0,
            shadows: [(0.0, 0.0); 2],
        }
    }
}

/// Renders mono sources to the two ears.
pub struct HeadModel {
    rate: f32,
    sources: Vec<Source>,
    /// The filter's coefficients that don't change with the angle.
    beta: f32,
    k: f32,
}

impl HeadModel {
    pub fn new(rate: u32) -> HeadModel {
        HeadModel {
            rate: rate as f32,
            sources: Vec::new(),
            beta: 2.0 * SOUND_SPEED / HEAD_RADIUS,
            k: 2.0 * rate as f32,
        }
    }

    /// Forgets the sound so far, as after a skip.
    pub fn reset(&mut self) {
        self.sources.clear();
    }

    /// Adds source `index`'s `samples`, as the ears hear them, to the
    /// interleaved stereo `out`. The source moves smoothly from `from` to
    /// `to` over the samples.
    pub fn add(
        &mut self,
        index: usize,
        samples: &[f32],
        from: Placement,
        to: Placement,
        out: &mut [f32],
    ) {
        if self.sources.len() <= index {
            self.sources.resize(index + 1, Source::default());
        }
        let (paths_from, paths_to) = (
            Path::ears(from.direction, self.rate),
            Path::ears(to.direction, self.rate),
        );
        let (beta, k) = (self.beta, self.k);
        let norm = 1.0 / (beta + k);
        let a1 = (beta - k) * norm;
        let n = samples.len() as f32;
        let src = &mut self.sources[index];
        for (i, &x) in samples.iter().enumerate() {
            let t = (i + 1) as f32 / n;
            let gain = from.gain + (to.gain - from.gain) * t;
            src.pos = (src.pos + 1) % HISTORY;
            src.history[src.pos] = x * gain;
            for ear in 0..2 {
                let (a, b) = (paths_from[ear], paths_to[ear]);
                let delay = a.delay + (b.delay - a.delay) * t;
                let shadow = a.shadow + (b.shadow - a.shadow) * t;
                // Linear interpolation between the two samples around the
                // fractional delay.
                let whole = delay.floor();
                let frac = delay - whole;
                let at = (src.pos + HISTORY - whole as usize) % HISTORY;
                let before = (at + HISTORY - 1) % HISTORY;
                let x = src.history[at] + (src.history[before] - src.history[at]) * frac;
                // Bilinear transform of (β + α s) / (β + s).
                let b0 = (beta + shadow * k) * norm;
                let b1 = (beta - shadow * k) * norm;
                let (x1, y1) = &mut src.shadows[ear];
                let y = b0 * x + b1 * *x1 - a1 * *y1;
                (*x1, *y1) = (x, y);
                out[i * 2 + ear] += y;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;
    const FRONT: [f32; 3] = [0.0, 0.0, -1.0];
    const LEFT: [f32; 3] = [-1.0, 0.0, 0.0];

    fn at(direction: [f32; 3]) -> Placement {
        Placement {
            direction,
            gain: 1.0,
        }
    }

    /// `seconds` of a 1 kHz tone.
    fn tone(seconds: f32) -> Vec<f32> {
        let n = (RATE as f32 * seconds) as usize;
        (0..n)
            .map(|i| (i as f32 * 1000.0 * std::f32::consts::TAU / RATE as f32).sin())
            .collect()
    }

    /// Root-mean-square level of each ear, after the first 10 ms.
    fn levels(stereo: &[f32]) -> (f32, f32) {
        let frames = &stereo.as_chunks::<2>().0[480..];
        let rms = |e: usize| {
            (frames.iter().map(|f| f[e] * f[e]).sum::<f32>() / frames.len() as f32).sqrt()
        };
        (rms(0), rms(1))
    }

    fn render(p: Placement) -> (f32, f32) {
        let input = tone(0.1);
        let mut out = vec![0.0; input.len() * 2];
        HeadModel::new(RATE).add(0, &input, p, p, &mut out);
        levels(&out)
    }

    #[test]
    fn front_is_centred() {
        let (l, r) = render(at(FRONT));
        assert!((l - r).abs() < 1e-4, "{l} {r}");
    }

    #[test]
    fn left_is_louder_left() {
        let (l, r) = render(at(LEFT));
        assert!(l > r * 1.5, "{l} {r}");
    }

    #[test]
    fn left_reaches_the_left_ear_first() {
        let mut click = vec![0.0; 64];
        click[0] = 1.0;
        let mut out = vec![0.0; 128];
        HeadModel::new(RATE).add(0, &click, at(LEFT), at(LEFT), &mut out);
        let first = |e: usize| {
            out.as_chunks::<2>()
                .0
                .iter()
                .position(|f| f[e].abs() > 1e-3)
                .unwrap()
        };
        assert!(first(0) + 20 < first(1), "{} {}", first(0), first(1));
    }

    #[test]
    fn gain_scales_the_sound() {
        let (l, _) = render(at(FRONT));
        let (half, _) = render(Placement {
            direction: FRONT,
            gain: 0.5,
        });
        assert!((half - l / 2.0).abs() < 1e-4, "{half} {l}");
    }

    #[test]
    fn steady_sound_from_the_front_keeps_its_level() {
        let mut out = vec![0.0; 9600];
        HeadModel::new(RATE).add(0, &[1.0; 4800], at(FRONT), at(FRONT), &mut out);
        assert!(out[out.len() - 2..].iter().all(|e| (e - 1.0).abs() < 1e-3));
    }

    #[test]
    fn rendering_in_parts_is_seamless() {
        let input = tone(0.02);
        let mut whole = vec![0.0; input.len() * 2];
        HeadModel::new(RATE).add(0, &input, at(LEFT), at(LEFT), &mut whole);
        let mut m = HeadModel::new(RATE);
        let half = input.len() / 2;
        let mut parts = vec![0.0; input.len() * 2];
        let (a, b) = parts.split_at_mut(half * 2);
        m.add(0, &input[..half], at(LEFT), at(LEFT), a);
        m.add(0, &input[half..], at(LEFT), at(LEFT), b);
        for (a, b) in whole.iter().zip(&parts) {
            assert!((a - b).abs() < 1e-6);
        }
    }

    #[test]
    fn moving_quickly_does_not_click() {
        // A tone that swings from the left to the right in 20 ms: no step
        // between samples much bigger than the tone's own.
        let input = tone(0.04);
        let half = input.len() / 2;
        let mut m = HeadModel::new(RATE);
        let mut out = vec![0.0; input.len() * 2];
        let (a, b) = out.split_at_mut(half * 2);
        m.add(0, &input[..half], at(LEFT), at(LEFT), a);
        m.add(0, &input[half..], at(LEFT), at([1.0, 0.0, 0.0]), b);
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
}
