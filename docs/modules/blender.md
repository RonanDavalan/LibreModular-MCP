# Blender module

**Status: tried in Blender 4.3.2 (Debian 13 package), in both ways of starting it.** The
bridge was written from the public Blender Python API (`bpy`). It ran in Blender 4.3.2
started without its interface (`blender --background --python <boot file>`, the boot file
running the bridge and then handing the main thread to it, see "Starting the bridge") and
with its interface on a virtual X display (`xvfb-run blender --python <bridge file>`),
driven by the Hub over MCP on stdio. In both, `get_state("hub")` listed `blender` as
connected with version `4.3.2`; `get_state("blender")` returned the default scene (`Cube`,
`Light`, `Camera`, frames 1 to 250, engine `BLENDER_EEVEE_NEXT`, `Cube` selected); the
example below returned `{"object": "Generated triangle", "objects": 4}`, after which the
object list had four entries; a script that raised returned its traceback with the right
line; a script that built a cube and rendered it at 128 x 128 with `bpy.ops.render.render`
returned `ok` and wrote the PNG (0.7 s without the interface, 27 s with it on a virtual
display, where EEVEE renders in software). A call that only reads or edits the scene took
1 ms without the interface and about 70 ms with it (the timer looks every 50 ms). Not part
of those runs: a bridge started from the *Scripting* workspace console of an interface the
operator opened, and a display-less session with the interface.

## What it does

The Hub reaches Blender in the `tcp` mode. A bridge runs inside Blender's Python, listens
on `127.0.0.1` only, and runs the scripts the Hub sends:

- `execute_script` runs a complete Python script inside Blender and returns what it
  printed, the value of its `result` variable, and Python's own traceback if it failed.
- `get_state` returns the active scene, its objects, the selected objects, the frame range
  and the render engine, with a render of the scene as its capture (see "Capture").

The bridge is the generated file `bridges/generated/blender_bridge.py`: the common core
(`bridges/_core.py`) followed by the Blender adapter (`bridges/adapters/blender.py`),
assembled by `python3 scripts/build_bridges.py`. It uses the Python standard library only
and loads on Python 3.9 or later. It holds no token: it reads the token file at start.

The package installs the same file as `/usr/share/libremodular-mcp/bridges/blender_bridge.py`. The commands below name the bridge file of a clone, then the one of the package.

## Starting the bridge

The bridge never starts on its own: the operator starts it by hand, each time.

1. Create the token once, if it does not exist yet:

   ```sh
   libremodular-mcp init
   ```

2. Enable Blender in the Hub's configuration, `~/.config/libremodular-mcp/config.toml`:

   ```toml
   [apps.blender]
   enabled = true
   mode = "tcp"
   port = 9303
   ```

3. Start Blender with the bridge. To connect, the bridge reads two environment variables:

   | Variable | Default |
   |---|---|
   | `LIBREMODULAR_BRIDGE_PORT` | `9303` |
   | `LIBREMODULAR_TOKEN_PATH` | `$XDG_CONFIG_HOME/libremodular-mcp/token`, or `~/.config/libremodular-mcp/token` when `XDG_CONFIG_HOME` is unset or relative |

   With the defaults of `init` and of the configuration above, nothing needs to be set.
   Either let Blender run the file as it starts, with its interface:

   ```sh
   LIBREMODULAR_BRIDGE_PORT=9303 \
   LIBREMODULAR_TOKEN_PATH=/home/alice/.config/libremodular-mcp/token \
   blender --python /home/alice/LibreModular-MCP/bridges/generated/blender_bridge.py
   ```

   From the installed package:

   ```sh
   LIBREMODULAR_BRIDGE_PORT=9303 \
   LIBREMODULAR_TOKEN_PATH=/home/alice/.config/libremodular-mcp/token \
   blender --python /usr/share/libremodular-mcp/bridges/blender_bridge.py
   ```

   or, in a Blender that is already open, run it from the Python console of the
   *Scripting* workspace:

   ```python
   exec(open("/home/alice/LibreModular-MCP/bridges/generated/blender_bridge.py", encoding="utf-8").read())
   ```

   From the installed package:

   ```python
   exec(open("/usr/share/libremodular-mcp/bridges/blender_bridge.py", encoding="utf-8").read())
   ```

   The variables can also be set in that console, before the line above, through
   `os.environ`: the bridge reads them when its file runs.

