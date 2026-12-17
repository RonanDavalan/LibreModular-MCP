# PrusaSlicer engine

**Status: tried with PrusaSlicer 2.9.2 (Debian 13), driven by the Hub over MCP on stdio.**
The answer to `get_state("hub")`, parts made by the `openscad` engine then sliced and drawn, parts that do not print
and attempts to leave the sandbox were observed through the Hub. No G-code was printed on a machine. It is not
available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The Hub runs each Python script inside a sandbox, with functions that call `/usr/bin/prusa-slicer`: measure a
model, slice it into G-code, draw the toolpaths. PrusaSlicer runs without its window.

## Configuration

```toml
[apps.prusaslicer]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/printing"]
```

The list is empty by default. What to adapt: the directory is yours, where your models and the `.ini` file of your
printer are.

`bubblewrap`, `python3` and the Debian package `prusa-slicer` must be installed (`sudo apt install bubblewrap python3 prusa-slicer`).

## The settings of your printer

Without a configuration file, PrusaSlicer slices for a generic printer: bed 200x200x200 mm, nozzle 0.4 mm, layers
0.3 mm, no printer temperatures of yours. **Do not print such a G-code.** To slice for your printer, export its
settings in PrusaSlicer (File, Export, Export Config), put the `.ini` in a directory of `read_roots` and pass its path as
`config`. The empty home of the sandbox holds none of your profiles.

## The functions

| Function | What it does |
|---|---|
| `info(model)` | `size` (mm), `volume` (mm³), `facets`, `parts`, `manifold`, `open_edges` of a model |
| `slice(model, output="part.gcode", settings=None, config=None, timeout=None)` | Writes the G-code and returns its counts and warnings |
| `preview(gcode, output="preview.png", width=1600, height=1200, layer=None, rotate=25, tilt=55)` | Draws the toolpaths as a PNG |
| `prusa_slicer(*arguments)` | Runs any other command, for example `"--export-stl", "--rotate-x=90", "--output=" + shared("turned.stl"), shared("part.stl")`. An export needs `--output`, on a new file: without it PrusaSlicer would replace the model it reads |
| `shared(name)` | The path of a file of the exchange directory |

A model is an `stl`, `obj`, `3mf`, `amf` or `step` file. A relative name is taken in the exchange directory, where
the `openscad` engine writes `openscad.stl`.

`settings` are the options of PrusaSlicer with underscores (`prusa-slicer --help-fff` lists them):
`layer_height`, `fill_density`, `perimeters`, `support_material`, `brim_width`, `filament_density`,
`filament_cost`, `rotate_x`, `rotate_y`, `rotate`, `scale`… They win over the `config` file.

`slice` returns:

| Key | Meaning |
|---|---|
| `time`, `seconds` | The printing time that PrusaSlicer estimates; a real printer differs |
| `filament_mm`, `filament_cm3`, `filament_g`, `cost` | The material; the mass is for PLA (1.24 g/cm³) unless the settings or the file give a density |
| `layers`, `height_mm` | The number of layers and the top of the last one |
| `settings` | The values that were used |
| `model` | What `info` gives |
| `warnings` | What PrusaSlicer says: print stability, empty layers, supports, holes in the mesh |
| `assumed` | The values the engine added |

## Does it print?

- `RenderError` means that PrusaSlicer gives no G-code: part outside the bed, nothing to extrude, nothing on the
  first layer, layer higher than the nozzle. Its message says which.
- A G-code with `warnings` can still fail on the printer: floating parts, long bridges, low adhesion, empty
  layers. Tell the operator each of them.
- No warning means that PrusaSlicer found nothing, not that the part prints: thin walls can be dropped silently.
  Look at the preview, and compare `height_mm` and `model.size` with what you meant.

## Seeing it

`preview` draws the toolpaths, not the model. Colours: external perimeters orange, inner perimeters yellow, top
and bottom solid layers purple and red, overhangs bright red, bridges violet, supports green, skirt and brim blue.
`layer=n` draws one layer from above, from 1. The returned `colours` lists the types that the part holds.

## Examples

A part made by `openscad`, sliced and drawn:

```python
import json
r = slice("openscad.stl", "part.gcode", settings={"layer_height": 0.2, "fill_density": "15%"})
preview("part.gcode", "part.png")
print("LMM_RESULT: " + json.dumps({"time": r["time"], "grams": r["filament_g"], "warnings": r["warnings"]}))
```

A part that PrusaSlicer warns about, sliced again with supports:

```python
import json
first = slice("openscad.stl", "part.gcode")
if first["warnings"]:
    second = slice("openscad.stl", "part-supports.gcode", settings={"support_material": True})
    preview("part-supports.gcode", "part-supports.png")
    print("LMM_RESULT: " + json.dumps({"without": first["warnings"], "with": second["warnings"],
                                       "grams": [first["filament_g"], second["filament_g"]]}))
```

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); a background job runs for at most `background_timeout_s` (3600 s) |
| Address space | 2 GiB per process |
| Files and network | `LMM_WORK_DIR` and `LMM_SHARED_DIR` read and write, `read_roots` read only, no network |
| Preview | Up to 4096x4096 pixels; its time grows with the length of the toolpaths |

The G-code is a text written in the exchange directory. The Hub sends nothing to a printer.
