# G'MIC engine

**Status: tried with G'MIC 2.9.4 (Debian 13), driven by the Hub over MCP on stdio.** The answer to `get_state` before any script, the
scripts of this guide, procedural textures and filters whose images were looked at, a long job on a large image, the wrong requests listed
below refused with their reason, no download without a network, and attempts to read the token and a file of the home directory, to reach
the network and to write outside the declared directories were observed through the Hub. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script is Python. `gmic(...)` runs `/usr/bin/gmic` with the words you give it, no shell, writes one image, reads it back with G'MIC and
only then gives it its name. It is meant for filters and procedural textures; for assembling and comparing images, see
[the ImageMagick engine](imagemagick.md).

## Configuration

```toml
[apps.gmic]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/photos"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default. What to adapt: the two directories are yours; `read_roots` is only needed for files you keep outside the
exchange directory.

`bubblewrap` and the Debian package `gmic` must be installed (`sudo apt install bubblewrap gmic`). The package of the Hub depends on
`bubblewrap`, not on the engine. `libremodular-mcp engines` says which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr`, with `gmic` and the fonts, `/etc/ImageMagick-7` and `/etc/fonts` | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and the display | None |

## Writing a script

The script receives, besides the standard library:

- `gmic(*arguments, output=name, width=None, height=None, timeout=None)`;
- `identify(path)`, what G'MIC reads back from an image file;
- `shared(name)`, the path of a file of the exchange directory;
- `RenderError`, the exception the functions raise.

`arguments` are the words of the command line of `gmic`, without the final output. `output` is one file among `png`, `jpg`, `tif` and `bmp`;
a relative name is taken in the exchange directory, and it cannot hold `, [ ] { } $ :`, which G'MIC reads as options.

```python
import json

# A plasma texture, then a marble made from it: values are normalised before they are written.
plasma = gmic("640,360,1,3", "plasma", "0.6", "normalize", "0,255", output="plasma.png")
marble = gmic("640,360,1,1,'sin((x+120*u([-1,1]))/20)'", "blur", "6", "normalize", "0,255",
              output="marble.png")
soft = gmic(shared("plasma.png"), "blur", "4", "sharpen", "150", "cut", "0,255", output="soft.png")
print("LMM_RESULT: " + json.dumps({"sizes": [plasma["width"], plasma["height"]], "mean": round(soft["mean"], 1),
                                   "uniform": marble["uniform"]}))
```

`gmic` returns `width`, `height`, `depth`, `channels`, `min`, `max`, `mean`, `uniform`, `images`, `size_bytes`, `warnings` and `printed`, the
lines `echo_stdout` wrote. These numbers are read from the file, not from the pipeline.

**Values are written as they are.** A `png` of values between 0 and 1 is black: end with `normalize 0,255`. Values above 255 give a 16-bit
`png` or `tif`; a `tif` of negative values, or above 65535, is written in floating point, which other programs read differently, and comes
with a warning. A uniform image comes with a warning.

## Example

```python
import json

# A seamless-looking stone: noise, smoothed, then lit from the left through its own relief.
made = gmic("640,640,1,1", "noise", "80", "blur", "5", "normalize", "0,255", "deriche", "3,1,x",
            "normalize", "40,230", output="stone.png")
values = gmic(shared("stone.png"), "echo_stdout", "{ia}", output="copy.png")
print("LMM_RESULT: " + json.dumps({"min": made["min"], "max": made["max"], "mean": values["printed"][-1]}))
```

Look at an image before you say that it is right.

## The state

`get_state("gmic")` gives `state.render`: `null` before the first image, then what `identify` reads of the last image produced, from the
file as it is now, with `changed` true when something else replaced it, or `error`. There is no document and no screenshot.

## What goes wrong

The functions raise `RenderError`, and nothing is replaced, when:

- G'MIC fails;
- no image is left in the list (`rm`), or several are (it would write `name_000000.png`, `name_000001.png`): `append x`, `montage` or `keep[-1]`;
- the image is a volume: the file would keep one slice;
- the pipeline stops with `quit` before the output;
- `width` or `height` is not met;
- G'MIC does not finish before `timeout`.

An extension outside the list, or a name G'MIC would read as options, is a `ValueError`. A damaged input file makes G'MIC abort, and the error
says `SIGABRT` with its message.

`gmic update` and a web address as an input fail: the sandbox has no network, and G'MIC downloads nothing by itself. `exec` runs a shell
inside the sandbox, where it can reach nothing more than the script does.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| `RLIMIT_CPU` | The seconds of the delay multiplied by the number of processors |
| `RLIMIT_AS` (address space) | 2 GiB per process; G'MIC uses 8 threads at most. `smooth` on 16 megapixels fits; on 36 it fails with `Failed to allocate memory` and nothing is written |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub. Run a long script with `background: true` and
follow it with `get_state("job:<id>")`.

## What does not work inside the sandbox

- Showing an image on a screen: there is none (`display` prints figures instead).
- Any network address, and the update of the command definitions.
- Your own command definitions in the home directory: it is empty. Load them with `command` followed by the path of a file the script can read.

## When the engine answers `unavailable`

`/usr/bin/gmic` is missing (`sudo apt install gmic`), or `bubblewrap` is not installed or too old (version 0.8 or later). `reason` says which.
