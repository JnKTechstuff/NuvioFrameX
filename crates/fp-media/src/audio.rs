//! Audio: resampling, time-stretch, ambisonic and surround rendering and device output.

pub mod ambisonic;
pub mod head_model;
pub mod limiter;
pub mod output;
pub mod resample;
pub mod stretch;
pub mod surround;
pub(crate) mod timing;

/// Output sample rate for every device.
pub const RATE: u32 = 48_000;
