# OpenSCAD engine

**Status: tried with OpenSCAD 2021.01 (Debian 13), driven by the Hub over MCP on stdio.**
The answer to `get_state("hub")`, a parametric part exported to STL with its preview, a 2D drawing with text, a parse error, and
attempts to include or import the token and a file of the home directory were observed through the Hub. It is not available on
Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The Hub runs each script with `/usr/bin/openscad`, inside a sandbox. A 3D model is exported to
`LMM_SHARED_DIR/openscad.stl` (ASCII STL), a 2D model to `LMM_SHARED_DIR/openscad.svg`, and either one is
drawn in `LMM_SHARED_DIR/openscad.png`, 800x600. A new call replaces the files of the same names.

**The preview is not drawn by OpenSCAD.** OpenSCAD 2021.01 draws an image only through an X server: without
one it ends with a segmentation fault and an empty PNG, and the sandbox has no socket on which a virtual
display could listen. The engine therefore draws the exported geometry itself: a three-quarter view with
one light for a 3D model, the filled outlines for a 2D one. The preview shows no `color()`, no axes, and
nothing that is not exported (`%` and `*` objects).

## Configuration

```toml
[apps.openscad]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/data"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default. What to adapt: the two directories are yours.

`bubblewrap` and the Debian packages `openscad` must be installed
(`sudo apt install bubblewrap openscad`); the packages of the Hub depend on `bubblewrap`, not on
the engine. `libremodular-mcp engines` says which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr` and the few files of `/etc` and `/var` that the program needs, with the libraries of `/usr/share/openscad` and the fonts of the system | Read |
| The work directory, `LMM_WORK_DIR` (where the script is and where relative names are searched), and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, and local sockets of the machine | None |

Everything else does not exist inside the sandbox. A mounted file keeps its real path.

## Writing a script

- Write a complete program. `echo` and warnings come back in `stderr`.
- An `import` or `include` that finds nothing writes `ERROR:` or `WARNING:` in `stderr` and OpenSCAD goes on:
  the answer stays `ok` when something else is left to export. Read `stderr`.
- The variables `LMM_SHARED_DIR` and `LMM_WORK_DIR` are defined for you; do not assign them:
  `import(str(LMM_SHARED_DIR, "/part.stl"));`.
- `use <file.scad>` and `include <file.scad>` search the work directory, then `use` and `include` also
  search `LMM_SHARED_DIR`.
- Do not print an `LMM_RESULT:` line. On success `result` holds the size of the bounding box,
  `{"size": [x, y, z], "triangles": n}`, or `{"size": [x, y], "paths": n}` for a 2D model.

```scad
side = 30;
difference() {
  cube(side, center = true);
  sphere(d = side * 1.3, $fn = 64);
}
```

## The answer

`status` is `ok` when the program ends with code 0 **and** wrote at least one file that is not empty in
the work or exchange directory. `artifacts` lists the files the call created or changed there, each with
`path`, `size` in bytes and `type` (from the extension of the name); links are not listed, and at most 100
files are, after which `truncated` is `true`. A file that a script of another target writes in the
exchange directory during the call is listed too, and counts as a file of this call. A file written only
in a directory of `extra_write_roots` is neither listed nor counted.

`status` is `error` in two cases. A process that ends with a non-zero code or a signal gives
`error.type` `ProcessError`. A process that ends with code 0 and wrote nothing gives `error.type`
`NoOutput`. In both, `error.traceback` is the last 16 KiB of the standard error and `stderr` carries it
from its start. A message that names a file of the work directory starting with `lmm-call-` names your
script: its line numbers are your lines. That file is removed when the call ends.

An `ok` answer says that a file exists, not that it shows what you meant: look at the image.

The script guard of the Hub does not apply here: the sandbox replaces it, and the audit journal
records `"guard": "isolated"`.

## State

`get_state("openscad")` returns an empty `state`, no capture, `app_version`, and two more keys:
`usage`, a short note on how to write a script for this engine, and `files`, the 20 latest files of
the work and exchange directories, newest first.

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
| Preview | The time of the drawing grows with the number of triangles and counts in the time of the call |

Nothing outlives the call: every process started by a script ends with it, and with the Hub.

## What does not work inside the sandbox

- The camera, colour scheme and image options of OpenSCAD: the preview has one view.
- Libraries installed in your home directory, unless you declare their directory and include them by path.
- Any network access.

## When the engine answers `unavailable`

`bubblewrap` missing or older than 0.8, user namespaces forbidden by the distribution or by a
container, the Hub running as `root`, `/usr/bin/openscad` or `/usr/bin/python3` missing, a declared write
directory that holds a symbolic link on the way to another declared directory or to the Hub's
configuration, or Windows. No script then runs, and no setting runs the engine outside the sandbox.

## Example

A spacer ring, whose size comes back in `result`:

```scad
outer = 40; inner = 22; height = 8;
$fn = 96;
difference() {
  cylinder(d = outer, h = height);
  translate([0, 0, -1]) cylinder(d = inner, h = height + 2);
}
```

It writes `openscad.stl` and `openscad.png`.
