# Inkscape module

**Status: tried in Inkscape 1.4 (Debian 13 package), driven by the Hub over MCP on stdio.**
With `/usr/bin/python3` (3.13.5) and `/usr/share/inkscape/extensions` on `PYTHONPATH`, the
example below ran and returned `{"layers": ["Layer 1", "Notes"]}` in 141 ms; `get_state`
then listed both layers and a PNG capture (RGBA, mode 600); a script that raised returned
its traceback with the right line; a second script found the document as the first had
left it. One defect came out of that run and is fixed: `import inkex` imports numpy, and on
a machine with many cores its BLAS library started one thread per core, which never
finished starting under the 2 GiB address-space limit (the call ended in `timeout` after
30 s). The module now sets `OPENBLAS_NUM_THREADS=1` and `OMP_NUM_THREADS=1`.

On Linux every process of this module runs in a sandbox. Tried on Debian 13 with bubblewrap
0.12.0: the capture of a document with two fonts is byte for byte the one the same Inkscape makes
outside the sandbox; the 157 system extensions are listed, `inkex` imports from the system, a
system extension and the `inkscape` command run from a script; fonts, extensions and Python modules
of the home directory appear only when their directory is declared.

## What it does

The Hub reaches Inkscape in the `cli` mode: there is no bridge and no long-running
process. Each `execute_script` starts one Python process that runs the script and ends;
each `get_state` starts one Python process that reads the working document, then runs
`inkscape` once to export a capture. On Linux each of these processes runs in a sandbox (see
*The sandbox*).

The working document is `current.svg` in the Hub's private work directory for Inkscape. For
a single client it is `<runtime>/libremodular-mcp/work/inkscape/`; when several clients run
at once, each has its own, under `<runtime>/libremodular-mcp/workspaces/<name>/work/inkscape/`
(see *Several clients at once* in the README). The first script creates it, private (mode
600), as an empty SVG with one layer named `Layer 1`. Every script starts from that file
as the previous script left it: nothing else persists between scripts. If `current.svg`
is a symbolic link, belongs to another user or is open to the group or others, the Hub
refuses to use it and answers `unavailable`.

## Configuration

```toml
[apps.inkscape]
enabled = true
mode = "cli"
```

