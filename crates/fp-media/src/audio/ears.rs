//! How sound from any direction reaches each ear: measurements of a dummy
//! head (subject D1 of the SADIE II database, University of York, Apache
//! 2.0), packed by `tools/sound/make_ears.py` as a delay and a short filter
//! for each direction.
//!
//! The outer ears make a sound behind duller than the same one in front,
//! which tells the two apart before the head has turned.

use std::sync::LazyLock;

/// Directions measured: rows from straight down to straight up, each going
/// round to the left from straight ahead.
const ELEVATIONS: usize = 13;
const AZIMUTHS: usize = 80;
/// Filter length in samples at 48 kHz.
const TAPS: usize = 128;
/// What the packed filters' full scale stands for.
const SCALE: f32 = 4.0;
/// Samples rendered with one pair of filters, blending into the next pair:
/// under 3 ms.
const BLOCK: usize = 128;
/// Samples each source keeps for the delays: more than the longest, 36.
const HISTORY: usize = 64;

/// The left ear's delays (samples) and filters by direction; the right ear
/// is its mirror image.
struct Table {
    delays: Vec<f32>,
    filters: Vec<[f32; TAPS]>,
}

static TABLE: LazyLock<Table> = LazyLock::new(|| {
    let bytes = include_bytes!("ears.bin");
    let (head, rest) = bytes.split_at(10);
    let sizes = [ELEVATIONS, AZIMUTHS, TAPS].map(|n| (n as u16).to_le_bytes());
    assert!(head[..4] == *b"EARS" && head[4..] == *sizes.as_flattened());
    let (delays, filters) = rest.split_at(ELEVATIONS * AZIMUTHS * 2);
    Table {
        delays: (delays.as_chunks::<2>().0.iter())
            .map(|&b| f32::from(u16::from_le_bytes(b)) / 256.0)
            .collect(),
        filters: (filters.as_chunks::<{ TAPS * 2 }>().0.iter())
            .map(|f| {
                let taps = f.as_chunks::<2>().0;
                std::array::from_fn(|i| f32::from(i16::from_le_bytes(taps[i])) / 32767.0 * SCALE)
            })
            .collect(),
    }
});

/// Where a sound comes from for the head, and how loud it is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Unit vector towards the sound in the head's axes (OpenXR: X right,
    /// Y up, Z back).
    pub direction: [f32; 3],
    pub gain: f32,
}

/// How sound from one direction reaches one ear.
#[derive(Clone, Copy, PartialEq)]
struct Path {
    /// Delay in samples.
    delay: f32,
    filter: [f32; TAPS],
}

impl Path {
    /// To the left ear from `direction`, blended from the four measurements
    /// around it.
    fn left([x, y, z]: [f32; 3]) -> Path {
        let up = y.clamp(-1.0, 1.0).asin().to_degrees();
        let left = (-x).atan2(-z).to_degrees().rem_euclid(360.0);
        let row = (up + 90.0) / 180.0 * (ELEVATIONS - 1) as f32;
        let column = left / 360.0 * AZIMUTHS as f32;
        let (r, c) = (
            (row as usize).min(ELEVATIONS - 2),
            column as usize % AZIMUTHS,
        );
        let (fr, fc) = (row - r as f32, column - column.floor());
        let next = (c + 1) % AZIMUTHS;
        let mut path = Path {
            delay: 0.0,
            filter: [0.0; TAPS],
        };
        for (r, c, share) in [
            (r, c, (1.0 - fr) * (1.0 - fc)),
            (r, next, (1.0 - fr) * fc),
            (r + 1, c, fr * (1.0 - fc)),
            (r + 1, next, fr * fc),
        ] {
            let at = r * AZIMUTHS + c;
            path.delay += TABLE.delays[at] * share;
            for (f, m) in path.filter.iter_mut().zip(&TABLE.filters[at]) {
                *f += m * share;
            }
        }
        path
    }

