# JACK module

**Status: tried in PipeWire 1.4.2.** The bridge and the launcher ran, through the real `libremodular-mcp`
and `libremodular-launch`, against a PipeWire 1.4.2 server started for the run alone (the Debian 13
packages `pipewire`, `pipewire-bin` and `pipewire-jack`) with two JACK clients, `jack_metro` and
`jack_iodelay` (package `jack-example-tools`). Before and after each change, `get_state` returned the
ports and links that `pw-link -o`, `-i` and `-l` list. A script linked two ports and unlinked them, four
kinds of refusal named their two ports, a faulty script was traced to its line, and the script guard
refused a script that started `pw-link` itself. The sound server of the operator's own session was only
read: one `get_state` returned what `pw-link` lists, and no script was sent to it.

Not part of those runs: the `jackd` of the `jackd2` package, another version of PipeWire, a window
manager or a session manager that links ports by itself while a script runs, and the sound itself: the
bridge links ports, it renders nothing and the model hears nothing. The unit tests of the adapter use a
fake `pw-link` and a fake `pw-dump` and run the same whether or not PipeWire is installed.

## What it does

The Hub reaches the sound server of the operator through the `jack` target, in the `tcp` mode. On this
machine JACK is served by PipeWire: applications that speak JACK (through `pipewire-jack`) and native
PipeWire applications put their audio and MIDI ports in one graph, and a link joins an output port to an
input port.

- `execute_script` runs a complete Python script that lists the ports and the links and links or unlinks
  ports.
- `get_state` returns the ports and the links.

The bridge is a stand-alone Python process, not a plug-in: it starts `/usr/bin/pw-link` and
`/usr/bin/pw-dump` itself and gives a script four gestures, never the programs and never the server. It
does not start, stop or configure the sound server, and it does not start an application: Hydrogen,
`jack_metro` or any other client is the operator's to open. A sound file is made by an engine such as
`hydrogen`, which renders to a file without a sound server; this target wires what is already running.

The bridge is the generated file `bridges/generated/jack_bridge.py`: the common core
(`bridges/_core.py`) followed by the adapter (`bridges/adapters/jack.py`), assembled by
`python3 scripts/build_bridges.py`. It uses the Python standard library only and loads on Python 3.9 or
later, with or without PipeWire. It holds no token. The package installs the same file as
`/usr/share/libremodular-mcp/bridges/jack_bridge.py`.

The target is for Linux, where PipeWire is; it was tried nowhere else.

## What to know first

- **A link decides who hears what.** Linking a capture port (a microphone, `capture_MONO`) to an
  application's input lets that application hear the microphone. Linking an application's output to the
  speakers makes the operator hear it. Link only what the operator asked for, and read the state before and
  after.
- **The scripts are not in the sandbox of the process engines.** A script of this target runs in the
  bridge with your rights, like a script of GIMP or LibreOffice, under the script guard of the Hub: it
  refuses a script that starts a process, opens a network connection or deletes a file, and
  `get_state("hub")` shows `jack` in the mode `tcp`. The engines (`python`, `hydrogen`, ...) cannot reach
  the sound server at all: their sandbox closes its local socket, which is why this target is a bridge.
- **What leaves the machine.** The state names every port as `node:port`, as `pw-link` prints it. Those
  names carry the names of your sound cards and of the applications that have a port open, and they go to the
  company that provides the model. The state holds no property of a client (account, machine, process) and
  no title of a medium, and nothing else that `pw-dump` knows.

## Starting

The Hub never starts the bridge, and never on the word of the model. The bridge starts on an explicit
gesture of the operator, with the sound server already running as the same user.

Enable the target in `~/.config/libremodular-mcp/config.toml`. The values below are the defaults.

```toml
[apps.jack]
enabled = true
mode = "tcp"
port = 9305
```

### With the launcher

Create the token once, if it does not exist yet (`libremodular-mcp init`), then:

```sh
libremodular-launch jack \
    --bridge-file /home/alice/LibreModular-MCP/bridges/generated/jack_bridge.py
```

From the installed package:

```sh
libremodular-launch jack --bridge-file /usr/share/libremodular-mcp/bridges/jack_bridge.py
```

It starts the bridge and returns. Output of a run, two lines of which are wrapped here:

