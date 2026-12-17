# KiCad engine

**Status: tried with KiCad 9.0.2 (Debian 13), driven by the Hub over MCP on stdio.** The answer to `get_state` before any script, the scripts
of this guide, the design rules check of a wrong board and then of the corrected one, 3D images that were looked at, a 2D plot and the Gerber
and drill files, a missing footprint, an unreadable board, a large image as a background job, and attempts to read the token and a file of the
home directory, to reach the network and to write outside the declared directories were observed through the Hub. It is not available on
Windows. Schematics are not drawn by this engine.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The Hub runs each Python script with `/usr/bin/python3` inside a sandbox. The script builds a printed circuit board with `pcbnew`, the Python
module of KiCad, saves it, has its design rules checked and renders it with `/usr/bin/kicad-cli`. The board file is the document: open it in
KiCad to go on by hand.

## Configuration

```toml
[apps.kicad]
enabled = true

[security]
read_roots = ["/home/alice/boards"]
```

The list is empty by default. What to adapt: the directory is yours; `read_roots` is only needed for files you keep outside the exchange
directory.

`bubblewrap` and the Debian packages `kicad` and `kicad-footprints` must be installed (`sudo apt install bubblewrap kicad`, which brings the
footprints). The 3D bodies of the components come from `kicad-packages3d`, which Debian only suggests and which takes about 5 GB
(`sudo apt install kicad-packages3d`): without it the images show pads and silkscreen only, and each image says so. KiCad is installed by you
and never redistributed by this project. `libremodular-mcp engines` says which engines find their program.

## What a script sees

| Content | Access |
|---|---|
| `/usr` with KiCad and its libraries, `/etc/fonts` | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and the display | None |

## Writing a script

`import pcbnew` gives the API of KiCad. These names are provided:

| Name | What it does |
|---|---|
| `shared(name)` | The path of a file of the exchange directory |
| `footprint(library, name)` | A footprint of the libraries of KiCad; `RenderError` with the closest names when there is none |
| `drc(path)` | The design rules check of a saved board: `errors`, `warnings`, `unconnected`, `violations` with positions in millimetres |
| `render(path, output, ...)` | The 3D image (`.png`, `.jpg`): `side`, `width`, `height`, `rotate=(x, y, z)`, `zoom`, `perspective`, `floor`, `quality`, `background` |
| `kicad_cli(*words)` | Any other command of `kicad-cli`, such as a 2D plot or the Gerber files |

KiCad rounds the size of an image down to its own steps: 3840x2160 gives 3808x2128. Read `width` and `height` in the answer.

## Example

A connector, a resistor and a light-emitting diode, checked and rendered:

```python
import json
import pcbnew

board = pcbnew.CreateEmptyBoard()
mm = pcbnew.FromMM


def at(x, y):
    return pcbnew.VECTOR2I(mm(x), mm(y))


def place(library, name, reference, x, y, angle=0):
    part = footprint(library, name)
    part.SetReference(reference)
    part.SetPosition(at(x, y))
    part.SetOrientationDegrees(angle)
    board.Add(part)
    return {pad.GetNumber(): pad for pad in part.Pads()}


j1 = place("Connector_PinHeader_2.54mm", "PinHeader_1x02_P2.54mm_Vertical", "J1", 104, 104)
r1 = place("Resistor_THT", "R_Axial_DIN0207_L6.3mm_D2.5mm_P10.16mm_Horizontal", "R1", 110, 104)
d1 = place("LED_THT", "LED_D5.0mm", "D1", 128.54, 104, 180)

# Each net: its pads, joined in this order through the given corners.
for name, first, last, corners in (
    ("VCC", j1["1"], r1["1"], []),
    ("LED_A", r1["2"], d1["2"], []),
    ("GND", d1["1"], j1["2"], [(128.54, 110), (107, 110), (107, 106.54)]),
):
    net = pcbnew.NETINFO_ITEM(board, name)
    board.Add(net)
    first.SetNet(net)
    last.SetNet(net)
    points = [first.GetPosition()] + [at(*corner) for corner in corners] + [last.GetPosition()]
    for start, end in zip(points, points[1:]):
        track = pcbnew.PCB_TRACK(board)
        track.SetStart(start)
        track.SetEnd(end)
        track.SetWidth(mm(0.5))
        track.SetLayer(pcbnew.F_Cu)
        track.SetNet(net)
        board.Add(track)

outline = [(100, 98), (134, 98), (134, 114), (100, 114), (100, 98)]
for start, end in zip(outline, outline[1:]):
    edge = pcbnew.PCB_SHAPE(board)
    edge.SetShape(pcbnew.SHAPE_T_SEGMENT)
    edge.SetStart(at(*start))
    edge.SetEnd(at(*end))
    edge.SetLayer(pcbnew.Edge_Cuts)
    edge.SetWidth(mm(0.1))
    board.Add(edge)

path = shared("led.kicad_pcb")
pcbnew.SaveBoard(path, board)
checked = drc(path)
image = render(path, "led.png", rotate=(325, 0, 20), floor=True)
print("LMM_RESULT: " + json.dumps({"errors": checked["errors"], "unconnected": checked["unconnected"],
                                   "violations": checked["violations"], "image": image}))
```

Then the 2D plot of the copper and the silkscreen, and the files a factory asks for:

```python
import json
import os

path = shared("led.kicad_pcb")
kicad_cli("pcb", "export", "svg", "--mode-single", "--fit-page-to-board", "--exclude-drawing-sheet",
          "-l", "F.Cu,F.SilkS,Edge.Cuts", "-o", shared("led.svg"), path)
gerbers = shared("led-gerbers")
os.makedirs(gerbers, exist_ok=True)
kicad_cli("pcb", "export", "gerbers", "-o", gerbers, path)
kicad_cli("pcb", "export", "drill", "-o", gerbers + "/", path)
print("LMM_RESULT: " + json.dumps(sorted(os.listdir(gerbers))))
```

Look at an image before you say that it is right.

## The state

`get_state("kicad")` gives `state.render`: `null` before the first image, then `path`, `width`, `height`, `size_bytes` of the last image, with
`changed` true when something else replaced it, or `error`; and `state.drc`: `null` before the first check, then the counts of the last one.

## What goes wrong

`pcbnew` returns `None` without an error for a footprint or a board it cannot load, and `kicad-cli pcb render` ends without an error and without
an image when it cannot write: `footprint`, `drc` and `render` raise `RenderError` with the reason instead. A board with errors is not a failed
call: read `errors`, `unconnected` and `violations`. Saving a board also writes its `.kicad_pro` and `.kicad_prl` project files next to it.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| `RLIMIT_CPU` | The seconds of the delay times the processors: the 3D renderer uses all of them |
| `RLIMIT_AS` (address space) | 2 GiB per process |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub.

## What does not work inside the sandbox

- The windows of KiCad: there is no screen.
- Libraries added in the settings of your KiCad: the home directory of the sandbox is empty. Load them by their path with
  `pcbnew.FootprintLoad`, from a directory of `read_roots`.
- Any network address.

## When the engine answers `unavailable`

`/usr/bin/kicad-cli` or the footprint libraries are missing (`sudo apt install kicad kicad-footprints`), or `bubblewrap` is not installed or
too old (version 0.8 or later). `reason` says which.
