# Piper engine

**Status: tried with Piper 1.8.0 (the `piper-tts` Python package, installed by the operator on Debian 13) and the voice `fr_FR-siwis-medium`, driven by the Hub over MCP on stdio.** The answer to `get_state` before any script, French sentences said by the script of this guide, their measure read by the Hub and by a calculation of its own, the wrong requests listed below refused with their reason, and attempts to read the token and a file of the home directory, to reach a network or a sound server and to write outside the declared directories were observed through the Hub. The measure is all that was checked: nothing was listened to. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script is Python. `say(...)` runs the `piper` program on a text with one of the voices you installed, writes one WAV file, measures it and only then gives it its name. Piper is a neural voice: it sounds far more natural than `espeak` or `festival`, and says the language its voice was trained on. A model cannot listen: the measure is what it can report.

## Piper and its voices are yours to install

LibreModular-MCP ships the description of the engine, this guide and the code of the bridge. It does not ship, download or install Piper or any voice, in the same way that it does not install GIMP or Blender: you install them, or your model does, and you tell the Hub where they are. `get_state("piper")` says whether they are there.

On Debian, `python3 -m venv` needs the `python3-venv` package (`sudo apt install python3-venv`).

```sh
python3 -m venv ~/piper-venv
~/piper-venv/bin/pip install piper-tts
mkdir -p ~/piper-voices
~/piper-venv/bin/python -m piper.download_voices fr_FR-siwis-medium --download-dir ~/piper-voices
```

Each voice is a pair of files, `<voice>.onnx` and `<voice>.onnx.json`, and has its own licence, which you read where you download it. Any directory of such pairs is a directory of voices.

## Configuration

The Hub does not look for Piper. You declare two absolute paths in its configuration: the `piper` program and the directory of the voices.

```toml
[apps.piper]
enabled = true
mode = "cli"

[apps.piper.paths]
application = "/home/alice/piper-venv/bin/piper"
voices = "/home/alice/piper-voices"
```

Use your own home directory in place of `/home/alice`. A script cannot read or change this file. `libremodular-mcp engines` lists `piper` as `yours` and gives these lines.

`bubblewrap` must be installed (`sudo apt install bubblewrap`). The sandbox reads `/usr` and the two paths you declared. A Piper environment that is not under `/usr`, like the one above, must also be readable by the program: add its directory to the read directories.

```toml
[security]
read_roots = ["/home/alice/piper-venv"]
```

## What a script sees

The sandbox is that of the other process engines: `/usr` read only, `LMM_WORK_DIR` and `LMM_SHARED_DIR` read and write, the two declared paths and the directories of `read_roots` and `extra_write_roots`, an empty home directory, no network, no local socket and no sound server. The token, the configuration and the audit journal of the Hub are not visible.

## The script

The script receives, besides the standard library:

- `say(text, voice=None, speaker=0, length_scale=1.0, noise_scale=None, noise_w_scale=None, sentence_silence=0.2, volume=0.9, output="piper.wav", timeout=20)`;
- `voices()`, the installed voices: `voice`, `language`, `sample_rate`, `quality`, `speakers`;
- `measure(path)`, the measure of any PCM WAV file;
- `shared(name)`, the path of a file of the exchange directory;
- `RenderError`, the exception `say` raises when nothing is said.

```python
import json

opening = say("La nuit tombe. Une petite lampe reste allumée.", voice="fr_FR-siwis-medium",
              length_scale=1.2, sentence_silence=0.7, output="ouverture.wav")
closing = say("Dors maintenant. La lumière veille encore.", voice="fr_FR-siwis-medium",
              length_scale=1.2, sentence_silence=0.7, noise_scale=0, noise_w_scale=0, output="fin.wav")
print("LMM_RESULT: " + json.dumps([opening["duration_s"], closing["duration_s"]]))
```

`voice` is the name `voices()` gives; None takes the first. `speaker` is the number of a speaker for a voice that has several. `length_scale` goes from 0.25 to 4 and sets the length of the phonemes: above 1 is slower. `sentence_silence` is the silence after each sentence, from 0 to 10 s. `volume` goes from 0.01 to 1 and is the share of full scale the loudest sample reaches: at its default, 0.9, the loudest sample stays below full scale, at 1 it reaches it and `say` warns. `noise_scale` and `noise_w_scale`, from 0 to 2, are the noise of the voice and of its rhythm; left to None they take the values of the voice, and two renders of the same text then differ. With both at 0 two renders of the same text and settings are identical sample by sample. A relative `output` is taken in the exchange directory, where the other engines read it. The text is plain text, at most 20000 characters. The measure is `path`, `duration_s` (at most 600), `sample_rate`, `bits`, `size_bytes` and, for each channel, `peak_dbfs`, `rms_dbfs` and `full_scale_samples`, with `said` (the text and the settings) and `warnings`.

A voice trained on one language says any text with that language's sounds: French text through an English voice is said with an English accent, and a writing system the voice does not know is said as noise or not at all.

## The state

`get_state("piper")` gives `state.voices`, the installed voices, and `state.voices_help`, the command that downloads one, when there is none; `state.render`, `null` before the first file, then the measure of the last file produced, read from the file as it is now, with `changed` true when something else replaced it, or `error`; and `state.said`, what that file says, `null` when it was replaced. There is no document and no screenshot.

When the program is missing, or a path is not declared, `get_state` answers `unavailable` with the reason and the command that installs Piper.

## What goes wrong

`say` raises `ValueError` before anything runs for a voice that is not installed, a speaker the voice does not have, a setting out of its range, an empty text, a text without a letter or a digit, a control character, more than 20000 characters, or an output that is not a `.wav` file in an existing directory. Piper itself ignores a setting out of range, a speaker it does not have and a zero length of phonemes, and ends with 0.

It raises `RenderError`, and nothing is replaced, when Piper fails, writes no file or no sample, when the speech is longer than 600 s or the file larger than 64 MiB, or when it does not finish before `timeout`.

## Limits

The limits of the process engines apply: 30 s of wall-clock time by default (`default_timeout_s`), 2 GiB of address space, 256 open files and 256 processes. Piper's runtime uses every processor, so the processor time allowed is the delay on each of them; 90 s of speech took 4.5 s. Run a long text with `background: true` and give `say` a longer `timeout`.

## When the engine answers `unavailable`

`piper` or `voices` is not declared in `[apps.piper.paths]`, the program or the directory is not there, or `bubblewrap` is not installed or too old (version 0.8 or later). `reason` says which.
