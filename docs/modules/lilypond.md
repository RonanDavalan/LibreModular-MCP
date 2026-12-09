# LilyPond engine

**Status: tried with LilyPond 2.24.4 (Debian 13), driven by the Hub over MCP on stdio.**
The answer to `get_state("hub")`, eight bars for piano engraved to an image and a MIDI file, a syntax error, an empty file, and
attempts to read the token and a file of the home directory and to write outside the declared directories were observed through the Hub. It is not available on
Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The Hub runs each file as one process of `/usr/bin/lilypond --png`, inside a sandbox. Pages are
engraved at 150 dots per inch to `LMM_SHARED_DIR/lilypond.png`, or `lilypond-page1.png`,
`lilypond-page2.png`… when there are several. A `\score` that has both `\layout {}` and `\midi {}` also
writes `LMM_SHARED_DIR/lilypond.midi`. A new call replaces the files of the same names.

## Configuration

```toml
[apps.lilypond]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/data"]
extra_write_roots = ["/home/alice/exports"]
```

Both lists are empty by default. What to adapt: the two directories are yours.

`bubblewrap` and the Debian packages `lilypond` must be installed
(`sudo apt install bubblewrap lilypond`); the package of the Hub depends on `bubblewrap`, not on
the engine. `libremodular-mcp engines` says which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr` and the few files of `/etc` and `/var` that the program needs, with Ghostscript and the fonts of the system | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, and local sockets of the machine | None |

Everything else does not exist inside the sandbox. A mounted file keeps its real path.

## Writing a script

- Start with `\version "2.24.4"`.
- The current directory is the exchange directory, where LilyPond writes: a relative file name goes there.
- Without `\layout {}`, a `\score` that has `\midi {}` engraves nothing.
- `\include "name.ly"` finds a file of `LMM_SHARED_DIR` by its name.
- Scheme code runs inside the sandbox; `(getenv "LMM_SHARED_DIR")` gives the exchange directory. To return a
  value, `#(display "LMM_RESULT: 1\n")` must be the last thing the file prints.

```lilypond
\version "2.24.4"
\score {
  \relative c' { c4 e g c | g1 }
  \layout {}
  \midi {}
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

`get_state("lilypond")` returns an empty `state`, no capture, `app_version`, and two more keys:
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

Nothing outlives the call: every process started by a script ends with it, and with the Hub.

## What does not work inside the sandbox

- Audio: the engine writes a MIDI file, it plays and records nothing.
- Command-line options of your own.
- Any network access.

## When the engine answers `unavailable`

`bubblewrap` missing or older than 0.8, user namespaces forbidden by the distribution or by a
container, the Hub running as `root`, `/usr/bin/lilypond` or `/usr/bin/python3` missing, a declared write
directory that holds a symbolic link on the way to another declared directory or to the Hub's
configuration, or Windows. No script then runs, and no setting runs the engine outside the sandbox.

## Example

A canon of two voices, with a value returned:

```lilypond
\version "2.24.4"
theme = \relative c'' { c4 d e c | c d e c | e f g2 | e4 f g2 }
\score {
  <<
    \new Staff { \theme r1 }
    \new Staff { r1 \theme }
  >>
  \layout {}
  \midi { \tempo 4 = 104 }
}
#(display "LMM_RESULT: {\"voices\": 2}\n")
```

It writes `lilypond.png` and `lilypond.midi`.
