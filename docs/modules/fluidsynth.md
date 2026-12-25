# FluidSynth engine

**Status: tried with FluidSynth 2.4.4 and the General MIDI soundfont `fluid-soundfont-gm` (Debian 13), driven by the Hub over MCP on stdio.**
The answer to `get_state("fluidsynth")` before any script, a melody of eight notes written by a script and rendered to a WAV file, the
soundfont, the instruments, the notes and the measure of that file read by the Hub and by a calculation of its own, an instrument chosen in
another bank of the soundfont and a percussion kit, documents and soundfonts refused with their reason, a script that fails, three minutes
of sound, ten minutes in the background, and attempts to read the token and a file of the home directory, to reach a sound server and to write outside the declared
directories were observed through the Hub. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script writes a tune as a Standard MIDI file to `LMM_DOCUMENT` (`current.mid` in the work directory of the engine), with the class
`Score` or by hand. `render()` turns that file into `LMM_SHARED_DIR/fluidsynth.wav` with `/usr/bin/fluidsynth` and a SoundFont, off line,
without any sound server, and returns the measure of the file. A model cannot listen: the measure (duration, peak, mean level, samples at
full scale) is what it can report, and it never says that a tune sounds good.

FluidSynth does not play in real time: `fluidsynth -F` computes the tune as fast as the machine can, and three minutes of sound take a few
seconds.

## Configuration

```toml
[apps.fluidsynth]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/soundfonts"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default. What to adapt: the two directories are yours; `read_roots` is only needed for a soundfont you keep outside
`/usr`.

`bubblewrap`, the Debian package `fluidsynth` and the soundfont of the system must be installed (`sudo apt install bubblewrap fluidsynth
fluid-soundfont-gm`); the package of the Hub depends on `bubblewrap`, not on the engine. The soundfont of the system is the file
`/usr/share/sounds/sf2/default-GM.sf2`, which the engine names in its description: without it the engine answers `unavailable`.
`libremodular-mcp engines` says which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr`, with `fluidsynth` and the soundfonts of `/usr/share/sounds` | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and every sound server | None |

FluidSynth is started by `render` alone, with the options `-ni -F`: it opens no network port (its server mode, `-s`, is never used) and
no sound device. Everything else does not exist inside the sandbox. A mounted file keeps its real path.

The script receives, besides the standard library:

- `LMM_DOCUMENT`, `LMM_WORK_DIR` and `LMM_SHARED_DIR`, in the environment;
- `Score`, which writes the MIDI file;
- `render(soundfont=None, gain=0.2, rate=44100, timeout=20)`, which renders the file and returns its measure;
- `RenderError`, the exception that `render` raises.

## The tune

`get_state("fluidsynth")` before the first script says that there is no document yet; run any script, even `pass`, to create the empty
document. After that `get_state` gives the soundfont and its instruments, the list to choose from. A tune of eight notes on program 24, a
scale of C major, one note per beat:

```python
import json

score = Score(bpm=120)
score.program(0, 24)                       # channel 0 plays program 24 of the soundfont
for beat, pitch in enumerate((60, 62, 64, 65, 67, 69, 71, 72)):
    # pitch 60 is middle C; the note starts at `beat` and lasts one beat
    score.note(0, pitch, beat, 1)
score.save()
print("LMM_RESULT: " + json.dumps(render()))
```

It writes `fluidsynth.wav` in the exchange directory: 16 bits, 44 100 Hz, two channels, 7.6 seconds long with a peak at -23.8 dBFS. The file
lasts a few seconds longer than the last note (here 3.6 seconds more): FluidSynth lets the sound ring out. A duration is read on the
measure, never computed from the tempo. The default gain is low: raise `gain` and read the peak again.

- `Score(bpm=120)`: the tempo, above 3.58 (a MIDI tempo is three bytes of microseconds per beat).
- `score.program(channel, program, bank=0)`: the instrument a channel plays from the start, `channel` from 0 to 15, `program` and `bank` from 0
  to 127. A second call for the same channel replaces the first. The channel 9 plays percussion kits: `program` selects the kit, there is no
  bank. A channel with no `program` plays program 0 of bank 0, the piano.
- `score.note(channel, pitch, beat, beats, velocity=96)`: a note, `beat` the position where it starts and `beats` its length, both in beats
  (a quarter note), `pitch` from 0 to 127 (36 is the bass drum of the percussion channel), `velocity` from 1 to 127.
- `score.save()`: writes the working document and returns its path. `score.midi()` returns the bytes of the file.

A script can also write the MIDI file itself, with any tool of the standard library: `render` and `get_state` read formats 0 and 1 in ticks
per beat, running status and tempo changes included. A file in format 2, in SMPTE time or that is not a MIDI file is refused.

