# PyMOL engine

**Status: tried with PyMOL 3.1.0 (Debian 13), driven by the Hub over MCP on stdio.** The answer to `get_state` before any script, the script
of this guide, a structure loaded from a local file, images that were looked at, refused files and pictures, a large image as a background job,
and attempts to read the token and a file of the home directory, to reach the network and to write outside the declared directories were
observed through the Hub. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The Hub runs each Python script with `/usr/bin/python3` inside a sandbox, with PyMOL already started without a window. The script loads a
molecular structure from a local file, chooses how it is shown and ray traces it to a PNG image.

## Configuration

```toml
[apps.pymol]
enabled = true

[security]
read_roots = ["/home/alice/structures"]
```

The list is empty by default. What to adapt: the directory is yours; `read_roots` is only needed for files you keep outside the exchange
directory.

`bubblewrap` and the Debian package `pymol` must be installed (`sudo apt install bubblewrap pymol`). PyMOL is installed by you and never
redistributed by this project. `libremodular-mcp engines` says which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr` with the application and its data | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and your display | None |

## Writing a script

These names are provided; do not import PyMOL again.

| Name | What it does |
|---|---|
| `cmd` | The command module of PyMOL: `load`, `show_as`, `color`, `spectrum`, `orient`, `zoom`, `bg_color`, `viewport`... |
| `shared(name)` | The path of a file of the exchange directory |
| `RenderError` | The error `render` raises when there is nothing to draw |
| `render(output, width=None, height=None)` | Ray traces the scene to a `.png`; the size is that of `cmd.viewport` (1600x1200 at the start) unless given |

`cmd.fetch` cannot work: there is no network. Put the files in the exchange directory, or declare their directory in `read_roots`.

## Example

This builds a small peptide, saves it, loads it back from the local file and draws it. With a file of yours, keep only the lines from
`cmd.load`.

```python
import json

cmd.fab("ACDEFGHIKLMNPQRSTVWYACDEFGHIKL", "built", ss=1)
cmd.save(shared("peptide.pdb"), "built")
cmd.delete("built")

cmd.load(shared("peptide.pdb"), "peptide")
cmd.show_as("cartoon")
cmd.show("sticks", "peptide and not name C+N+O")
cmd.spectrum("count", selection="peptide")
cmd.bg_color("white")
cmd.orient()
image = render("peptide.png")
print("LMM_RESULT: " + json.dumps({"atoms": cmd.count_atoms("peptide"), "image": image}))
```

Look at an image before you say that it is right.

`cmd.orient` can cut the edges of a picture that is not wide: `cmd.zoom("all", complete=1)` after it keeps everything in.

## The state

`get_state("pymol")` gives `state.render`: `null` before the first image, then `path`, `width`, `height`, `size_bytes` of the last image, with
`changed` true when something else replaced it, or `error`; and `state.objects`: the objects of the last image with their atom counts. Nothing
else is kept from one script to the next.

## What goes wrong

PyMOL loads a file that is not a structure as an object without atoms, and `cmd.png` says nothing when it cannot write: `render` raises
`RenderError` instead, as it does for a picture of a single colour. A file cut in the middle loads the atoms it has: compare the counts with what
you expect. A selection that matches nothing is ignored without an error.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| `RLIMIT_CPU` | The seconds of the delay times the processors: the ray tracer uses up to 8 threads |
| `RLIMIT_AS` (address space) | 2 GiB per process |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub.

## What does not work inside the sandbox

- The window of PyMOL, its menus and its OpenGL drawing: images are ray traced.
- `cmd.fetch` and any network address.
- Your `.pymolrc` and your plugins: the home directory of the sandbox is empty.

## When the engine answers `unavailable`

`/usr/bin/pymol` is missing (`sudo apt install pymol`), or `bubblewrap` is not installed or too old (version 0.8 or later). `reason` says which.
