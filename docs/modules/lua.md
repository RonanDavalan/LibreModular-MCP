# Lua engine

**Status: tried with Lua 5.4.7 (Debian 13), driven by the Hub over MCP on stdio.**
The answer to `get_state("hub")`, a script returning a value, a syntax error, a runtime error, files
listed in `artifacts`, a file passed to another engine, the common uses listed below and four
attempts to leave the sandbox (the token, a file of the home directory, a server on `127.0.0.1`, a
write outside the declared directories) were observed through the Hub. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The Hub runs each script as one process of `/usr/bin/lua5.4`, as `lua5.4 <script>`, inside a sandbox, and keeps
nothing between two scripts except the files a script leaves in the work and exchange directories.
There is no document, no bridge and no long-running process.

## Configuration

```toml
[apps.lua]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/data"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default. What to adapt: the two directories are yours. `bubblewrap` and
the Debian package `lua5.4` must be installed (`sudo apt install bubblewrap lua5.4`); the
packages of the Hub depend on `bubblewrap`, not on `lua5.4`. `libremodular-mcp engines` says
which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr` and the few files of `/etc` that the interpreter needs | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, and local sockets of the machine | None |

Everything else does not exist inside the sandbox; there is no `/etc/passwd`. The environment holds
`PATH`, `HOME`, `LANG`, `LC_ALL` (when the Hub has them), `LMM_WORK_DIR` and `LMM_SHARED_DIR`, and
nothing else. A mounted file keeps its real path. The modules of the system directories are visible; the standard library is certain to be there.

## Writing a script

- Write the whole job in one script.
- To return a value, print `LMM_RESULT: ` followed by JSON as the **last line** of the standard
  output. Without such a line, or when its JSON is invalid (the line then stays in `stdout`),
  `result` is `null`.

```lua
print('LMM_RESULT: {"answer": 42}')
```

  The standard library has no JSON encoder: build the line yourself, and escape the strings you
  put in it.

- Write files in `LMM_WORK_DIR`, which keeps them for the next script of this engine.
- To pass a file to another engine or application, write it in `LMM_SHARED_DIR`.

## The answer

`artifacts` lists the files the call created or changed in the two directories, each with `path`,
`size` in bytes and `type` (from the extension of the name); links are not listed, and at most 100
files are, after which `truncated` is `true`. A file that a script of another target writes in the
exchange directory during the call is listed too.

A process that ends with a non-zero code or a signal gives `status` `error`, with `error.type`
`ProcessError`, `error.message` (the exit code or the signal) and `error.traceback`, the last 16 KiB
of the standard error; `stderr` carries the standard error from its start. A traceback names the
script by a file of the work directory whose name starts with `lmm-call-`: its line numbers are
the lines of your script. That file is removed when the call ends.

Lua shortens the file name in its own messages (`...-script.lua:2:`): the number after the name is
the line.

The script guard of the Hub does not apply here: the sandbox replaces it, and the audit journal
records `"guard": "isolated"`.

## State

`get_state("lua")` returns an empty `state`, no capture, `app_version`, and two more keys:
`usage`, a short note on how to write a script for this engine, and `files`, the 20 latest files of
the work and exchange directories, newest first.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| `RLIMIT_CPU` | The same number of seconds; for a background job, its seconds multiplied by the number of processors |
| `RLIMIT_AS` (address space) | 2 GiB per process |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub.

## What does not work inside the sandbox

- Any network access, including a server listening on `127.0.0.1`.
- LuaRocks packages installed in your home directory, unless you declare their directory.
- The kernel keyring, `io_uring` and new user namespaces.

## When the engine answers `unavailable`

`bubblewrap` missing or older than 0.8, user namespaces forbidden by the distribution or by a
container, the Hub running as `root`, `/usr/bin/lua5.4` or `/usr/bin/python3` missing, a declared write
directory that holds a symbolic link on the way to another declared directory or to the Hub's
configuration, or Windows. No script then runs, and no setting runs the engine outside the sandbox.

## Example

```lua
local values = {3, 1, 4, 1, 5, 9, 2, 6}
local sum = 0
for _, v in ipairs(values) do sum = sum + v end
print(string.format('LMM_RESULT: {"sum": %d}', sum))
```

It returns `{"sum": 31}`.
