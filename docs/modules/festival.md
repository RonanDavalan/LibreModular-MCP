# Festival engine

**Status: tried with Festival 2.5.0 (Debian 13) and the voices `kal_diphone`, `ked_diphone` and `cmu_us_slt_arctic_hts`, driven by the Hub
over MCP on stdio.** The answer to `get_state` before any script, a sentence said by each voice, its measure read by the Hub and by a
calculation of its own, the wrong requests listed below refused with their reason, and attempts to read the token and a file of the home
directory, to reach a sound server and to write outside the declared directories were observed through the Hub. The measure is all that was
checked: nothing was listened to. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script is Python. `say(...)` runs `/usr/bin/text2wave`, the program of Festival that writes a text to a file, measures the WAV and only
then gives it its name. It speaks English; for another language use the [`espeak` engine](espeak.md). A model cannot listen: the
measure is what it can report.

## Configuration

```toml
[apps.festival]
enabled = true
mode = "cli"
```

`bubblewrap`, the Debian package `festival` and at least one voice must be installed
(`sudo apt install bubblewrap festival festvox-kallpc16k`; `festvox-kdlpc16k` and `festvox-us-slt-hts` add two voices). The package of the Hub
depends on `bubblewrap`, not on the engine.

## What a script sees

The sandbox is that of the other process engines: `/usr` read only, `LMM_WORK_DIR` and `LMM_SHARED_DIR` read and write, the directories of
`read_roots` and `extra_write_roots`, an empty home directory, no network, no local socket and no sound server.

## The script

The script receives, besides the standard library:

- `say(text, voice=None, stretch=1.0, output="festival.wav", timeout=20)`;
- `voices()`, the installed free voices: `voice`, `language`, `stretch`;
- `measure(path)`, `shared(name)` and `RenderError`.

```python
import json

voice = voices()[0]["voice"]
slow = say("This sentence is said slowly, through the Hub.", voice=voice, stretch=1.4, output="slow.wav")
print("LMM_RESULT: " + json.dumps(slow["duration_s"]))
```

`voice` is the first installed one when left out. `stretch` (0.5 to 3) lengthens the speech; a voice whose `stretch` is false (the HTS voice)
ignores it, and asking it is refused. Accents and typographic signs are replaced by ASCII, with a warning; a letter of another writing system
is refused. The script passes no Scheme expression to Festival. The measure is the one of the [`espeak` engine](espeak.md).

Only voices whose Debian package is in the main section are offered. Voices and lexicons of `contrib` and `non-free` are not, even installed.
No French voice for Festival is packaged by Debian 13.

## The state

`get_state("festival")` gives `state.voices`, `state.render` (the measure of the last file produced, with `changed`) and `state.said`, what
that file says. There is no document and no screenshot.

## What goes wrong

`say` raises `ValueError` before Festival runs for a voice that is not offered, a `stretch` out of range or ignored by the voice, an empty
text, a text without a letter or a digit, a letter ASCII cannot hold, more than 20000 characters, or an output that is not a `.wav` file.

It raises `RenderError`, and nothing is replaced, when Festival reports an error of its interpreter (it still ends with 0), is ended by a
signal, writes no file, no sample or silence, when the speech is longer than 600 s or the file larger than 64 MiB, or when it does not finish
before `timeout`.

## Limits

The limits of the process engines apply: 30 s of wall-clock time by default, 2 GiB of address space, 256 open files and 256 processes. Run a
long text with `background: true`.

## When the engine answers `unavailable`

`/usr/bin/festival`, `/usr/bin/text2wave` or `/usr/share/festival/voices` is missing (`sudo apt install festival festvox-kallpc16k`), or
`bubblewrap` is not installed or too old (version 0.8 or later). With Festival installed and no free voice, `say` raises `RenderError` and
names the packages.
