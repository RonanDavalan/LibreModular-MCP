# Stellarium engine

**Status: tried with Stellarium 24.3 (Debian 13), driven by the Hub over MCP on stdio.** The answer to `get_state` before any script, the script
of this guide, images of 1920x1080 and 3840x2160 that were looked at, a wrong script and a wrong date, a background job, and attempts to read a
file of the home directory and to write outside the declared directories were observed through the Hub. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The Hub runs each script of Stellarium (ECMAScript) in a new Stellarium process inside a sandbox, on a virtual display (Xvfb) with software
OpenGL: no window appears on your screen. When the script ends, the Hub takes the picture and closes Stellarium.

## Configuration

```toml
[apps.stellarium]
enabled = true
```

`bubblewrap`, `python3` and the Debian packages `stellarium`, `xvfb`, `gcc`, `libc6-dev` and `libgl1-mesa-dri` must be installed
(`sudo apt install bubblewrap python3 stellarium xvfb gcc libc6-dev libgl1-mesa-dri`). `gcc` compiles the small library (`engines/display.shim.c`) that
connects Stellarium to the virtual display through socket pairs. Stellarium is installed by you and never redistributed by this project.

## What a script sees

| Content | Access |
|---|---|
| `/usr` with the application and its data | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and your display | None |

## Writing a script

The script is that of the Stellarium scripting engine (`core`, `StelMovementMgr`, `ConstellationMgr`, `LandscapeMgr`...). The picture is taken
when it ends: do not call `core.quitStellarium`.

| Need | Line |
|---|---|
| Place (longitude, latitude, altitude in metres) | `core.setObserverLocation(2.35, 48.85, 35, 0, "Paris", "Earth");` |
| Time, in UTC | `core.setDate("2026-12-21T22:00:00", "utc");` |
| Direction (altitude, azimuth; 180 is south) | `core.moveToAltAzi(35, 180, 0);` |
| Field of view in degrees | `StelMovementMgr.zoomTo(100, 0);` |
| Position of an object | `core.getObjectInfo("Sirius")` |
| A line in the answer | `core.output("text");` |
| Image size (a comment, 1920x1080 without it) | `// size: 3840x2160` |

## Example

The winter sky above Paris, looking south:

```javascript
// size: 1920x1080
core.setObserverLocation(2.35, 48.85, 35, 0, "Paris", "Earth");
core.setDate("2026-12-21T22:00:00", "utc");
ConstellationMgr.setFlagLines(true);
ConstellationMgr.setFlagLabels(true);
LandscapeMgr.setFlagAtmosphere(false);
core.moveToAltAzi(35, 180, 0);
StelMovementMgr.zoomTo(100, 0);
var sirius = core.getObjectInfo("Sirius");
core.output("Sirius altitude " + sirius.altitude.toFixed(1) + ", azimuth " + sirius.azimuth.toFixed(1));
```

The answer gives in `result` the date, the place and the coordinates that were really used. Look at the image before you say that it is right.

## The state

`get_state("stellarium")` gives `state.render`: `null` before the first image, then `path`, `width`, `height`, `size_bytes` of the last image,
with `changed` true when something else replaced it, or `error`; and `state.sky`: the date and place of that image.

## What goes wrong

After a script error Stellarium would keep running: the Hub stops it at the first one and says it. A date that is not understood would be
replaced by the present moment: it stops the run too. A place given by an unknown name, and an object name that does not exist, are ignored by
Stellarium without a word: give the place by its coordinates, and check `found` in `core.getObjectInfo`.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A background job runs for at most `background_timeout_s` (3600 s by default) instead. |
| `RLIMIT_CPU` | The seconds of the delay times the processors: the software drawing uses several threads |
| `RLIMIT_AS` (address space) | 8 GiB (a run was measured at 4 GiB of address space and 1.2 GiB of memory) per process |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 512 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub.

## What does not work inside the sandbox

- The window of Stellarium, its dialogs and its plugins (satellites, meteor showers, telescopes...).
- Online searches and updates of the catalogues: there is no network.
- Landscapes, scripts and settings of your own Stellarium: the home directory of the sandbox is empty.

## When the engine answers `unavailable`

`/usr/bin/stellarium`, `/usr/bin/Xvfb` or `/usr/bin/gcc` is missing, or `bubblewrap` is not installed or too old (version 0.8 or later).
`reason` says which.
