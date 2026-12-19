//! Audio: resampling, time-stretch, ambisonic rendering and device output.

pub mod ambisonic;
pub(crate) mod cinema;
pub mod output;
pub mod resample;
pub(crate) mod spatial;
pub mod stretch;
pub(crate) mod timing;

/// Output sample rate for every device.
pub const RATE: u32 = 48_000;
