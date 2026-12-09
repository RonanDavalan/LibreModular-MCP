# Pure Data engine

**Status: tried with Pure Data 0.55.2 (Debian 13), driven by the Hub over MCP on stdio.**
The answer to `get_state("puredata")` before any script, a patch with an oscillator, an envelope and the two buses written by a script and
rendered to a WAV file, the structure of the patch and the measure of that file read by the Hub and by a calculation of its own, the file of
another engine (`hydrogen`) read and processed by a second patch, patches refused with their reason (an unknown object among them), a script
that fails, ten minutes of sound, and attempts to read the token and a file of the home directory, to reach a sound server and to write
outside the declared directories were observed through the Hub. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script writes a Pure Data patch, a text `.pd` file, to `LMM_DOCUMENT` (`current.pd` in the work directory of the engine).
`render(seconds)` turns that patch into `LMM_SHARED_DIR/puredata.wav` with `/usr/bin/pd`, off line, without any sound server, and returns the
measure of the file. A model cannot listen: the measure (duration, peak, mean level, samples at full scale) is what it can report, and it
never says that a piece sounds good.

Pure Data does not run the patch in real time: `pd -batch` computes it as fast as the machine can, and ten minutes of sound take less than a
second. The call lasts longer for a long render, because the measure reads the whole file (see *Limits*).

## Configuration

```toml
[apps.puredata]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/samples"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default. What to adapt: the two directories are yours; `read_roots` is only needed for sound files you keep outside
the exchange directory.

`bubblewrap` and the Debian package `puredata` must be installed (`sudo apt install bubblewrap puredata`); the package of the Hub depends on
`bubblewrap`, not on the engine. `puredata` brings the extra objects of `/usr/lib/puredata/extra` (`rev1~`, `bob~`, `sigmund~`...), which
a patch can use. `libremodular-mcp engines` says which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr`, with `pd` and its objects of `/usr/lib/puredata` | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and every sound server | None |

The patch runs in the same sandbox as the script: a `[netreceive]` or a `[netsend]` in a patch cannot use the network either. Everything
else does not exist inside the sandbox. A mounted file keeps its real path.

The script receives, besides the standard library:

- `LMM_DOCUMENT`, `LMM_WORK_DIR` and `LMM_SHARED_DIR`, in the environment;
- `render(seconds, rate=44100, timeout=20)`, which renders the patch and returns its measure;
- `RenderError`, the exception that `render` raises.

## The patch

A patch is a text file. The first script finds an empty one, `#N canvas 0 0 450 300 12;`. A script can write the whole file each time, as
the example does, or change the one it finds. Each statement ends with a semicolon:

- `#X obj x y name arguments;` is an object, `#X msg x y text;` a message box, `#X text x y words;` a comment, `#X floatatom x y;` a number box.
  `x` and `y` are the position in pixels and do not matter to the sound.
- `#X connect from outlet to inlet;` joins two objects. Objects are numbered from 0, in the order they are written in that canvas; an array
  drawn in a graph counts as one object, a comment too. A connection to a number that does not exist makes `render` fail.
- A subpatch is `#N canvas x y w h name 0;`, its statements, then `#X restore x y pd name;`; an array is a graph:
  `#N canvas 0 0 450 300 name 0;`, `#X array name size float 2;`, `#X restore x y graph;`.
- A semicolon or a comma inside a message box is written `\;` or `\,`, a space inside a name `\ `. In a Python string, write the backslash
  twice or use a raw string `r"..."`.

The sound leaves the patch by two buses, `[throw~ lmm-left]` and `[throw~ lmm-right]`. A patch that feeds one of them only is rendered, the
other channel is silent. The patch does not start the audio (`render` does it), does not write a file with `[writesf~]` (it is cut by `pd quit`
and leaves an empty file) and never sends `pd quit`, which stops Pure Data before the recorder has written the file. The names `lmm-left`
and `lmm-right` belong to the recorder: a patch that catches them or draws an array of that name makes `render` fail.

