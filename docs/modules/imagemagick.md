# ImageMagick engine

**Status: tried with ImageMagick 7.1.1 (Debian 13), driven by the Hub over MCP on stdio.** The answer to `get_state` before any script, a batch of
images, a contact sheet and a comparison with its figure, text drawn with a font of the system, the images looked at, the wrong requests
listed below refused with their reason, the security policy of the system applying in the sandbox, an image of 64 megapixels, and attempts
to read the token and a file of the home directory, to reach the network and to write outside the declared directories were observed through
the Hub. It is not available on Windows.**

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script is Python. `magick(...)` runs `/usr/bin/magick` with the words you give it, no shell, writes one image, reads it back with
`identify` and only then gives it its name. `compare(...)` measures how two images differ.

## Configuration

```toml
[apps.imagemagick]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/rushes"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default. What to adapt: the two directories are yours; `read_roots` is only needed for files you keep outside the
exchange directory.

`bubblewrap` and the Debian package `imagemagick` must be installed (`sudo apt install bubblewrap imagemagick`). The packages of the Hub depend on `bubblewrap`, not on the engine. `libremodular-mcp engines` says which engines
find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr`, with `magick` and the fonts, `/etc/ImageMagick-7`, `/etc/fonts` and the configuration of Ghostscript | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and every sound server | None |

## The script

The script receives, besides the standard library:

- `magick(*arguments, output=name, width=None, height=None, timeout=None)`;
- `compare(first, second, metric="RMSE", output=None, fuzz=None, timeout=None)`;
- `identify(path)`, what ImageMagick says of an image;
- `shared(name)`, the path of a file of the exchange directory;
- `RenderError`, the exception the functions raise.

`arguments` are the words of the command line of `magick`, without the output file; `"montage"` as the first word makes a contact sheet. There
is no shell: parentheses are `"("` and `")"`. `output` is one file among `png`, `jpg`, `gif`, `tif`, `webp`, `bmp`, `ppm`, `pgm`, `pbm` and
`exr`; a relative name is taken in the exchange directory.

```python
import json

for number in range(1, 5):                      # a batch: one call per image
    magick("-size", "640x360", "gradient:navy-orange", "-fill", "white",
           "-draw", "circle %d,180 %d,220" % (number * 120, number * 120),
           output="dot%d.png" % number)
sheet = magick("montage", "-label", "%f", *[shared("dot%d.png" % n) for n in range(1, 5)],
               "-geometry", "320x180+6+6", "-tile", "2x2", output="sheet.png")
change = compare(shared("dot1.png"), shared("dot2.png"), metric="AE", output="change.png")
print("LMM_RESULT: " + json.dumps({"sheet": [sheet["width"], sheet["height"]], "pixels_that_differ": change["value"]}))
```

`magick` returns `format`, `width`, `height`, `depth_bits`, `colorspace`, `alpha`, `images`, `size_bytes` and `warnings`. `compare` returns
`metric`, `value`, `normalized` (between 0 and 1, when ImageMagick gives it), `same` (true when ImageMagick holds the images alike, within
`fuzz`) and `output`. The metrics are `AE` (how many pixels differ), `MAE`, `MSE`, `RMSE`, `PAE`, `PSNR`, `SSIM` and `NCC`; for identical
images `PSNR` has no finite value and ImageMagick 7.1.1 gives 0, so read `same`.

Look at an image before you say that it is right.

## The state

`get_state("imagemagick")` gives `state.render`: `null` before the first image, then what `identify` says of the last image produced by
`magick` or `compare`, read from the file as it is now, with `changed` true when something else replaced it, or `error`. There is no
document and no screenshot.

## What goes wrong

The functions raise `RenderError`, and nothing is replaced, when:

- ImageMagick fails, or reports an error and still ends with 0;
- several images come out for one file name (it would write `name-0.png`, `name-1.png`): join them, or pick one with `input.gif[0]`;
- the format written is not the one the extension says;
- `width` or `height` is not met;
- the two images of `compare` differ in size: it would measure a part of them;
- ImageMagick does not finish before `timeout`.

An extension outside the list is a `ValueError`: ImageMagick would write the format of the input under that name.

The security policy of the system, `/etc/ImageMagick-7/policy.xml`, applies inside the sandbox. On Debian 13: no `@file` argument (write the
text in the script and pass it as `label:text`), no `http:` or `https:` image, 1 GiB of memory, 256 megapixels, 32000 pixels of width or
height. It is the choice of the operator and of the distribution, not the barrier: the sandbox is.

An `output` in a directory that does not exist is a `ValueError`: create it first with `os.makedirs`. A directory the sandbox mounts read only
gives a `RenderError` with the words of the program.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| `RLIMIT_CPU` | The seconds of the delay multiplied by the number of processors |
| `RLIMIT_AS` (address space) | 2 GiB per process; ImageMagick uses 8 threads at most |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub. Run a long script with `background: true` and
follow it with `get_state("job:<id>")`.

## What does not work inside the sandbox

- Showing an image on a screen: there is none.
- Any network address.
- What the policy of the system refuses.

## When the engine answers `unavailable`

`/usr/bin/magick` is missing (`sudo apt install imagemagick`), or `bubblewrap` is not installed or too old (version 0.8 or later). `reason` says which.
