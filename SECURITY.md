# Security policy

## Supported versions

Only the latest release and the latest commit of the default branch are supported.

## Reporting a vulnerability

Report it privately, through the private vulnerability reporting of the repository (the
*Security* tab, then *Report a vulnerability*). Do not open a public issue for it.

A report is easier to act on with: the commit it applies to, the configuration used (never the
token), the exact script or request, and what happened compared with what should have.

## What to expect

- An acknowledgement within 7 days.
- A first assessment, saying whether the report is accepted as a vulnerability, within 30 days.
- A fix, or a reason why there will be none, communicated to the reporter before it is made
  public. The reporter is credited unless they ask not to be.

## Good-faith research

Research that follows this policy is welcome and will not be pursued: testing on your own
machine with your own token, reporting what you find, and not keeping, sharing or using
anyone's data or access beyond what is needed to show the problem. Do not run tests against
machines or accounts that are not yours.

## Scope

In scope: the Hub (`libremodular-mcp` and `libremodular-launch`) and the bridges in `bridges/`.
For example: the token reaching an output, a log or a process argument; a bridge answering
someone who does not hold the token, or listening on an address other than `127.0.0.1`; the
Hub opening a connection to anything but a local bridge; a file the Hub creates with
permissions wider than its owner's; a capture or a path escaping its directory; a script of a
process engine (`inkscape`, `python`, `bash`, `lua`, `nodejs`, `ruby`, `povray`, `openscad`,
`graphviz`, `lilypond`, `gnuplot`, `pdf`, `hydrogen`, `puredata`, `fluidsynth`, `ffmpeg`, `imagemagick`,
`sox`, `lv2`, `csound`, `abc`, `espeak`, `festival`, `piper`, `gmic`, `asymptote`, `rawtherapee`, `darktable`, `godot`, `kicad`, `ngspice`, `pymol`, `stellarium`, `prusaslicer`, `reaper`, `solidcraft`, `scribus`, `latex`, `drawio`, `dia`) that leaves its sandbox: reads or writes a file it was not
given, reaches the token, the configuration or the journal, opens a connection, or leaves a process
behind; or the text of a `pdf` script reaching the audit journal.

Not in scope:

- The applications themselves (GIMP, Krita, Blender, Inkscape, LibreOffice), the sound server, the programs the engines run, and their scripting
  interfaces. This includes the UNO port of LibreOffice, which has no authentication: the
  README lists it under *Limits*.
- A script that gets past the script guard. The guard is a safety net against accidents, not a
  sandbox, and a script of a target joined by a bridge (GIMP, Krita, Blender, LibreOffice,
  `jack`), or of Inkscape on Windows, already runs with the rights of the user.
- What a script reads or returns reaching the company that provides the model, the values of a
  PDF form included: that is how the two tools work. The README says it under *What leaves the
  machine*.
- A write or a read that the operator allows through `read_roots` or `extra_write_roots`.
- The sandbox of Chromium inside draw.io (Electron): the engine starts the program with `--no-sandbox`, because that sandbox needs a setuid helper or user namespaces, which the Hub's sandbox closes. The Hub's sandbox is what bounds the program; a diagram that leaves it is in scope.
- A flaw of the graphics driver reached by the scripts of an engine the operator gave the card (`gpu = true`).
- A script of a target joined by a bridge that rewrites `config.toml` to enable again a target the operator disabled (measured with Blender): it runs with the user's rights, and the change reaches the next Hub that starts, not the one that runs (`docs/choosing-what-the-model-can-touch.md`).
- Anything that needs the attacker to already run code as the same user: that user can read the
  token file.
