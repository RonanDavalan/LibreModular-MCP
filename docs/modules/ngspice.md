# ngspice engine

**Status: tried with ngspice 44.2 and gnuplot 6.0.2 (Debian 13), driven by the Hub over MCP on stdio.** The answer to `get_state` before any
script, the scripts of this guide, a transient, an AC, a DC and an operating point analysis whose values were recomputed apart, curves that
were looked at, netlists that compute nothing or are wrong, a run that would write too much, and attempts to read the token and a file of the
home directory, to reach the network and to write outside the declared directories were observed through the Hub. It is not available on
Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The Hub runs each Python script with `/usr/bin/python3` inside a sandbox. The script hands a SPICE netlist to `/usr/bin/ngspice`, receives the
vectors of each analysis, computes with them, and has a curve drawn to PNG by `/usr/bin/gnuplot`.

## Configuration

```toml
[apps.ngspice]
enabled = true

[security]
read_roots = ["/home/alice/circuits"]
```

The list is empty by default. What to adapt: the directory is yours; `read_roots` is only needed for files you keep outside the exchange
directory, such as the model files of a manufacturer (`.include`).

`bubblewrap` and the Debian packages `ngspice` and `gnuplot-nox` must be installed (`sudo apt install bubblewrap ngspice gnuplot-nox`).
ngspice is installed by you and never redistributed by this project. `libremodular-mcp engines` says which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr` with ngspice and gnuplot, `/etc/fonts` | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and the display | None |

## Writing a script

`simulate(netlist)` returns one entry per analysis of the netlist: `"tran"`, `"ac"`, `"dc"`, `"op"` (a second one of a kind is `"tran2"`), and
`"warnings"`. Each entry is a dict of vectors: `"time"`, `"frequency"` or `"v(v-sweep)"` first, then `"v(node)"` and `"i(source)"`. An `ac`
analysis gives complex numbers. The first line of a netlist is its title and is not simulated.

`curve(analysis, vectors, output, ...)` draws vectors of one analysis to a PNG: `title`, `ylabel`, `x`, `width`, `height`, `log_x`, and for an
`ac` analysis `decibels` (true by default) and `phase`.

## Example

A low-pass filter of 1 kΩ and 100 nF: its cutoff frequency, computed from the AC analysis, and its two curves.

```python
import json
import math

result = simulate("""RC low-pass
V1 in 0 DC 0 AC 1 PULSE(0 5 100u 1u 1u 500u 1m)
R1 in out 1k
C1 out 0 100n
.tran 1u 2m
.ac dec 200 10 100k
.end
""")
ac = result["ac"]
cutoff = next(f for f, v in zip(ac["frequency"], ac["v(out)"]) if abs(v) <= 1 / math.sqrt(2))
curve(result["tran"], ["v(in)", "v(out)"], "rc-time.png", title="RC low-pass, 1 kohm and 100 nF", ylabel="V")
curve(ac, ["v(out)"], "rc-bode.png", title="RC low-pass: gain")
print("LMM_RESULT: " + json.dumps({"cutoff_hz": cutoff, "expected_hz": 1 / (2 * math.pi * 1e3 * 100e-9),
                                   "warnings": result["warnings"]}))
```

A diode needs a model; a `.dc` analysis sweeps a source:

```python
import json

result = simulate("""LED and its resistor
V1 in 0 5
R1 in a 330
D1 a 0 RED
.model RED D(IS=1e-18 N=1.8 RS=2)
.dc V1 0 5 0.05
.end
""")
sweep = result["dc"]
current = [-1000 * i for i in sweep["i(v1)"]]
curve(dict(sweep, **{"mA": current}), ["mA"], "led-current.png", title="Current of the LED", ylabel="mA")
print("LMM_RESULT: " + json.dumps({"mA_at_5V": current[-1], "v_led": sweep["v(a)"][-1]}))
```

Look at a curve before you say that the circuit does what you meant.

## The state

`get_state("ngspice")` gives `state.render`: `null` before the first curve, then `path`, `width`, `height`, `size_bytes` of the last one, with
`changed` true when something else replaced it, or `error`.

## What goes wrong

ngspice ends without an error when a netlist has no element, no source or no analysis, and ignores `.measure` when it writes its results:
`simulate` raises `RenderError` or `ValueError` instead, and refuses `.measure` and `.control` blocks. Compute in Python. An error of ngspice
gives its own words, with the faulty line. Results over 64 MiB stop the run: take a longer time step. A node connected to one element only is
not an error for ngspice: read the values.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| Results of one `simulate` | 64 MiB |
| `RLIMIT_CPU` | The seconds of the delay |
| `RLIMIT_AS` (address space) | 2 GiB per process |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub.

## What does not work inside the sandbox

- The interactive mode and the plot window of ngspice: there is no screen.
- XSPICE code models that must be compiled, and any network address.

## When the engine answers `unavailable`

`/usr/bin/ngspice` or `/usr/bin/gnuplot` is missing (`sudo apt install ngspice gnuplot-nox`), or `bubblewrap` is not installed or too old
(version 0.8 or later). `reason` says which.