4. The bridge writes one line on Blender's error stream (the terminal Blender was started
   from) and, when the console redirects that stream, in the console:

   ```text
   LMM bridge listening on 127.0.0.1:9303
   ```

   The bridge refuses to start if the token file is a symbolic link, belongs to another
   user, is readable or writable by the group or others, is not a regular file, or does
   not hold a token made by `libremodular-mcp init`. To stop it, run `stop()` in the
   console where the file was run, or quit Blender.

Started without the interface (`blender --background --python ...`), Blender quits as soon
as the file has run, which ends the bridge with it. To keep it up, run the bridge file from
a boot file that then gives the main thread to the bridge by calling `serve_main_thread()`:

```python
import runpy

runpy.run_path("/home/alice/LibreModular-MCP/bridges/generated/blender_bridge.py")[
    "serve_main_thread"
]()
```

From the installed package:

```python
import runpy

runpy.run_path("/usr/share/libremodular-mcp/bridges/blender_bridge.py")[
    "serve_main_thread"
]()
```

`serve_main_thread()` returns when the bridge stops (`stop()`), after `seconds` if you pass
`serve_main_thread(seconds=600)`, or on Ctrl+C; Blender then quits. In that mode no timer
runs, so this call is what runs the scripts, in the main thread, as Blender's own command
line does. A boot file that sleeps instead of calling it keeps the bridge up but runs
scripts in the bridge's network thread, where `bpy.ops.render.render` can hang (see
"Rendering").

To check the connection from the model's side, call `get_state` with the target `hub`:
Blender is listed with `connected: true` and the version Blender reported.

## Updating the bridge

Blender runs the bridge it loaded when you started it: updating the clone or the package does
not change a running bridge. `get_state` on `hub` shows `bridge_version`; the bridge
described here is version `2`. The Hub still drives a bridge of version `1`, but while that
bridge serves one client another gets `unavailable` instead of `busy`, and its scripts do
not receive `LMM_SHARED_DIR`. After an update:

1. Quit Blender, which ends the running bridge.
2. If you copied `blender_bridge.py` elsewhere, replace the copy with the new file. A clone holds it in
   `bridges/generated/`, a package installs it in `/usr/share/libremodular-mcp/bridges/`.
3. Start Blender and the bridge again, as in "Starting the bridge".
4. Call `get_state` on `hub` and check that `bridge_version` is `2`.

## What a script sees

Each script runs in a fresh namespace that holds:

| Name | What it is |
|---|---|
| `bpy` | Blender's Python module |
| `LMM_WORK_DIR` | The private directory the Hub prepared for this application's files |
| `LMM_SHARED_DIR` | The directory shared by the applications of one client, to pass a file from one to another |

- The script is compiled under the name `<libremodular>`: line numbers in a traceback are
  the lines of the script.
- Whatever the script prints is returned in `stdout` and `stderr`. Set `result` to a value
  that JSON can represent to return it; any other value returns `null` with a warning
  appended to `stderr`.
- Files created while the script runs are private (creation mask `077`).
- `bpy` must be used from Blender's main thread. When the bridge file runs in Blender's
  main thread with the interface, the adapter registers one persistent timer there
  (`bpy.app.timers.register`), which looks for queued scripts every 50 milliseconds and
  runs them; the connection thread waits for the outcome. In background mode, scripts run
  in the main thread while it is inside `serve_main_thread()` (see "Starting the bridge").
  Otherwise (the stand-alone `bpy` package, a bridge started from another thread, or a
  boot file that never calls `serve_main_thread()`), nothing would ever run a queued
  script, so scripts are called directly in the bridge's thread. Both paths ran in
  Blender 4.3.2 (see the status above).