```text
bridge started (process 846570), listening on 127.0.0.1:9305
a script lists and links the ports of the sound server with ports(), links(), connect() and
disconnect()
stop the bridge with 'libremodular-launch jack --stop'; the sound server is not started,
stopped or changed
```

What the launcher does, and does not do:

- The bridge is started as `/usr/bin/python3 <the bridge file>`, with exactly these variables: `PATH`,
  `HOME`, `LANG` and `LC_ALL` as the launcher has them, `XDG_RUNTIME_DIR`, `PIPEWIRE_RUNTIME_DIR` and
  `PIPEWIRE_REMOTE` when the launcher has them (they say where the sound server is), `LIBREMODULAR_BRIDGE_PORT`
  and `LIBREMODULAR_TOKEN_PATH`. The token itself is in no argument and no variable: the bridge reads the file.
- The bridge is detached, in a group of its own, with its input and output sent nowhere.
- The bridge file must be an absolute path to a regular file, not a link, owned by you or by root and not
  writable by the group or others. A fresh clone made with a `umask` of `002` gives mode `664`, which the
  launcher refuses: run `chmod 600` on the file once. The file the package installs is owned by root with
  mode `644`.
- It refuses to start a second bridge while the bridge of an earlier launch still runs. A running LibreOffice
  is no obstacle: the two launchers keep separate records.
- The process it started is recorded in `$XDG_RUNTIME_DIR/libremodular-mcp/launch/jack.pids` (directory
  `700`, file `600`).

`libremodular-launch jack --stop` ends the bridge, **only after checking that the recorded process still is
the bridge**: a number another program has taken since is never signalled. The sound server is not touched,
and the links a script made stay where they are.

Exit codes: `0` done; `2` a wrong usage, or a refusal you can fix (the target is not enabled, a bridge file that
cannot be trusted, a bridge already running); `1` a failure (an unreadable configuration, no `XDG_RUNTIME_DIR`,
a program that did not start).

### By hand

Start the bridge with the system Python, in the session that has the sound server:

```sh
LIBREMODULAR_BRIDGE_PORT=9305 \
LIBREMODULAR_TOKEN_PATH=/home/alice/.config/libremodular-mcp/token \
/usr/bin/python3 /home/alice/LibreModular-MCP/bridges/generated/jack_bridge.py
```

From the installed package:

```sh
LIBREMODULAR_BRIDGE_PORT=9305 \
LIBREMODULAR_TOKEN_PATH=/home/alice/.config/libremodular-mcp/token \
/usr/bin/python3 /usr/share/libremodular-mcp/bridges/jack_bridge.py
```

The bridge writes one line on its error stream, `LMM bridge listening on 127.0.0.1:9305`, and runs until
the process is stopped. It refuses to start if the token file is a link, belongs to another user, is open to
the group or others, or is not a token made by `libremodular-mcp init`.

To check the connection from the model's side, call `get_state` with the target `hub`: `jack` is listed with
`connected: true`, the mode `tcp` and the version of PipeWire.

## Updating the bridge

The bridge is a process that keeps the code it was started with: updating the clone or the package does not
change it. `get_state` on `hub` shows `bridge_version`; the bridge described here is version `2`. After an
update:

1. End the running bridge: `libremodular-launch jack --stop` if the launcher started it, otherwise stop its
   process.
2. If you copied `jack_bridge.py` elsewhere, replace the copy with the new file. A clone holds it in
   `bridges/generated/`, a package installs it in `/usr/share/libremodular-mcp/bridges/`.
3. Start it again as in "Starting".
4. Call `get_state` on `hub` and check that `bridge_version` is `2`.

## What a script sees

A script runs in the bridge, which is a separate process, in a fresh namespace that holds:

| Name | What it is |
|---|---|
| `ports()` | The list of the ports of the sound server, as `get_state` returns them |
| `links()` | The list of the links, each `{"output": <name>, "input": <name>}` |
| `connect(output, input)` | Links the output port `output` to the input port `input`; returns nothing |
| `disconnect(output, input)` | Removes the link from `output` to `input`; returns nothing |
| `LMM_WORK_DIR` | The private directory the Hub prepared for this application's files |
| `LMM_SHARED_DIR` | The directory shared by the applications of one client |

- The script is compiled under the name `<libremodular>`: line numbers in a trace are the lines of the script.
- Whatever the script prints is returned in `stdout` and `stderr`. Set `result` to a value that JSON can
  represent to return it.
