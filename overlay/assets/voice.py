import pathlib
import sys

import numpy as np
import soundfile as sf
from kokoro_onnx import Kokoro
from scipy.signal import butter, sosfilt

OUT = pathlib.Path(__file__).resolve().parent / "voice"
VOICE = "bf_emma"
PHRASES = {
    "black_hole": "Black hole in next system.",
    "neutron_star": "Neutron star in next system.",
    "white_dwarf": "White dwarf in next system.",
    "exobiology": "Exobiological signature.",
    "unknown_exobiology": "Unknown exobiology signature.",
    "rare_exobiology": "Rare exobiology signature on planet surface.",
    "green_giant": "Potential green giant signature.",
    "stellar_phenomena": "Notable stellar phenomena detected.",
    "high_gravity": "High gravity world.",
    "ringed_landable": "Landable world with rings.",
    "large_landable": "Unusually large landable world.",
    "small_world": "Unusually small world.",
    "large_giant": "Unusually large gas giant.",
    "fast_orbit": "Unusually fast orbit.",
    "ringed_earthlike": "Earth-like world with rings.",
    "earthlike_moon": "Earth-like world orbiting a planet.",
    "ringed_water": "Water world with rings.",
    "ringed_ammonia": "Ammonia world with rings.",
    "helium_giant": "Helium gas giant.",
    "helium_rich_giant": "Helium rich gas giant.",
    "water_giant": "Water giant detected.",
    "rare_atmosphere": "Rare atmosphere.",
    "many_rings": "Unusual number of rings.",
    "rare_volcanism": "Rare volcanism.",
    "refuel": "Refuel at this star.",
}
PEAK = 0.6
SILENCE = 0.01
TAIL_S = 0.15


def trimmed(x, rate):
    loud = np.flatnonzero(np.abs(x) > SILENCE * np.abs(x).max())
    return np.concatenate([x[loud[0]:loud[-1] + 1], np.zeros(int(rate * TAIL_S))])


def cockpit(x, rate):
    x = sosfilt(butter(2, [180, 7000], "band", fs=rate, output="sos"), x)
    level = np.sqrt(sosfilt(butter(1, 12, fs=rate, output="sos"), x * x).clip(1e-8))
    x = x * (level + 0.02) ** -0.45
    n = np.arange(len(x))
    delay = (0.011 + 0.0015 * np.sin(2 * np.pi * 0.4 * n / rate)) * rate
    y = x + 0.35 * np.interp(n - delay, n, x, left=0)
    for ms, gain in ((23, 0.16), (37, 0.11), (53, 0.07)):
        k = int(ms * rate / 1000)
        y[k:] += gain * x[:-k]
    return y


def main():
    models = pathlib.Path(sys.argv[1])
    kokoro = Kokoro(str(models / "kokoro-v1.0.int8.onnx"), str(models / "voices-v1.0.bin"))
    OUT.mkdir(exist_ok=True)
    for name, phrase in PHRASES.items():
        audio, rate = kokoro.create(phrase, voice=VOICE, speed=1.0, lang="en-gb")
        spoken = cockpit(trimmed(np.asarray(audio, float).ravel(), rate), rate)
        spoken *= PEAK / np.abs(spoken).max()
        sf.write(OUT / f"{name}.wav", spoken, rate, subtype="PCM_16")
        print(f"{name}.wav  {len(spoken) / rate:.2f} s")


if __name__ == "__main__":
    main()
