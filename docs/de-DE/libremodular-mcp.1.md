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

**libremodular-mcp apps** {**list**|**enable** _Name_|**disable** _Name_}

**libremodular-mcp** {**-h**|**--help**|**-V**|**--version**}

# BESCHREIBUNG

**libremodular-mcp** ist der Hub: ein einziges Programm, das das Model Context Protocol über seine Standardeingabe und Standardausgabe spricht und dem Modell zwei Werkzeuge gibt, **execute_script** und
**get_state**. Der Hub schickt ein Skript an die Brücke der Anwendung, die *target_app* nennt, oder führt es als einen Prozess der Engine dieses Namens aus, und liefert zurück, was das Skript ausgegeben hat, sein Ergebnis oder die Fehlerspur der Anwendung selbst. Eine
Brücke ist eine Python-Datei, die in der Anwendung oder neben ihr läuft; der Hub startet keine davon, außer der Brücke von LibreOffice, die **libremodular-launch**(1) auf Anforderung startet.

Jeder Prozess der Engines (die Ziele mit dem Modus **cli**: **inkscape**, **python**, **bash**, **lua**, **nodejs**, **ruby**, **povray**, **openscad**, **graphviz**, **lilypond**, **gnuplot**, **pdf**, **hydrogen**, **puredata**, **fluidsynth**, **ffmpeg**, **imagemagick**, **sox**, **lv2**, **csound**, **abc**, **espeak**, **festival**, **piper**, **gmic**, **asymptote**, **rawtherapee**, **darktable**, **godot**, **kicad**, **ngspice**, **pymol**, **stellarium**, **prusaslicer**, **reaper**, **solidcraft**, **scribus**, **latex**, **drawio** und **dia**) läuft in einer Sandbox, die **bwrap**(1), Version 0.8 oder neuer, baut: Er sieht die Systemdateien, die er braucht, seine Arbeits- und Austauschverzeichnisse und die Verzeichnisse von **read_roots** (lesend) und **extra_write_roots** (lesend und schreibend) der Konfiguration; er hat kein Netzwerk und ein leeres Home-Verzeichnis; das Token, die Konfiguration und das Audit-Journal werden ihm nie gezeigt. Lässt sich die Sandbox nicht aufbauen, antwortet das Ziel mit **unavailable** und dem Grund. Unter Windows, das diese Sandbox nicht hat, läuft **inkscape** ohne sie, und die anderen Engines sind nicht verfügbar.

Ein Skript eines Ziels im Modus **cli**, das länger als **default_timeout_s** dauern kann, wird mit **background** auf wahr gesendet: **execute_script** antwortet sofort mit dem Status **running** und einem **job**, und **get_state** mit dem Ziel **job:**_id_ liefert dasselbe Objekt, noch **running**, danach endgültig. Ein Auftrag durchläuft die Prüfungen jedes Aufrufs, läuft höchstens **background_timeout_s**, endet mit dem Hub und schreibt eine Zeile ins Audit-Journal, wenn er startet, und eine, wenn er endet, beide mit dem Schlüssel **job**. Die Antworten der 32 zuletzt beendeten Aufträge bleiben im Speicher. Eine über eine Brücke angebundene Anwendung führt ein Skript zur Zeit aus und lehnt einen Auftrag ab.

Ein MCP-Client startet den Hub mit dem Argument **serve**. Keine Anwendung ist aktiviert, solange Sie sie nicht mit **apps enable** verlangen oder für sie in der Konfigurationsdatei **enabled = true** setzen; ein Ziel, das nicht aktiviert ist, wird dem Modell nicht aufgelistet, und seine Skripte werden abgelehnt.

# BEFEHLE

**serve**
:   Bedient MCP über die Standardeingabe und Standardausgabe. Das ist der Standard, wenn kein Befehl angegeben wird. Existiert das Token nicht, legt der erste Start es und die Beispielkonfiguration an wie **init**, ohne das Token anzuzeigen, und sagt auf seiner Fehlerausgabe, dass nichts aktiviert ist und wie man etwas aktiviert. Der Hub startet nicht, wenn die Berechtigungen des Tokens zu weit
    gefasst sind oder wenn **XDG_RUNTIME_DIR** nicht gesetzt ist.

**init**
:   Legt das Konfigurationsverzeichnis, eine Beispielkonfiguration, in der jede Anwendung deaktiviert ist, und das Token an, das die Brücken prüfen. Einmal ausführen. Der Befehl überschreibt die Konfiguration
    nie und behält ein vorhandenes Token.

**engines**
:   Listet die Engines auf, die das Programm mitbringt, sagt, welche ihr Programm auf dieser Maschine finden, und gibt die Konfigurationszeilen aus, die sie aktivieren. Der Befehl liest weder die Konfiguration noch das Token und ändert nichts.