`get_state("puredata")` gives the patch as it is: `objects`, each with its `rank`, its `kind` (`obj`, `msg`, `comment`, `floatatom`,
`symbolatom`, `subpatch` or `graph`) and its `text`, as written in the file; a subpatch or a graph also has `inside`, the number of objects and
connections it holds, at every depth; `connections`, the number of connections of the patch itself; `arrays`, the `name` and `size` of every
array; and `render`. Before the first script there is no document yet, and the state says so; run any script, even an empty one, to create it.

## A sine under an envelope

A sine at 440 Hz, shaped by an envelope that rises in 10 ms and falls in 1.5 s, sent to both buses:

```python
import json
import os

objects = [
    "obj 20 20 loadbang",                    # 0
    r"msg 20 50 0.5 10 \, 0 1500 10",        # 1: up to 0.5 in 10 ms, then down to 0 in 1500 ms
    "obj 20 90 vline~",                      # 2
    "obj 160 20 osc~ 440",                   # 3
    "obj 160 130 *~",                        # 4
    "obj 160 180 throw~ lmm-left",           # 5
    "obj 300 180 throw~ lmm-right",          # 6
]
connections = [(0, 0, 1, 0), (1, 0, 2, 0), (2, 0, 4, 1), (3, 0, 4, 0), (4, 0, 5, 0), (4, 0, 6, 0)]

lines = ["#N canvas 0 0 450 300 12;"]
lines += ["#X %s;" % text for text in objects]
lines += ["#X connect %d %d %d %d;" % link for link in connections]
with open(os.environ["LMM_DOCUMENT"], "w") as out:
    out.write("\n".join(lines) + "\n")
print("LMM_RESULT: " + json.dumps(render(2)))
```

It writes `puredata.wav` in the exchange directory: 2 seconds, 44 100 Hz, 16 bits, two channels, peak at -6.02 dBFS (an amplitude of 0.5).
`seconds` is the length of the file: the patch is cut or padded with silence to that length.

## Processing the file of another engine

An engine that renders a WAV file writes it in the exchange directory (`hydrogen.wav`, for `hydrogen`). A patch reads it into arrays and
plays them back, here at half the level, one array for each channel:

```python
import json
import os

source = os.environ["LMM_SHARED_DIR"] + "/hydrogen.wav"
lines = [
    "#N canvas 0 0 450 300 12;",
    "#N canvas 0 0 450 300 left 0;", "#X array left 100 float 2;",
    "#X restore 20 200 graph;",                                # 0
    "#N canvas 0 0 450 300 right 0;", "#X array right 100 float 2;",
    "#X restore 200 200 graph;",                               # 1
    "#X obj 20 20 loadbang;",                                  # 2
    "#X msg 20 50 read -resize %s left right;" % source,       # 3: reads the two channels
    "#X obj 20 80 soundfiler;",                                # 4
    "#X obj 300 20 loadbang;",                                 # 5
    "#X obj 300 60 tabplay~ left;",                            # 6
    "#X obj 400 60 tabplay~ right;",                           # 7
    "#X obj 300 100 *~ 0.5;",                                  # 8
    "#X obj 400 100 *~ 0.5;",                                  # 9
    "#X obj 300 140 throw~ lmm-left;",                         # 10
    "#X obj 400 140 throw~ lmm-right;",                        # 11
    "#X connect 2 0 3 0;", "#X connect 3 0 4 0;",
    "#X connect 5 0 6 0;", "#X connect 5 0 7 0;",
    "#X connect 6 0 8 0;", "#X connect 7 0 9 0;",
    "#X connect 8 0 10 0;", "#X connect 9 0 11 0;",
]
with open(os.environ["LMM_DOCUMENT"], "w") as out:
    out.write("\n".join(lines) + "\n")
print("LMM_RESULT: " + json.dumps(render(2.4)))
```