- A port is named as `ports()` gives it: the name of its node, a colon, the name of the port
  (`metro:120_bpm`). Pass those names, as text that does not start with a dash.
- A link made by `connect` stays after the script and after the bridge is stopped, until `disconnect` or until
  something else removes it. A script that fails after a `connect` has still made it: call `get_state` before
  you retry.
- The programs are started for each call, with an environment of six variables at most and the language of
  the messages set to English, whatever the language of the system.

## State

`get_state("jack")` returns under `state`:

| Key | Content |
|---|---|
| `ports` | Every port, sorted by name: `name`, `direction` (`output` or `input`), `type` and `physical` |
| `links` | Every link, sorted by output then input: `output` and `input`, the two names |
| `skipped_ports` | The number of ports `pw-dump` describes without a name for the node or the port, which cannot be named and are not listed |
| `skipped_links` | The number of links whose port is not in the list |

`type` is `audio` or `midi` according to the format PipeWire gives the port, and `other` for any other format
(video) or none. `physical` is true for the ports of a device (a sound card, a MIDI interface) and false for those
of an application. The ports of the monitor of an output device are outputs, named `<device>:monitor_FL`.

The state is `null` with a warning when the bridge does not run, and `{}` with a warning when the sound server
cannot be reached (see *Errors*). It has no screenshot: a graph of ports has no picture.

## Errors

| `error.type` | When |
|---|---|
| `LinkRefused` | `pw-link` refused to link or unlink. The message names both ports, the code of `pw-link` and its words |
| `JackUnavailable` | `pw-link` or `pw-dump` is missing, does not answer within 10 seconds, writes more than 16 Mio or something that is not the expected JSON, or cannot reach the sound server |
| `ValueError` | A port name that is not text, is empty, is longer than 512 characters, holds a control character or starts with a dash: nothing was run |

Measured with PipeWire 1.4.2, the refusals of `pw-link` and their messages:

- a link that already exists: `failed to link ports: File exists`;
- a port that does not exist: `failed to link ports: No such file or directory`;
- an output linked to an output: `failed to link ports: No such file or directory`, as if the port did not
  exist;
- a link that is not there, removed: `failed to unlink ports: No such file or directory`.

A server that is not running: `JackUnavailable`, `pw-dump failed (code 255): can't connect: Host is down`.

The trace of such an error begins at the line of the script and goes on in the bridge's own frames, so the
line numbers to read are the first ones; the message is the part to read.

## Example

A script that links the output of a metronome to the input of a delay line and returns the links. It ran as
written, with a link already made by `jack_iodelay` between its own two ports, through the real
`libremodular-mcp`; the answer below is what the Hub returned in that run, with fields in the order the Hub
writes them.

```python
connect("metro:120_bpm", "jack_delay:in")
result = links()
```

```json
{
  "app": "jack",
  "artifacts": [],
  "duration_ms": 15,
  "error": null,
  "result": [
    {"input": "jack_delay:in", "output": "jack_delay:out"},
    {"input": "jack_delay:in", "output": "metro:120_bpm"}
  ],
  "status": "ok",
  "stderr": "",
  "stdout": "",
  "truncated": false
}
```

Run again, the same script fails with `LinkRefused` and the message
`pw-link could not link metro:120_bpm and jack_delay:in (code 255): failed to link ports: File exists`.

## Limits

- **PipeWire only.** The bridge starts `pw-link` and `pw-dump`, which speak to PipeWire. A `jackd` of the
  `jackd2` package is not driven: the JACK library that the system loads by default does not reach PipeWire,
  and `jack_lsp` then answers that no server is running.
- **One server.** The bridge talks to the sound server that its own environment names (`XDG_RUNTIME_DIR`,
  `PIPEWIRE_RUNTIME_DIR`, `PIPEWIRE_REMOTE`); a script cannot choose another.
- **Ports and links only.** No volume, no sample rate, no node, no start or stop of the server, no link by
  identifier.
- **The graph moves.** A session manager or an application can link or unlink ports between two calls: read
  the state again before you rely on it.
- The bridge serves one connection at a time, and one script at a time. The Hub opens a connection for each
  request and closes it with the answer; a client that arrives while a script runs gets `busy`.
- The Hub's script guard is a heuristic against accidents, not a sandbox. It does not see a path passed as a
  function parameter, nor what a program does by talking to the sound server itself.
