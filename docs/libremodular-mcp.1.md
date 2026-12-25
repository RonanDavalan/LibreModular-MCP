---
title: LIBREMODULAR-MCP
section: 1
header: LibreModular-MCP
---

# NAME

libremodular-mcp - MCP server that lets a language model drive desktop applications by running scripts in them

# SYNOPSIS

**libremodular-mcp** [**serve**]

**libremodular-mcp init** [**--rotate**]

**libremodular-mcp engines**

**libremodular-mcp apps** {**list**|**enable** _name_|**disable** _name_}

**libremodular-mcp** {**-h**|**--help**|**-V**|**--version**}

# DESCRIPTION

**libremodular-mcp** is the Hub: one binary that speaks the Model Context Protocol on its standard input and standard output, and gives the model two tools, **execute_script** and **get_state**. The
Hub sends a script to the bridge of the application named by *target_app*, or runs it as one process of the engine of that name, and returns what the script printed, its result, or the application's own error trace. A bridge is a Python file
that runs inside the application or next to it; the Hub starts none of them, apart from the LibreOffice bridge that **libremodular-launch**(1) starts on request.

Every process of the engines (the targets whose mode is **cli**: **inkscape**, **python**, **bash**, **lua**, **nodejs**, **ruby**, **povray**, **openscad**, **graphviz**, **lilypond**, **gnuplot**, **pdf**, **hydrogen**, **puredata**, **fluidsynth**, **ffmpeg**, **imagemagick**, **sox**, **lv2**, **csound**, **abc**, **espeak**, **festival**, **piper**, **gmic**, **asymptote**, **rawtherapee**, **darktable**, **godot**, **kicad**, **ngspice**, **pymol**, **stellarium**, **prusaslicer**, **reaper**, **solidcraft**, **scribus**, **latex**, **drawio** and **dia**) runs in a sandbox made by **bwrap**(1), version 0.8 or later: it sees the system files it needs, its work and exchange directories and the directories of **read_roots** (read) and **extra_write_roots** (read and write) of the configuration; it has no network and an empty home directory; the token, the configuration and the audit journal are never shown to it. When the sandbox cannot be set up, the target answers **unavailable** with the reason. On Windows, which has no such sandbox, **inkscape** runs without it and the other engines are unavailable.

A script of a target whose mode is **cli** that may run longer than **default_timeout_s** is sent with **background** set to true: **execute_script** answers at once with the status **running** and a **job**, and **get_state** with the target **job:**_id_ returns the same object, still running, then final. A job passes the checks of any other call, runs for at most **background_timeout_s**, ends with the Hub, and writes one line in the audit journal when it starts and one when it ends, both with the key **job**. The answers of the 32 latest finished jobs are kept in memory. An application joined by a bridge runs one script at a time and refuses a job.

An MCP client starts the Hub with the argument **serve**. No application is enabled until you ask for it with **apps enable**, or set **enabled = true** for it in the configuration file; a target that is not enabled is not listed to the model and its scripts are refused.

# COMMANDS

**serve**
:   Serve MCP on standard input and output. This is the default when no command is given. When the token does not exist, the first start creates it and the example configuration, as **init** does, without showing the token, and says on its error output that nothing is enabled and how to enable one. The Hub refuses to start when the token's permissions are too wide, or when
    **XDG_RUNTIME_DIR** is not set.

**init**
:   Create the configuration directory, an example configuration with every application disabled, and the token the bridges check. Run it once. It never overwrites the configuration, and it keeps an
    existing token.

**engines**
:   List the engines the binary carries, say which ones find their program on this machine, and print the configuration lines that enable them. It reads neither the configuration nor the token, and changes nothing.

**apps**
:   Choose what the model can touch. **apps list** says for each target whether it is enabled or disabled, and notes an enabled target whose program is not found. **apps enable** _name_ and **apps disable** _name_ replace the **enabled** line of the section of that target in the configuration file, keeping every other line, comment and the order, write the file anew in mode 600, and refuse a name that is not a target by saying the valid names. A Hub that is already running keeps its earlier choice: restart the MCP client. A script sent to an application joined by a bridge runs with your rights and can rewrite the configuration file; the change reaches the next Hub that starts.

