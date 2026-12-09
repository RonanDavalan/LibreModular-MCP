---
title: LIBREMODULAR-MCP
section: 1
header: LibreModular-MCP
---

# NAME

libremodular-mcp – MCP-Server, mit dem ein Sprachmodell Desktop-Anwendungen steuert, indem es Skripte in ihnen ausführt

# ÜBERSICHT

**libremodular-mcp** [**serve**]

**libremodular-mcp init** [**--rotate**]

**libremodular-mcp engines**

**libremodular-mcp** {**-h**|**--help**|**-V**|**--version**}

# BESCHREIBUNG

**libremodular-mcp** ist der Hub: ein einziges Programm, das das Model Context Protocol über seine Standardeingabe und Standardausgabe spricht und dem Modell zwei Werkzeuge gibt, **execute_script** und
**get_state**. Der Hub schickt ein Skript an die Brücke der Anwendung, die *target_app* nennt, oder führt es als einen Prozess der Engine dieses Namens aus, und liefert zurück, was das Skript ausgegeben hat, sein Ergebnis oder die Fehlerspur der Anwendung selbst. Eine
Brücke ist eine Python-Datei, die in der Anwendung oder neben ihr läuft; der Hub startet keine davon, außer der Brücke von LibreOffice, die **libremodular-launch**(1) auf Anforderung startet.

Jeder Prozess der Engines (die Ziele mit dem Modus **cli**: **inkscape**, **python**, **bash**, **lua**, **nodejs**, **ruby**, **povray**, **openscad**, **graphviz**, **lilypond**, **gnuplot**, **pdf**, **hydrogen**, **puredata**, **fluidsynth**, **ffmpeg**, **imagemagick**, **sox**, **lv2**, **csound**, **abc**, **espeak**, **festival** und **piper**) läuft in einer Sandbox, die **bwrap**(1), Version 0.8 oder neuer, baut: Er sieht die Systemdateien, die er braucht, seine Arbeits- und Austauschverzeichnisse und die Verzeichnisse von **read_roots** (lesend) und **extra_write_roots** (lesend und schreibend) der Konfiguration; er hat kein Netzwerk und ein leeres Home-Verzeichnis; das Token, die Konfiguration und das Audit-Journal werden ihm nie gezeigt. Lässt sich die Sandbox nicht aufbauen, antwortet das Ziel mit **unavailable** und dem Grund. Unter Windows, das diese Sandbox nicht hat, läuft **inkscape** ohne sie, und die anderen Engines sind nicht verfügbar.

Ein Skript eines Ziels im Modus **cli**, das länger als **default_timeout_s** dauern kann, wird mit **background** auf wahr gesendet: **execute_script** antwortet sofort mit dem Status **running** und einem **job**, und **get_state** mit dem Ziel **job:**_id_ liefert dasselbe Objekt, noch **running**, danach endgültig. Ein Auftrag durchläuft die Prüfungen jedes Aufrufs, läuft höchstens **background_timeout_s**, endet mit dem Hub und schreibt eine Zeile ins Audit-Journal, wenn er startet, und eine, wenn er endet, beide mit dem Schlüssel **job**. Die Antworten der 32 zuletzt beendeten Aufträge bleiben im Speicher. Eine über eine Brücke angebundene Anwendung führt ein Skript zur Zeit aus und lehnt einen Auftrag ab.

Ein MCP-Client startet den Hub mit dem Argument **serve**. Keine Anwendung ist aktiviert, solange Sie für sie in der Konfigurationsdatei nicht **enabled = true** setzen.

# BEFEHLE

**serve**
:   Bedient MCP über die Standardeingabe und Standardausgabe. Das ist der Standard, wenn kein Befehl angegeben wird. Der Hub startet nicht, wenn das Token nicht existiert, wenn seine Berechtigungen zu weit
    gefasst sind oder wenn **XDG_RUNTIME_DIR** nicht gesetzt ist.

**init**
:   Legt das Konfigurationsverzeichnis, eine Beispielkonfiguration, in der jede Anwendung deaktiviert ist, und das Token an, das die Brücken prüfen. Einmal ausführen. Der Befehl überschreibt die Konfiguration
    nie und behält ein vorhandenes Token.

**engines**
:   Listet die Engines auf, die das Programm mitbringt, sagt, welche ihr Programm auf dieser Maschine finden, und gibt die Konfigurationszeilen aus, die sie aktivieren. Der Befehl liest weder die Konfiguration noch das Token und ändert nichts.

# OPTIONEN

**--rotate**
:   Mit **init**: ersetzt das vorhandene Token. Jede laufende Brücke hält noch das bisherige Token und muss neu gestartet werden.

**-h**, **--help**
:   Gibt die Hilfe aus und beendet das Programm.

**-V**, **--version**
:   Gibt *libremodular-mcp* gefolgt von der Version aus und beendet das Programm.

# DATEIEN

