#!/usr/bin/env python3
"""Generate reproducible, original test tones for console audio-reactivity tests.

No external dependencies or copyrighted recordings. This intentionally writes
only to a caller-chosen directory, outside the repository by default.

Usage:
    python3 tools/generate_reference_audio.py --output ~/Desktop/psvl-audio
"""
from __future__ import annotations

import argparse
from math import pi, sin, log, exp
from pathlib import Path
import struct
import wave

RATE = 44_100  # Broad compatibility with music players and external consoles.
DURATION = 8.0
PEAK = 0.32   # Leave headroom and avoid test-signal clipping.


def write_wav(path: Path, sample_fn) -> None:
    """Write signed, 16-bit stereo PCM; signal source is a pure callback."""
    with wave.open(str(path), "wb") as handle:
        handle.setnchannels(2)
        handle.setsampwidth(2)
        handle.setframerate(RATE)
        frames = bytearray()
        for index in range(int(RATE * DURATION)):
            t = index / RATE
            value = max(-1.0, min(1.0, sample_fn(t)))
            sample = round(value * 32767)
            # Identical L/R signal helps isolate renderer behaviour from panning.
            frames.extend(struct.pack("<hh", sample, sample))
        handle.writeframes(frames)


def silence(t: float) -> float:
    return 0.0


def pulse(t: float) -> float:
    # A 75 BPM envelope with a low-frequency tone, intended for visibly
    # testing onset/beat response rather than sounding like music.
    beat_phase = t % 0.8
    envelope = max(0.0, 1.0 - beat_phase / 0.10)
    return PEAK * envelope * sin(2.0 * pi * 110.0 * t)


def sweep(t: float) -> float:
    # Log frequency sweep 80 Hz -> 8 kHz with analytically integrated phase.
    f0, f1 = 80.0, 8000.0
    k = log(f1 / f0) / DURATION
    phase = 2.0 * pi * f0 * ((exp(k * t) - 1.0) / k)
    # Half-second gentle fade prevents clicks at start/end.
    fade = min(1.0, t / 0.5, max(0.0, (DURATION - t) / 0.5))
    return PEAK * fade * sin(phase)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path,
                        help="Writable folder for generated WAV test files")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    for name, signal in (("silence", silence), ("75bpm_pulse", pulse),
                         ("frequency_sweep", sweep)):
        destination = args.output / f"psvl_{name}.wav"
        write_wav(destination, signal)
        print(f"Wrote: {destination}")
    print("Note: Some PlayStation firmware versions require MP3. If necessary, "
          "convert these original WAVs to a compatible MP3 using a local encoder.")


if __name__ == "__main__":
    main()