The message `read -resize <file> <array> ...` of `[soundfiler]` reads one channel into each array and sets its size to the length of the file.
Run the `hydrogen` script first: the file must exist. A file name with a space in it is written with `\ ` in the message.

## The measure

`render()` returns, and `get_state("puredata")` gives under `render` for the file as it is now:

| Key | Meaning |
|---|---|
| `path` | The WAV file: `LMM_SHARED_DIR/puredata.wav`, replaced by the next render |
| `duration_s`, `sample_rate`, `bits` | Length, frequency and sample size |
| `channels` | One object per channel: `peak_dbfs`, `rms_dbfs` (decibels below full scale, `null` for a channel that is exactly silent) and `full_scale_samples` (the samples at full scale, which clip) |
| `stale` | `true` when the patch changed after the render: render again before you trust the numbers |

`render` is `null` before the first render. The measure reads PCM files only, which is what `render` writes. A patch that sends nothing to one
bus, or that plays a file that is silent, is rendered and measured: its channel shows `null` for the peak. Read the measure before you say
the sound is there.

## What goes wrong

`render()` checks the patch before it starts Pure Data, and reads what Pure Data says afterwards, because Pure Data ends with code 0 and
writes a silent file, or none, when an object does not exist, when a file cannot be opened or written, or when the patch quits early. It
raises `RenderError`, whose message says what is wrong, for:

- a document that is missing, empty or that does not start with `#N canvas`, and a patch that sends nothing to `lmm-left` or `lmm-right`;
- any line that Pure Data starts with `error:` (an object it cannot create, with the text of the object in the message; bad arguments for an
  object; a file it cannot read or write; a message an object does not understand), a connection to an object that does not exist
  (`connection failed`) and a bus defined twice (`multiply defined`);
- a patch that sends `pd quit`, so that no file is written, and a file whose length is not the `seconds` asked for;
- `seconds` out of range (above 0, at most 600, and at most 28 800 000 samples at the rate), a `rate` out of range (8000 to 192000), a `pd`
  that ends with a non-zero code or does not end within `timeout` seconds (a patch that loops for ever).

A render that fails leaves the previous `puredata.wav` alone. The recorder is written to `lmm-recorder.pd` in the work directory.

Pure Data also prints lines that are not failures: `lmm-render.wav: biggest amplitude = 0.5` after every render, and `warning:` lines
other than `multiply defined`; they do not fail the render. In the sandbox a patch that opens a `[netreceive]` fails with
`error: netreceive: listen failed: Permission denied (13)`.

## The answer

`status` is `ok` when the script ends without an exception. `artifacts` lists the files the call created or changed in the work and exchange
directories, with `path`, `size` and `type`: the patch (`current.pd`), the recorder (`lmm-recorder.pd`), `puredata.wav` (`audio/wav`) and
`render.json`, which says which patch the render was made from. An error shows the trace of the script: its line numbers are your lines.

The script guard of the Hub does not apply here: the sandbox replaces it, and the audit journal records `"guard": "isolated"`.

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

Nothing outlives the call: every process started by a script ends with it, and with the Hub.

The recorder keeps both channels in memory, 16 bytes per sample: ten minutes at 44 100 Hz use 420 MB and the largest render (150 seconds at
192 000 Hz, 28 800 000 samples) 457 MB, under the 2 GiB of address space. Pure Data computes either in less than a second, but the call
lasts about seven seconds, the measure of the file included, and `get_state` takes about six seconds as long as that file is the last
render. For a long render, run the script with `background: true`.

## What does not work inside the sandbox

- Playing the patch: there is no sound server and no sound card, the engine only writes files. `[dac~]` and `[adc~]` make no sound.
- MIDI, JACK, the graphical interface, `[netsend]` and `[netreceive]` (the render fails with the reason), and any network access.
- A patch that writes a file with `[writesf~]`.

## When the engine answers `unavailable`

`/usr/bin/pd` is missing (`sudo apt install puredata`), or `bubblewrap` is not installed or too old (version 0.8 or later). `reason` says which.