```toml
[security]
read_roots = ["/home/alice/drawings"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default, and open directories to the script; what to adapt: the paths are
yours.

There is no port. The programs the module starts are fixed when the Hub starts, and
neither a script nor the configuration can change them:

| Program | Path |
|---|---|
| Python interpreter | `/usr/bin/python3` |
| Inkscape extensions, put on `PYTHONPATH` so that `import inkex` works | `/usr/share/inkscape/extensions` |
| Inkscape, for its version and for captures | `/usr/bin/inkscape` |
| bubblewrap, which builds the sandbox (version 0.8 or later) | `/usr/bin/bwrap` |

On a clean Debian 13, the `inkscape` package does not pull in `python3-tinycss2`, which `import inkex` needs: install both with `sudo apt install inkscape python3-tinycss2`. Without it, a script that imports `inkex` ends with `ModuleNotFoundError: No module named 'tinycss2'`.

## What a script sees

The script is written to a private file of the work directory, never passed on the
command line, and removed once the process has ended. The command is an argument list
without a shell: `python3 -c <fixed bootstrap> <script file> <limits>`. The bootstrap
applies the limits below, then compiles the script under the name `<libremodular>`, so
line numbers in a traceback are the lines of the script.

The process starts in the work directory, in the sandbox, with exactly
this environment and nothing else from the Hub (in particular never the token):

| Variable | Value |
|---|---|
| `PATH`, `HOME`, `LANG`, `LC_ALL` | The Hub's values, when the Hub has them; `HOME` is an empty directory at that path |
| `PYTHONPATH` | `/usr/share/inkscape/extensions` |
| `LMM_DOCUMENT` | The path of `current.svg` |
| `LMM_WORK_DIR` | The work directory |
| `LMM_SHARED_DIR` | The directory shared by the applications of one client, to pass a file from one to another |
| `OPENBLAS_NUM_THREADS`, `OMP_NUM_THREADS` | `1`: numpy, which `inkex` imports, would otherwise start one thread per core |

Files the script creates follow the Hub's creation mask, `077`: they are private. A
script that replaces `current.svg` with a new file therefore leaves a private file the
next script can use; one that writes a file readable by others makes the Hub refuse it.

## The sandbox

[bubblewrap](https://github.com/containers/bubblewrap) builds a namespace where only these exist;
Landlock (when the kernel has it) and a system call filter are added inside it.

| Content | Script | State and capture |
|---|---|---|
| `/usr`, the fonts configuration and cache, a few files of `/etc` | Read | Read |
| The work directory | Read and write | Read and write |
| The exchange directory | Read and write | Read |
| `read_roots` | Read | Read |
| `extra_write_roots` | Read and write | Read |
| The home directory and `/tmp` | Empty, in memory, 256 MiB each | The same |
| The token, the configuration and the audit journal | None, even under a declared directory | None |
| The network and local sockets | None | None |

The capture also gets the one file it writes. Nothing else exists: a file of your home, your fonts
(`~/.local/share/fonts`), your Inkscape extensions (`~/.config/inkscape/extensions`) and the Python
packages of `~/.local` are invisible unless their directory is declared; the extensions of your home
are importable once declared, but the Hub does not add them to `PYTHONPATH`. The root directory itself and the
kernel's file systems (`/proc`, `/sys`, `/dev`) are never mounted, even if declared. The preferences of your
Inkscape are not read. A mounted file keeps its real path.

The script guard of the Hub does not apply to a sandboxed script: the audit journal records
`"guard": "isolated"`.

If the sandbox cannot be set up (`bwrap` missing or older than 0.8, user namespaces forbidden by
the distribution or a container, the Hub run as `root`, or a declared write directory that holds a
symbolic link on the way to another declared directory or to the Hub's configuration), the answer is `unavailable` with the reason and
nothing runs. No setting runs Inkscape outside the sandbox.

On Windows, which has no such sandbox, none of this applies: Inkscape runs with the user's rights,
under the limits of a job object, and the script guard applies.

## Result and errors

- The answer lists in `artifacts` the files the call created or changed in the work and exchange
  directories, the working document among them, each with `path`, `size` and `type`.
- To return a value, a script prints `LMM_RESULT: ` followed by JSON as the **last line**
  of its standard output. The Hub takes that line out of `stdout` and returns the value
  as `result`. Without such a line, or when its JSON is invalid (the line then stays in
  `stdout`), `result` is `null`. If the output exceeds `max_output_bytes`, the end of the
  output, and the result line with it, is lost, and the answer carries `"truncated": true`.
- When the script raises an exception (`SystemExit` included), the bootstrap writes
  `LMM_ERROR: ` followed by `{"type", "message", "traceback"}` as the last line of the
  standard error. The Hub takes that line out of `stderr` and returns it as `error`, with
  Python's own traceback.
- A process that ends with a non-zero code or a signal without that line (for example
  killed by a limit) gives `error.type` `ProcessError`, and a message with the exit code
  or the signal; there is no traceback.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | The Hub's `default_timeout_s` (30 s by default). When it runs out, every process of the sandbox, children included, is killed with `SIGKILL`, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| `RLIMIT_CPU` | The same number of seconds; for a background job, its seconds multiplied by the number of processors |
| `RLIMIT_AS` (address space) | 2 GiB: a larger allocation fails with `MemoryError` or ends the process |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 (Inkscape 1.4 used up to 38 threads to export on 32 processors) |
| Output | `max_output_bytes` per stream; the rest is read and dropped, so the process never blocks on a full pipe |

The capture that `get_state` takes renders the document under the same address-space, open-file and core-dump
limits, and stops after 30 seconds.

After a process ends, anything still running in its sandbox is killed with it, a process that left its group (with `setsid`, for example) included, and the same happens when the Hub itself dies. One script
runs at a time: a second request meanwhile answers `busy`.

## State

`get_state("inkscape")` reads `current.svg` in a Python process started with the same
environment and limits, and returns, under `state`:

| Key | Content |
|---|---|
| `width`, `height` | The attributes of the root element, as written (for example `210mm`), or `null` |
| `element_count` | The number of elements, root included |
| `layers` | Every `g` element whose `inkscape:groupmode` is `layer`, at any depth: `id`, `label` (`inkscape:label`) |

While `current.svg` does not exist, `state` is `{}` and a warning says that the document
does not exist yet; looking at the state never creates it. A `current.svg` that exists is
read whether or not a script has run since the Hub started, so a document left by an earlier
run of the Hub is described. A document that declares entities is refused: `state` is `{}` and a warning
says so. Nothing in the document is resolved or fetched, and a `DOCTYPE` without entity
declarations is read without fetching its DTD. The Hub itself parses no XML.

Layer names are document content: they are returned as they are and are never
interpreted, whatever they say. A layer made with `inkex.Layer.new` has no `id` until the
script sets one, and is listed with `id: null`.

The answer of `get_state("inkscape")` also carries `usage`, a note on how to write its scripts, and
`files`, the latest files of the work and exchange directories.

## Capture

`inkscape --export-type=png --export-filename=<path chosen by the Hub> current.svg`, with
the same environment, in the same kind of sandbox, and 30 seconds to finish, under the limits of
scripts. A picture the document refers to is drawn only if its directory is visible in the sandbox.
If Inkscape is missing or fails,
`screenshot` is `null` and a warning says why. The Hub then checks the file before
returning its path.

## Connection and version

`get_state("hub")` shows Inkscape as connected when `/usr/bin/python3` exists and
`inkscape --version` answers within 5 seconds; the version is the word after `Inkscape`
in that answer (for example `1.2.2`). The module keeps no process: releasing it does
nothing, and an Inkscape window the operator opened is never touched.

## Example

A script that adds a layer with a rectangle through `inkex`, saves the document and
returns the layer labels. Run as written on a fresh document, it returns
`{"layers": ["Layer 1", "Notes"]}`.

```python
import json
import os

