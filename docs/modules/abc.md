# ABC notation engine

**Status: tried with abc2midi 5.02 (package `abcmidi` 20250216), abcm2ps 8.14.17 and Ghostscript 10.05.1 (Debian 13), driven by the Hub
over MCP on stdio.** The answer to `get_state("abc")` before any script, the tune of this guide written by a script and rendered to a MIDI
file and an engraved page, the header, the notes, the page and the MIDI file read by the Hub and by a calculation of its own, that MIDI file
played by the `fluidsynth` engine through the exchange directory, a score of several pages, notations refused with their reason, a script
that fails, and attempts to leave the sandbox were observed through the Hub. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

[ABC notation](https://abcnotation.com/) writes a tune as compact text. The script writes one tune to `LMM_DOCUMENT` (`current.abc` in the
work directory of the engine). `render()` makes two things of it: `LMM_SHARED_DIR/abc.mid`, a MIDI file, with `abc2midi`, and
`LMM_SHARED_DIR/abc.png`, the engraved score, with `abcm2ps` and Ghostscript.

## Configuration

```toml
[apps.abc]
enabled = true
mode = "cli"
```

`bubblewrap` and the Debian packages `abcmidi`, `abcm2ps` and `ghostscript` must be installed (`sudo apt install bubblewrap abcmidi
abcm2ps ghostscript`); the package of the Hub depends on `bubblewrap`, not on the engine. `libremodular-mcp engines` says which engines find
their programs.

## What a script sees

| Content | Access |
|---|---|
| `/usr`, with the three programs and their fonts | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and every sound server | None |

The script receives, besides the standard library:

- `LMM_DOCUMENT`, `LMM_WORK_DIR` and `LMM_SHARED_DIR`, in the environment;
- `render(timeout=20)`, which writes the MIDI file and the pages;
- `RenderError`, the exception that `render` raises.

## The tune

A tune in G for a flute and a bass, eight beats, played twice:

```python
import json, os

open(os.environ["LMM_DOCUMENT"], "w").write(r"""X:1
T:Little walk
M:4/4
L:1/8
Q:1/4=120
K:G
V:1
%%MIDI program 73
|: GABc d2 d2 | e2 g2 d4 :|
V:2 clef=bass
%%MIDI program 32
|: G,,4 D,4 | C,4 G,,4 :|
""")
print("LMM_RESULT: " + json.dumps(render()))
```

`midi` says that the file plays 26 notes on two channels, the programs 73 and 32, for 8 seconds at 120. `abc.png` is a page of 1275 by 1650
pixels: look at it before you say that the score is right.

- The header is `X:1`, `T:`, `M:`, `L:`, `Q:`, then `K:`, which closes it. Exactly one tune (`X:`) per document: `abc2midi` would only play
  the first.
- `C` is middle C, `c` the octave above; `,` and `'` move octaves; `^`, `_` and `=` are accidentals; a number multiplies the length; `z` is a
  rest; `[CEG]` a chord; `|:` and `:|` a repeat.
- `V:1`, `V:2` write voices. `%%MIDI program n` (0 to 127) chooses the General MIDI instrument; `%%MIDI channel 10` plays percussion.
- PostScript written in the document (`%%postscript`, `%%beginps`) is ignored.

## Hearing the tune

This engine writes notes, not sound. With the [`fluidsynth` engine](fluidsynth.md) enabled, a script of `fluidsynth` takes the MIDI file
from the exchange directory:

```python
import json, os, shutil

shutil.copyfile(os.path.join(os.environ["LMM_SHARED_DIR"], "abc.mid"), os.environ["LMM_DOCUMENT"])
print("LMM_RESULT: " + json.dumps(render()))
```

`fluidsynth.wav` then holds the tune, and its `render` measures it.

## The state

`get_state("abc")` gives the header of the tune as written, and what the last render left, read on the files as they are now:

| Key | Meaning |
|---|---|
| `tunes` | How many `X:` lines the document holds |
| `title`, `composer`, `meter`, `unit_length`, `tempo`, `key` | The fields of the header, `null` when absent |
| `render.midi` | `path`, `duration_s` (to the end of the last note), `tempo`, `notes`, `channels` (`channel` from 0, `programs`, `notes`, `lowest`, `highest`) |
| `render.pages` | Each page: `path`, `width`, `height`, `size_bytes` |
| `render.stale` | `true` when the document changed after the render |
| `render.changed` | `true` when something else replaced or removed one of the files |

`render` is `null` before the first render. `render()` returns `midi`, `pages`, `warnings` and `stale`.

## What goes wrong

`abc2midi` ends with code 0 after its own errors, writes a MIDI file with no note for an empty tune and accepts a program above 127.
`render` reads what both programs say and the MIDI file before it gives the files their names. It raises `RenderError` for:

- a document that is missing, empty, larger than 1 MiB or does not hold exactly one tune;
- a blank line is followed by music: it ends the tune, and `abc2midi` would leave out the rest without saying;
- an error line of `abc2midi`, no MIDI file, no note, or a `%%MIDI program` above 127;
- an error of `abcm2ps`, with the faulty line and the place, or no page;
- a score of more than 30 pages, a page that Ghostscript does not draw, or a render that does not end within `timeout` seconds.

A render that fails leaves the previous files alone. A bar of the wrong length is a warning, not an error. With several pages the files are
`abc-page1.png`, `abc-page2.png` and so on.

## The answer

`status` is `ok` when the script ends without an exception. `artifacts` lists the files the call created or changed: the document
(`current.abc`), `abc.mid` (`audio/midi`), the pages (`image/png`) and `render.json`. The script guard of the Hub does not apply here: the
sandbox replaces it, and the audit journal records `"guard": "isolated"`.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); a background job runs for at most `background_timeout_s` (3600 s by default) instead |
| `RLIMIT_CPU` | The same number of seconds, per process |
| `RLIMIT_AS` (address space) | 2 GiB per process |
| `RLIMIT_NOFILE` | 256 open files |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |

Drawing takes most of the time: about a second for twenty pages. For a long score give `render` a longer `timeout`.

## When the engine answers `unavailable`

One of `/usr/bin/abc2midi`, `/usr/bin/abcm2ps` or `/usr/bin/gs` is missing (`sudo apt install abcmidi abcm2ps ghostscript`), or
`bubblewrap` is not installed or too old (version 0.8 or later). `reason` says which.
