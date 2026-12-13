#!/usr/bin/env python3
"""Render CC0 instrumental recordings from public-domain melodies."""

from array import array
import math
from pathlib import Path
import subprocess
import sys
import tempfile
import wave

RATE = 44100
BIRTHDAY = [
    (67, 0.5), (67, 0.5), (69, 1), (67, 1), (72, 1), (71, 2),
    (67, 0.5), (67, 0.5), (69, 1), (67, 1), (74, 1), (72, 2),
    (67, 0.5), (67, 0.5), (79, 1), (76, 1), (72, 1), (71, 1), (69, 2),
    (77, 0.5), (77, 0.5), (76, 1), (72, 1), (74, 1), (72, 3),
]
TWINKLE = [
    (60, 1), (60, 1), (67, 1), (67, 1), (69, 1), (69, 1), (67, 2),
    (65, 1), (65, 1), (64, 1), (64, 1), (62, 1), (62, 1), (60, 2),
    *([(67, 1), (67, 1), (65, 1), (65, 1), (64, 1), (64, 1), (62, 2)] * 2),
    (60, 1), (60, 1), (67, 1), (67, 1), (69, 1), (69, 1), (67, 2),
    (65, 1), (65, 1), (64, 1), (64, 1), (62, 1), (62, 1), (60, 2),
]


def render(output, melody, bpm):
    pcm = array("h")
    for note, beats in melody:
        duration = beats * 60 / bpm
        frequency = 440 * 2 ** ((note - 69) / 12)
        for sample in range(round(duration * RATE)):
            time = sample / RATE
            phase = math.tau * frequency * time
            envelope = min(1.0, time / 0.012, (duration - time) / 0.10)
            tone = (
                0.74 * math.sin(phase) * math.exp(-2.2 * time)
                + 0.17 * math.sin(phase * 2) * math.exp(-5.0 * time)
                + 0.09 * math.sin(phase * 3) * math.exp(-9.0 * time)
            )
            pcm.append(round(15000 * tone * envelope))
    if sys.byteorder == "big":
        pcm.byteswap()

    with tempfile.TemporaryDirectory() as temporary:
        source = Path(temporary) / "instrumental.wav"
        with wave.open(str(source), "wb") as track:
            track.setparams((1, 2, RATE, 0, "NONE", "not compressed"))
            track.writeframes(pcm.tobytes())
        subprocess.run(
            ["ffmpeg", "-v", "error", "-y", "-i", str(source), "-c:a", "libopus",
             "-b:a", "80k", str(output)],
            check=True,
        )


if __name__ == "__main__":
    music = Path(__file__).resolve().parents[2] / "assets" / "music"
    render(music / "happy-birthday.ogg", BIRTHDAY, 94)
    render(music / "twinkle.ogg", TWINKLE, 88)
    render(music / "twinkle-slow.ogg", TWINKLE, 72)
