import pathlib
import re
import sys

import numpy as np
import soundfile as sf
from faster_whisper import WhisperModel
from scipy.signal import resample_poly

from voice import OUT, PHRASES

HEARING_RATE = 16000
PAD = HEARING_RATE // 2


def words(text):
    return re.sub(r"[^a-z ]", "", text.lower()).split()


def main():
    model = WhisperModel("base.en", device="cpu", compute_type="int8", cpu_threads=4)
    wrong = 0
    for name, phrase in PHRASES.items():
        audio, rate = sf.read(pathlib.Path(OUT) / f"{name}.wav", dtype="float32")
        heard = resample_poly(audio, HEARING_RATE, rate).astype("float32")
        text = " ".join(s.text.strip() for s in model.transcribe(np.pad(heard, PAD))[0])
        ok = words(text) == words(phrase)
        wrong += not ok
        print(f"{'ok   ' if ok else 'WRONG'} {name}: {text}")
    sys.exit(1 if wrong else 0)


if __name__ == "__main__":
    main()
