//! Tells how a video packs its eyes by its picture: in side-by-side and
//! top/bottom 3D the frame's two halves show the same scene, and in 2D they
//! don't.
//!
//! Each half is compared block by block, a block found again in the other
//! half within the reach of 3D depth. Only detail counts: a block's rows and
//! columns are levelled first, as straight edges (black bars, a horizon)
//! look alike in both halves of any video.
//!
//! YouTube's VR180 videos squeeze two 180° eyes into about 16:9, the shape of
//! a half side-by-side film, but put a soft black frame with round corners
//! round each, which no film has.

use crate::format::{Projection, StereoLayout, VideoFormat, cubemap_shape};

/// Each eye's picture is compared at this many pixels square.
const SIDE: usize = 128;
const BLOCK: usize = 16;
/// How far sideways a block may be in the other eye, in pixels of [`SIDE`]:
/// 9% of the picture.
const REACH: usize = 12;
/// The least detail of a block that is compared, in 8-bit levels.
const MIN_DETAIL: f32 = 3.0;
/// Blocks correlated this well show the same thing.
const SAME: f32 = 0.8;
/// The least blocks with detail a picture is judged by.
const MIN_BLOCKS: usize = 8;
/// The share of blocks found in the other half from which the halves are the
/// two eyes, and up to which they are parts of one picture. Measured on real
/// films and VR videos: 3D is nearly always above 0.4, 2D below 0.15.
const EYES: f32 = 0.35;
const ONE_PICTURE: f32 = 0.2;
/// Frames that must agree.
const AGREE: usize = 2;
/// Correlation of a picture's left and right edges from which they join up,
/// as a 360° picture's do: 0.65 or more there, under 0.3 in films.
const JOINED: f32 = 0.5;
/// YouTube's frame round a VR180 eye, in pixels of [`SIDE`] and 8-bit levels:
/// the rim is darker than `RIM_DARK`, and `FRAME` in from the middle of each
/// side the picture is brighter than `INSIDE_LIT`, 44 or more in real ones.
const RIM_DARK: f32 = 24.0;
const FRAME: usize = 10;
const INSIDE_LIT: f32 = 30.0;

/// Where in a video to take frames from, as shares of its length, until
/// [`Halves::format`] has an answer. The first is the library thumbnail's.
pub const POSITIONS: [f64; 5] = [0.2, 0.5, 0.35, 0.65, 0.8];
/// The size frames are best given at: each half still fills what it is
/// compared at.
pub const PICTURE: u32 = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Packing {
    SideBySide,
    TopBottom,
    /// One picture: 2D.
    One,
}

/// What a video's frames said so far.
#[derive(Clone, Debug, Default)]
pub struct Halves {
    /// Each telling frame's packing, and how well the left and right edges
    /// of one eye's picture match where they have detail.
    seen: Vec<(Packing, Option<f32>)>,
    /// The left eye of side-by-side frames, each pixel at its brightest in
    /// any of them.
    left_eye: Vec<f32>,
}

