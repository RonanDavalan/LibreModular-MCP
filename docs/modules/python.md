# Python engine

**Status: tried with Python 3.13.5 (Debian 13), driven by the Hub over MCP on stdio.**
The answer to `get_state("hub")`, a script returning a value, a traceback, files in the work and
exchange directories, the limits, a script that loops and the sandbox refusals listed below were
observed through the Hub. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The Hub runs each script as one process of `/usr/bin/python3`, inside a sandbox, and keeps nothing
between two scripts except the files the script leaves in the work directory. There is no document,
no bridge and no long-running process: `get_state("python")` returns an empty `state`, no capture, and
two more keys, `usage` (how to write a script for this engine) and `files` (the 20 latest files of the
work and exchange directories, newest first).

## Configuration

```toml
[apps.python]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/data"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default. What to adapt: the two directories are yours. `bubblewrap` must be
installed (`sudo apt install bubblewrap`); the packages of the Hub depend on it.

## What a script sees

| Content | Access |
|---|---|
| `/usr` and the few files of `/etc` that Python needs | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, and local sockets of the machine | None |

Everything else does not exist inside the sandbox. The root directory itself and the kernel's file systems (`/proc`,
`/sys`, `/dev`) are never mounted, even if declared. A mounted file keeps its real path, so a path a
script returns is also valid outside. The environment holds `PATH`, `HOME`, `LANG`, `LC_ALL` (when
the Hub has them), `LMM_WORK_DIR` and `LMM_SHARED_DIR`, and nothing else.

Python packages installed in your home directory (`~/.local`) are not visible unless you declare
their directory in `read_roots`; the packages of the system are.

## Result and errors

- `artifacts` lists the files the call created or changed in the work and exchange directories, each
  with `path`, `size` and `type` (from the extension of the name); links are not listed, and at most 100
  files are, after which `truncated` is `true`.
- To return a value, print `LMM_RESULT: ` followed by JSON as the **last line** of the standard
  output. Without it `result` is `null`.
- An exception (`SystemExit` included) comes back as `error`, with Python's own traceback.
- A process that ends with a non-zero code or a signal without a traceback gives `error.type`
  `ProcessError`.
- The script guard of the Hub does not apply here: the sandbox replaces it, and the audit journal
  records `"guard": "isolated"`.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| `RLIMIT_CPU` | The same number of seconds; for a background job, its seconds multiplied by the number of processors |
| `RLIMIT_AS` (address space) | 2 GiB |
| `RLIMIT_NOFILE` | 256 open files |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream |

Nothing outlives the call: every process started by a script ends with it, and with the Hub.

`OPENBLAS_NUM_THREADS` is `1`: with one thread per processor, `import numpy` does not finish under
the address space limit on a machine with many processors. A script that needs more threads sets the
variable before it imports numpy, and stays within the limit.

## What does not work inside the sandbox

- Any network access, including a server listening on `127.0.0.1`.
- Local (Unix) sockets: `multiprocessing.Manager()` fails (`multiprocessing.Pool` works).
- `getpass.getuser()` and the account database: there is no `/etc/passwd`.
- The kernel keyring, `io_uring` and new user namespaces.

## When the sandbox cannot be set up

The engine answers `unavailable` with the reason, and no script runs: `bubblewrap` missing, user
namespaces forbidden by the distribution or by a container, the Hub running as `root` (the process
limit would not apply), a declared write directory that holds a symbolic link on the way to another declared directory or to the Hub's
configuration, or Windows. No setting runs the engine outside the sandbox.

On Ubuntu releases that restrict unprivileged user namespaces through AppArmor, the reason names
the refusal; whether the packaged `bwrap` is allowed depends on that system's AppArmor profiles.

## Example

A script that reads nothing from the machine and returns a value:

```python
import json
import statistics

values = [3, 1, 4, 1, 5, 9, 2, 6]
print("LMM_RESULT: " + json.dumps({"mean": statistics.mean(values), "median": statistics.median(values)}))
```

It returns `{"mean": 3.875, "median": 3.5}`.