Parameters of `render`: `soundfont` is the path of a `.sf2` or `.sf3` file that the script can read (the default is the soundfont of the
system); `gain` is the master gain, above 0 and at most 10 (FluidSynth's default is 0.2, which leaves a lot of room: raise it and read the
peak); `rate` goes from 8000 to 96000; `timeout` is the number of seconds FluidSynth may take.

## The state

`get_state("fluidsynth")` gives the document as it is, in beats:

| Key | Meaning |
|---|---|
| `soundfont` | The soundfont of the last render, else the default one |
| `soundfont_error` | `null`, or why that file cannot be read (then `instruments` is empty and the channels name no instrument) |
| `instruments` | Every instrument of the soundfont: `bank`, `program` and `name`. The percussion kits are in bank 128 |
| `tempo`, `tempo_changes` | The first tempo, in beats per minute, and the later changes (`beat`, `bpm`) |
| `beats` | Where the last note ends |
| `channels` | For each channel that plays: `program`, `bank` and `instrument`, the name the soundfont gives to the instrument of its first note (`null` if it has none), `notes`, `lowest`, `highest`, and `later`, the other instruments it takes afterwards |
| `notes` | Each note: `channel`, `pitch`, `beat`, `beats`, `velocity`; above 256 KiB of JSON they are written to `notes_file`, a file of the work directory, instead |
| `render` | The measure of `fluidsynth.wav` as it is now |

## The measure

`render()` returns, and `get_state("fluidsynth")` gives under `render` for the file as it is now:

| Key | Meaning |
|---|---|
| `path` | The WAV file: `LMM_SHARED_DIR/fluidsynth.wav`, replaced by the next render |
| `duration_s`, `sample_rate`, `bits` | Length, frequency and sample size |
| `channels` | One object per channel: `peak_dbfs`, `rms_dbfs` (decibels below full scale, `null` for a channel that is exactly silent) and `full_scale_samples` (the samples at full scale, which clip) |
| `stale` | `true` when the document changed after the render: render again before you trust the numbers |

`render` is `null` before the first render. The measure reads PCM files only, which is what `render` writes.

## What goes wrong

`render()` checks the document and the soundfont before it starts FluidSynth, and reads what FluidSynth says afterwards, because FluidSynth
ends with code 0 and writes a silent file, or the sound of another instrument or soundfont, when the soundfont does not exist, the MIDI
file cannot be read or has no note, an instrument is missing, or the output cannot be written. It raises `RenderError`, whose message says
what is wrong, for:

- a soundfont that does not exist, is not a file or is not a SoundFont file (it must start with `RIFF` and `sfbk` and carry its list of
  instruments);
- a document that is missing, empty, not a Standard MIDI file or has no note;
- a channel whose instrument (the bank and the program, or the percussion kit) the soundfont does not hold: FluidSynth would replace it by
  another or play nothing;
- a score of more than 600 seconds;
- any line that FluidSynth starts with `fluidsynth: error` or `fluidsynth: warning`, except its warning that the soundfont lacks an
  instrument that no note uses; a non-zero code, no file, a file shorter than the score or a `fluidsynth` that does not end within
  `timeout` seconds;
- `gain` or `rate` out of range, or a `soundfont` that is not a path.

A soundfont without percussion, or with a single instrument, renders a tune that asks for nothing else; a note on channel 9 is then refused.

No error says that a soundfont is out of tune: its samples can be. Measure the pitch of an instrument, over the range you write for, before
you use it: in FluidR3, the pizzicato strings (program 45) play the low notes about 12 cents sharp (the median of 65 notes from E2 to A3).

A render that fails leaves the previous `fluidsynth.wav` alone. `Score` raises `ValueError` for a channel, a pitch, a program, a bank, a
velocity, a position or a tempo that a MIDI file cannot hold.

## The answer

`status` is `ok` when the script ends without an exception. `artifacts` lists the files the call created or changed in the work and exchange
directories, with `path`, `size` and `type`: the document (`current.mid`, `audio/midi`), `fluidsynth.wav` (`audio/wav`), `render.json`, which
says which document the render was made from, and `soundfont.json`, which says which soundfont. An error shows the trace of the script: its
line numbers are your lines.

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

A render of three minutes takes about three seconds, and the longest one, ten minutes of sound, about twenty: give `render` a larger
`timeout` than its default of 20 seconds for it, and run the script with `background: true` when the call may last more than
`default_timeout_s`. `get_state` reads the whole file to measure it: six seconds for ten minutes, a file of 106 MB.

## What does not work inside the sandbox

- Playing the tune: there is no sound server and no sound card, the engine only writes files.
- MIDI devices, JACK, the command server of FluidSynth and any network access.
- A soundfont outside `/usr`, the work and exchange directories and the directories of `read_roots`.

## When the engine answers `unavailable`

`/usr/bin/fluidsynth` or `/usr/share/sounds/sf2/default-GM.sf2` is missing (`sudo apt install fluidsynth fluid-soundfont-gm`), or
`bubblewrap` is not installed or too old (version 0.8 or later). `reason` says which.