# OPTIONS

**--rotate**
:   With **init**: replace the existing token. Every running bridge still holds the previous token and must be restarted.

**-h**, **--help**
:   Print the help and exit.

**-V**, **--version**
:   Print *libremodular-mcp* followed by the version, and exit.

# FILES

*$XDG_CONFIG_HOME/libremodular-mcp/config.toml*
:   The configuration, mode 600. The default location is *~/.config/libremodular-mcp/config.toml*. Its section **[hub]** bounds sizes and times: **default_timeout_s** (30) is the time a call waits for its script, at most **max_timeout_s** (300); **max_background_jobs** (4, from 0 to 64) is the number of background jobs that may run at the same time, 0 refusing them all; **background_timeout_s** (3600, at least **default_timeout_s**) is the time a job may run, which the description of an engine may shorten; **max_script_bytes** (262144) is the largest script accepted; **max_output_bytes** (1048576) bounds what a script printed and returned, and a state, the answer saying **truncated** when something was cut. Its section **[security]** holds **read_roots**, the absolute directories the sandboxed engines may read, empty by default, and **extra_write_roots**, those they may write.

*$XDG_CONFIG_HOME/libremodular-mcp/token*
:   The token of the bridges, mode 600. It is never printed.

*$XDG_STATE_HOME/libremodular-mcp/audit.jsonl*
:   The audit journal, one line per tool call, mode 600. The default location is *~/.local/state/libremodular-mcp/audit.jsonl*. A call is refused when the journal has no room left for its line, on a full disk for example.

*$XDG_RUNTIME_DIR/libremodular-mcp/*
:   Volatile files, mode 700: the work directories, the exchange directory and the screenshots. A single Hub uses this directory; each other Hub running at the same time uses *workspaces/* followed by the name of its workspace. A screenshot over 20 MiB is refused, at most 50 are kept, and none older than an hour.

*/usr/share/libremodular-mcp/bridges/*
:   The bridges installed by the package: *gimp_bridge.py*, *krita_bridge.py*, *blender_bridge.py*, *uno_bridge.py* and *jack_bridge.py*, owned by root and readable by everyone. The guide of each application,
    in */usr/share/doc/libremodular-mcp/docs/modules/*, says how to start its bridge. A bridge keeps running the code it was started with: restart it after an update.

*/usr/share/doc/libremodular-mcp/*
:   The README and the guides, including *docs/GUIDE_LLM.md*, which a model reads before using the tools.

# ENVIRONMENT

**XDG_RUNTIME_DIR**
:   Required by **serve**. A desktop session sets it.

**LIBREMODULAR_WORKSPACE**
:   The workspace of this Hub, 1 to 32 letters, digits, *-* or *_*. Without it, **serve** takes the first free one. It refuses to start while another running Hub holds the workspace.

**XDG_CONFIG_HOME**, **XDG_STATE_HOME**
:   Base directories of the configuration and of the journal. When they are not set, **HOME** gives *~/.config* and *~/.local/state*.

# EXIT STATUS

**0**
:   Success.

**1**
:   A failure: no usable base directory, a missing or unsafe token, a file that cannot be written.

**2**
:   A wrong command line.

# EXAMPLES

Create the configuration and the token:

```sh
libremodular-mcp init
```

Declare the Hub in an MCP client: the command is */usr/bin/libremodular-mcp* with the argument **serve**.

# AVAILABILITY

Version 0.3.0 is packaged for Debian and Ubuntu, Fedora, openSUSE Leap and Arch Linux; its installation, its use, its upgrade from 0.2.1 and its removal were validated on a virtual machine of each version the README lists, and for Debian 13 on two physical machines. Install the package of your family:

```sh
sudo apt install ./libremodular-mcp_*_amd64.deb
sudo dnf install ./libremodular-mcp-*.fc*.x86_64.rpm
sudo zypper install --allow-unsigned-rpm ./libremodular-mcp-*.leap*.x86_64.rpm
sudo pacman -U ./libremodular-mcp-*-x86_64.pkg.tar.zst
```

# SEE ALSO

**libremodular-launch**(1), **bwrap**(1)
