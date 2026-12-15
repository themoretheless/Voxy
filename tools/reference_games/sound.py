#!/usr/bin/env python3
"""Generate the three original CC0 loops. No samples, effects or external tools."""
from array import array
from math import exp, sin, sqrt, tau
from pathlib import Path
from random import Random
import sys
import wave

RATE = 48_000
ROOT = Path(__file__).resolve().parents[2] / "examples"


def note(loop, start, midi, gain, length, *, attack=.009, decay=3.5, overtone=2.0):
    freq = 440 * 2 ** ((midi - 69) / 12)
    first = round(start * RATE)
    count = round(length * RATE)
    for i in range(count):
        t = i / RATE
        phase = tau * freq * t
        envelope = min(1, t / attack, (count - i) / (RATE * .05)) * exp(-decay * t)
        body = sin(phase) + .35 * sin(overtone * phase) + .11 * sin(3.01 * phase)
        loop[(first + i) % len(loop)] += gain * envelope * body


def sky():
    loop = [0.] * (RATE * 8)
    for bar, root in enumerate((45, 41, 48, 43)):
        start = bar * 2
        note(loop, start, root, .32, 1.8, attack=.055, decay=1.8)
        for beat, interval in enumerate((12, 19, 24, 31, 26, 24, 19)):
            gain = .19 if beat % 2 == 0 else .075
            note(loop, start + beat / 4, root + interval, gain, .68, decay=6.5)
            note(loop, start + beat / 4 + .375, root + interval, .036, .52, decay=5)
    return loop


def atelier():
    loop = [0.] * (RATE * 8)
    for t, midi in ((0., 62), (.375, 69), (1., 76), (2.75, 73), (4., 59),
                    (4.75, 66), (5.2, 71), (6., 69), (6.25, 78)):
        note(loop, t, midi, .19, 3.2, attack=.021, decay=1.3, overtone=2.012)
        note(loop, t + .15, midi + 12, .037, 2.6, attack=.08, decay=1.65, overtone=2.715)
    return loop


def river():
    rng = Random(408)
    loop = [0.] * (RATE * 6)
    # Band-limited rustle with a slowly changing current and quiet water drops.
    high, low = 0., 0.
    for i in range(len(loop)):
        a = tau * i / len(loop)
        high += .102 * (rng.uniform(-1., 1.) - high)
        low += .018 * (high - low)
        loop[i] = (high - low) * (.54 + .08 * sin(2*a) + .05*sin(7*a)) * min(1, i/1200, (len(loop)-1-i)/1200)
    for _ in range(82):
        note(loop, rng.uniform(0, 6), rng.randint(55, 80), rng.uniform(.012, .048),
             .16, decay=36, overtone=2.43)
    return loop


def write(name, loop):
    peak = max(map(abs, loop))
    scale = .43 * 32767 / peak
    pcm = array("h", (round(v * scale) for v in loop))
    if sys.byteorder == "big":
        pcm.byteswap()
    path = ROOT / name
    with wave.open(str(path), "wb") as output:
        output.setparams((1, 2, RATE, len(pcm), "NONE", "PCM"))
        output.writeframes(pcm.tobytes())
    rms = sqrt(sum(v * v for v in pcm) / len(pcm)) / 32767
    print(name, len(pcm) / RATE, "s, RMS", round(rms, 4))


if __name__ == "__main__":
    write("reference-3d-action/audio/pulse.wav", sky())
    write("reference-voxel-destruction/audio/rumble.wav", river())
    write("reference-interactive-scene/audio/chime.wav", atelier())

