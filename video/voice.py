"""Speaks video/narration.json with Kokoro (British English, male voice).

Usage: python3 video/voice.py MODEL_DIR OUT_DIR [VOICE] [SPEED]
MODEL_DIR has kokoro-v1.0.onnx and voices-v1.0.bin from
github.com/thewh1teagle/kokoro-onnx (release model-files-v1.0).
Writes one WAV per line and durations.json (seconds per line).
"""
import json
import os
import re
import sys

import numpy as np
import soundfile as sf
from kokoro_onnx import Kokoro

model_dir, out = sys.argv[1], sys.argv[2]
voice = sys.argv[3] if len(sys.argv) > 3 else "bm_george"
speed = float(sys.argv[4]) if len(sys.argv) > 4 else 1.0
here = os.path.dirname(os.path.abspath(__file__))
lines = json.load(open(os.path.join(here, "narration.json")))
k = Kokoro(os.path.join(model_dir, "kokoro-v1.0.onnx"), os.path.join(model_dir, "voices-v1.0.bin"))
os.makedirs(out, exist_ok=True)
# Spellings that the British phonemizer says right.
SAY = {"async": "A-sync"}
durations = {}
for key, text in lines.items():
    for word, said in SAY.items():
        text = re.sub(rf"\b{word}\b", said, text)
    audio, rate = k.create(text, voice=voice, speed=speed, lang="en-gb")
    loud = np.where(np.abs(audio) > 0.01)[0]
    if len(loud):
        audio = audio[max(0, loud[0] - rate // 50): loud[-1] + rate // 10]
    sf.write(os.path.join(out, key + ".wav"), audio, rate)
    durations[key] = round(len(audio) / rate, 3)
json.dump(durations, open(os.path.join(out, "durations.json"), "w"), indent=1)
print(json.dumps(durations))