import inkex

document = inkex.load_svg(os.environ["LMM_DOCUMENT"])
svg = document.getroot()
layer = svg.add(inkex.Layer.new("Notes"))
layer.add(inkex.Rectangle.new(10, 10, 80, 40))
document.write(os.environ["LMM_DOCUMENT"])
labels = [node.label for node in svg.descendants().filter(inkex.Layer)]
print("LMM_RESULT: " + json.dumps({"layers": labels}))
```

## `inkex` 1.4: traps that raise no error

Observed in Inkscape 1.4.

- `inkex.Circle.new(a, b)` and `inkex.Ellipse.new(a, b)` take two arguments, and the
  second is not the centre: `inkex.Circle.new(64, 64)` gives `cx="64.0" cy="0.0" r="64.0"`,
  a circle stuck to the top edge of the document. A third argument raises a `TypeError`.
  Create the element, then set `cx` and `cy` explicitly.
- `inkex.Path` has no segment methods (`M`, `L`, `C`, `Z`, `moveTo`, `lineTo`). Set the
  `d` attribute of a `path` element instead, for example with `lxml.etree.SubElement`
  and `.set("d", ...)`.
- The document is kept between two scripts: what a script added is still there for the
  next one. A script that rebuilds the whole drawing removes the children of the root
  first (`for child in list(svg): svg.remove(child)`).

## Limits of the protection

- The sandbox limits what a script reaches, not what it does with what it reaches: a script may
  overwrite or delete anything in a directory of `extra_write_roots`.
- The limits are per process: not the memory of all processes together, nor the disk a script
  fills in a directory it may write.
- On Windows a script runs with the user's rights; the guard there is a safety net against
  accidents, not a sandbox.
