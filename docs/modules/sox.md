# SoX engine

**Status: tried with SoX 14.4.2 (Debian 13), driven by the Hub over MCP on stdio.** The answer to `get_state` before any script, a sound made, cut,
normalized, mixed and converted to FLAC, MP3 and Ogg Vorbis, its measure read by the Hub and by a calculation of its own, the wrong requests
listed below refused with their reason, ten minutes of sound, and attempts to read the token and a file of the home directory, to reach a
sound server and to write outside the declared directories were observed through the Hub. The measure is all that was checked: nothing
was listened to. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script is Python. `sox(...)` runs `/usr/bin/sox` with the words you give it, no shell, writes one sound file, measures it and only then
gives it its name. A model cannot listen: the measure is what it can report.

## Configuration

```toml
[apps.sox]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/rushes"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default. What to adapt: the two directories are yours; `read_roots` is only needed for files you keep outside the
exchange directory.

`bubblewrap` and the Debian package `sox` must be installed (`sudo apt install bubblewrap sox`; `libsox-fmt-mp3` for MP3). The package of the Hub depends on `bubblewrap`, not on the engine. `libremodular-mcp engines` says which engines
find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr`, with `sox` | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and every sound server | None |

## The script

The script receives, besides the standard library:

- `sox(*arguments, output=name, effects=(), duration=None, timeout=None)`;
- `measure(path)`, the measure of any sound file SoX reads;
- `shared(name)`, the path of a file of the exchange directory;
- `RenderError`, the exception the functions raise.

The command run is `sox -V2 arguments output effects`: `arguments` are the inputs and the format options that come before the output file,
`effects` is the list of words that follow it. A `-V` option in `arguments` is
refused: the engine reads the warnings. A relative `output` is taken in the exchange directory.

```python
import json

sox("-n", "-r", 48000, "-c", 2, "-b", 16, output="tone.wav", effects=["synth", 4, "sine", 440, "gain", -12])
cut = sox(shared("tone.wav"), output="cut.wav",
          effects=["trim", 1, 2, "fade", "t", 0.1, 2, 0.1, "gain", "-n", -1], duration=2.0)
sox(shared("cut.wav"), output="cut.flac")
print("LMM_RESULT: " + json.dumps(cut))
```

`"-m"` as the first word mixes the inputs that follow; two inputs without it are played one after the other. The measure is `path`,
`format`, `duration_s`, `sample_rate`, `bits` (`null` for a lossy format), `size_bytes` and, for each channel, `peak_dbfs`, `rms_dbfs`
(`null` for silence) and `full_scale_samples`; `sox` adds `warnings`. Clipping is a warning, not an error: read it and the peak.

## The state

`get_state("sox")` gives `state.render`: `null` before the first file, then the measure of the last file produced by `sox`, read from the
file as it is now, with `changed` true when something else replaced it, or `error`. There is no document and no screenshot. A format the
measure does not read is first decoded to 32 bits in the work directory.

## What goes wrong

`sox` raises `RenderError`, and nothing is replaced, when:

- SoX fails (an input that is missing or unreadable, an extension it does not know, an output it cannot write);
- SoX meets the end of an input too soon and still ends with 0: a truncated file, or an effect that starts past the end;
- the file written holds no sample;
- `duration` is not met within 50 ms;
- SoX does not finish before `timeout`.

An `output` in a directory that does not exist is a `ValueError`: create it first with `os.makedirs`. A directory the sandbox mounts read only
gives a `RenderError` with the words of the program.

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

## What does not work inside the sandbox

- Playing or recording: there is no sound server and no sound card.
- Any network address.
- Formats whose library is not installed.

## When the engine answers `unavailable`

`/usr/bin/sox` is missing (`sudo apt install sox`), or `bubblewrap` is not installed or too old (version 0.8 or later). `reason` says which.
