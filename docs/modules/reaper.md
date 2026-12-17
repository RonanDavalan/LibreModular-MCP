# REAPER engine

**Status: tried with REAPER 7.86 (the Linux x86-64 archive of its publisher, extracted by the operator on Debian 13), driven by the Hub over MCP on stdio.** An edit of a spoken sentence and a piece of music with fades, gains and effects, its render measured by the Hub and by SoX, the project saved and taken up again by a later script, the two scripts of this guide, a ten-minute render in the background, the wrong requests listed below refused with their reason, and attempts to read the token and a file of the home directory, to reach a network or a sound server and to write outside the declared directories were observed through the Hub. The measure is all that was checked: nothing was listened to. It was not tried with a licence key. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script is a Lua ReaScript, the scripting language built into REAPER. Each call starts REAPER on a virtual display inside the sandbox, with an empty project, runs the script, closes REAPER, measures every file the script rendered and only then gives it its name. A project saved by one call can be opened by a later one.

## REAPER is yours to install, and it is not free software

LibreModular-MCP ships the description of the engine, this guide and the code of the bridge. It does not ship or download REAPER. You get it from its publisher, [reaper.fm](https://www.reaper.fm/download.php), under its own licence: a 60-day evaluation, after which you need to buy a licence. The engine does nothing to get around it.

```sh
mkdir -p ~/reaper ~/reaper-lmm
tar -xf reaper786_linux_x86_64.tar.xz -C ~/reaper
sudo apt install bubblewrap python3 xvfb gcc libc6-dev libgl1-mesa-dri libgtk-3-0t64 libasound2t64
```

`~/reaper-lmm` is the settings directory of this engine. REAPER writes its settings there, among them the start of the evaluation, so keep it. If you have a licence, copy its key file, `reaper-license.rk`, from the settings directory of your own REAPER into `~/reaper-lmm`. A script of the engine can read that directory, hence the key.

**Never open your own REAPER on `~/reaper-lmm`**: a sandboxed script writes there, and a REAPER you start yourself would run, outside any sandbox, what it finds. For the same reason the engine refuses to start when the directory holds a startup script or an extension.

**Never declare `~/.config/REAPER`, the settings directory of your own REAPER**, for that reason. The engine refuses that path.

## Configuration

```toml
[apps.reaper]
enabled = true
mode = "cli"

[apps.reaper.paths]
application = "/home/alice/reaper/reaper_linux_x86_64/REAPER/reaper"
resources = "/home/alice/reaper-lmm"

[security]
read_roots = ["/home/alice/reaper/reaper_linux_x86_64/REAPER"]
extra_write_roots = ["/home/alice/reaper-lmm"]
```

Use your own home directory in place of `/home/alice`. A script cannot read or change this file. `libremodular-mcp engines` lists `reaper` as `yours` and gives these lines.

## What a script sees

The sandbox is that of the other process engines: `/usr` read only, `LMM_WORK_DIR` and `LMM_SHARED_DIR` read and write, the declared paths and the directories of `read_roots` and `extra_write_roots`, an empty home directory, no network and no sound device. The token, the configuration and the audit journal of the Hub are not visible.

To edit a file of yours, its directory must be in `read_roots`.

## The script

Besides the whole `reaper.*` API, the script receives:

- `add_audio{file=, track="audio", position=0, length=, offset=0, volume_db=0, fade_in=0, fade_out=0}`: puts an audio file on a track, in seconds, and returns the item;
- `track(name)`: the track of that name, made if needed;
- `fx(track, name)`: adds an effect and returns its index, for `reaper.TrackFX_SetParam`;
- `render(name, {start=, stop=, tail=0, sample_rate=48000, channels=2})`: renders the master mix to a 24-bit WAV file;
- `save(name)` and `open(name)`: a REAPER project (`.rpp`);
- `shared(name)`: the path of a file of the exchange directory, where a relative name is taken;
- `print`, which writes to the output, and the global `result`, the value the script returns.

The effects are those shipped with REAPER: ReaEQ, ReaComp, ReaDelay, ReaVerbate, ReaGate, ReaLimit, ReaPitch, ReaXcomp and the JS effects. No system plug-in (LV2, CLAP, VST) is scanned. Dialogs raise an error, since nobody can answer them. A function given to `reaper.defer` never runs: REAPER closes when the script ends.

With a `voice.wav` (the `espeak` engine, for instance) and a `music.wav` of at least 8 seconds (the `sox` engine) in the exchange directory:

```lua
add_audio{file="music.wav", track="music", length=6, volume_db=-6, fade_in=1, fade_out=2}
add_audio{file="voice.wav", track="voice", position=1.5}
fx("voice", "ReaComp")
render("guide-mix.wav")
save("guide-edit.rpp")
```

A later script takes the edit up again:

```lua
open("guide-edit.rpp")
local item = reaper.GetTrackMediaItem(track("music"), 0)
reaper.SetMediaItemInfo_Value(item, "D_VOL", 10 ^ (-18 / 20))
render("guide-mix-quiet-music.wav")
result = {items = reaper.CountMediaItems(0), seconds = reaper.GetProjectLength(0)}
```

The answer holds `value` (the global `result`, or a printed `LMM_RESULT: ` JSON line), `renders` (for each file `path`, `duration_s`, `sample_rate`, `bits` and, per channel, `peak_dbfs`, `rms_dbfs` and `full_scale_samples`) and `warnings`: a completely silent render, one that reaches full scale, a media file of the project that is missing.

## The state

`get_state("reaper")` gives `state.render`, `null` before the first file, then the measure of the last file produced, with `changed` true when something else replaced it; and `state.project`, the length, tracks, items and effects the last successful script left. There is no screenshot.

When the program is missing, or a path is not declared, `get_state` answers `unavailable` with the reason.

## What goes wrong

The script ends with an error, with the line of the script, for: a file that does not exist or is not audio, an offset or a length outside the file, an effect that does not exist, a render of an empty project (REAPER would show a box and wait), a project with a missing media file, a name that does not end in `.wav` or `.rpp`, the same file rendered twice, a directory that cannot be written, a dialog. REAPER itself keeps silent about most of these: with the raw `reaper.*` functions, check what they return.

## Limits

The limits of the process engines apply: 30 s of wall-clock time by default (`default_timeout_s`), 8 GiB of address space for this engine, 256 open files and 256 processes. Run a long edit with `background: true`. The measure of a long file takes time too.

Two Hubs that run this engine at the same moment share the settings directory.

## When the engine answers `unavailable`

`application` or `resources` is not declared in `[apps.reaper.paths]`, the program or the directory is not there, or `bubblewrap` is not installed or too old (version 0.8 or later). `reason` says which.