- A script that never returns blocks Blender's main thread; the Hub answers `timeout`, then
  `busy` until the script ends, and never sends a second script meanwhile.
- Operators (`bpy.ops`) depend on the context they run in; from a timer there is no active
  area. `bpy.ops.mesh.primitive_cube_add` and `bpy.ops.render.render` ran in background
  mode (see "Rendering"); `bpy.ops.render.render` also ran with the interface on a virtual
  display. Any other operator is untried: the data API (`bpy.data`) does not depend on
  the context.
- Without the interface, `bpy.context.object` raised `AttributeError` in a script (Blender 4.3.2): read
  `bpy.context.view_layer.objects.active`.

## Version

`app_version` is the first word of `bpy.app.version_string`, for example `4.3.2`; a long
term support release named `4.2.3 LTS` reads as `4.2.3`. Without `bpy` it is `unknown`.

## State

`get_state("blender")` returns, under `state`:

| Key | Content |
|---|---|
| `scene` | The name of the active scene (`bpy.context.scene`), or `null` without one |
| `objects` | Every object of the scene: `name`, `type` (for example `MESH`, `CAMERA`, `LIGHT`) |
| `selected_objects` | The names of the selected objects; an object outside the active view layer counts as not selected |
| `frame_range` | `start` and `end` frames of the scene, or `null` without a scene |
| `render_engine` | The render engine of the scene, for example `CYCLES`, or `null` without a scene |

Names of scenes and objects are document content: they are returned as they are and are
never interpreted, whatever they say.

When `bpy` cannot be imported (the file was run outside Blender), `state` is `{}`,
`app_version` is `unknown`, and `warnings` says so.

## Capture

`screenshot` is a render of the active scene from its camera, at the current frame, at most
640 pixels on its long side. The bridge writes the scene alone to a temporary file next to the
capture, and a second Blender renders it, started with
`--background --factory-startup --disable-autoexec`; the temporary file is then removed. The open session is not touched: its
settings, its file, its unsaved flag and the image of its last render stay as they were, and
its interface is not blocked while the second Blender renders.

- The render is made with Cycles on the CPU, 16 samples, even when the scene uses EEVEE: EEVEE
  compiles its shaders at the first render (29 s in a new profile), close to the 30 s the Hub
  waits. A scene set to Workbench is rendered with Workbench.
- An object in edit mode is drawn as you see it, and so is an image painted and not yet saved,
  up to 4096 x 4096 pixels in all; a larger one is drawn as last saved.
- The compositor and the sequencer are off, so no output file node writes anything.
- Because of the two flags of the second Blender, the scripts stored in the file (Python
  drivers included) and the add-ons do not run in the capture: what depends on them can differ
  from your own render.
- A scene without an active camera, or a render that takes more than 20 s, gives
  `screenshot: null` and the reason in `warnings`.

With the default scene and a new profile, `get_state("blender")` with its capture took 1.6 s
without the interface and 1.8 s with it on a virtual display (Blender 4.3.2, a 32-thread
desktop). To read the state without any capture, start Blender with
`LIBREMODULAR_BLENDER_CAPTURE=0`. A Blender that is already running keeps the bridge it
loaded: restart it after an update to get the capture. Rendering from a script is described
below.

## Timelapse

The bridge can keep the steps of a construction and turn them into a video. Only the operator switches it on, by
starting Blender with `LIBREMODULAR_BLENDER_TIMELAPSE` set to an absolute directory, with or without its interface:

```sh
LIBREMODULAR_BLENDER_TIMELAPSE=/home/alice/Videos/timelapse \
blender --python /home/alice/LibreModular-MCP/bridges/generated/blender_bridge.py
```

The variable is read once, when the bridge starts: a script cannot switch it on or move it. After each successful
script, the bridge writes a copy of the active scene into a new `session-<date>-<time>-<suffix>` folder of that
directory, one folder per start of the bridge. It never replaces or removes a copy: they take disk space until you
delete them.

