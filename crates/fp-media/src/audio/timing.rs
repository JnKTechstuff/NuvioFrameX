//! When each piece of decoded sound plays. Windows Media packets hold
//! several frames, and the decoder gives a time to one of them at most.

/// The most sound held for a frame that says its time, seconds.
const HOLD: f64 = 2.0;

/// A frame's samples and how long they last, seconds.
type Sound = (f64, Vec<f32>);

/// Times the frames of one sound track, in the order decoded.
#[derive(Default)]
pub(crate) struct Timing {
    /// When the last frame ended, once one has had a time.
    next: Option<f64>,
    /// The frames decoded before then.
    held: Vec<Sound>,
}

impl Timing {
    /// Takes a frame's `samples`, `secs` long, starting at `time` when the
    /// decoder says. Returns the sound that can now play and when each piece
    /// starts. A frame without a time follows the one before; with none
    /// before, it waits for the first that has one.
    pub(crate) fn add(&mut self, time: Option<f64>, secs: f64, samples: Vec<f32>) -> Vec<Sound> {
        let before: f64 = self.held.iter().map(|(secs, _)| secs).sum();
        self.held.push((secs, samples));
        let Some(mut at) = time.map(|t| t - before).or(self.next) else {
            if before + secs > HOLD {
                self.held.clear();
            }
            return Vec::new();
        };
        let mut timed = Vec::with_capacity(self.held.len());
        for (secs, samples) in self.held.drain(..) {
            timed.push((at, samples));
            at += secs;
        }
        self.next = Some(at);
        timed
    }

    /// Forgets the track so far: a skip or another track.
    pub(crate) fn reset(&mut self) {
        *self = Timing::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A WMA Pro frame at 48 kHz, seconds.
    const FRAME: f64 = 2048.0 / 48_000.0;

    /// When each of `times` plays, as the decoder gives them.
    fn starts(timing: &mut Timing, times: &[Option<f64>]) -> Vec<f64> {
        times
            .iter()
            .flat_map(|&t| timing.add(t, FRAME, vec![0.0; 2]))
            .map(|(start, _)| start)
            .collect()
    }

    #[test]
    fn wma_pro_sound_plays_without_gaps() {
        // The times FFmpeg gives a 1080p Windows Media file's first frames.
        let mut times = vec![None; 6];
        times.extend([Some(0.341), None, Some(0.426), None, Some(0.512), None]);
        times.extend([Some(0.597), Some(0.640), None, None, Some(0.768), None]);
        let starts = starts(&mut Timing::default(), &times);
        assert_eq!(starts.len(), times.len(), "every frame plays");
        assert!((starts[0] - (0.341 - 6.0 * FRAME)).abs() < 1e-9);
        for pair in starts.windows(2) {
            assert!((pair[1] - pair[0] - FRAME).abs() < 0.002, "{starts:?}");
        }
    }

    #[test]
    fn a_frame_with_a_time_plays_at_once() {
        let mut timing = Timing::default();
        assert_eq!(starts(&mut timing, &[Some(5.0)]), [5.0]);
        // A gap in the recording stays one.
        assert_eq!(starts(&mut timing, &[Some(9.0)]), [9.0]);
        timing.reset();
        assert!(starts(&mut timing, &[None]).is_empty());
    }

    #[test]
    fn sound_never_given_a_time_is_not_kept() {
        let mut timing = Timing::default();
        assert!(starts(&mut timing, &[None; 200]).is_empty());
        assert!(timing.held.len() < 60, "{}", timing.held.len());
    }
}
