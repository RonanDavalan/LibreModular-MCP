# Choosing what the model can touch

Some people want the model to work with LibreOffice and GIMP and nothing else. Some are afraid of what a
model would do with the other tools. One setting answers both: the Hub sends a script only to the targets
whose section in `config.toml` says `enabled = true`. Every other target is out of the model's reach: the
model does not see it listed and cannot send a script to it. This guide shows the three commands that change the setting, what
the model sees afterwards, and what the setting does not do.

## You open LibreOffice and GIMP, nothing else

Nothing is enabled after `libremodular-mcp init`, nor after the first start of the Hub. Say what you want:

```sh
libremodular-mcp apps enable gimp
libremodular-mcp apps enable libreoffice-writer
libremodular-mcp apps enable libreoffice-calc
libremodular-mcp apps list | grep -E 'enabled|targets'
```

What these commands printed on Debian 13 (the path is the one of your own configuration file):

```text
gimp: enabled in /home/alice/.config/libremodular-mcp/config.toml
A Hub that is already running keeps its earlier choice: restart your MCP client for this to take effect.
libreoffice-writer: enabled in /home/alice/.config/libremodular-mcp/config.toml
A Hub that is already running keeps its earlier choice: restart your MCP client for this to take effect.
libreoffice-calc: enabled in /home/alice/.config/libremodular-mcp/config.toml
A Hub that is already running keeps its earlier choice: restart your MCP client for this to take effect.
gimp                   enabled
libreoffice-writer     enabled
libreoffice-calc       enabled
3 of 47 targets enabled. Change one with: libremodular-mcp apps enable <name> | apps disable <name>
```

`apps list` prints every target on its own line with its state: `enabled`, `disabled`, or `enabled` with the
note `program not found on this machine` when you enabled a target whose program is not installed. Without
the filter, the 47 lines are the 47 targets of this version.

To keep the model away from a target again:

```sh
libremodular-mcp apps disable gimp
```

```text
gimp: disabled in /home/alice/.config/libremodular-mcp/config.toml
A Hub that is already running keeps its earlier choice: restart your MCP client for this to take effect.
```

Disabling a target that is already disabled changes nothing and says so (`gimp is already disabled; nothing
changed`). A name that is not a target is refused with the valid names:

```text
error: unknown application "photoshop"; valid names: gimp, krita, blender, inkscape, libreoffice-writer, ...
```

(The real message lists all 47 names.) The exit code is 1 and the file is not touched.

Enabling a target tells the Hub to route to it; it does not start the application. Start its bridge as its
guide says (`docs/modules/<name>.md`), or, for a process engine, nothing more.

## What the commands do to your file

- They read `~/.config/libremodular-mcp/config.toml`, refuse it if it is a link, belongs to someone else or
  is readable by others, and refuse it if the Hub would refuse it.
- They replace one line: the `enabled` line of the section `[apps.<name>]`. When the section has no such
  line, the line is added under the section header; when there is no section, one is added at the end.
  Every other line, comment and the order of the sections stay as they were. Before writing, the command
  reads the edited text again with the Hub's own parser and refuses to write when anything but that one
  target would change.
- They write a new file next to the old one, in mode 600 like the token, then rename it over the old one,
  so the file is never half written. When the file does not exist, they tell you to run
  `libremodular-mcp init` first.

You can still edit the file by hand; the commands read whatever you wrote.

## What the model sees

For a target you did not enable, three things hold. They were measured with the Hub of this version, on a
real session.

- `get_state("hub")` does not list it. The model sees only `gimp`, `libreoffice-writer` and
  `libreoffice-calc` in the example above.
- `execute_script` refuses a script for it with `status` `refused`, and `get_state` for it answers
  `connected: false` with a warning. Both give the reason, which says that the target is disabled and that
  the operator has not enabled it, and which targets are active:
  `target_app "python" is disabled: the operator has not enabled it; active applications: bash`.
  A name that is not a target gets the older message, `unknown or inactive target_app`.
- Nothing is sent to the application: the refusal happens in the Hub, before any connection.

## When a change takes effect

The Hub reads `config.toml` once, when it starts. A change made while it runs does not reach it: measured, a
Hub that was running when `python` was enabled still listed only `bash` and still refused `python`, and a Hub
started afterwards listed both. Your MCP client starts the Hub, so restart the client (or the session that
uses it) after `apps enable` or `apps disable`. The commands say so each time.

## What the setting does not do

- It does not limit what a script does inside a target you enabled. A script sent to GIMP is Python run by
  GIMP, with your rights; the guard of the Hub refuses the patterns it knows, not everything
  (`docs/GUIDE_LLM.md`, step 6, and the Security section of the README).
- **A script sent to an application joined by a bridge can rewrite your configuration file and enable a
  target again.** The bridge of GIMP, Krita, Blender, LibreOffice or `jack` runs with your rights, and
  `config.toml` is your file. Measured with Blender 4.3.2 and a real Hub: a script that wrote the file at its
  literal path was refused by the guard (`G-4`), and a script that built the path from `XDG_CONFIG_HOME` wrote
  a section `[apps.python]` with `enabled = true`, status `ok`. The Hub that was running did not take the
  new section into account (see above); the next Hub that started did. So a target you disabled can come
  back at your next restart if you enabled a bridged application and the model chose to do this. GIMP,
  Krita, LibreOffice and `jack` run their scripts the same way, with the same rights; only Blender was
  tried. The process engines (`python`, `bash`, `inkscape`, `ffmpeg` and the others of mode `cli`) cannot do
  it on Linux: their sandbox never shows the configuration. If the list must stay final, enable no bridged
  application, and read `apps list` again at the start of each session.
- It does not hide that a target exists: the names in the error above are the names of every target of this
  version.

## A new installation, and an installation you already have

A new installation enables nothing. The first start of the Hub, which creates the example configuration and
the token when `init` was not run, writes one line on its error output, which your client shows in its log:

```text
libremodular-mcp: first start, nothing is enabled: the model can touch no application yet. To enable one: libremodular-mcp apps enable <name> (the names: libremodular-mcp apps list); configuration: /home/alice/.config/libremodular-mcp/config.toml
```

An installation that already exists keeps its settings. The commands never run by themselves, the Hub reads
the same keys as in 0.2.1, and a configuration of 0.2.1 gives the same decisions: the test
`a_configuration_of_0_2_1_gives_the_same_decisions_after_a_round_trip` loads one, enables and disables a
target, and finds the file byte for byte as it was.