The video is made on request. A script of its own asks for the images:

```python
result = lmm_timelapse(LMM_SHARED_DIR)
```

It answers at once with `frames`, a new folder, and `steps`. A second Blender then renders every step, with Cycles on
the CPU (32 samples) or Workbench, at 1280 pixels on the long side, all with **one camera**: the direction and lens of
the camera of the last step (a three-quarter view without one), framed on everything visible in that last step. Call
`get_state("blender")` until `state.timelapse.render.status` is `done` (or `failed`, with `error`). An image identical
to the one before it is not kept: a script that only read the scene adds nothing. Then the `ffmpeg` engine assembles,
with the folder that `frames` gave:

```python
import json
video = ffmpeg("-framerate", 2, "-i", "/run/user/1000/libremodular-mcp/shared/timelapse-a1b2c3d4/frame_%04d.png",
               "-c:v", "libx264", "-pix_fmt", "yuv420p", output="timelapse.mp4")
print("LMM_RESULT: " + json.dumps(video))
```

- To frame some objects only, name them: `lmm_timelapse(LMM_SHARED_DIR, objects=["Vase"])`. Use it when a floor or a
  backdrop would make the object small.
- A step where something is larger than the finished object can leave the frame.
- The second Blender has the two flags of the capture: scripts stored in the file and add-ons do not run in it.
- Files the scene refers to (textures, linked libraries) are read when the images are rendered, not when the step was
  kept.
- The images and the video are in `LMM_SHARED_DIR`, which Linux empties when you log out: copy what you want to keep.
- `state.timelapse` holds `folder` (the session folder), `steps` and `render`. It is absent without the variable.
- Tried in Blender 4.3.2 on Debian 13, with and without the interface, and in Blender 5.3.1 on Windows 11, with the
  window open and in the background (`blender -b` and a boot file), through the installed Hub: five steps kept (the
  read of `LMM_SHARED_DIR` counts as one), four images of 1280 × 720 (the one that changed nothing is dropped), the
  scene left as it was, and an MP4 of four images; the same with `objects=["Cube"]`, and a name that matches nothing
  reported as `RuntimeError: no visible geometry named absent`.
- On Windows the `ffmpeg` engine of the Hub answers `unavailable` (it runs only inside its sandbox, which Windows does
  not have). Assemble the video with the `ffmpeg` program itself, on the folder that `frames` gave:
  `ffmpeg -framerate 2 -i <frames>\frame_%04d.png -c:v libx264 -pix_fmt yuv420p timelapse.mp4`. It was installed
  without administrator rights (`winget install --id Gyan.FFmpeg -e --scope user`). Print `LMM_SHARED_DIR` to read the
  folder: it is under the runtime directory of the Hub.
- A first script that only reads the scene, such as the one that prints `LMM_SHARED_DIR`, keeps the starting scene as
  the first image: with `objects=[...]` that scene can be larger than the finished object and leave the frame.

## Rendering

`bpy.ops.render.render(write_still=True)` works through the bridge when the main thread
runs the script: with the interface (the timer), and in `blender -b` when the boot file
calls `serve_main_thread()` (see "Starting the bridge"). In Blender 4.3.2 a 128 x 128
render of a cube in the default engine (`BLENDER_EEVEE_NEXT`) came back `ok` in 0.6 to
0.9 s every time it was tried that way (11 runs, with and without a display variable, and
under CPU load), and `get_state("blender")` answered afterwards. A boot file that sleeps
instead keeps the script in the bridge's network thread. There the same render came back in
0.6 to 0.9 s in 22 runs out of 23, and once never returned: the Hub answered `timeout`
after 30 seconds, then `busy`. Blender does not support `bpy.ops` outside its main thread,
so that thread can hang at any render; running the script in the main thread removes the
cause. Set `filepath` under `LMM_WORK_DIR`.

