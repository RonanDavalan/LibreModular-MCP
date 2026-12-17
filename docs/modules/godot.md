# Godot engine

**Status: tried with Godot 4.8 (the official standard Linux x86_64 build, installed by the operator on Debian 13), driven by the Hub over MCP on stdio.**
The answer to `get_state` before any script, the script of this guide drawn and its result read, a 2D drawing, a picture of
3840x2160, a scene written to a .glb file and read back, parse and runtime errors, a script without `run`, and attempts to
read the token and a file of the home directory, to reach a network or a local socket and to write outside the declared
directories were observed through the Hub. Drawing with the graphics card was tried with an NVIDIA GeForce RTX 3060 and
the proprietary driver 590.48.01; no other card or driver was tried. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script is GDScript. The Hub builds a throwaway project around it, adds your node to the running scene tree, calls its
`run` function, and saves what the window shows to `LMM_SHARED_DIR/godot.png`. Everything happens in one process per call,
inside a sandbox: the scene does not stay open between two calls.

**The picture is drawn on a virtual display, in software unless you open the graphics card.** `godot --headless` draws nothing, and the sandbox has no local
socket on which a display server could listen. For each call the engine starts `Xvfb` inside the sandbox and compiles a
small C library (`engines/display.shim.c`) that connects Godot to it through socket pairs. No real display or socket of
the machine is used. By default no graphics card is used either: the renderer is Godot's Compatibility renderer (OpenGL)
on Mesa's `llvmpipe`, there is no SDFGI or volumetric fog, and a heavy scene takes time. See *Drawing with the graphics
card* below.

## Godot is yours to install

LibreModular-MCP ships the description of the engine, this guide and the code around the script. It does not ship, download
or install Godot, in the same way that it does not install GIMP or Blender. Debian 13 packages Godot 3.6 only: download the
standard build (not the .NET one) of Godot 4 for Linux from [godotengine.org](https://godotengine.org/download/linux/),
check it against the published SHA-512 sums, and unzip it where you like.

The engine also needs packages of Debian:

```sh
sudo apt install bubblewrap python3 xvfb gcc libc6-dev libgl1-mesa-dri libxcursor1 libxinerama1 libxrandr2 libxi6 libfontconfig1 libxkbcommon0 libdbus-1-3
```

## Configuration

The Hub does not look for Godot. You declare the absolute path of its program, and its directory when it is not under `/usr`.

```toml
[apps.godot]
enabled = true
mode = "cli"

[apps.godot.paths]
application = "/home/alice/godot/Godot_v4.8-stable_linux.x86_64"

[security]
read_roots = ["/home/alice/godot"]
extra_write_roots = []
```

What to adapt: the two paths are yours. `get_state("godot")` says whether the program is found, and its version.

## Drawing with the graphics card

```toml
[apps.godot]
enabled = true
gpu = true
```

`gpu` is absent, and so `false`, until you write it. With it, the sandbox of each script also holds the devices of the
card (`/dev/dri`, `/dev/nvidia*`) and, read-only, the parts of `/sys` its driver reads; Godot draws with Vulkan and the
Forward+ renderer, off screen, and the first line of `stdout` is `drawn by <name of the card>`. When Godot finds no card
it can use, the script stops with that reason instead of drawing in software.

**What it costs in isolation.** A script of the model now talks to the graphics driver of the kernel: a flaw of that driver
is within its reach, which is not so in software. Open the card only when you need it. The other processes of the engine
(version, state) do not receive it. The address space of a script rises from 2 GiB to 8 GiB, because the NVIDIA driver
does not compile its programs under 4 GiB.

Measured on the machine above, with the first script of this guide: 4.6 s without the card and 5.1 s with it at
1280x720 (about 3 s of the second go to compiling shaders, which the empty home of the sandbox does not keep from one call
to the next); 10.3 s without and 5.5 s with it at 3840x2160. A 3840x2160 scene of 625 spheres with SDFGI, volumetric fog
and ambient occlusion took 10 s with the card; in software it did not finish within 30 s or ran out of the 2 GiB.

## What a script sees

| Content | Access |
|---|---|
| `/usr`, the fonts and a few files of `/etc` | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots`, the one of Godot among them | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The graphics card | None, unless `gpu = true` |
| The network, the real display and the local sockets of the machine | None |

## Writing a script

- The script starts with `extends Node` (or a subclass, such as `Node2D` or `Node3D`) and defines `func run():`. Do not
  call `quit`: the engine does, after it has saved the picture.
- Build what you want to see with `add_child`. A 3D view needs a `Camera3D` and a light. Without a `WorldEnvironment` the
  background is plain grey.
- The window is 1280x720. `get_window().size = Vector2i(width, height)` changes it, up to 3840x2160.
- `run` may `await get_tree().physics_frame` or `process_frame`. Scene time advances by exactly 1/60 s per frame,
  whatever the machine takes to draw it: a simulation does not depend on the speed of the drawing.
- `OS.get_environment("LMM_SHARED_DIR")` and `OS.get_environment("LMM_WORK_DIR")` give the two directories. There is no
  import step: read files with `Image.load_from_file` or `GLTFDocument.append_from_file`, not with `load`.
- What `run` returns, when it is not `null`, comes back as `result`.

A dozen boxes fall on a floor for three seconds, and the script says how high the highest one rests:

```gdscript
extends Node3D

func body(kind, shape, mesh, colour, place):
	var node = kind.new()
	var collision = CollisionShape3D.new()
	collision.shape = shape
	node.add_child(collision)
	var visible = MeshInstance3D.new()
	visible.mesh = mesh
	var material = StandardMaterial3D.new()
	material.albedo_color = colour
	visible.material_override = material
	node.add_child(visible)
	node.position = place
	add_child(node)
	return node

func box(size):
	var shape = BoxShape3D.new()
	shape.size = size
	var mesh = BoxMesh.new()
	mesh.size = size
	return [shape, mesh]

func run():
	var camera = Camera3D.new()
	add_child(camera)
	camera.look_at_from_position(Vector3(7, 6, 9), Vector3(0, 1, 0))
	var sun = DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-55, 35, 0)
	sun.shadow_enabled = true
	add_child(sun)
	var ground = box(Vector3(14, 0.5, 14))
	body(StaticBody3D, ground[0], ground[1], Color(0.55, 0.57, 0.6), Vector3(0, -0.25, 0))
	var crates = []
	for i in 12:
		var cube = box(Vector3.ONE)
		var colour = Color.from_hsv(i / 12.0, 0.65, 0.95)
		var place = Vector3((i % 3) - 1.0 + 0.2 * (i % 2), 1.0 + 1.3 * i, (i % 4) * 0.35 - 0.5)
		crates.append(body(RigidBody3D, cube[0], cube[1], colour, place))
	for frame in 300:
		await get_tree().physics_frame
	var highest = 0.0
	for crate in crates:
		highest = max(highest, crate.position.y)
	return {"boxes": crates.size(), "highest_centre": snapped(highest, 0.01)}