    /// To both ears.
    fn ears([x, y, z]: [f32; 3]) -> [Path; 2] {
        [Path::left([x, y, z]), Path::left([-x, y, z])]
    }
}

/// One source's recent samples, and where it last was.
struct Source {
    /// The last `HISTORY` samples, then room for a block.
    dry: [f32; HISTORY + BLOCK],
    /// Each ear's last `TAPS - 1` delayed samples, then room for a block.
    late: [[f32; TAPS - 1 + BLOCK]; 2],
    /// The direction the last block ended with, and its paths.
    last: Option<([f32; 3], Box<[Path; 2]>)>,
}

impl Default for Source {
    fn default() -> Self {
        Source {
            dry: [0.0; HISTORY + BLOCK],
            late: [[0.0; TAPS - 1 + BLOCK]; 2],
            last: None,
        }
    }
}

/// Renders mono sources at 48 kHz to the two ears.
#[derive(Default)]
pub struct Ears {
    sources: Vec<Source>,
}

impl Ears {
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
            self.sources.resize_with(index + 1, Source::default);
        }
        let source = &mut self.sources[index];
        let all = samples.len() as f32;
        let (mut done, mut out) = (0, out);
        for block in samples.chunks(BLOCK) {
            let n = block.len();
            let (start, end) = (done as f32 / all, (done + n) as f32 / all);
            done += n;
            let gains = [start, end].map(|t| from.gain + (to.gain - from.gain) * t);
            source.render(
                block,
                gains,
                between(from.direction, to.direction, end),
                out,
            );
            out = &mut out[n * 2..];
        }
    }
}

impl Source {
    /// Adds a block of at most [`BLOCK`] samples to `out`, its gain going
    /// from the first of `gains` to the second and its direction from the
    /// last block's to `direction`.
    fn render(&mut self, block: &[f32], gains: [f32; 2], direction: [f32; 3], out: &mut [f32]) {
        let n = block.len();
        self.take_in(block, gains);
        let start = || (direction, Box::new(Path::ears(direction)));
        let (at, from) = self.last.take().unwrap_or_else(start);
        let to = (!near(at, direction)).then(|| Box::new(Path::ears(direction)));
        for ear in 0..2 {
            let from = &from[ear];
            let to = to.as_ref().map(|to| &to[ear]);
            self.delay(ear, n, from.delay, to.unwrap_or(from).delay);
            let mut heard = self.filter(ear, n, &from.filter);
            if let Some(to) = to {
                let after = self.filter(ear, n, &to.filter);
                for (i, (h, a)) in heard.iter_mut().zip(&after).enumerate() {
                    *h += (a - *h) * (i + 1) as f32 / n as f32;
                }
            }
            for (frame, h) in out.as_chunks_mut::<2>().0.iter_mut().zip(&heard[..n]) {
                frame[ear] += h;
            }
        }
        self.make_room(n);
        self.last = Some(to.map_or((at, from), |to| (direction, to)));
    }

    fn take_in(&mut self, block: &[f32], [from, to]: [f32; 2]) {
        let step = (to - from) / block.len() as f32;
        for (i, (d, x)) in self.dry[HISTORY..].iter_mut().zip(block).enumerate() {
            *d = x * (from + step * (i + 1) as f32);
        }
    }

    /// Fills the ear's late samples from the dry ones, `from` to `to`
    /// samples later.
    fn delay(&mut self, ear: usize, n: usize, from: f32, to: f32) {
        let step = (to - from) / n as f32;
        for (i, late) in self.late[ear][TAPS - 1..][..n].iter_mut().enumerate() {
            let delay = from + step * (i + 1) as f32;
            let whole = delay as usize;
            // The curve through the four samples around (Catmull-Rom),
            // which keeps more treble than a straight line.
            let at = HISTORY + i - whole;
            let [a, b, c, d] = [at + 1, at, at - 1, at - 2].map(|i| self.dry[i]);
            let t = delay - whole as f32;
            *late = b + 0.5
                * t
                * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
        }
    }

