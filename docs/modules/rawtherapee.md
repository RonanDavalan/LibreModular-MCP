# RawTherapee

**Status: tried with RawTherapee 5.11 on Debian 13, on a Canon CR3 photograph.** It is not available on Windows: the Hub answers `unavailable`, because the engine runs only inside its sandbox, which Windows does not have.

The `rawtherapee` engine develops raw photographs with `rawtherapee-cli`, one isolated process per script, by stacking partial processing profiles. The application is installed by you and is never distributed with LibreModular-MCP.

## Install

```sh
sudo apt install bubblewrap python3 rawtherapee
```

## Enable

In `~/.config/libremodular-mcp/config.toml`:

```toml
[apps.rawtherapee]
enabled = true

[security]
# The directories of your photographs: the engine reads them and cannot write there.
read_roots = ["/home/alice/Pictures"]
```

Add the line to your existing `[security]` section if you have one. A photograph already in the exchange directory needs no declaration.

## How layers stack

`develop` applies, in this order, the last one winning:

- `base`: a profile shipped with RawTherapee, `Auto-Matched Curve - ISO Low` by default, or `None`;
- `profiles`: partial `.pp3` files you keep, or names of shipped profiles (see `profiles()`);
- `settings`: a partial profile written as a dictionary, `{"Section": {"Key": value}}`.

Sections and keys are those of a `.pp3` file: save a profile from RawTherapee and read it to find them.

RawTherapee drops a key it does not know and replaces a list value it does not know, without an error. The engine reads back the profile RawTherapee actually applied: a setting of yours that is not there, or not with your value, raises `RenderError` and no image is written. Numbers out of the range of the interface are applied as they are.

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
        "Exposure": {"Compensation": 0.4, "Saturation": 10},
        "Vibrance": {"Enabled": True, "Pastels": 25},
    },
    long_edge=1600,
)
print("LMM_RESULT: " + json.dumps(corrected))
```

## What comes out

`develop` writes `.jpg` (`quality`, 90 by default), `.png` or `.tif` (`bits` 8 or 16) and returns `path`, `format`, `width`, `height`, `depth_bits` and `size_bytes`. `get_state` gives the shipped `profiles` and `render`, the last image as it is now.

The image keeps the author, copyright and camera data of the photograph. `metadata=False` removes them.

## Limits

- The engine takes 4 GiB of memory per process: a 45-megapixel photograph does not develop in 2 GiB.
- A full-size photograph takes several seconds on every processor. For a series, call `execute_script` with `background: true`.
- The profile you saved for a photograph next to it is not read: give it in `profiles`.

## Sandbox

`/usr` read only, `LMM_WORK_DIR` and `LMM_SHARED_DIR` read and write, the directories of `read_roots` and `extra_write_roots`, an empty home directory, no network. The token, the configuration and the audit journal of the Hub are not visible.
