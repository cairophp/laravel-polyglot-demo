"""Lays the voice-over on a screen recording.

Usage: python3 video/mix.py RAW_VIDEO VOICE_DIR STARTS_JSON OUT.mp4
STARTS_JSON maps each line of narration.json to the second of the
recording where it begins. VOICE_DIR is what voice.py wrote. Writes OUT.mp4
(H.264 + AAC at -16 LUFS) and OUT.srt beside it.
"""
import json
import os
import subprocess
import sys

import numpy as np
import soundfile as sf

raw, voices, starts_file, out = sys.argv[1:5]
here = os.path.dirname(os.path.abspath(__file__))
lines = json.load(open(os.path.join(here, "narration.json")))
starts = json.load(open(starts_file))
rate = 24000
ends = {}
track = np.zeros(1, dtype=np.float32)
for key, at in starts.items():
    audio, r = sf.read(os.path.join(voices, key + ".wav"), dtype="float32")
    assert r == rate, r
    begin = int(at * rate)
    if len(track) < begin + len(audio):
        track = np.pad(track, (0, begin + len(audio) - len(track)))
    track[begin:begin + len(audio)] += audio
    ends[key] = at + len(audio) / rate
track *= 0.89 / max(1e-6, np.abs(track).max())
wav = out + ".voice.wav"
sf.write(wav, track, rate)


def stamp(t):
    ms = int(round(t * 1000))
    return f"{ms // 3600000:02}:{ms // 60000 % 60:02}:{ms // 1000 % 60:02},{ms % 1000:03}"


with open(os.path.splitext(out)[0] + ".srt", "w") as srt:
    for n, (key, at) in enumerate(sorted(starts.items(), key=lambda kv: kv[1]), 1):
        srt.write(f"{n}\n{stamp(at)} --> {stamp(ends[key])}\n{lines[key]}\n\n")

length = max(ends.values()) + 1.5
subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", raw, "-i", wav,
                "-t", f"{length:.2f}", "-map", "0:v", "-map", "1:a",
                "-vf", f"fps=30,format=yuv420p,fade=t=out:st={length - 1:.2f}:d=1",
                "-af", f"aresample=48000,loudnorm=I=-16:TP=-1.5,apad,afade=t=out:st={length - 1:.2f}:d=1",
                "-c:v", "libx264", "-crf", "20", "-preset", "slow", "-c:a", "aac", "-b:a", "160k",
                "-movflags", "+faststart", out], check=True)
os.remove(wav)
print(out, f"{length:.1f} s")
