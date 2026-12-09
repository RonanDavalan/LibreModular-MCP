# FFmpeg engine

**Status: tried with FFmpeg 7.1.6 (Debian 13), driven by the Hub over MCP on stdio.** The answer to `get_state` before any script, frames rendered by
POV-Ray through the Hub and a WAV file assembled into a video whose duration and size were read again with `ffprobe` outside the Hub, a
frame extracted and looked at, the wrong inputs listed below refused with their reason, a script that fails, 74 seconds at 3840x2160 in the
background, and attempts to read the token and a file of the home directory, to reach the network and to write outside the declared
directories were observed through the Hub. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script is Python. `ffmpeg(...)` runs `/usr/bin/ffmpeg` with the words you give it, no shell, writes one file, reads it back with
`ffprobe` and only then gives it its name. FFmpeg ends with code 0 for several wrong results; the function refuses them, and the previous
file stays.

## Configuration

```toml
[apps.ffmpeg]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/rushes"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default. What to adapt: the two directories are yours; `read_roots` is only needed for files you keep outside the
exchange directory.

`bubblewrap` and the Debian package `ffmpeg` must be installed (`sudo apt install bubblewrap ffmpeg`). The package of the Hub depends on `bubblewrap`, not on the engine. `libremodular-mcp engines` says which engines
find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr`, with `ffmpeg`, `ffprobe` and the fonts, and the font configuration in `/etc/fonts` | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and every sound server | None |

## The script

The script receives, besides the standard library:

- `ffmpeg(*arguments, output=name, width=None, height=None, duration=None, frames=None, timeout=None)`;
- `probe(path, count_frames=False)`, what `ffprobe` says of a file;
- `shared(name)`, the path of a file of the exchange directory;
- `RenderError`, the exception the function raises.

`arguments` are the words of the command line of FFmpeg: inputs and options, without `ffmpeg`, `-y` or the output file. Numbers are
accepted as they are. `output` is one file; a relative name is taken in the exchange directory, and its extension chooses the container.
`-hide_banner -nostdin -nostats -loglevel level+warning -xerror -y` come first, and `-reinit_filter 0` before each `-i` that has no choice of
its own. `-v` and `-loglevel` are refused: the engine reads the messages.

Rendered frames (here `frames/f_0001.png` to `f_0048.png` in the exchange directory) and a sound (`music.wav`) make a video:

```python
import json

film = ffmpeg("-framerate", 24, "-i", shared("frames/f_%04d.png"), "-i", shared("music.wav"),
              "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac",
              output="film.mp4", width=1280, height=720, duration=2.0, frames=48)
ffmpeg("-ss", 1, "-i", shared("film.mp4"), "-frames:v", 1, output="frame.png")
print("LMM_RESULT: " + json.dumps(film))
```

The answer is what `ffprobe` read in the file: `format`, `duration_s`, `size_bytes`, `streams` (`type`, `codec`, `duration_s`; `width`,
`height`, `pix_fmt`, `fps`, `frames` for video; `sample_rate`, `channels` for audio) and `warnings`. `width`, `height`, `duration` (one
frame of slack) and `frames` are what you asked for: the function refuses a file that does not have them. Without `duration` on the command
line, the video lasts as long as its longest input: cut with `-t` or `-shortest` and say which.

Look at a frame before you report what the video shows, and never say that it moves or sounds well: you can only measure it.

## The state

`get_state("ffmpeg")` gives `state.render`: `null` before the first file, then what `ffprobe` says of the last file the function produced,
read from the file as it is now, with `changed` true when something else replaced it, or `error` when it is gone or unreadable. There is no
document and no screenshot.

## What goes wrong

`ffmpeg` raises `RenderError`, and nothing is replaced, when:

- FFmpeg ends with another code than 0, or reports an error and still ends with 0 (an unreadable frame in a sequence);
- nothing is encoded, in the whole file or in one of its streams (a `-ss` past the end), even when FFmpeg writes a file for it;
- a numbered input sequence has a gap: FFmpeg would stop there and call it a success;
- the frames of an input change of size or pixel format: FFmpeg would convert them without saying (`"-reinit_filter", 1` before `-i`
  accepts it);
- `width`, `height`, `duration` or `frames` is not met;
- FFmpeg does not finish before `timeout`.

A gap is looked for in a `%d` pattern of an image sequence, from `-start_number` or the first number found between 0 and 4, up to
the last number present, or to the count of `-frames:v` when there is one input and no filter, rate or seek option after it. A glob
(`-pattern_type glob`) takes whatever exists: check `frames` then. One output file per call: for numbered images, call once per image.

An `output` in a directory that does not exist is a `ValueError`: create it first with `os.makedirs`. A directory the sandbox mounts read only
gives a `RenderError` with the words of the program.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| `RLIMIT_CPU` | The seconds of the delay multiplied by the number of processors |
| `RLIMIT_AS` (address space) | 8 GiB per process, four times that of the other engines: encoding 3840x2160 takes several gigabytes. FFmpeg sees at most 16 processors, so that its memory does not grow with the machine |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub. Run a long script with `background: true` and
follow it with `get_state("job:<id>")`.

## What does not work inside the sandbox

- Playing or recording: there is no sound server, no screen and no camera.
- Any network address as input or output.
- Hardware encoders: no device of the graphics card is shown.

## When the engine answers `unavailable`

`/usr/bin/ffmpeg` or `/usr/bin/ffprobe` is missing (`sudo apt install ffmpeg`), or `bubblewrap` is not installed or too old (version 0.8 or later). `reason` says which.