    /// The ear's late samples through `filter`.
    fn filter(&self, ear: usize, n: usize, filter: &[f32; TAPS]) -> [f32; BLOCK] {
        let mut out = [0.0; BLOCK];
        for (k, h) in filter.iter().enumerate() {
            let late = &self.late[ear][TAPS - 1 - k..][..n];
            for (o, x) in out[..n].iter_mut().zip(late) {
                *o += h * x;
            }
        }
        out
    }

    /// Moves the last samples to the front for the next block.
    fn make_room(&mut self, n: usize) {
        self.dry.copy_within(n..n + HISTORY, 0);
        for late in &mut self.late {
            late.copy_within(n..n + TAPS - 1, 0);
        }
    }
}

/// Whether two directions are under a quarter of a degree apart, too little
/// to hear: a head is never quite still.
fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    [0, 1, 2].map(|i| (a[i] - b[i]).powi(2)).iter().sum::<f32>() < 0.004 * 0.004
}

/// The direction `t` of the way from `a` to `b`.
fn between(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    if a == b || t >= 1.0 {
        return b;
    }
    let v = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
    let length = v.iter().map(|c| c * c).sum::<f32>().sqrt();
    if length < 1e-3 {
        // Straight across: there is no way to prefer.
        return b;
    }
    v.map(|c| c / length)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRONT: [f32; 3] = [0.0, 0.0, -1.0];
    const BACK: [f32; 3] = [0.0, 0.0, 1.0];
    const LEFT: [f32; 3] = [-1.0, 0.0, 0.0];
    const RIGHT: [f32; 3] = [1.0, 0.0, 0.0];

    fn at(direction: [f32; 3]) -> Placement {
        Placement {
            direction,
            gain: 1.0,
        }
    }

    /// `seconds` of a tone.
    fn tone(hz: f32, seconds: f32) -> Vec<f32> {
        let n = (48_000.0 * seconds) as usize;
        (0..n)
            .map(|i| (i as f32 * hz * std::f32::consts::TAU / 48_000.0).sin())
            .collect()
    }

    fn render(input: &[f32], p: Placement) -> Vec<f32> {
        let mut out = vec![0.0; input.len() * 2];
        Ears::default().add(0, input, p, p, &mut out);
        out
    }

    /// Each ear's level against the tone's, in dB, after the first 10 ms.
    fn levels(hz: f32, direction: [f32; 3]) -> [f32; 2] {
        let out = render(&tone(hz, 0.1), at(direction));
        let frames = &out.as_chunks::<2>().0[480..];
        [0, 1].map(|e| {
            let power = frames.iter().map(|f| f[e] * f[e]).sum::<f32>() / frames.len() as f32;
            10.0 * (power * 2.0).log10()
        })
    }

    #[test]
    fn front_is_centred_and_as_loud_as_the_channel() {
        for hz in [100.0, 300.0, 1000.0, 3000.0] {
            let [l, r] = levels(hz, FRONT);
            assert!((l - r).abs() < 0.01, "{hz} Hz: {l} {r}");
            assert!(l.abs() < 2.5, "{hz} Hz: {l}");
        }
    }

    #[test]
    fn a_side_is_louder_and_earlier_in_its_ear() {
        let [l, r] = levels(3000.0, LEFT);
        assert!(l > r + 6.0, "{l} {r}");
        let mut click = vec![0.0; 128];
        click[0] = 1.0;
        let out = render(&click, at(LEFT));
        let first = |e: usize| {
            let frames = out.as_chunks::<2>().0;
            frames.iter().position(|f| f[e].abs() > 0.02).unwrap()
        };
        // About 0.7 ms between the ears.
        assert!(
            (28..=38).contains(&(first(1) - first(0))),
            "{} {}",
            first(0),
            first(1)
        );
    }

    #[test]
    fn right_is_the_mirror_image_of_left() {
        let input = tone(700.0, 0.05);
        let (l, r) = (render(&input, at(LEFT)), render(&input, at(RIGHT)));
        for (a, b) in l.as_chunks::<2>().0.iter().zip(r.as_chunks::<2>().0) {
            assert!((a[0] - b[1]).abs() < 1e-5 && (a[1] - b[0]).abs() < 1e-5);
        }
    }

    #[test]
    fn behind_is_duller_than_in_front() {
        let (front, back) = (levels(12_500.0, FRONT)[0], levels(12_500.0, BACK)[0]);
        assert!(back < front - 4.0, "{front} {back}");
    }

    #[test]
    fn gain_scales_the_sound() {
        let input = tone(1000.0, 0.02);
        let whole = render(&input, at(LEFT));
        let half = render(
            &input,
            Placement {
                gain: 0.5,
                ..at(LEFT)
            },
        );
        for (a, b) in whole.iter().zip(&half) {
            assert!((a / 2.0 - b).abs() < 1e-5);
        }
    }

    #[test]
    fn rendering_in_parts_is_seamless() {
        let input = tone(1000.0, 0.02);
        let whole = render(&input, at(LEFT));
        let mut ears = Ears::default();
        let mut parts = vec![0.0; input.len() * 2];
        // Not a whole number of blocks.
        let (a, b) = parts.split_at_mut(333 * 2);
        ears.add(0, &input[..333], at(LEFT), at(LEFT), a);
        ears.add(0, &input[333..], at(LEFT), at(LEFT), b);
        for (a, b) in whole.iter().zip(&parts) {
            assert!((a - b).abs() < 1e-5);
        }
    }

    #[test]
    fn moving_quickly_does_not_click() {
        // A tone that goes from the left to halfway in front in 20 ms, far
        // faster than a head turns: no step between samples much bigger
        // than when it stays in either place.
        let halfway = [-0.707, 0.0, -0.707];
        let steepest = |from: [f32; 3], to: [f32; 3]| {
            let input = tone(1000.0, 0.04);
            let half = input.len() / 2;
            let mut ears = Ears::default();
            let mut out = vec![0.0; input.len() * 2];
            let (a, b) = out.split_at_mut(half * 2);
            ears.add(0, &input[..half], at(from), at(from), a);
            ears.add(0, &input[half..], at(from), at(to), b);
            (out[960..].as_chunks::<2>().0.windows(2))
                .map(|w| (w[1][0] - w[0][0]).abs().max((w[1][1] - w[0][1]).abs()))
                .fold(0.0, f32::max)
        };
        let still = steepest(LEFT, LEFT).max(steepest(halfway, halfway));
        let moving = steepest(LEFT, halfway);
        assert!(moving < still * 1.05, "{still} {moving}");
    }

    #[test]
    fn every_direction_blends_without_a_seam() {
        // Neighbouring directions sound nearly alike, over the top and past
        // straight ahead too.
        let path = |up: f32, left: f32| {
            let (up, left) = (up.to_radians(), left.to_radians());
            Path::left([-left.sin() * up.cos(), up.sin(), -left.cos() * up.cos()])
        };
        for up in [-90.0, -89.9, -40.0, 0.0, 14.9, 89.9, 90.0] {
            for left in [0.0, 4.4, 179.9, 359.9] {
                let (a, b) = (path(up, left), path((up + 0.2_f32).min(90.0), left + 0.2));
                let apart: f32 = (a.filter.iter().zip(&b.filter))
                    .map(|(a, b)| (a - b).powi(2))
                    .sum();
                let size: f32 = a.filter.iter().map(|a| a * a).sum();
                assert!(apart < size * 0.02, "{up} {left}: {apart} of {size}");
                assert!((a.delay - b.delay).abs() < 0.5, "{up} {left}");
                assert!((1.0..HISTORY as f32 - 3.0).contains(&a.delay));
            }
        }
    }
}