```

## Writing a scene for another application

`GLTFDocument` writes what you built to a `.glb` file that Blender and other programs open:

```gdscript
extends Node3D

func run():
	var shape = MeshInstance3D.new()
	shape.mesh = TorusMesh.new()
	add_child(shape)
	var document = GLTFDocument.new()
	var state = GLTFState.new()
	document.append_from_scene(self, state)
	return document.write_to_filesystem(state, OS.get_environment("LMM_SHARED_DIR") + "/scene.glb")
```

## The answer

`status` is `ok` when the program ends without an error **and** wrote at least one file that is not empty. `artifacts` lists
the files the call created or changed, `godot.png` first among what you look at.

`status` is `error` when the script cannot be read (a parse error, with its line in `stderr`), has no `run`, or raises a
`SCRIPT ERROR`: the first one stops the run, because Godot would otherwise go on until the time limit. The other errors of
Godot (`ERROR:`, such as a file it cannot write) do not stop it: read `stderr`. `error.traceback` is the last 16 KiB of
the standard error. The lines cited for `res://script.gd` are the lines of your script.

An `ok` answer says that a picture exists, not that it shows what you meant: look at it.

The script guard of the Hub does not apply here: the sandbox replaces it, and the audit journal records
`"guard": "isolated"`.

## State

`get_state("godot")` gives `app_version`, `usage`, `files` (the 20 latest files of the work and exchange directories) and
`state.render`: `path`, `width`, `height` and `size_bytes` of the last `godot.png`, with `changed` true when something else
replaced it.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| `RLIMIT_CPU` | The delay multiplied by the number of processors, per process |
| `RLIMIT_AS` (address space) | 2 GiB per process; 8 GiB for a script when `gpu = true` |
| `RLIMIT_NOFILE` | 256 open files |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |

## What does not work

- Without `gpu = true`, the Forward+ and Mobile renderers, and whatever only they draw.
- Sound: the audio driver is a dummy one.
- C# scripts: the engine runs the standard build and GDScript.
- Imported resources (`load` of a `.png` or a `.glb` file) and editor plugins.
- Any network access.

## When the engine answers `unavailable`

`bubblewrap` missing or older than 0.8, user namespaces forbidden by the distribution or by a container, the Hub running as
`root`, `application` not declared or not found, `/usr/bin/python3`, `/usr/bin/gcc` or `/usr/bin/Xvfb` missing, or
Windows. No script then runs.
