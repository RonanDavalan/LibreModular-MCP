# eSpeak NG engine

**Status: tried with eSpeak NG 1.52.0 (Debian 13), driven by the Hub over MCP on stdio.** The answer to `get_state` before any script, a sentence
in French and one in English, their measure read by the Hub and by a calculation of its own, every offered voice saying a word, the wrong
requests listed below refused with their reason, and attempts to read the token and a file of the home directory, to reach a sound server and
to write outside the declared directories were observed through the Hub. The measure is all that was checked: nothing was listened to. It is
not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script is Python. `say(...)` runs `/usr/bin/espeak-ng` on a text, writes one WAV file, measures it and only then gives it its name. The
voices are synthetic and mechanical. A model cannot listen: the measure is what it can report.

## Configuration

```toml
[apps.espeak]
enabled = true
mode = "cli"
```

`bubblewrap` and the Debian package `espeak-ng` must be installed (`sudo apt install bubblewrap espeak-ng`). The package of the Hub depends on
`bubblewrap`, not on the engine. `libremodular-mcp engines` says which engines find their program.

## What a script sees

The sandbox is that of the other process engines: `/usr` read only, `LMM_WORK_DIR` and `LMM_SHARED_DIR` read and write, the directories of
`read_roots` and `extra_write_roots`, an empty home directory, no network, no local socket and no sound server. The token, the configuration
and the audit journal of the Hub are not visible.

## The script

The script receives, besides the standard library:

- `say(text, voice="en-us", variant=None, speed=175, pitch=50, volume=100, output="espeak.wav", timeout=20)`;
- `voices()`, the voices that can be asked: `voice`, `name`, `gender`;
- `variants()`, the timbres a voice can take;
- `measure(path)`, the measure of any PCM WAV file;
- `shared(name)`, the path of a file of the exchange directory;
- `RenderError`, the exception `say` raises when nothing is said.

```python
import json

french = say("Bonjour, ceci est une phrase dite par le Hub.", voice="fr-fr", output="bonjour.wav")
english = say("Hello, this sentence was spoken through the Hub.", voice="en-us", variant="f3",
              speed=150, output="hello.wav")
print("LMM_RESULT: " + json.dumps([french["duration_s"], english["duration_s"]]))
```

`speed` is in words per minute (80 to 450), `pitch` goes from 0 to 99 and `volume` from 1 to 200. A relative `output` is taken in the
exchange directory, where the other engines read it. The text is plain text, at most 20000 characters: SSML markup is not interpreted. The
measure is `path`, `duration_s` (at most 600), `sample_rate`, `bits`, `size_bytes` and, for each channel, `peak_dbfs`, `rms_dbfs` and
`full_scale_samples`, with `said` (the text and the settings) and `warnings`.

The MBROLA voices are not offered: their Debian packages are in `contrib` and `non-free`.

## The state

`get_state("espeak")` gives `state.voices`; `state.render`, `null` before the first file, then the measure of the last file produced, read
from the file as it is now, with `changed` true when something else replaced it, or `error`; and `state.said`, what that file says, `null`
when it was replaced. There is no document and no screenshot.

## What goes wrong

`say` raises `ValueError` before anything runs for a voice or a variant that eSpeak NG does not have, a setting out of its range, an empty
text, a text without a letter or a digit, a control character, more than 20000 characters, or an output that is not a `.wav` file in an
existing directory. eSpeak NG itself ignores an unknown variant and a setting out of range, and ends with 0.

It raises `RenderError`, and nothing is replaced, when eSpeak NG fails, writes no file (it ends with 0 when it cannot write), no sample or
silence, when the speech is longer than 600 s or the file larger than 64 MiB, or when it does not finish before `timeout`.

## Limits

The limits of the process engines apply: 30 s of wall-clock time by default (`default_timeout_s`), 2 GiB of address space, 256 open files and
256 processes. Run a long text with `background: true` and give `say` a longer `timeout`.

## When the engine answers `unavailable`

`/usr/bin/espeak-ng` is missing (`sudo apt install espeak-ng`), or `bubblewrap` is not installed or too old (version 0.8 or later). `reason`
says which.
