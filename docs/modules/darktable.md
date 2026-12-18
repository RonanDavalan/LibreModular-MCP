# darktable

**Status: tried with darktable 5.0.1 on Debian 13, on a Canon CR3 photograph.** It is not available on Windows: the Hub answers `unavailable`, because the engine runs only inside its sandbox, which Windows does not have.

The `darktable` engine develops raw photographs with `darktable-cli`, one isolated process per script, by the styles darktable ships or by module settings the engine writes. The application is installed by you and is never distributed with LibreModular-MCP. Your darktable library, configuration and styles database are neither read nor changed.

## Install

```sh
sudo apt install bubblewrap python3 darktable
```

## Enable

In `~/.config/libremodular-mcp/config.toml`:

```toml
[apps.darktable]
enabled = true

[security]
# The directories of your photographs: the engine reads them and cannot write there.
read_roots = ["/home/alice/Pictures"]
```

Add the line to your existing `[security]` section if you have one. A photograph already in the exchange directory needs no declaration.

## What applies

`develop` starts from the default processing darktable gives a raw file, then applies:

- `style`: a shipped camera style (`styles("EOS R5")` finds it) or the path of a `.dtstyle` file you exported;
- `settings`: `{"module": {"field": value}}`, over the style;
- or `xmp`: a whole darktable sidecar, alone.

`modules()` lists the modules the engine writes, with their fields, defaults and ranges: `exposure`, `sigmoid`, `colorbalancergb`, `velvia`, `vibrance`, `monochrome`, `sharpen`, `bloom`, `grain`, `vignette` and `crop`. `crop` takes the edges `left`, `top`, `right` and `bottom` as fractions of the image. White balance and noise reduction are left to darktable: take them from a style or a sidecar.

`darktable-cli` reads a parameter block of the wrong size as garbage and skips a module it does not know, without an error. The engine writes the blocks itself, from the structures of darktable 5.0, and reads back in the exported image the history darktable applied: an entry that is not there raises `RenderError` and no image is written. With another version of darktable, look at the image with more care.

## Scripts

```python
import json
photo = "/home/alice/Pictures/IMG_0001.CR3"
first = develop(photo, "look.jpg", long_edge=1600)
print("LMM_RESULT: " + json.dumps(first))
```

Look at `look.jpg` in the exchange directory, then correct it:

```python
import json
photo = "/home/alice/Pictures/IMG_0001.CR3"
corrected = develop(
    photo,
    "corrected.jpg",
    settings={
        "exposure": {"exposure": 1.2},
        "colorbalancergb": {"saturation_global": 0.15, "contrast": 0.1},
        "vignette": {"brightness": -0.3},
    },
    long_edge=1600,
)
print("LMM_RESULT: " + json.dumps(corrected))
```

A shipped style, found by the name of the camera:

```python
import json
photo = "/home/alice/Pictures/IMG_0001.CR3"
styled = develop(photo, "styled.jpg", style=styles("EOS R5")[0], long_edge=1600)
print("LMM_RESULT: " + json.dumps(styled))
```

## What comes out

`develop` writes `.jpg` (`quality`, 90 by default), `.png` or `.tif` (`bits` 8 or 16) and returns `path`, `format`, `width`, `height`, `depth_bits`, `size_bytes` and `history`, the modules applied. `get_state` gives `modules`, `shipped_styles` and `render`, the last image as it is now.

The image keeps the author, copyright, camera data and processing history of the photograph. `metadata=False` removes them from a `.jpg` or a `.png`.

## Limits

- The engine takes 4 GiB of memory per process and uses no graphics card.
- For a series, call `execute_script` with `background: true`.
- The sidecar next to a photograph is not read: give it as `xmp`.

## Sandbox

`/usr` read only, `LMM_WORK_DIR` and `LMM_SHARED_DIR` read and write, the directories of `read_roots` and `extra_write_roots`, an empty home directory, no network. The token, the configuration and the audit journal of the Hub are not visible.
