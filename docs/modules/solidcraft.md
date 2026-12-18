# SolidCraft engine

**Status: tried with SolidCraft 0.67.0 (the Linux x86_64 command line of its release) on Debian 13, driven by the Hub
over MCP on stdio.** The answer to `get_state("hub")`, parametric parts built, exported and drawn, a part passed to
the `prusaslicer` engine, refused requests and attempts to leave the sandbox were observed through the Hub. No part
was made on a machine. The desktop application was not tried with this engine. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The Hub runs each Python script inside a sandbox, with functions that call `solidcraft-cli`: build a parametric solid
from SolidCraft's commands, measure it, export it, draw it. SolidCraft is not distributed by this project: you install
it yourself.

SolidCraft has its own MCP server (`solidcraft-cli mcp`), which gives a model live sessions and can drive the desktop
window: use it for that. This engine adds what the Hub gives every engine. The scripts cannot write outside the work
and exchange directories (`solidcraft-cli run` alone writes wherever a command says), they have no network, the images
and files come back with the answer, and the next engine takes them up (slicing, rendering, other drawings).

## Configuration

Download `solidcraft-cli-<version>-linux-x86_64.tar.gz` and `SHA256SUMS.txt` from a
[release of SolidCraft](https://github.com/tangency-labs/solidcraft/releases), check the archive, extract it, then:

```toml
[apps.solidcraft]
enabled = true
mode = "cli"

[apps.solidcraft.paths]
application = "/home/alice/solidcraft/solidcraft-cli"

[security]
read_roots = ["/home/alice/solidcraft"]
```

What to adapt: the directory where you extracted the program. `bubblewrap` and `python3` must be installed
(`sudo apt install bubblewrap python3`).

## The functions

| Function | What it does |
|---|---|
| `build(steps, design=None, save=None, out=(), params=None, timeout=None)` | Runs the commands, then writes the design and the exports |
| `snapshot(design, output="view.png", view="iso", width=1600, height=1200, section=None, timeout=None)` | Draws a `.sc` or `.step` file as a PNG |
| `commands(text="")` | The commands whose id contains `text`, with their parameters; without `text`, every id |
| `describe(command_id)` | The documentation and the JSON Schemas of one command |
| `skill(name="solidcraft-modeling", file=None)` | A guide for agents shipped with SolidCraft |
| `solidcraft(*arguments)` | Any other call of `solidcraft-cli`; returns what it printed |
| `shared(name)` | The path of a file of the exchange directory |

A step is `(command, params)`, for example `("solid.box", {"length": 10, "width": 5, "height": 2})`. Lengths are in
millimetres and may be expressions naming parameters. Read `skill(file="reference.md")` first: it gives the sketch
planes, the usual commands and a worked example. `section="x=20"` cuts the model at that coordinate; look at it from the side that faces the cut (`view="right"` for x,
`"front"` for y, `"top"` for z). A relative name given to `build` and `snapshot` is taken in the
exchange directory; a path written inside a command is taken in the work directory, so write `shared(name)` there.

`save` is a `.sc` design, `out` one or several files in `step`, `stl`, `3mf`, `obj`, `iges` or `gltf`. `build`
returns:

| Key | Meaning |
|---|---|
| `bodies` | For each body: `name`, `bbox` (mm), `volume_mm3`, `area_mm2`, `mass_g`, `faces`, `closed` |
| `total` | The sums |
| `results` | What each step answered |
| `files` | The files written |
| `warnings` | A step that changed no body, a body that is not closed, the warnings of SolidCraft |

## Is the part right?

- Every step is checked against the command's contract: an unknown key is refused (the program alone ignores it).
- `RenderError` names the step and the reason, and nothing is written.
- A cut or a hole that misses the part succeeds: `warnings` says which step changed no body.
- Compare `bodies` and `total` with the numbers you computed, then look at the snapshot.

## Examples

A plate with a hole, measured, exported and drawn:

```python
import json
steps = [
    ("parameters.add", {"name": "L", "expression": "60 mm"}),
    ("solid.box", {"length": "L", "width": 40, "height": 6}),
    ("sketch.create", {"plane": "XY", "offset": "6", "name": "Holes"}),
    ("sketch.point", {"point": [20, 20]}),
    ("sketch.finish", {}),
    ("solid.hole", {"sketch": "Holes", "diameter": 5}),
]
r = build(steps, save="plate.sc", out=["plate.step", "plate.stl"])
snapshot("plate.sc", "plate.png")
print("LMM_RESULT: " + json.dumps({"total": r["total"], "warnings": r["warnings"]}))
```

The saved design rebuilt at another length:

```python
import json
r = build([], design="plate.sc", params={"L": "90 mm"}, out="plate-long.step")
print("LMM_RESULT: " + json.dumps(r["total"]))
```

`plate.stl` in the exchange directory can be sliced by the `prusaslicer` engine: `slice("plate.stl", "plate.gcode")`.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); a background job runs for at most `background_timeout_s` (3600 s) |
| Address space | 2 GiB per process |
| Files and network | `LMM_WORK_DIR` and `LMM_SHARED_DIR` read and write, `read_roots` read only, no network |
| Images | Up to 4096x4096 pixels, drawn by the processor: no surface analysis colours |
| Desktop features | No window, no send to a slicer, no `solidcraft-cli mcp` session kept between scripts |

SolidCraft keeps nothing between two scripts: the design lives in the `.sc` file you save.
