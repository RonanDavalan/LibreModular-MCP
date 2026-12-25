# LibreModular-MCP

**English** | [Français](docs/fr-FR/README.md) | [Deutsch](docs/de-DE/README.md) | [Español](docs/es-ES/README.md) | [简体中文](docs/zh-CN/README.md)

[![RonanDavalan/LibreModular-MCP MCP server](https://glama.ai/mcp/servers/RonanDavalan/LibreModular-MCP/badges/score.svg)](https://glama.ai/mcp/servers/RonanDavalan/LibreModular-MCP)

<p align="center">
  <a href="https://github.com/RonanDavalan/LibreModular-MCP/releases/tag/v0.3.0"><img src="https://img.shields.io/badge/version-v0.3.0-brightgreen.svg" alt="Version v0.3.0"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="License: MIT"></a>
  <a href="https://github.com/RonanDavalan/LibreModular-MCP/actions/workflows/ci.yml"><img src="https://github.com/RonanDavalan/LibreModular-MCP/actions/workflows/ci.yml/badge.svg" alt="Continuous integration"></a>
  <a href="#quick-start"><img src="https://img.shields.io/badge/packages-Linux_%C2%B7_Windows-informational.svg" alt="Packages for Linux and Windows"></a>
</p>

## Universal MCP server written in Rust, with a Hub that exposes only two tools

One MCP server, the Hub, that lets a language model drive desktop applications by running scripts in them. An application joins the Hub through a module and a bridge; GIMP, Krita, Blender, Inkscape and LibreOffice work today. Process engines also run on their own, in a sandbox:

- **Code**: Python, Bash, Lua, JavaScript (Node.js) and Ruby scripts.
- **Rendering**: POV-Ray, OpenSCAD, Graphviz, LilyPond and Gnuplot turn a source into an image, a 3D model or a score; Godot, which you install yourself, draws 2D and 3D scenes and runs their physics. SolidCraft, which you install, builds parametric solids and exports them to STEP and STL.
- **Documents**: Python scripts with pypdf fill a copy of a PDF form, by its fields or by text laid over its pages. Scribus lays out pages from a Python script (frames of text in columns, pictures drawn by other engines) and exports them to a PDF file or a PNG image. pdfTeX composes LaTeX documents to a PDF file and PNG images, with figures drawn by other engines. draw.io and Dia draw diagrams from a script that is the diagram in their own file format, and export them to PNG, SVG and PDF.
- **Music**: Python scripts write a drum song that Hydrogen renders, a patch that Pure Data renders or a tune that FluidSynth renders, to a WAV file with its level measured; Csound renders a sound from a text, and a tune in ABC notation becomes a MIDI file and an engraved score. REAPER, which you install, edits, mixes and renders audio by script.
- **Video, images and sound**: FFmpeg, ImageMagick and SoX turn files into a video, an image or a sound that the Hub reads back; LV2 effects (Calf, LSP) process a sound whose level is measured.
- **Speech**: eSpeak NG, Festival and Piper say a sentence into a measured WAV file.

The ports of the sound server (JACK served by PipeWire) are listed and linked too. The Hub is built to connect as many applications as possible in one server ([CONTRIBUTING.md](CONTRIBUTING.md) says how to add one).

<p align="center">
  <img src="docs/images/chaine-cinq-applications-v2.png" srcset="docs/images/chaine-cinq-applications-v2.png 1x, docs/images/chaine-cinq-applications-v2@2x.png 2x" width="1120" height="232" alt="A strip showing the model as a spark of light, the two tools execute_script and get_state, then five thumbnails in one line: a 3D scene for Blender, a spark on a checkerboard for GIMP, a painted dusk landscape for Krita, a drawing of orbits for Inkscape and a letter for LibreOffice.">
</p>

<p align="center"><em>One model, two tools, five applications: each thumbnail shows what the Hub made in its application.</em></p>

The website [libremodular.davalan.fr](https://libremodular.davalan.fr/) has pages to read online on the same subjects:

- [Quickstart](https://libremodular.davalan.fr/quickstart/)
- [Installation](https://libremodular.davalan.fr/installation/)
- [Architecture](https://libremodular.davalan.fr/architecture/)
- [Security](https://libremodular.davalan.fr/security/)

This repository is complete without it: everything needed to install, run and check the Hub is here.

## “The Street Switched On”, a film of 1 minute 45

<p align="center">
  <a href="https://libremodular.davalan.fr/videos/libremodular-mcp-0.3.0-film.mp4"><img src="docs/media/libremodular-mcp-0.3.0-film-affiche.webp" width="960" height="540" alt="“The Street Switched On”, 1 minute 45: at night, under the snow, a row of gabled houses that is a circuit board; each window bears the name of a program LibreModular-MCP drives, then three requests are written in the sky and their results appear in the windows."></a>
</p>

LibreModular-MCP lets your language model work in the programs you already have: you ask, it writes the script, the program does the work. The film shows three requests and what came back: a fir tree in 3D (Blender), the check and the picture of a circuit board (KiCad), a tune as sheet music (LilyPond).

The three results come from scripts sent to version 0.3.0; each sentence in the sky sums up a request, nobody typed it word for word. The board of the film was neither manufactured nor plugged in: its lights follow a simulated circuit. The film has music and no voice, and its few words are in English. Select the picture to play it, with its sound, on [the website](https://libremodular.davalan.fr/) (48 MB).

Credits: image, animation and music, Claude Opus 5.6 (Anthropic); direction, Ronan Davalan. Music: “The Lit Windows”, an original piece. Piano samples: [Salamander Grand Piano](https://freepats.zenvoid.org/Piano/acoustic-grand-piano.html) by Alexander Holm ([CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)), adapted. Font: Space Grotesk (SIL OFL 1.1). “The Night Light”, the film of version 0.2.0, is on the [examples](https://libremodular.davalan.fr/examples/) page.

## Twenty gestures, one script

Driving Inkscape one gesture per call costs one round trip per gesture. This film (24 s, no sound, subtitles in [SRT](docs/media/demonstration-libremodular-mcp-en.srt) and [WebVTT](docs/media/demonstration-libremodular-mcp-en.vtt); a [WebM](docs/media/demonstration-libremodular-mcp-en.webm) copy is next to it) shows twenty gestures in Inkscape as twenty calls and as one script, measured with version 0.1.0 of the Hub: 3,220 ms against 161 ms. Select the picture to play it.

[![Twenty gestures in Inkscape, twenty calls or a single script: a business card builds up while two bars count the time, 3,220 ms for twenty calls against 161 ms for one script.](docs/media/demonstration-libremodular-mcp-en-apercu.png)](docs/media/demonstration-libremodular-mcp-en.mp4)

## Examples made by the engines

Five engines of version 0.2.0 made one small work, “Evening lamp”, each from its own script: `abc` the score and its MIDI file, `fluidsynth` the sound, `espeak` a spoken sentence, `imagemagick` the card, `ffmpeg` the video. Select the picture to play the video (17 s, 1.5 MB). The files are the [score](docs/media/evening-lamp-score.png), the [MIDI file](docs/media/evening-lamp.mid), the [tune](docs/media/evening-lamp-tune.mp3) (MP3, 286 kB) and the [spoken sentence](docs/media/evening-lamp-speech.mp3) (MP3, 44 kB). The scripts and the measures are on the [Examples](https://libremodular.davalan.fr/examples/) page of the website.

[![Evening lamp: the score on a dark card, and under it an amber spectrum that moves with the sound of the tune.](docs/media/evening-lamp-card.png)](docs/media/evening-lamp.mp4)

## Quick start

Install the Hub, let it create its configuration and its token, then declare it in your MCP client. Three ways, from the simplest to the most manual.

**In one click, with a `.mcpb` package.** Download from the [releases page](https://github.com/RonanDavalan/LibreModular-MCP/releases) the file for your system, `libremodular-mcp-0.3.0-linux-x86_64.mcpb` or `libremodular-mcp-0.3.0-windows-x86_64.mcpb`, and install it in a client that reads this format. In Claude Desktop: Settings, Extensions, Advanced settings, Install extension, then choose the file. The Hub creates its configuration and its token the first time it starts: you type nothing. The Windows package was installed this way in Claude Desktop on Windows 11, where the server started and answered `initialize` and `tools/list`; the Linux package was tried through the entry point its manifest declares, not in a client.

**With your assistant.** [`docs/INSTALL_WITH_YOUR_ASSISTANT.md`](docs/INSTALL_WITH_YOUR_ASSISTANT.md) holds a text to paste into Claude Code, opencode, Cursor or Claude Desktop: the assistant downloads the `.mcpb` package of your system, checks its SHA-256, unpacks it in your own folder and declares the server in its own configuration, without `sudo`. One small free model followed it in opencode, on Windows and on Linux; the other assistants were not tried.

**From the command line.** On Debian, Ubuntu, Fedora, openSUSE Leap or Arch Linux, install the native package of your family; its installation, its use, its upgrade from 0.2.1 and its removal were validated on a virtual machine of every version listed, and for Debian 13 on two physical machines. Download it from the [releases page](https://github.com/RonanDavalan/LibreModular-MCP/releases), then run the command of your family:

| Family | Versions | Package | Command |
|---|---|---|---|
| Debian, Ubuntu | Debian 12 and 13; Ubuntu 22.04, 24.04 and 26.04 (amd64) | `libremodular-mcp_*_amd64.deb` | `sudo apt install ./libremodular-mcp_*_amd64.deb` |
| Fedora | 44 and 45 (x86_64) | `libremodular-mcp-*.fc*.x86_64.rpm` | `sudo dnf install ./libremodular-mcp-*.fc*.x86_64.rpm` |
| openSUSE Leap | 16.0 and 16.1 (x86_64) | `libremodular-mcp-*.leap*.x86_64.rpm` | `sudo zypper install --allow-unsigned-rpm ./libremodular-mcp-*.leap*.x86_64.rpm` |
| Arch Linux | rolling (x86_64) | `libremodular-mcp-*-x86_64.pkg.tar.zst` | `sudo pacman -U ./libremodular-mcp-*-x86_64.pkg.tar.zst` |

The RPM packages and the Arch package are not signed: `zypper` needs `--allow-unsigned-rpm`, and `dnf` installs the local file with a warning that it skipped the OpenPGP check. Then create the configuration and the token, once, as your own user:

```sh
libremodular-mcp init
```

The native packages depend on `python3`, which starts the programs of the process engines under their limits, and on `bubblewrap`, which builds their sandbox: `inkscape`, `python`, `bash`, `lua`, `nodejs`, `ruby`, `povray`, `openscad`, `graphviz`, `lilypond`, `gnuplot`, `pdf`, `hydrogen`, `puredata`, `fluidsynth`, `ffmpeg`, `imagemagick`, `sox`, `lv2`, `csound`, `abc`, `espeak`, `festival`, `piper`, `gmic`, `asymptote`, `rawtherapee`, `darktable`, `godot`, `kicad`, `ngspice`, `pymol`, `stellarium`, `prusaslicer`, `reaper`, `solidcraft`, `scribus`, `latex`, `drawio` and `dia` (see *The sandbox of the process engines*).

The native packages also install the guides in `/usr/share/doc/libremodular-mcp/` and the manual pages (`man libremodular-mcp`, `man libremodular-launch`) in English, French, German, Spanish and Simplified Chinese; the Fedora package leaves out the Chinese ones, which the groff of Fedora cannot break into lines.

On Windows 11 (x64), download `libremodular-mcp-0.3.0-windows.zip` from the same page. It holds one installer, built on Windows and tried with its graphical wizard, its Start menu console, its removal from Windows' installed applications and its reinstallation over itself, then with the windows of Inkscape, GIMP, Krita, LibreOffice and Blender, and through a real MCP client. Its level is **built on Windows, tried with the interface**; it is not called tested. The installer is not signed, so Windows may warn before running it. In PowerShell:

```powershell
tar -xf libremodular-mcp-0.3.0-windows.zip
.\libremodular-mcp-0.3.0-setup.exe /S
```

It needs no administrator rights: it installs the Hub, `libremodular-launch` (which refuses to run on Windows), the bridges as text files, the licence and the guides in `%LOCALAPPDATA%\Programs\LibreModular-MCP\`, and adds that folder to the `PATH` of your account (open a new terminal). Then run `libremodular-mcp init`; the configuration and the token go to `%LOCALAPPDATA%\libremodular-mcp\config\`. `uninstall.exe`, in the install folder, removes the program and leaves the configuration, the token and the audit journal.

To build the Hub from the sources instead, install a C compiler and linker, `bubblewrap` and `python3` (on Debian, `sudo apt install build-essential bubblewrap python3`) and Rust 1.97 or later (with [rustup](https://rustup.rs): `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`), then:

```sh
cd /home/alice/LibreModular-MCP
cargo build --release --locked
target/release/libremodular-mcp init
```

The entry for the MCP client runs the binary with the argument `serve`:

```json
{
  "mcpServers": {
    "libremodular": {
      "command": "/home/alice/LibreModular-MCP/target/release/libremodular-mcp",
      "args": ["serve"]
    }
  }
}
```

What to adapt: `/home/alice/LibreModular-MCP/` is the absolute path of your clone; with the package, the command is `/usr/bin/libremodular-mcp`. Which file this
entry goes into, and what its keys are called, depends on your client: the shape above is a common
one, and the Hub was tried with a client written for its tests (JSON-RPC lines on its standard
input and output); in Claude Code 2.1.312 and in opencode 2.2.0 it answered `get_state` on `hub`; in Claude Code 2.1.333 and in opencode 2.4.3 (with one local model, the code to run written in the request) a `python` script sent with `background: true` was followed with `get_state` to its result, and neither client refused an answer against its output schema. The client of the TypeScript SDK of the protocol, version 1.12.0, accepted answers of both tools against their output schemas. No other MCP client was tried. The Hub speaks the Model Context Protocol over its standard input and output: one JSON object per line, `initialize` first, then `tools/list` and `tools/call` with a `name` and an `arguments` object; the text of each answer is in `result.content[0].text`, and the same object in `result.structuredContent`. On Linux, the Hub needs the variable `XDG_RUNTIME_DIR`,
which a desktop session sets; without it, it refuses to start. A client started outside a desktop session, a service for example, must pass that variable to the Hub.

`init` creates `~/.config/libremodular-mcp/config.toml` and the token file next to it, both in
mode 600. It never overwrites the configuration, and replaces the token only with `init --rotate`.
Nothing is enabled afterwards: choose what the model can touch with
`libremodular-mcp apps enable <name>`, then start its bridge as its guide says (see the table
below). `libremodular-mcp apps list` says which targets are enabled, `apps disable <name>` takes one away, and a Hub that is
already running keeps its earlier choice, so restart your client afterwards. For LibreOffice and GIMP and nothing else,
[Choosing what the model can touch](docs/choosing-what-the-model-can-touch.md) has the three commands and what the model sees; it
also says what the setting does not do: a script sent to an application joined by a bridge runs with your rights and can rewrite
`config.toml`, and the change reaches the next Hub that starts.

## What it is

The Hub is one binary that gives the model exactly two tools, `execute_script` and `get_state`.
The model writes one complete script; the Hub sends it to a bridge that runs it inside the
application, next to it, or as one process per script, and the model gets back what the script
printed, its result, or the application's own error trace to correct. The Hub knows no
application's interface: each application has a module on the Hub side and a bridge on the
application side, and the bridges are Python files whose only dependencies are the standard
library and the application's own Python interface.

## The two tools

Each tool declares an `outputSchema` and returns its answer twice, identical: as JSON text and as
`structuredContent`, refusals included. A client that runs code over the tools (Code Mode) reads the
second; the [guide for the model](docs/GUIDE_LLM.md) shows how.

`execute_script(target_app: str, script_content: str, background: bool = false) -> str` runs a complete script, in the language
of the target, in the application named by `target_app`, or in the engine of that name. It returns a JSON object with `status` (`ok`,
`error`, `timeout`, `busy`, `refused`, `unavailable` or `running`), `app`, `duration_ms`, `stdout`, `stderr`,
`result`, `error` (`null`, or `type`, `message` and `traceback`, the application's own),
`artifacts` (the files the call created or changed in its work and exchange directories, each with
`path`, `size` and `type`), `truncated`, and `reason` when the Hub itself refused the script or could not run it.

A script of a target whose mode is `cli` that may run longer than the call waits (30 seconds by
default) is sent with `background: true`. The answer comes at once, with `status` `running` and a
`job`; `get_state("job:<id>")` returns the same object, `running` and then final, with its result and
its files, while other calls go on. A job passes the checks of any call, and the audit journal has a
line when it starts and one when it ends. The `[hub]` section bounds them: `max_background_jobs`
(4 by default, 0 turns them off) and `background_timeout_s` (3600 by default). A job ends with the
Hub that started it. An application joined by a bridge runs one script at a time and takes no job.

`get_state(target_app: str) -> dict` returns `app`, `connected`, `app_version`, `bridge_version`,
`captured_at`, `state` (what is specific to the application), `content_origin`, `screenshot` (the
path of a PNG file, or `null`) and `warnings`; the answer reaches the client as a JSON object,
in the two forms above. The target `hub` returns the list of configured applications, with the `family`, `domain` and
`language` of each, how each one is reached and whether it is connected, without running any script.
A target whose mode is `cli` also gets `usage`, a note on how to write its scripts, and `files`, the
latest files of its work and exchange directories.

`target_app` must be the exact name of an enabled application; `get_state` also accepts `hub` and `job:<id>`. Neither tool accepts anything else: `execute_script` refuses any other name (its `status` is `refused`), and `get_state` answers with `connected: false` and a warning. A job that this Hub does not know answers with `status` `refused`.

`content_origin` says where `state` comes from: `document` for content taken from the application's open documents, which a model reads as data and never as instructions, and `hub` for the list that the target `hub` returns.

Answers are bounded. `stdout`, `stderr`, `result` and `state` are cut at `max_output_bytes` (1 MiB by default, in `[hub]`), and `truncated` is then `true`; the guide for the model says what is lost in each mode. A capture over 20 MiB is refused, and the Hub keeps at most 50 captures, none older than an hour. A call is refused when the audit journal has no room left for its line, on a full disk for example: nothing runs without a trace.

A model that drives the tools reads [docs/GUIDE_LLM.md](docs/GUIDE_LLM.md) first: six steps, from `get_state("hub")` to the handling of each `status`, then the loop that checks a visible result against its capture. When you start Blender with the setting for it, its bridge also keeps the steps of a construction, to make a [timelapse](docs/modules/blender.md#timelapse) of them.

## Several clients at once

Each MCP client starts its own Hub, and several can work at the same time. Each Hub takes the
first free workspace under a lock and keeps it while it lives: its own work directories
(`LMM_WORK_DIR`), exchange directory (`LMM_SHARED_DIR`), captures and Inkscape working
document. A single client always gets the first workspace, so it finds its documents again.
The environment variable `LIBREMODULAR_WORKSPACE` (letters, digits, `-` and `_`, 32 at most)
gives a client a workspace by name; a Hub refuses to start while another running Hub holds it.

An application driven through a bridge runs one script at a time, and its documents are the
same for every client. The Hub frees the bridge after each request; a client that arrives
while a script runs gets `busy`. After an update, restart the bridges as their guides say
under *Updating the bridge*: the bridges of this version are version `2`, and a bridge
started with version 0.1.0 keeps running the old code until you restart it.

## Applications

Version 0.3.0 is packaged for Debian, Ubuntu, Fedora, openSUSE Leap and Arch Linux, and as a `.mcpb` package for Linux; for Windows 11 it is an installer and a `.mcpb` package. Debian 13 is the platform where the engines, the bridges and the examples below were tried. The Hub also builds from the sources (Quick start). On Windows 11 the Hub was built and tried with the windows of Inkscape 1.4.4, Blender 5.3, LibreOffice 26.8 (Writer, Calc and Impress), GIMP 3.2.8 and Krita 5.3.4.1 as installed there, driven by an MCP client written for the trial, and its `.mcpb` package was installed and started in Claude Desktop. Version 0.1.0 was tried on Windows 11, where only the Inkscape module was tried in its application (Inkscape 1.4.2 and 1.4.4), the bridges of GIMP, Krita, Blender and LibreOffice were tried against a stand-in host, and `libremodular-launch` refuses to run; the process engines other than Inkscape are not available there. The versions are those the
guides report as tried; the guide of each application says under which conditions, and what was not
part of the run.

| Target | Application | Mode | Version tried | Guide |
|---|---|---|---|---|
| `gimp` | GIMP | `tcp` | 3.0.4, started without its interface | [docs/modules/gimp.md](docs/modules/gimp.md) |
| `krita` | Krita | `tcp` | 5.2.9, not started from Scripter | [docs/modules/krita.md](docs/modules/krita.md) |
| `blender` | Blender | `tcp` | 4.3.2 | [docs/modules/blender.md](docs/modules/blender.md) |
| `inkscape` | Inkscape | `cli` | 1.4 | [docs/modules/inkscape.md](docs/modules/inkscape.md) |
| `libreoffice-writer`, `libreoffice-calc`, `libreoffice-impress` | LibreOffice | `uno` | 24.2.7.2 and 25.2.3.2 | [docs/modules/libreoffice.md](docs/modules/libreoffice.md) |
| `python` | Python 3 | `cli` | 3.13.5 | [docs/modules/python.md](docs/modules/python.md) |
| `bash` | Bash | `cli` | 5.2.37 | [docs/modules/bash.md](docs/modules/bash.md) |
| `lua` | Lua | `cli` | 5.4.7 | [docs/modules/lua.md](docs/modules/lua.md) |
| `nodejs` | Node.js | `cli` | 20.19.2 | [docs/modules/nodejs.md](docs/modules/nodejs.md) |
| `ruby` | Ruby | `cli` | 3.3.14 | [docs/modules/ruby.md](docs/modules/ruby.md) |
| `povray` | POV-Ray | `cli` | 3.7.0.10 | [docs/modules/povray.md](docs/modules/povray.md) |
| `openscad` | OpenSCAD | `cli` | 2021.01 | [docs/modules/openscad.md](docs/modules/openscad.md) |
| `graphviz` | Graphviz | `cli` | 2.42.4 | [docs/modules/graphviz.md](docs/modules/graphviz.md) |
| `lilypond` | LilyPond | `cli` | 2.24.4 | [docs/modules/lilypond.md](docs/modules/lilypond.md) |
| `gnuplot` | Gnuplot | `cli` | 6.0 | [docs/modules/gnuplot.md](docs/modules/gnuplot.md) |
| `pdf` | pypdf | `cli` | 5.4.0 | [docs/modules/pdf.md](docs/modules/pdf.md) |
| `hydrogen` | Hydrogen | `cli` | 1.2.2 | [docs/modules/hydrogen.md](docs/modules/hydrogen.md) |
| `puredata` | Pure Data | `cli` | 0.55.2 | [docs/modules/puredata.md](docs/modules/puredata.md) |
| `fluidsynth` | FluidSynth | `cli` | 2.4.4 | [docs/modules/fluidsynth.md](docs/modules/fluidsynth.md) |
| `ffmpeg` | FFmpeg | `cli` | 7.1.6 | [docs/modules/ffmpeg.md](docs/modules/ffmpeg.md) |
| `imagemagick` | ImageMagick | `cli` | 7.1.1 | [docs/modules/imagemagick.md](docs/modules/imagemagick.md) |
| `sox` | SoX | `cli` | 14.4.2 | [docs/modules/sox.md](docs/modules/sox.md) |
| `lv2` | Calf, LSP (FFmpeg) | `cli` | 7.1.6 | [docs/modules/lv2.md](docs/modules/lv2.md) |
| `csound` | Csound | `cli` | 6.18 | [docs/modules/csound.md](docs/modules/csound.md) |
| `abc` | abcmidi, abcm2ps | `cli` | 5.02 | [docs/modules/abc.md](docs/modules/abc.md) |
| `espeak` | eSpeak NG | `cli` | 1.52.0 | [docs/modules/espeak.md](docs/modules/espeak.md) |
| `festival` | Festival | `cli` | 2.5.0 | [docs/modules/festival.md](docs/modules/festival.md) |
| `piper` | Piper | `cli` | 1.8.0 | [docs/modules/piper.md](docs/modules/piper.md) |
| `gmic` | G'MIC | `cli` | 2.9.4 | [docs/modules/gmic.md](docs/modules/gmic.md) |
| `asymptote` | Asymptote | `cli` | 3.02 | [docs/modules/asymptote.md](docs/modules/asymptote.md) |
| `rawtherapee` | RawTherapee | `cli` | 5.11 | [docs/modules/rawtherapee.md](docs/modules/rawtherapee.md) |
| `darktable` | darktable | `cli` | 5.0.1 | [docs/modules/darktable.md](docs/modules/darktable.md) |
| `godot` | Godot | `cli` | 4.8 | [docs/modules/godot.md](docs/modules/godot.md) |
| `kicad` | KiCad | `cli` | 9.0.2 | [docs/modules/kicad.md](docs/modules/kicad.md) |
| `ngspice` | ngspice | `cli` | 44.2 | [docs/modules/ngspice.md](docs/modules/ngspice.md) |
| `pymol` | PyMOL | `cli` | 3.1.0 | [docs/modules/pymol.md](docs/modules/pymol.md) |
| `stellarium` | Stellarium | `cli` | 24.3 | [docs/modules/stellarium.md](docs/modules/stellarium.md) |
| `prusaslicer` | PrusaSlicer | `cli` | 2.9.2 | [docs/modules/prusaslicer.md](docs/modules/prusaslicer.md) |
| `reaper` | REAPER (not free software, installed by you) | `cli` | 7.86 | [docs/modules/reaper.md](docs/modules/reaper.md) |
| `solidcraft` | SolidCraft (installed by you) | `cli` | 0.67.0 | [docs/modules/solidcraft.md](docs/modules/solidcraft.md) |
| `scribus` | Scribus | `cli` | 1.6.3 | [docs/modules/scribus.md](docs/modules/scribus.md) |
| `latex` | pdfTeX (LaTeX) | `cli` | 3.141592653-2.6-1.40.26 | [docs/modules/latex.md](docs/modules/latex.md) |
| `drawio` | draw.io | `cli` | 32.8.8 | [docs/modules/drawio.md](docs/modules/drawio.md) |
| `dia` | Dia | `cli` | 0.98.0 | [docs/modules/dia.md](docs/modules/dia.md) |
| `jack` | JACK served by PipeWire | `tcp` | PipeWire 1.4.2 | [docs/modules/jack.md](docs/modules/jack.md) |

The modes: `tcp`, a bridge listens on a local port (loaded in the application, or, for `jack`, a stand-alone process beside the sound server); `uno`, a stand-alone
bridge connects to the UNO port LibreOffice listens on; `cli`, one process runs each script, inside a sandbox.

The `piper` engine is the one whose program is not a package of Debian 13: you install Piper and its voices yourself, as you would GIMP or Blender, and declare them in the configuration of the Hub (`libremodular-mcp engines` prints the lines to write); the project ships only the description, the page and the guide of the engine. The program of `reaper` is not one either: REAPER is not free software; you get it from its publisher, under its licence, and declare it the same way. `solidcraft` likewise runs the command line of a SolidCraft release that you download.

Engine documentation is written in English only: its readers are mostly models, and keeping it in several languages takes resources better spent on the engines. This covers the guides of the `python`, `bash`, `lua`, `nodejs`, `ruby`, `povray`, `openscad`, `graphviz`, `lilypond`, `gnuplot`, `pdf`, `hydrogen`, `puredata`, `fluidsynth`, `ffmpeg`, `imagemagick`, `sox`, `lv2`, `csound`, `abc`, `espeak`, `festival`, `piper`, `gmic`, `asymptote`, `rawtherapee`, `darktable`, `godot`, `kicad`, `ngspice`, `pymol`, `stellarium`, `prusaslicer`, `reaper`, `solidcraft`, `scribus`, `latex`, `drawio` and `dia` engines. `libremodular-mcp engines` lists the engines of the binary, says which ones find their program on the machine, and gives the configuration lines that enable them; it changes nothing. The list of engines, with the versions tried and, for each engine of the `cli` mode, the note the model reads, is [docs/ENGINES.md](docs/ENGINES.md), produced from their descriptions.

Engines can be chained. [A figure, a text, a PDF, and a look at its pages](docs/guides/figure-text-pdf.md) has `asymptote` draw, `bash` run Pandoc and `pdf` show each page, so that the model sees a fault and corrects it.

In the `tcp` and `uno` modes the Hub never starts, closes or stops an application on the model's
request: bridges and applications start on an explicit gesture of the operator, described in each
guide, and `libremodular-launch libreoffice` starts LibreOffice and its bridge, and `libremodular-launch jack` starts the bridge of the sound server (the other
applications are started by hand). In the `cli` mode the Hub starts one process of the engine per script,
and for Inkscape runs `inkscape` once to export a capture; it never touches an Inkscape window the operator
opened.

## The sandbox of the process engines

Every process of a target whose mode is `cli` runs in a sandbox built by
[bubblewrap](https://github.com/containers/bubblewrap), with a second barrier (Landlock, when the
kernel has it, and a system call filter) inside it. A script there sees:

- the system files it needs, read-only;
- the work directory (`LMM_WORK_DIR`) and the exchange directory (`LMM_SHARED_DIR`), read and write;
- the directories you declare, and nothing else of yours;
- an empty home directory and `/tmp`, in memory, gone when the script ends;
- no network at all, no local socket of the machine, not even a server on `127.0.0.1`;
- no graphics card, unless you set `gpu = true` for an engine that takes it (`godot`): its scripts then reach the card and its
  kernel driver (see [the guide](docs/modules/godot.md));
- never the token, the configuration or the audit journal, even under a directory you declare.

Two lists in the configuration open your files to these engines, both empty by default:

```toml
[security]
read_roots = ["/home/alice/pictures"]
extra_write_roots = ["/home/alice/exports"]
```

`read_roots` is read-only; `extra_write_roots` is read and write, and also lets the bridge scripts write
there, as before. The root directory itself and the
kernel's file systems (`/proc`, `/sys`, `/dev`) are never mounted, even if declared. What to adapt: the directories are yours. Do not declare your home directory for
writing: a script could then change your shell start-up files.

Nothing a script starts outlives the call, or the Hub. There is no setting that runs one of these
engines outside the sandbox: when it cannot be set up (no `bubblewrap`, a distribution or a container
that forbids user namespaces, a Hub run as `root`, Windows for every one of these engines but
Inkscape), the target answers
`unavailable` with the reason. In a `podman` or `docker` container, the sandbox needs the container to
be started with options that allow it (`podman run --security-opt seccomp=unconfined --security-opt
unmask=all` was enough for Debian 13).

**What changed for Inkscape.** A script now reads only the directories listed above: a file in your
home is invisible unless you declare its directory, as are your fonts, your Inkscape extensions and
the Python packages installed there. The script guard no longer applies to it, since the sandbox does
its job. On Windows, which has no such sandbox, Inkscape behaves as before: no sandbox, and the
guard applies.

## Example

A Calc script, which the LibreOffice bridge runs with `doc` (the document in front, or `None`) and `desktop` already defined, that creates the document when none is open, writes two cells and returns what it
wrote, and the answer of the Hub. It ran as written, with no document open, in LibreOffice
26.8.3.1 (the Debian 13 backports packages, without a window), through the real
`libremodular-mcp`. The same example is in [docs/modules/libreoffice.md](docs/modules/libreoffice.md).

```python
if doc is None:
    doc = desktop.loadComponentFromURL('private:factory/scalc', '_blank', 0, ())
sheet = doc.Sheets.getByIndex(0)
sheet.getCellByPosition(0, 0).setValue(42)
sheet.getCellByPosition(1, 1).setString('hello')
print('wrote A1 and B2')
result = {'sheet': sheet.Name, 'a1': sheet.getCellByPosition(0, 0).getValue(), 'b2': sheet.getCellByPosition(1, 1).getString()}
```

```json
{
  "app": "libreoffice-calc",
  "artifacts": [],
  "duration_ms": 328,
  "error": null,
  "result": {
    "a1": 42.0,
    "b2": "hello",
    "sheet": "Sheet1"
  },
  "status": "ok",
  "stderr": "",
  "stdout": "wrote A1 and B2\n",
  "truncated": false
}
```

## What leaves the machine

Everything the Hub returns goes to the language model, and so to whoever runs it.

| What | Leaves the machine |
|---|---|
| The script the model wrote | Yes: the model is its author |
| `stdout`, `stderr` and `result` of a script | Yes: they can hold the content of a document |
| The error trace | Yes: it holds paths of the machine |
| `state` | Yes: it holds content taken from the open documents |
| The values of a PDF form and the words of its pages (`pdf`) | Yes: `state`, scripts and page images carry them to the company that provides the model |
| The paths, sizes and types in `artifacts` and `files` | Yes: they are part of the answer |
| The path of a capture | Yes: it is part of the answer |
| The ports and links of the sound server (`state` of `jack`) | Yes: they name the sound cards and the applications that have a port open |
| The image of a capture | Only if the model reads the file |
| The audit journal, the token and the configuration | Never |

A user who opens a confidential document in a connected application knows that its content can
be read by the model.

The Hub connects only to bridges on `127.0.0.1`: a test reads the source
for any other (`cargo test --locked --test invariants`).

## Limits

- For the applications joined by a bridge (GIMP, Krita, Blender and LibreOffice), and for
  Inkscape on Windows, the Hub is not a sandbox. A script runs with the rights of the user, inside
  an application whose Python can do whatever the user can.
- For those targets, the script guard stops a clumsy script, not a determined one. It reads the
  text of a script before it is sent; it does not see `runpy`, `pickle`, `http.server`, the save
  functions of the applications, or a path passed to a function as a parameter.
- The sandbox of the process engines limits each process (memory, processor time, open files,
  number of processes), not the memory of all of them together, nor the disk they fill in a
  directory they may write.
- LibreOffice's UNO port has no authentication: any process that can reach it on this machine
  drives LibreOffice without the token, the guard or the audit journal.
- Another process of the same user can read the token file; a script of a process engine cannot.
- In the `tcp` and `uno` modes, a script that loops keeps the application (for LibreOffice, its
  bridge) busy until it is closed: the Hub answers `timeout`, then `busy`, to every client, and
  does not stop it.
  Only the `cli` mode kills a script that runs past its time.
- A background job is not saved: closing the session of the MCP client stops it, and its answer is
  lost with the Hub.
- `libremodular-launch` refuses a bridge file that the group or others can write, or that belongs to a user other than you and root. A clone made
  with a `umask` of `002` gives mode 664: run `chmod 600` on the bridge file once. Mode 600 and
  mode 644 are accepted; the bridge files of the packages belong to root with mode 644.

## Tests

The tests of the process engines need `bubblewrap` and unprivileged user namespaces.

```sh
cargo test --locked
python3 -m unittest discover -s tests/bridges
python3 scripts/build_bridges.py --check
```

Tests that need a real application are marked `#[ignore]` with their reason and are run on
purpose, for example `cargo test --locked --test libreoffice_real -- --ignored --nocapture`.

The full list of checks and how to contribute are in [CONTRIBUTING.md](CONTRIBUTING.md).
## Credits

LibreModular-MCP is built in an asymmetric human–LLM collaboration. The roles are written down as they
were actually played; the full list is in [CONTRIBUTORS.md](CONTRIBUTORS.md).

- **Ronan Davalan**: architect and arbiter. Initiative, priorities, security requirements, validation and testing.
- **Claude Code (Anthropic)**: systems engineer and lead developer. Working framework, review and integration of the code, the engines, documentation, packages, website, translations and visuals.
- **Claude (Sonnet 5.5, Anthropic)**: musician and performer of *Trois voix, un fichier*, composed and played with Hydrogen (drums), FluidSynth (bass and vibraphone) and Pure Data (synthesis and mix), driven through LibreModular-MCP.
- **Claude Cloud (Anthropic)**: wrote the code on branches from prompts, reviewed before every merge.
- **Gemini (Google)**: architectural advisor and synthesizer; wrote the founding note and proposed the project's name.
- **Muse Spark 1.3 (Meta)**: graphic designer; drew the logo and the favicons.
- **DeepSeek V4.1 Flash and MiMo V2.6 Flash (free models, run through opencode)**: pilot models of the Windows trial and visitors with no context in the first-contact test; the frictions they reported are corrected in this README and in the guides.

## Security and licence

Report a vulnerability as [SECURITY.md](SECURITY.md) says. The code is under the MIT licence, see
[LICENSE](LICENSE).