impl Halves {
    /// Looks at one whole frame, an RGBA picture `width` x `height`.
    pub fn look(&mut self, rgba: &[u8], width: usize, height: usize) {
        let pixels = rgba.as_chunks::<4>().0;
        if width < 2 || height < 2 || pixels.len() < width * height {
            return;
        }
        let picture = Picture {
            luma: pixels
                .iter()
                .map(|p| {
                    0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2])
                })
                .collect(),
            width,
            height,
        };
        let (half_w, half_h) = (width / 2, height / 2);
        let left = picture.part(0, 0, half_w, height);
        let side_by_side = alike(&left, &picture.part(half_w, 0, half_w, height));
        let top_bottom = alike(
            &picture.part(0, 0, width, half_h),
            &picture.part(0, half_h, width, half_h),
        );
        let packing = match (side_by_side, top_bottom) {
            (Some(s), Some(t)) if s <= ONE_PICTURE && t <= ONE_PICTURE => Packing::One,
            (Some(s), t) if s >= EYES && t.unwrap_or(0.0) <= ONE_PICTURE => Packing::SideBySide,
            (s, Some(t)) if t >= EYES && s.unwrap_or(0.0) <= ONE_PICTURE => Packing::TopBottom,
            _ => return,
        };
        if packing == Packing::SideBySide {
            self.left_eye.resize(left.len(), 0.0);
            for (brightest, v) in self.left_eye.iter_mut().zip(left) {
                *brightest = brightest.max(v);
            }
        }
        let (eye_w, eye_h) = match packing {
            Packing::SideBySide => (half_w, height),
            Packing::TopBottom => (width, half_h),
            Packing::One => (width, height),
        };
        self.seen.push((packing, picture.edges_match(eye_w, eye_h)));
    }

    /// The format of a video shown `width` x `height`, once enough frames
    /// agree.
    pub fn format(&self, width: u32, height: u32) -> Option<VideoFormat> {
        // A cubemap's halves are never alike, and it is no flat picture.
        if width == 0 || height == 0 || cubemap_shape(width, height) {
            return None;
        }
        let packing = self.packing()?;
        if packing == Packing::SideBySide && framed(&self.left_eye) {
            return Some(VideoFormat::new(
                Projection::EQUIRECT_180,
                StereoLayout::SideBySide,
            ));
        }
        let edges: Vec<f32> = self
            .seen
            .iter()
            .filter(|s| s.0 == packing)
            .filter_map(|s| s.1)
            .collect();
        // None: the edges were always dark or plain.
        let joined =
            (!edges.is_empty()).then(|| edges.iter().sum::<f32>() / edges.len() as f32 >= JOINED);
        Some(shape(packing, joined, width as f32 / height as f32, width))
    }

    /// Whether these are the two eyes of a YouTube VR180 video, once enough
    /// frames agree.
    pub fn youtube_vr180(&self) -> Option<bool> {
        Some(self.packing()? == Packing::SideBySide && framed(&self.left_eye))
    }

    fn packing(&self) -> Option<Packing> {
        [Packing::SideBySide, Packing::TopBottom, Packing::One]
            .into_iter()
            .find(|p| self.seen.iter().filter(|s| s.0 == *p).count() >= AGREE)
    }
}

/// Whether a [`SIDE`] square eye's picture has YouTube's soft black frame.
fn framed(eye: &[f32]) -> bool {
    let last = SIDE - 1;
    let mean = |xs: std::ops::RangeInclusive<usize>, ys: std::ops::RangeInclusive<usize>| {
        let n = xs.clone().count() * ys.clone().count();
        let sum: f32 = ys
            .flat_map(|y| xs.clone().map(move |x| eye[y * SIDE + x]))
            .sum();
        sum / n as f32
    };
    let rim = [
        mean(0..=0, 0..=last),
        mean(last..=last, 0..=last),
        mean(0..=last, 0..=0),
        mean(0..=last, last..=last),
    ];
    let far = last - FRAME;
    let middle = 40..=87;
    let mut inside = [
        mean(FRAME..=FRAME, middle.clone()),
        mean(far..=far, middle.clone()),
        mean(middle.clone(), FRAME..=FRAME),
        mean(middle, far..=far),
    ];
    let corner = |x: usize, y: usize| mean(x..=x + 4, y..=y + 4);
    let near = FRAME / 2;
    let corners = [
        corner(near, near),
        corner(last - 4 - near, near),
        corner(near, last - 4 - near),
        corner(last - 4 - near, last - 4 - near),
    ];
    inside.sort_by(f32::total_cmp);
    rim.iter().all(|v| *v < RIM_DARK)
        && inside[0] > INSIDE_LIT
        && corners
            .iter()
            .all(|v| *v < 0.5 * (inside[1] + inside[2]) / 2.0)
}