*$XDG_CONFIG_HOME/libremodular-mcp/config.toml*
:   Die Konfiguration, Modus 600. Der Standardort ist *~/.config/libremodular-mcp/config.toml*. Ihr Abschnitt **[hub]** begrenzt Größen und Zeiten: **default_timeout_s** (30) ist die Zeit, die ein Aufruf auf sein Skript wartet, höchstens **max_timeout_s** (300); **max_background_jobs** (4, von 0 bis 64) ist die Zahl der Hintergrundaufträge, die gleichzeitig laufen dürfen, 0 lehnt alle ab; **background_timeout_s** (3600, mindestens **default_timeout_s**) ist die Zeit, die ein Auftrag laufen darf; die Beschreibung einer Engine kann sie verkürzen. Ihr Abschnitt **[security]** enthält **read_roots**, die absoluten Verzeichnisse, die die Engines in der Sandbox lesen dürfen, standardmäßig leer, und **extra_write_roots**, die sie beschreiben dürfen.

*$XDG_CONFIG_HOME/libremodular-mcp/token*
:   Das Token der Brücken, Modus 600. Es wird nie ausgegeben.

*$XDG_STATE_HOME/libremodular-mcp/audit.jsonl*
:   Das Audit-Journal, eine Zeile pro Werkzeugaufruf, Modus 600. Der Standardort ist *~/.local/state/libremodular-mcp/audit.jsonl*.

*$XDG_RUNTIME_DIR/libremodular-mcp/*
:   Flüchtige Dateien, Modus 700: die Arbeitsverzeichnisse, das Austauschverzeichnis und die Aufnahmen. Ein einzelner Hub nutzt dieses Verzeichnis; jeder weitere gleichzeitig laufende Hub nutzt *workspaces/* gefolgt vom Namen seines Arbeitsbereichs.

*/usr/share/libremodular-mcp/bridges/*
:   Die vom Paket installierten Brücken: *gimp_bridge.py*, *krita_bridge.py*, *blender_bridge.py* und *uno_bridge.py*, Eigentum von root und für alle lesbar. Der Leitfaden jeder Anwendung in
    */usr/share/doc/libremodular-mcp/docs/modules/* sagt, wie ihre Brücke gestartet wird.

*/usr/share/doc/libremodular-mcp/*
:   Die README und die Leitfäden, darunter *docs/GUIDE_LLM.md*, den ein Modell liest, bevor es die Werkzeuge benutzt.

# UMGEBUNG

**XDG_RUNTIME_DIR**
:   Wird von **serve** verlangt. Eine Desktop-Sitzung setzt sie.

**LIBREMODULAR_WORKSPACE**
:   Der Arbeitsbereich dieses Hubs, 1 bis 32 Buchstaben, Ziffern, *-* oder *_*. Ohne sie nimmt **serve** den ersten freien. Er verweigert den Start, solange ein anderer laufender Hub den Arbeitsbereich hält.

**XDG_CONFIG_HOME**, **XDG_STATE_HOME**
:   Basisverzeichnisse der Konfiguration und des Journals. Sind sie nicht gesetzt, ergibt **HOME** *~/.config* und *~/.local/state*.

# EXIT-CODES

**0**
:   Erfolg.

**1**
:   Ein Fehlschlag: kein brauchbares Basisverzeichnis, ein fehlendes oder unsicheres Token, eine Datei, die sich nicht schreiben lässt.

**2**
:   Eine falsche Befehlszeile.

# BEISPIELE

Konfiguration und Token anlegen:

```sh
libremodular-mcp init
```

Den Hub in einem MCP-Client eintragen: Der Befehl ist */usr/bin/libremodular-mcp* mit dem Argument **serve**.

# VERFÜGBARKEIT

Die nativen Pakete unterstützen Debian 12 und 13 sowie Ubuntu 22.04, 24.04 und 26.04 (amd64), Fedora 43, 44 und 45 sowie openSUSE Leap 16.0 und 16.1 (x86_64) und Arch Linux (x86_64); ihre Installation und ihre Entfernung wurden in einem Container validiert. Installieren Sie das Paket Ihrer Familie mit einem dieser Befehle:

Debian und Ubuntu:

```sh
sudo apt install ./libremodular-mcp_*_amd64.deb
```

Fedora:

```sh
sudo dnf install ./libremodular-mcp-*.fc*.x86_64.rpm
```

openSUSE Leap:

```sh
sudo zypper install --allow-unsigned-rpm ./libremodular-mcp-*.leap*.x86_64.rpm
```

Arch Linux:

```sh
sudo pacman -U ./libremodular-mcp-*-x86_64.pkg.tar.zst
```

Für Windows 11 (x64) gibt es ein Installationsprogramm, auf Windows gebaut und ohne Bildschirm erprobt, noch nicht auf dem Rechner eines Benutzers ausprobiert; es wird im Archiv *libremodular-mcp-0.1.0-windows.zip* geliefert und installiert den Hub ohne Administratorrechte. Es installiert diese Handbuchseiten nicht. In PowerShell:

```powershell
tar -xf libremodular-mcp-0.1.0-windows.zip
.\libremodular-mcp-0.1.0-setup.exe /S
```

# SIEHE AUCH

**libremodular-launch**(1), **bwrap**(1)
