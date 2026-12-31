---
name: voice-clips
description: Add, change or re-record the overlay's spoken lines - record a phrase in the Emma voice with the cockpit effect, check it with speech recognition, and play it from a game event in overlay/src/voice.rs. Use when asked for a new voice line, announcement, warning or spoken alert, a different wording, volume or cockpit effect, or a different voice.
---

# Voice clips

The overlay speaks by playing recordings compiled into the exe; it generates no speech itself.

| file                            | what it holds                                                              |
| ------------------------------- | -------------------------------------------------------------------------- |
| `overlay/assets/voice.py`       | the phrases (`PHRASES`), the voice, the cockpit effect and the peak level  |
| `overlay/assets/voice/*.wav`    | the recordings, 24 kHz 16-bit mono, committed                              |
| `overlay/assets/voice_check.py` | speech recognition that compares each recording with its phrase            |
| `overlay/src/voice.rs`          | which event plays which clip                                               |
| `overlay/src/win/notify.rs`     | `speak()`, which plays a clip unless "Play sounds" is off                  |

`overlay/DESIGN.md`, *Sounds*, says when each line plays and why.

## 1. Set up the recorder

Work outside the repo: neither the models nor these packages are committed or shipped.
In Bash, with `WORK` set to a full path with forward slashes (`C:/...`) in the scratchpad:

```bash
mkdir -p "$WORK/models"
python -m venv "$WORK/env"
"$WORK/env/Scripts/python" -m pip install kokoro-onnx==0.7.0 soundfile scipy faster-whisper
R=https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0
curl -fL -o "$WORK/models/kokoro-v1.0.int8.onnx" "$R/kokoro-v1.0.int8.onnx"
curl -fL -o "$WORK/models/voices-v1.0.bin" "$R/voices-v1.0.bin"
```

The models are about 120 MB together.

## 2. Record

1. Add `"<file name>": "<phrase>."` to `PHRASES` in `overlay/assets/voice.py`.
   Keep the phrase short, at two seconds or so, and end it with a full stop.
2. Record every phrase, from the repo root:

   ```bash
   "$WORK/env/Scripts/python" overlay/assets/voice.py "$WORK/models"
   ```

3. Run `git status --short overlay/assets/voice`: only the clips you meant to change may show.
   The same phrase, settings and package versions record the same bytes, so any other changed clip means a package version differs.

## 3. Check

```bash
"$WORK/env/Scripts/python" overlay/assets/voice_check.py
```

- It prints what a speech recogniser hears in each clip and exits 1 when that differs from the phrase.
  The first run downloads the recogniser.
- For a clip marked `WRONG`, respell the difficult word in the phrase as it sounds, or reword it.
  A respelled phrase keeps reporting `WRONG` when the recogniser writes the normal spelling; read what it heard.
- It proves the words are clear, not that the clip sounds good.
  Ask the user to listen, and give them the full path of the `.wav`.

## 4. Play it

In `overlay/src/voice.rs`:

1. Add a `Line` constant with the recording and its words, the phrase in `PHRASES` without the full stop, and add it to `every_line()` in the tests.
   The HUD flashes the words in red while the line plays.
2. Choose the line in `Voice`:
   - `fold()` sees every new journal event.
     Set `now` to play at once, or `due` to wait for the hyperspace tunnel.
   - `surveyed()` sees the system map answer, for a line that depends on the prediction or the codex.
     `fold()` returns true to ask for that answer.
   - An arrival clears everything, so nothing carries over to the next system.
3. Say each thing once: keep the ids already announced, as `confirmed` and `mapped` do.
4. Test that the line plays, that it plays once, and that it stays silent when it should.
   Take field names and event order from real journals; body names are full in the journal (`<system> 1 a`) and short in the system map (`1 a`).

- `PlaySoundW` plays one sound at a time, so a new sound cuts off the one playing.
- Claim aloud only what the game's data supports; a prediction needs good odds before it is spoken.

## 5. Finish

1. Update *Sounds* in `overlay/DESIGN.md`, and the features in `README.md` when a player would notice.
2. Run `(cd overlay && cargo test --release)`.
3. Close the overlay, run `(cd overlay && cargo build --release)` and start it again, as the `start-overlay` skill describes.
   The exe carries the clips, so the installer needs no change.

## Changing the voice

- `VOICE` names a Kokoro voice; `bf_emma` is the user's choice, so change it only when asked.
- **Never clone the game's cockpit voices**, or any real person's voice without their consent: they are recordings of actors and belong to Frontier.
- Check the licence of any other voice, its training recordings included; many Piper voices are for non-commercial use only.
- Never add speech generation to the app without asking: Piper and espeak-ng are GPL-3.0 and the app is Apache-2.0.
