//! Headphone cinema soundstage with crossfeed and diffuse side reflections.

use super::RATE;

pub(crate) struct CinemaRoom {
    history: Vec<[f32; 2]>,
    cursor: usize,
    filtered: [f32; 2],
}

impl CinemaRoom {
    pub(crate) fn new() -> Self {
        Self {
            history: vec![[0.0; 2]; (RATE as usize * 60 / 1000) + 1],
            cursor: 0,
            filtered: [0.0; 2],
        }
    }

    pub(crate) fn reset(&mut self) {
        self.history.fill([0.0; 2]);
        self.cursor = 0;
        self.filtered = [0.0; 2];
    }

    pub(crate) fn process(&mut self, samples: &mut [f32]) {
        let len = self.history.len();
        let tap = |ms: usize| ms * RATE as usize / 1000;
        // Attenuate highs in reflected paths, approximating head shadow and
        // room absorption. The direct signal stays unfiltered and undelayed.
        let alpha = 1.0 - (-std::f32::consts::TAU * 2800.0 / RATE as f32).exp();
        for frame in samples.as_chunks_mut::<2>().0 {
            let cross = self.history[(self.cursor + len - RATE as usize * 3 / 10_000) % len];
            let early = self.history[(self.cursor + len - tap(13)) % len];
            let rear_left = self.history[(self.cursor + len - tap(29)) % len];
            let rear_right = self.history[(self.cursor + len - tap(43)) % len];
            let late = self.history[(self.cursor + len - tap(53)) % len];
            let input = [frame[0], frame[1]];
            for (filtered, sample) in self.filtered.iter_mut().zip(input) {
                *filtered += alpha * (sample - *filtered);
            }
            self.history[self.cursor] = self.filtered;
            self.cursor = (self.cursor + 1) % len;
            // Side-only rear energy keeps centered dialogue out of the rear
            // reflections. Coefficients reserve headroom for full-scale input.
            frame[0] = input[0] * 0.78
                + cross[1] * 0.06
                + early[1] * 0.06
                + (rear_left[0] - rear_left[1]) * 0.035
                + late[0] * 0.03;
            frame[1] = input[1] * 0.78
                + cross[0] * 0.06
                + early[0] * 0.06
                + (rear_right[1] - rear_right[0]) * 0.035
                + late[1] * 0.03;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reflections_cross_channels_and_reset() {
        let mut room = CinemaRoom::new();
        let mut samples = vec![0.0; RATE as usize / 10 * 2];
        samples[0] = 1.0;
        room.process(&mut samples);
        assert!(samples[(RATE as usize * 13 / 1000) * 2 + 1] > 0.0);
        room.reset();
        let mut silence = vec![0.0; samples.len()];
        room.process(&mut silence);
        assert!(silence.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn dialogue_stays_centered_and_processing_is_independent_of_block_size() {
        let input: Vec<f32> = (0..9600)
            .flat_map(|i| {
                let sample = (i as f32 * 0.13).sin();
                [sample, sample]
            })
            .collect();
        let mut whole = input.clone();
        CinemaRoom::new().process(&mut whole);
        assert!(
            whole
                .as_chunks::<2>()
                .0
                .iter()
                .all(|s| s[0] == s[1] && s[0].abs() <= 1.0)
        );
        let mut blocked = input;
        let mut room = CinemaRoom::new();
        for block in blocked.chunks_mut(254) {
            room.process(block);
        }
        assert_eq!(whole, blocked);
    }
}