**apps**
:   Wählt, was das Modell berühren darf. **apps list** sagt für jedes Ziel, ob es aktiviert oder deaktiviert ist, und vermerkt ein aktiviertes Ziel, dessen Programm nicht gefunden wird. **apps enable** _Name_ und **apps disable** _Name_ ersetzen die Zeile **enabled** im Abschnitt dieses Ziels in der Konfigurationsdatei und behalten alle anderen Zeilen, die Kommentare und die Reihenfolge, schreiben die Datei neu im Modus 600 und weisen einen Namen, der kein Ziel ist, mit den gültigen Namen zurück. Ein bereits laufender Hub behält seine frühere Wahl: Starten Sie den MCP-Client neu. Ein Skript, das an eine über eine Brücke verbundene Anwendung gesendet wird, läuft mit Ihren Rechten und kann die Konfigurationsdatei neu schreiben; die Änderung erreicht den nächsten Hub, der startet.

# OPTIONEN

**--rotate**
:   Mit **init**: ersetzt das vorhandene Token. Jede laufende Brücke hält noch das bisherige Token und muss neu gestartet werden.

**-h**, **--help**
:   Gibt die Hilfe aus und beendet das Programm.

**-V**, **--version**
:   Gibt *libremodular-mcp* gefolgt von der Version aus und beendet das Programm.

# DATEIEN

*$XDG_CONFIG_HOME/libremodular-mcp/config.toml*
:   Die Konfiguration, Modus 600. Der Standardort ist *~/.config/libremodular-mcp/config.toml*. Ihr Abschnitt **[hub]** begrenzt Größen und Zeiten: **default_timeout_s** (30) ist die Zeit, die ein Aufruf auf sein Skript wartet, höchstens **max_timeout_s** (300); **max_background_jobs** (4, von 0 bis 64) ist die Zahl der Hintergrundaufträge, die gleichzeitig laufen dürfen, 0 lehnt alle ab; **background_timeout_s** (3600, mindestens **default_timeout_s**) ist die Zeit, die ein Auftrag laufen darf; die Beschreibung einer Engine kann sie verkürzen; **max_script_bytes** (262 144) ist das größte akzeptierte Skript; **max_output_bytes** (1 048 576) begrenzt, was ein Skript ausgegeben und zurückgegeben hat, sowie einen Zustand, und die Antwort sagt **truncated**, wenn etwas abgeschnitten wurde. Ihr Abschnitt **[security]** enthält **read_roots**, die absoluten Verzeichnisse, die die Engines in der Sandbox lesen dürfen, standardmäßig leer, und **extra_write_roots**, die sie beschreiben dürfen.

*$XDG_CONFIG_HOME/libremodular-mcp/token*
:   Das Token der Brücken, Modus 600. Es wird nie ausgegeben.

*$XDG_STATE_HOME/libremodular-mcp/audit.jsonl*
:   Das Audit-Journal, eine Zeile pro Werkzeugaufruf, Modus 600. Der Standardort ist *~/.local/state/libremodular-mcp/audit.jsonl*. Ein Aufruf wird abgelehnt, wenn das Journal keinen Platz mehr für seine Zeile hat, zum Beispiel bei vollem Datenträger.

*$XDG_RUNTIME_DIR/libremodular-mcp/*
:   Flüchtige Dateien, Modus 700: die Arbeitsverzeichnisse, das Austauschverzeichnis und die Aufnahmen. Ein einzelner Hub nutzt dieses Verzeichnis; jeder weitere gleichzeitig laufende Hub nutzt *workspaces/* gefolgt vom Namen seines Arbeitsbereichs. Eine Aufnahme über 20 MiB wird abgelehnt, höchstens 50 werden aufbewahrt, keine älter als eine Stunde.

*/usr/share/libremodular-mcp/bridges/*
:   Die vom Paket installierten Brücken: *gimp_bridge.py*, *krita_bridge.py*, *blender_bridge.py*, *uno_bridge.py* und *jack_bridge.py*, Eigentum von root und für alle lesbar. Der Leitfaden jeder Anwendung in
    */usr/share/doc/libremodular-mcp/docs/modules/* sagt, wie ihre Brücke gestartet wird. Eine Brücke führt weiter den Code aus, mit dem sie gestartet wurde: Starten Sie sie nach einem Update neu.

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

Die Version 0.2.1 ist für Debian und Ubuntu, Fedora, openSUSE Leap und Arch Linux paketiert; ihre Installation und ihre Entfernung wurden in einem Container auf jeder Version validiert, die die README nennt; unter Debian 13 wurden sie außerdem auf zwei physischen Maschinen installiert, benutzt und entfernt. Installieren Sie das Paket Ihrer Familie:

```sh
sudo apt install ./libremodular-mcp_*_amd64.deb
sudo dnf install ./libremodular-mcp-*.fc*.x86_64.rpm
sudo zypper install --allow-unsigned-rpm ./libremodular-mcp-*.leap*.x86_64.rpm
sudo pacman -U ./libremodular-mcp-*-x86_64.pkg.tar.zst
```

# SIEHE AUCH

**libremodular-launch**(1), **bwrap**(1)
