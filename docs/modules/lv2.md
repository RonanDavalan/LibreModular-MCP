# LV2 effects engine

**Status: tried with FFmpeg 7.1.6 as the host, lilv-utils 0.24.26, Calf 0.90.3 and LSP Plugins 1.2.21 (Debian 13), driven by the Hub over MCP on
stdio. The answer to `get_state` before any script, a render of the FluidSynth engine passed through a Calf effect and an LSP effect, its measure
read by the Hub and by a calculation of its own, every usable plugin installed run once with its defaults, the wrong requests listed below
refused with their reason, ten minutes of sound, and attempts to read the token and a file of the home directory, to reach a sound server and to
write outside the declared directories were observed through the Hub. The measure is all that was checked: nothing was listened to. It is not
available on Windows.**

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script is Python. `effects(...)` passes a sound file through one or several LV2 plugins, writes a WAV, measures it and only then gives it its
name. The plugins are hosted by the `lv2` filter of FFmpeg; `lv2ls` and `lv2info` say which plugins are installed and what settings each takes.
A model cannot listen: the measure is what it can report.

## Configuration

```toml
[apps.lv2]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/rushes"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default. What to adapt: the two directories are yours; `read_roots` is only needed for files you keep outside the
exchange directory.

`bubblewrap`, `ffmpeg`, `lilv-utils` and some plugins must be installed (`sudo apt install bubblewrap ffmpeg lilv-utils calf-plugins
lsp-plugins-lv2`). Any LV2 effect installed for the whole system is offered; those of a home directory are not, since the sandbox has an empty
one. The package of the Hub depends on `bubblewrap`, not on the engine. `libremodular-mcp engines` says which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr`, with FFmpeg and the plugins | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and every sound server | None |

## The script

The script receives, besides the standard library:

- `effects(source, chain, output, tail=0, bits=24, timeout=None)`;
- `plugins(text=None)`, the usable plugins, those whose id or name holds `text`;
- `settings(plugin)`, one plugin and every setting it takes;
- `measure(path)`, the measure of any sound file FFmpeg reads;
- `shared(name)`, the path of a file of the exchange directory;
- `RenderError`, the exception raised when a file cannot be read or produced.

Relative names of `source` and `output` are taken in the exchange directory, where the other engines write their renders. `output` is a `.wav`
file of 16, 24 or 32 bits, at the sample rate of the source; the `sox` and `ffmpeg` engines make other formats from it. A step of `chain` is a
plugin, by its short name (`Compressor`, `compressor_stereo`) or its URI, or a pair `(plugin, {symbol: value})`; a setting not given keeps its
default. A chain has at most 16 steps. `tail` adds up to 600 seconds of silence before the effects, so that a reverb or a delay can ring.

```python
import json

wanted = [("Compressor", {"threshold": 0.005, "ratio": 8}),
          ("para_equalizer_x8_stereo", {"g_out": 0.5})]
made = effects("fluidsynth.wav", wanted, output="melody_fx.wav", tail=1)
print("LMM_RESULT: " + json.dumps({"source": made["source"]["channels"], "output": made["channels"],
                                   "warnings": made["warnings"]}))
```

`fluidsynth.wav` is the render of the `fluidsynth` engine; any sound file of the exchange directory takes its place.

Many levels are linear factors, not decibels: 1 is 0 dB, 0.5 about -6 dB, 0.005 about -46 dB. A threshold above the level of the sound
changes nothing: read `source` first. `settings` gives for each setting its `symbol`,
`name`, `type` (`number`, `integer`, `toggle` or `choice`), `default`, `min`, `max` and, when the plugin names values, `choices`, a map from the
number to its name. A toggle takes `True`, `False`, 0 or 1; a choice takes the number or the name.

The result of `effects` is the measure of the file (`path`, `format`, `duration_s`, `sample_rate`, `bits`, `size_bytes` and, for each channel,
`peak_dbfs`, `rms_dbfs`, null for silence, and `full_scale_samples`), with `source`, the same measure of the input, `chain`, what was applied,
and `warnings`.

A warning says that a mono sound was copied on both channels for a stereo plugin, that a stereo sound was averaged for a mono one, that the
output is silent while the source is not, or that samples reach full scale.

## The state

`get_state("lv2")` gives:

- `render`: `null` before the first file, then the measure of the last file produced by `effects`, read from the file as it is now, with `changed`
  true when something else replaced it, or `error`;
- `source` and `chain`: the measure of the input of that call and, for each plugin used, every setting with the `value` it had; `null` before;
- `plugins`: the usable plugins, with `id`, `uri`, `name`, audio `inputs` and `outputs` and the number of `settings`;
- `settings_file`: a JSON file with every setting of every usable plugin, by id. There are tens of thousands of them, too many for one answer.

There is no document and no screenshot. Reading the state reads every installed plugin and measures the last file: a few seconds, about fifteen for ten minutes of sound.

## What goes wrong

Nothing runs, and the answer is a `ValueError` that names what is accepted, for: a plugin that does not exist (with close names) or cannot be
used (with the reason); a setting the plugin does not have, an output meter included; a value outside the bounds, of the wrong type, not finite,
or not one of the choices; a chain that is empty or too long; an `output` that is not a `.wav` or whose directory does not exist.

`effects` raises `RenderError`, and nothing is replaced, when the source is missing, holds no sound, is truncated or unreadable, or has more than
two channels; when FFmpeg fails or reports an error while ending with 0; when the output has not the duration of the source plus `tail`; when the
output cannot be written; when FFmpeg does not finish before `timeout`.

The host alone would end with 0, in silence, for a setting that does not exist, a value outside its bounds or that is not a number, and a
truncated source: these checks are why `effects` exists.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| `RLIMIT_CPU` | The same number of seconds, per process; for a background job, its seconds multiplied by the number of processors |
| `RLIMIT_AS` (address space) | 2 GiB per process |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub. Run a long script with `background: true` and
follow it with `get_state("job:<id>")`.

## What does not work

- Instruments, and plugins with a side chain, several buses or more than two channels: they are not listed.
- Giving a plugin a file, such as an impulse response or a sample: the plugin runs without it.
- Plugin presets and automation: a value holds for the whole file.
- Compensating the delay a plugin adds (`settings` says `latency: true` for those that announce one).
- Telling that an MP3, Ogg or AAC source was cut short when nothing in it is damaged: only WAV and FLAC announce their length.
- A plugin that passes the checks can still give silence or leave the sound as it is with its defaults: compare `source` and the output.
- Playing or recording: there is no sound server and no sound card.

## When the engine answers `unavailable`

`/usr/bin/ffmpeg`, `/usr/bin/ffprobe`, `/usr/bin/lv2ls` or `/usr/bin/lv2info` is missing (`sudo apt install ffmpeg lilv-utils`), or `bubblewrap`
is not installed or too old (version 0.8 or later). `reason` says which. With no plugin installed, the engine answers and `plugins` is empty.
