# Csound engine

**Status: tried with Csound 6.18 (Debian 13), driven by the Hub over MCP on stdio.** The answer to `get_state("csound")` before any script,
the document of this guide written by a script and rendered to a WAV file, the header, the instruments, the score and the measure of that
file read by the Hub and by a calculation of its own, a sample of the exchange directory read by name, documents refused with their reason,
a script that fails, ten minutes of sound in the background, and attempts to leave the sandbox, from Python and from the orchestra, were
observed through the Hub. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script writes a Csound document, a `.csd` text, to `LMM_DOCUMENT` (`current.csd` in the work directory of the engine). `render()` turns
that file into `LMM_SHARED_DIR/csound.wav` with `/usr/bin/csound`, off line, without any sound server, and returns the measure of the file.
A model cannot listen: the measure (duration, peak, mean level, samples at full scale) is what it can report, and it never says that a sound
is good.

## Configuration

```toml
[apps.csound]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/samples"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default. What to adapt: the two directories are yours.

`bubblewrap` and the Debian package `csound` must be installed (`sudo apt install bubblewrap csound`); the packages of the Hub depend on
`bubblewrap`, not on the engine. `libremodular-mcp engines` says which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr`, with `csound` and its plugins | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and every sound server | None |

An orchestra can start programs (`system`) and open sockets (`OSCinit` and others): it does so inside the same sandbox as the script.

The script receives, besides the standard library:

- `LMM_DOCUMENT`, `LMM_WORK_DIR` and `LMM_SHARED_DIR`, in the environment;
- `render(timeout=20)`, which renders the document and returns the measure of the file;
- `RenderError`, the exception that `render` raises.

## The document

`get_state("csound")` before the first script says that there is no document yet. Two notes on a sine wave with an envelope:

```python
import json, os

open(os.environ["LMM_DOCUMENT"], "w").write(r"""<CsoundSynthesizer>
<CsInstruments>
sr = 48000
ksmps = 32
nchnls = 2
0dbfs = 1

instr 1
  aenv linsegr 0, 0.01, p4, 0.1, 0
  asig oscili aenv, p5
  outs asig, asig
endin
</CsInstruments>
<CsScore>
; instrument, start, duration, amplitude, frequency
i 1 0 1 0.5 440
i 1 1 1 0.25 660
</CsScore>
</CsoundSynthesizer>
""")
print("LMM_RESULT: " + json.dumps(render()))
```

It writes `csound.wav` in the exchange directory: 16 bits, 48 000 Hz, two channels, 2.1 seconds long (the release of the last note adds a
tenth of a second) with a peak at -3.64 dBFS.

- Set `sr`, `ksmps`, `nchnls` and `0dbfs = 1`. Without them Csound uses 44 100 Hz, one channel and a full scale of 32768.
- The score is not empty: `i` statements, or `f 0 seconds` when the orchestra schedules its own notes. Csound writes sound without end for
  an empty score, so `render` refuses it.
- The `<CsOptions>` section is ignored: the output file and its format are those of the engine.
- A file named without a path, by `diskin2`, `GEN01` or `#include`, is looked for in the exchange directory, where the other engines write:

```python
import json, os

open(os.environ["LMM_DOCUMENT"], "w").write(r"""<CsoundSynthesizer>
<CsInstruments>
sr = 48000
ksmps = 32
nchnls = 2
0dbfs = 1

instr 1
  aleft, aright diskin2 "csound.wav", p4
  aleft, aright reverbsc aleft, aright, 0.85, 9000
  outs aleft * 0.5, aright * 0.5
endin
</CsInstruments>
<CsScore>
i 1 0 5 0.5
</CsScore>
</CsoundSynthesizer>
""")
print("LMM_RESULT: " + json.dumps(render()))
```

Here the instrument reads the previous render, an octave lower, through a reverb. The new file replaces `csound.wav` once it is complete.

## The state

`get_state("csound")` gives the document as it is written, and the file:

| Key | Meaning |
|---|---|
| `header` | `sr`, `kr`, `ksmps`, `nchnls` and `0dbfs` as written in the orchestra, `null` when absent |
| `instruments` | What follows each `instr` |
| `opcodes` | The names of the user-defined opcodes |
| `score` | `i_statements` and `f_statements`: the lines written, before loops and macros expand |
| `render` | The measure of `csound.wav` as it is now, `null` before the first render |

## The measure

`render()` returns, and `get_state("csound")` gives under `render`:

| Key | Meaning |
|---|---|
| `path` | The WAV file: `LMM_SHARED_DIR/csound.wav`, replaced by the next render |
| `duration_s`, `sample_rate`, `bits` | Length, frequency and sample size (16 bits) |
| `channels` | One object per channel: `peak_dbfs`, `rms_dbfs` (decibels below full scale, `null` for a channel that is exactly silent) and `full_scale_samples` |
| `warnings` | (`render` only) Csound's warnings, and the number of clipped samples |
| `stale` | `true` when the document changed after the render |

## What goes wrong

Csound ends with code 0 and writes a silent or empty file for an instrument that sends nothing, a score line it cannot read, a negative
duration or values that are not numbers. `render` reads what Csound says and measures the file before it gives it its name. It raises
`RenderError` for:

- a document that is missing, empty, larger than 4 MiB, without its `<CsoundSynthesizer>`, `<CsInstruments>` or `<CsScore>` section, or with
  an empty score;
- a non-zero code, with the lines of Csound that say why: an orchestra that does not compile, a note on an instrument that does not exist,
  an init or performance error, a file that cannot be opened;
- no sample, silence on every channel, infinite values or values that are not numbers;
- a file that reaches 600 MiB (a score that does not end), a render longer than 600 seconds, or one that does not end within `timeout`
  seconds.

A render that fails leaves the previous `csound.wav` alone. Clipped samples are a warning, not an error.

## The answer

`status` is `ok` when the script ends without an exception. `artifacts` lists the files the call created or changed: the document
(`current.csd`), `csound.wav` (`audio/wav`) and `render.json`, which says which document the render was made from. The script guard of the
Hub does not apply here: the sandbox replaces it, and the audit journal records `"guard": "isolated"`.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); a background job runs for at most `background_timeout_s` (3600 s by default) instead |
| `RLIMIT_CPU` | The same number of seconds, per process; for a background job, its seconds multiplied by the number of processors |
| `RLIMIT_AS` (address space) | 2 GiB per process |
| `RLIMIT_NOFILE` | 256 open files |
| Processes and threads at once | 256 |
| A file written by `csound` | 600 MiB |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |

Csound computes on one processor. Ten minutes of two sine waves take a few seconds; sixty voices with sixty reverbs over ten minutes took
110 seconds on the machine of the trial. For a long render, launch the script with `background: true` and give `render` a longer `timeout`.

## What does not work inside the sandbox

- Real-time audio and MIDI devices: there is no sound server and no sound card.
- The network: OSC and socket opcodes reach nothing outside.
- A sample outside `/usr`, the work and exchange directories and the directories of `read_roots`.

## When the engine answers `unavailable`

`/usr/bin/csound` is missing (`sudo apt install csound`), or `bubblewrap` is not installed or too old (version 0.8 or later). `reason` says
which.