/// The format of a video packed as `packing`, of aspect ratio `ar`.
fn shape(packing: Packing, joined: Option<bool>, ar: f32, width: u32) -> VideoFormat {
    let near = |target: f32| (ar - target).abs() < 0.02 * target;
    let (projection, stereo) = match packing {
        Packing::SideBySide if near(2.0) || near(1.0) => {
            (Projection::EQUIRECT_180, StereoLayout::SideBySide)
        }
        Packing::SideBySide if ar < 2.8 => (Projection::Flat, StereoLayout::HalfSideBySide),
        Packing::SideBySide => (Projection::Flat, StereoLayout::SideBySide),
        Packing::TopBottom if joined == Some(true) || near(1.0) => {
            (Projection::EQUIRECT_360, StereoLayout::TopBottom)
        }
        Packing::TopBottom if near(0.5) => (Projection::EQUIRECT_180, StereoLayout::TopBottom),
        Packing::TopBottom if ar > 1.2 => (Projection::Flat, StereoLayout::HalfTopBottom),
        Packing::TopBottom => (Projection::Flat, StereoLayout::TopBottom),
        // Films come in 2:1 too, but only a 360° picture's edges join up.
        Packing::One if near(2.0) && joined != Some(false) => {
            (Projection::EQUIRECT_360, StereoLayout::Mono)
        }
        Packing::One if near(1.0) && width >= 2880 => {
            (Projection::EQUIRECT_180, StereoLayout::Mono)
        }
        Packing::One => (Projection::Flat, StereoLayout::Mono),
    };
    VideoFormat::new(projection, stereo)
}

struct Picture {
    luma: Vec<f32>,
    width: usize,
    height: usize,
}

impl Picture {
    /// The mean of the pixels in a `w` x `h` part, at least one.
    fn mean(&self, x: usize, y: usize, w: usize, h: usize) -> f32 {
        let (w, h) = (w.max(1), h.max(1));
        let sum: f32 = (y..y + h)
            .flat_map(|y| &self.luma[y * self.width + x..][..w])
            .sum();
        sum / (w * h) as f32
    }

    /// A part of the picture, scaled to [`SIDE`] square.
    fn part(&self, x: usize, y: usize, w: usize, h: usize) -> Vec<f32> {
        let at = |i: usize, n: usize| i * n / SIDE;
        (0..SIDE * SIDE)
            .map(|i| {
                let (cx, cy) = (i % SIDE, i / SIDE);
                let (x0, y0) = (at(cx, w), at(cy, h));
                self.mean(x + x0, y + y0, at(cx + 1, w) - x0, at(cy + 1, h) - y0)
            })
            .collect()
    }

    /// How well the detail down the left edge of the first eye's `w` x `h`
    /// picture matches its right edge's. None when either has none.
    fn edges_match(&self, w: usize, h: usize) -> Option<f32> {
        debug_assert!(w <= self.width && h <= self.height);
        let strip = (w / 256).max(1);
        let edge = |x: usize| {
            let column: Vec<f32> = (0..SIDE)
                .map(|i| {
                    let y = i * h / SIDE;
                    self.mean(x, y, strip, (i + 1) * h / SIDE - y)
                })
                .collect();
            fine(&column)
        };
        let (left, right) = (edge(0), edge(w - strip));
        let spread = |v: &[f32]| (v.iter().map(|a| a * a).sum::<f32>() / v.len() as f32).sqrt();
        let (l, r) = (spread(&left), spread(&right));
        if l.min(r) < 2.0 {
            return None;
        }
        let both: f32 = left.iter().zip(&right).map(|(a, b)| a * b).sum();
        Some(both / (left.len() as f32 * l * r))
    }
}

/// A column of pixels with its slow changes (the sky above, the ground
/// below) taken off.
fn fine(column: &[f32]) -> Vec<f32> {
    const AROUND: usize = 12;
    (0..column.len())
        .map(|i| {
            let near = &column[i.saturating_sub(AROUND)..(i + AROUND + 1).min(column.len())];
            column[i] - near.iter().sum::<f32>() / near.len() as f32
        })
        .collect()
}

type Block = [f32; BLOCK * BLOCK];

/// The block at (x, y) of a [`SIDE`] square picture with its rows and columns
/// levelled, and how much detail that leaves.
fn block(eye: &[f32], x: usize, y: usize) -> (Block, f32) {
    let mut b = [0.0; BLOCK * BLOCK];
    for (row, out) in b.as_chunks_mut::<BLOCK>().0.iter_mut().enumerate() {
        out.copy_from_slice(&eye[(y + row) * SIDE + x..][..BLOCK]);
        let mean = out.iter().sum::<f32>() / BLOCK as f32;
        out.iter_mut().for_each(|v| *v -= mean);
    }
    for column in 0..BLOCK {
        let mean = b.iter().skip(column).step_by(BLOCK).sum::<f32>() / BLOCK as f32;
        b.iter_mut()
            .skip(column)
            .step_by(BLOCK)
            .for_each(|v| *v -= mean);
    }
    let detail = (b.iter().map(|v| v * v).sum::<f32>() / b.len() as f32).sqrt();
    (b, detail)
}

