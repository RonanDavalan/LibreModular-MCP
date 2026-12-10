# Asymptote engine

**Status: tried with Asymptote 3.02 (Debian 13, TeX Live 2024), driven by the Hub over MCP on stdio.** The answer to `get_state` before any
script, the scripts of this guide, figures in two and three dimensions with LaTeX labels whose images were looked at, data read from the
exchange directory, several pages, a dense surface, a syntax error, an error of LaTeX, a script that draws nothing, and attempts to read the
token and a file of the home directory, to reach the network and to write outside the declared directories were observed through the Hub.
It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The Hub runs each script with `/usr/bin/asy`, inside a sandbox. The drawing becomes a vector PDF, `LMM_SHARED_DIR/asymptote.pdf`, and
Ghostscript draws from it `LMM_SHARED_DIR/asymptote.png` at 288 dots per inch. LaTeX sets the labels, so TeX Live does its share of the work.

## Configuration

```toml
[apps.asymptote]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/figures"]
```

The list is empty by default. What to adapt: the directory is yours; `read_roots` is only needed for files you keep outside the exchange
directory.

`bubblewrap` and the Debian packages `asymptote`, `texlive-latex-base` and `ghostscript` must be installed
(`sudo apt install bubblewrap asymptote texlive-latex-base ghostscript`). A label that asks for a LaTeX package needs the TeX Live package
that carries it. `libremodular-mcp engines` says which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr` with Asymptote and TeX Live, `/etc/texmf`, `/var/lib/texmf`, `/etc/fonts` and the configuration of Ghostscript | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and the display | None |

## Writing a script

The strings `LMM_SHARED_DIR` and `LMM_WORK_DIR` are defined. A figure of a function with its integral:

```asymptote
size(300, 180, IgnoreAspect);
import graph;
real f(real x) { return sin(x); }
fill(graph(f, 0, pi) -- (pi, 0) -- (0, 0) -- cycle, rgb(0.99, 0.93, 0.76));
draw(graph(f, 0, 2pi), rgb(0.11, 0.31, 0.85) + 1.2bp);
xaxis("$x$", BottomTop, LeftTicks);
yaxis("$\sin x$", LeftRight, RightTicks);
label("$\displaystyle\int_0^{\pi} \sin x\,dx = 2$", (pi / 2, 0.4));
```

`shipout(LMM_SHARED_DIR+"/other");` writes one more drawing. A script that calls `newpage()` gives `asymptote-1.png`, `asymptote-2.png`...
A script cannot return a value: there is no `LMM_RESULT` line.

## Example

A surface in three dimensions, drawn as vectors:

```asymptote
import graph3;
size(300);
currentprojection = orthographic(4, 3, 3);
real f(pair z) { return 0.8 * exp(-(z.x^2 + z.y^2) / 2) * cos(3 * z.x); }
surface s = surface(f, (-2, -2), (2, 2), nx=30, Spline);
draw(s, rgb(0.85, 0.47, 0.03), meshpen=gray(0.35) + 0.2bp);
draw((-2, -2, 0) -- (2, -2, 0), Arrow3);
draw((-2, -2, 0) -- (-2, 2, 0), Arrow3);
label("$x$", (0, -2.5, 0));
label("$y$", (-2.5, 0, 0));
```

Look at an image before you say that it is right.

## The state

`get_state("asymptote")` gives `state.render`: `null` before the first image, then `width`, `height` and `size_bytes` of the last PNG written,
read from the file as it is now, with `changed` true when something else replaced it, or `error`. There is no document and no screenshot.

## What goes wrong

The answer is not `ok` when Asymptote ends with an error, with its message and, for a label, the first error LaTeX gave; when Ghostscript
cannot draw the PDF; or when the script draws nothing and writes no file. A failed call leaves the previous images in place.

Three-dimensional figures are drawn without OpenGL, which needs a screen: surfaces show the edges of their patches, lighting is simple, and a
dense surface takes time (about twenty seconds for 120 by 120 patches on a recent computer; run it with `background: true`). Do not set
`settings.render` to a positive value: the call then writes nothing.

The safe mode of Asymptote refuses `system()`, but a script can change settings that make Asymptote start another program. The barrier is the
sandbox, not the safe mode.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| `RLIMIT_CPU` | The seconds of the delay |
| `RLIMIT_AS` (address space) | 2 GiB per process |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub.

## What does not work inside the sandbox

- The viewers and the interactive mode of Asymptote: there is no screen.
- OpenGL rendering, and the 3D PDF (PRC) of Adobe Reader.
- Any network address.

## When the engine answers `unavailable`

`/usr/bin/asy` or `/usr/bin/gs` is missing (`sudo apt install asymptote ghostscript`), or `bubblewrap` is not installed or too old
(version 0.8 or later). `reason` says which.
