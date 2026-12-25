"""Packs how sound reaches the ears from every direction, for surround sound's
virtual speakers (crates/fp-media/src/audio/ears.rs).

From subject D1 (a Neumann KU 100 dummy head) of the SADIE II database,
University of York, Apache 2.0:

    https://doi.org/10.5281/zenodo.12092466  (D1_HRIR_SOFA.zip)

    pip install numpy h5py
    python make_ears.py D1_48K_24bit_256tap_FIR_SOFA.sofa ../../crates/fp-media/src/audio/ears.bin

Each measurement becomes a delay and a minimum-phase filter, which can be
blended with its neighbours' without combing. The head is made symmetrical,
so a sound straight ahead is the same in both ears; the file holds the left
ear, and the right one is its mirror image.
"""

import struct
import sys

import h5py
import numpy as np

RATE = 48_000
TAPS = 128
AZIMUTHS = 80
ELEVATIONS = list(range(-90, 91, 15))
FFT = 4096
# Filters are kept in 16 bits, full scale being this.
SCALE = 4.0
# The ears' own loss of a sound straight ahead, made up for, so a centre
# speaker is as loud as the channel was.
FRONT_GAIN = 10 ** (3.2 / 20)


def minimum_phase(magnitude):
    """The filter of `magnitude` (rfft bins) that acts soonest."""
    log = np.log(np.maximum(magnitude, magnitude.max() * 1e-4))
    cepstrum = np.fft.irfft(log, FFT)
    cepstrum[1 : FFT // 2] *= 2
    cepstrum[FFT // 2 + 1 :] = 0
    return np.fft.irfft(np.exp(np.fft.rfft(cepstrum)), FFT)


def delay(measured, filtered, up=16):
    """How many samples `measured` comes after `filtered`, to 1/`up`."""
    spectrum = np.fft.rfft(measured, FFT) * np.conj(np.fft.rfft(filtered, FFT))
    # What tells the ears' delays apart is below the treble.
    spectrum[np.fft.rfftfreq(FFT, 1 / RATE) > 3000] = 0
    return np.argmax(np.fft.irfft(spectrum, FFT * up)) / up


def main(source, target):
    with h5py.File(source) as sofa:
        assert sofa["Data.SamplingRate"][0] == RATE
        at = np.radians(sofa["SourcePosition"][:, :2])
        responses = sofa["Data.IR"][:]
    units = np.stack([np.cos(at[:, 1]) * np.cos(at[:, 0]), np.cos(at[:, 1]) * np.sin(at[:, 0]),
                      np.sin(at[:, 1])], 1)

    def nearest(azimuth, elevation):
        a, e = np.radians(azimuth), np.radians(elevation)
        dots = units @ [np.cos(e) * np.cos(a), np.cos(e) * np.sin(a), np.sin(e)]
        assert dots.max() > np.cos(np.radians(1.0)), (azimuth, elevation)
        return np.argmax(dots)

    step = 360 / AZIMUTHS
    delays = np.zeros((len(ELEVATIONS), AZIMUTHS))
    filters = np.zeros((len(ELEVATIONS), AZIMUTHS, TAPS))
    fade = np.ones(TAPS)
    fade[-16:] = np.cos(np.linspace(0, np.pi / 2, 16)) ** 2
    for row, elevation in enumerate(ELEVATIONS):
        for column in range(AZIMUTHS):
            # The left ear, and the right one of the mirror image.
            pair = [responses[nearest(column * step, elevation), 0],
                    responses[nearest(-column * step, elevation), 1]]
            power = np.mean([np.abs(np.fft.rfft(p, FFT)) ** 2 for p in pair], 0)
            shortest = minimum_phase(np.sqrt(power))[:TAPS] * fade
            filters[row, column] = shortest * FRONT_GAIN
            delays[row, column] = np.mean([delay(p, shortest) for p in pair])
    delays -= delays.min()
    # A little above the least, for blending between samples.
    delays += 1
    assert np.abs(filters).max() < SCALE, np.abs(filters).max()
    with open(target, "wb") as out:
        out.write(struct.pack("<4sHHH", b"EARS", len(ELEVATIONS), AZIMUTHS, TAPS))
        out.write(np.round(delays * 256).astype("<u2").tobytes())
        out.write(np.round(filters / SCALE * 32767).astype("<i2").tobytes())
    print(f"delays {delays.min():.1f} to {delays.max():.1f} samples, "
          f"filters up to {np.abs(filters).max():.2f}")


if __name__ == "__main__":
    main(*sys.argv[1:])