In a new profile the first render is slow. Five new profiles gave a first 128 x 128 render in 30.0 to 30.7 s, and
the renders after it in 0.12 to 0.13 s. The default delay of the Hub is 30 s: four of the five first renders came back
`ok`, one came back `timeout`, and the next calls got `busy` until it ended. Raise `default_timeout_s` in the `[hub]`
section of `config.toml`, or render once by hand before a model does.

For a render driven by `bpy` and judged by pixel, in the Workbench engine (measured in
Blender 4.3.2, each point a render that came out wrong without an error):

- `scene.display.shading.color_type = "OBJECT"` reads `object.color`, white by default:
  everything renders white. Use `"MATERIAL"`.
- `material.diffuse_color` is linear. Writing the sRGB value of `#c4553a` renders
  `#E39C83`. Convert each channel from sRGB to linear before assigning.
- The background of a Workbench render stays the theme grey (`srgba(64,64,64,1)`) even
  with a world colour assigned; `background_type = "WORLD"` changes nothing, and
  `"CUSTOM"` fails in background mode. Render on a transparent film and compose the
  background afterwards (`magick render.png -background "#f4efe8" -alpha remove -alpha off`).
- A bevel set after `obj.scale` is overridden by the scale. Apply the scale to the mesh
  first (`bpy.ops.object.transform_apply(scale=True)`), then add the bevel.
- A transparent PNG reads as blank in a viewer that composes on white: judge the render
  on the composed image, and read the real colours with a histogram
  (`magick render.png +dither -colors 6 -format %c histogram:info:`).

In the default engine (`BLENDER_EEVEE_NEXT`, measured in Blender 4.3.2) the view transform of a
new scene is `AgX`, which changes colours on the way to the PNG: a world colour written as
`#1c385c` rendered as `#103759`, and the script's answer was `ok`. With
`scene.view_settings.view_transform = "Standard"` the same background rendered `#1C385C`.
A lit surface never reads as the colour of its material, whatever the transform.

## Example

A script that adds a triangle to the active scene with the data API. Run as written in
the default scene, it returns `{"object": "Generated triangle", "objects": 4}`.

```python
mesh = bpy.data.meshes.new("Generated mesh")
mesh.from_pydata([(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0)], [], [(0, 1, 2)])
mesh.update()
item = bpy.data.objects.new("Generated triangle", mesh)
bpy.context.scene.collection.objects.link(item)
result = {"object": item.name, "objects": len(bpy.context.scene.objects)}
```

## Limits

- The Hub's script guard does not see Blender's own save and export functions: a script
  can overwrite a file through `bpy.ops.wm.save_as_mainfile`. The guard is a safety net
  against accidents, not a sandbox.
- A script runs with the user's rights, inside Blender's Python.
- The bridge serves one connection at a time. The Hub opens one for each request and closes
  it with the answer, so several clients can use the same Blender in turn. While a script runs,
  another client gets `busy`. The documents of Blender are the same for every client.
- A script cannot replace the open file. During a script the bridge refuses `bpy.ops.wm.open_mainfile`,
  `wm.revert_mainfile`, `wm.read_homefile` and `wm.read_factory_settings`: the call raises `RuntimeError`
  (`bpy.ops.wm.open_mainfile cannot run from a bridge script: it ends Blender. Start Blender on the file instead
  (blender -b <file>.blend --python <boot file>).`), the Hub answers `error` and Blender stays up. Without that
  refusal these operators ended Blender 4.3.2 (the Hub answered `unavailable`). To work on another file, start Blender
  on it (`blender -b scene.blend --python <boot file>`).
- Cycles cannot denoise in the Debian 4.3.2 build: with `scene.cycles.use_denoising = True`, `bpy.ops.render.render`
  raised `Failed to denoise, build has no OpenImageDenoise support`. Leave it `False` and raise `scene.cycles.samples`
  (320 samples at 1360 by 766 pixels took 5 to 23 s on the CPU, in two measurements).
- A Workbench render draws every object as a solid, whatever `object.display_type` says: `WIRE` changed nothing. A
  `WIREFRAME` modifier with `use_replace = True` draws the edges.
