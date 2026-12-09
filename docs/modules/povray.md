# POV-Ray engine

**Status: tried with POV-Ray 3.7.0.10 (Debian 13), driven by the Hub over MCP on stdio.**
The answer to `get_state("hub")`, a lit scene that maps an image written by another engine, a parse error, and attempts to read the
token and a file of the home directory and to write outside the declared directories were observed through the Hub. It is not available on
Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The Hub runs each scene as one process of `/usr/bin/povray`, inside a sandbox, and renders it to
`LMM_SHARED_DIR/povray.png`: 800x600, antialiasing, 8 bits per channel. A new call replaces that image.

## Configuration

```toml
[apps.povray]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/data"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default. What to adapt: the two directories are yours.

`bubblewrap` and the Debian packages `povray povray-includes` must be installed
(`sudo apt install bubblewrap povray povray-includes`); the package of the Hub depends on `bubblewrap`, not on
the engine. `libremodular-mcp engines` says which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr` and the few files of `/etc` and `/var` that the program needs, with the standard include files | Read |
| The work directory, `LMM_WORK_DIR` (the current directory), and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, and local sockets of the machine | None |

Everything else does not exist inside the sandbox. A mounted file keeps its real path.

## Writing a script

- Write a complete scene. Its size is fixed: give the camera `right x*4/3`.
- `#include` and `image_map` find a file of `LMM_SHARED_DIR`, or of the work directory, by its name alone.
- A scene reads no environment variable and cannot return a value: `result` is always `null`.
- `#debug` and the messages of the renderer go to `stderr`. They start with a long banner: the line and the
  cause of a parse error are at the **end** of `error.traceback`.

```pov
#version 3.7;
global_settings { assumed_gamma 1.0 }
camera { location <0, 1, -4> right x*4/3 look_at <0, 0.5, 0> }
light_source { <-5, 8, -6> rgb 1 }
plane { y, 0 pigment { rgb <0.8, 0.8, 0.75> } }
sphere { <0, 0.7, 0>, 0.7 pigment { rgb <0.1, 0.3, 0.8> } finish { phong 0.8 } }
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

`get_state("povray")` returns an empty `state`, no capture, `app_version`, and two more keys:
`usage`, a short note on how to write a script for this engine, and `files`, the 20 latest files of
the work and exchange directories, newest first.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| `RLIMIT_CPU` | The same number of seconds multiplied by the number of processors, per process: POV-Ray renders on all of them |
| `RLIMIT_AS` (address space) | 2 GiB per process |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub.

## What does not work inside the sandbox

- A display window, and the shell-out options of POV-Ray.
- Command-line or INI options of your own: the size of the image cannot be changed.
- Any network access.

## When the engine answers `unavailable`

`bubblewrap` missing or older than 0.8, user namespaces forbidden by the distribution or by a
container, the Hub running as `root`, `/usr/bin/povray` or `/usr/bin/python3` missing, a declared write
directory that holds a symbolic link on the way to another declared directory or to the Hub's
configuration, or Windows. No script then runs, and no setting runs the engine outside the sandbox.

## Example

A glass sphere over a checkered floor:

```pov
#version 3.7;
global_settings { assumed_gamma 1.0 max_trace_level 12 }
#include "colors.inc"
#include "textures.inc"
camera { location <0, 2.2, -5> right x*4/3 look_at <0, 0.9, 0> }
light_source { <-6, 9, -5> White }
background { rgb <0.5, 0.65, 0.85> }
plane { y, 0 pigment { checker White Gray20 } }
sphere { <0, 1, 0>, 1 material { M_Glass3 } }
box { <-2.4, 0, 1>, <-1.2, 1.2, 2.2> pigment { Red } }
```

It writes `povray.png` in the exchange directory.