/// The share of `a`'s blocks with detail that show in `b` near the same
/// place. None when too few have any.
fn alike(a: &[f32], b: &[f32]) -> Option<f32> {
    let last = SIDE - BLOCK;
    let (mut blocks, mut found) = (0, 0);
    for y in (0..SIDE).step_by(BLOCK) {
        for x in (0..SIDE).step_by(BLOCK) {
            let (here, detail) = block(a, x, y);
            if detail < MIN_DETAIL {
                continue;
            }
            blocks += 1;
            let same = (y.saturating_sub(1)..=(y + 1).min(last)).any(|by| {
                (x.saturating_sub(REACH)..=(x + REACH).min(last)).any(|bx| {
                    let (there, other) = block(b, bx, by);
                    let both: f32 = here.iter().zip(&there).map(|(p, q)| p * q).sum();
                    both > SAME * detail * other.max(0.5) * here.len() as f32
                })
            });
            found += usize::from(same);
        }
    }
    (blocks >= MIN_BLOCKS).then(|| found as f32 / blocks as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Projection as P;
    use StereoLayout as S;

    const W: usize = 256;
    const H: usize = 256;

    /// A scene with detail everywhere, `seed`'s own, at (x, y) in 0..1.
    fn scene(seed: u32, x: f32, y: f32) -> u8 {
        let spot = |fx: f32, fy: f32| {
            let (cx, cy) = ((x * fx) as u32, (y * fy) as u32);
            let h = (cx.wrapping_mul(0x9E37_79B1) ^ cy.wrapping_mul(0x85EB_CA77) ^ seed)
                .wrapping_mul(0xC2B2_AE3D);
            (h >> 24) as f32
        };
        (0.6 * spot(23.0, 41.0) + 0.4 * spot(9.0, 13.0)) as u8
    }

    /// A frame whose pixel at (x, y) in 0..1 is as bright as `f` says.
    fn frame(f: impl Fn(f32, f32) -> u8) -> Vec<u8> {
        (0..W * H)
            .flat_map(|i| {
                let v = f((i % W) as f32 / W as f32, (i / W) as f32 / H as f32);
                [v, v, v, 255]
            })
            .collect()
    }

    /// The format two frames of a video give it.
    fn found(width: u32, height: u32, f: impl Fn(u32, f32, f32) -> u8) -> Option<(P, S)> {
        let mut halves = Halves::default();
        for seed in [7, 8] {
            assert_eq!(halves.format(width, height), None, "one frame isn't enough");
            halves.look(&frame(|x, y| f(seed, x, y)), W, H);
        }
        halves
            .format(width, height)
            .map(|f| (f.projection, f.stereo))
    }

    /// Two eyes, the right one's picture 3% of its width to the left.
    fn side_by_side(seed: u32, x: f32, y: f32) -> u8 {
        let right = x >= 0.5;
        let x = (x * 2.0).fract() + if right { 0.03 } else { 0.0 };
        scene(seed, x, y)
    }

    fn top_bottom(seed: u32, x: f32, y: f32) -> u8 {
        let bottom = y >= 0.5;
        let x = x + if bottom { 0.03 } else { 0.0 };
        scene(seed, x, (y * 2.0).fract())
    }

    #[test]
    fn two_eyes_side_by_side() {
        let found = |w, h| found(w, h, side_by_side);
        assert_eq!(found(1920, 1080), Some((P::Flat, S::HalfSideBySide)));
        assert_eq!(found(1920, 804), Some((P::Flat, S::HalfSideBySide)));
        assert_eq!(found(3840, 1080), Some((P::Flat, S::SideBySide)));
        assert_eq!(found(3840, 800), Some((P::Flat, S::SideBySide)));
        assert_eq!(found(5760, 2880), Some((P::EQUIRECT_180, S::SideBySide)));
    }

    #[test]
    fn two_eyes_top_and_bottom() {
        let found = |w, h| found(w, h, top_bottom);
        assert_eq!(found(1920, 1080), Some((P::Flat, S::HalfTopBottom)));
        assert_eq!(found(1920, 2160), Some((P::Flat, S::TopBottom)));
        assert_eq!(found(4096, 4096), Some((P::EQUIRECT_360, S::TopBottom)));
        assert_eq!(found(4096, 8192), Some((P::EQUIRECT_180, S::TopBottom)));
    }

    #[test]
    fn one_picture() {
        let found = |w, h| found(w, h, scene);
        let flat = Some((P::Flat, S::Mono));
        for (w, h) in [(1920, 1080), (3840, 1920), (5120, 1440), (1080, 2160)] {
            assert_eq!(found(w, h), flat, "{w}x{h}");
        }
        assert_eq!(found(1080, 1080), flat);
        assert_eq!(found(4096, 4096), Some((P::EQUIRECT_180, S::Mono)));
        assert_eq!(found(3840, 2560), None, "a cubemap");
        assert_eq!(found(0, 0), None);
    }

    #[test]
    fn a_360_pictures_edges_join_up() {
        // The right edge goes on where the left one starts.
        let round = |seed, x: f32, y| scene(seed, if x > 0.9 { x - 0.9 } else { x }, y);
        let joined = |seed, x: f32, y| {
            if x > 0.98 {
                scene(seed, 0.0, y)
            } else {
                round(seed, x, y)
            }
        };
        assert_eq!(found(3840, 1920, joined), Some((P::EQUIRECT_360, S::Mono)));
        // YouTube squeezes 360° top and bottom into 16:9.
        let stacked = |seed, x: f32, y: f32| joined(seed, x, (y * 2.0).fract());
        assert_eq!(
            found(3840, 2160, stacked),
            Some((P::EQUIRECT_360, S::TopBottom))
        );
    }

    #[test]
    fn youtubes_vr180_has_a_soft_black_frame() {
        // How lit (x, y) is in an eye framed as YouTube does it.
        let light = |x: f32, y: f32| {
            let (dx, dy) = ((x - 0.5).abs() * 2.0, (y - 0.5).abs() * 2.0);
            let round = (dx.powi(6) + dy.powi(6)).powf(1.0 / 6.0);
            ((0.97 - round) / 0.15).clamp(0.0, 1.0)
        };
        let eyes = |seed, x: f32, y| {
            let v = f32::from(side_by_side(seed, x, y));
            (v * light((x * 2.0).fract(), y)) as u8
        };
        let vr180 = Some((P::EQUIRECT_180, S::SideBySide));
        assert_eq!(found(3840, 2160, eyes), vr180);
        assert_eq!(found(3840, 2048, eyes), vr180);
        // A film with black bars all round has sharp corners.
        let bars = |seed, x: f32, y: f32| {
            let eye = (x * 2.0).fract();
            let lit = (0.05..0.95).contains(&eye) && (0.05..0.95).contains(&y);
            if lit { side_by_side(seed, x, y) } else { 0 }
        };
        assert_eq!(found(1920, 1080, bars), Some((P::Flat, S::HalfSideBySide)));
    }

    #[test]
    fn black_bars_are_not_two_eyes() {
        // A 4:3 film and a phone clip in 16:9, and a scope film: the bars'
        // edges repeat in both halves.
        let pillars = |seed, x: f32, y| {
            if (0.3..0.7).contains(&x) {
                scene(seed, x, y)
            } else {
                0
            }
        };
        let letterbox = |seed, x, y: f32| {
            if (0.12..0.88).contains(&y) {
                scene(seed, x, y)
            } else {
                0
            }
        };
        assert_eq!(found(1920, 1080, pillars), Some((P::Flat, S::Mono)));
        assert_eq!(found(1920, 1080, letterbox), Some((P::Flat, S::Mono)));
        // With nothing between them there is nothing to go by.
        assert_eq!(found(1920, 1080, |_, _, _| 16), None);
        let edges = |_, x: f32, y: f32| {
            if (0.3..0.7).contains(&x) || y > 0.9 {
                200
            } else {
                0
            }
        };
        assert_eq!(found(1920, 1080, edges), None);
    }
}
