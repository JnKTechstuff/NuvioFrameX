//! Subtle stereo room reflections for headphone cinema playback.

use super::RATE;

pub(crate) struct CinemaRoom {
    history: Vec<[f32; 2]>,
    cursor: usize,
}

impl CinemaRoom {
    pub(crate) fn new() -> Self {
        Self {
            history: vec![[0.0; 2]; (RATE as usize * 40 / 1000) + 1],
            cursor: 0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.history.fill([0.0; 2]);
        self.cursor = 0;
    }

    pub(crate) fn process(&mut self, samples: &mut [f32]) {
        let len = self.history.len();
        let tap = |ms: usize| ms * RATE as usize / 1000;
        for frame in samples.as_chunks_mut::<2>().0 {
            let early = self.history[(self.cursor + len - tap(13)) % len];
            let late = self.history[(self.cursor + len - tap(31)) % len];
            let input = [frame[0], frame[1]];
            self.history[self.cursor] = input;
            self.cursor = (self.cursor + 1) % len;
            frame[0] = input[0] * 0.87 + early[1] * 0.08 + late[0] * 0.05;
            frame[1] = input[1] * 0.87 + early[0] * 0.08 + late[1] * 0.05;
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
}
