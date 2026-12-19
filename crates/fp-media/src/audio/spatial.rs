//! Virtual 7.1 speakers rendered to headphones with interaural delay and
//! head-shadow filtering. Input uses FFmpeg's standard 7.1 channel order.

use super::{RATE, ambisonic};

pub(crate) struct Spatial {
    history: [[f32; 64]; 8],
    low: [[f32; 2]; 8],
    cursor: usize,
}

impl Spatial {
    pub(crate) fn new() -> Self {
        Self {
            history: [[0.0; 64]; 8],
            low: [[0.0; 2]; 8],
            cursor: 0,
        }
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::new();
    }

    pub(crate) fn render(&mut self, samples: &[f32], head: ambisonic::Quat) -> Vec<f32> {
        // Front L/R, center, LFE, back L/R, side L/R.
        let angles = [-30.0_f32, 30.0, 0.0, 0.0, -150.0, 150.0, -90.0, 90.0];
        let mut gains = [[0.0; 2]; 8];
        let mut delays = [[0; 2]; 8];
        let mut filters = [[0.0; 2]; 8];
        for (channel, degrees) in angles.into_iter().enumerate() {
            let a = degrees.to_radians();
            let direction = ambisonic::rotate_inverse(head, [a.sin(), 0.0, -a.cos()]);
            for (ear, gain) in gains[channel].iter_mut().enumerate() {
                let side = direction[0] * if ear == 0 { -1.0 } else { 1.0 };
                let far = (-side).max(0.0);
                *gain = if channel == 3 {
                    0.25
                } else {
                    0.5 * (1.0 - 0.45 * far)
                };
                delays[channel][ear] = if channel == 3 {
                    0
                } else {
                    (far * 0.00065 * RATE as f32).round() as usize
                };
                let cutoff = if channel == 3 {
                    120.0
                } else {
                    16000.0 - 13000.0 * far
                };
                filters[channel][ear] = 1.0 - (-std::f32::consts::TAU * cutoff / RATE as f32).exp();
            }
        }
        let mut out = Vec::with_capacity(samples.len() / 4);
        for frame in samples.as_chunks::<8>().0 {
            let mut ears = [0.0_f32; 2];
            for (channel, &sample) in frame.iter().enumerate() {
                self.history[channel][self.cursor] = sample;
                for (ear, output) in ears.iter_mut().enumerate() {
                    let sample =
                        self.history[channel][(self.cursor + 64 - delays[channel][ear]) % 64];
                    self.low[channel][ear] +=
                        filters[channel][ear] * (sample - self.low[channel][ear]);
                    *output += self.low[channel][ear] * gains[channel][ear];
                }
            }
            self.cursor = (self.cursor + 1) % 64;
            let peak = ears[0].abs().max(ears[1].abs()).max(1.0);
            out.extend(ears.map(|s| s / peak));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_follows_head_and_reset_clears_delays() {
        let mut input = vec![0.0; 256 * 8];
        for frame in input.as_chunks_mut::<8>().0 {
            frame[2] = 0.5;
        }
        let centered = Spatial::new().render(&input, ambisonic::IDENTITY);
        assert!(centered.as_chunks::<2>().0.iter().all(|p| p[0] == p[1]));
        let mut renderer = Spatial::new();
        let turned = renderer.render(&input, ambisonic::yaw(std::f32::consts::FRAC_PI_2));
        assert!(turned[510] < turned[511]);
        renderer.reset();
        assert!(
            renderer
                .render(&vec![0.0; input.len()], ambisonic::IDENTITY)
                .iter()
                .all(|s| *s == 0.0)
        );
    }
}
