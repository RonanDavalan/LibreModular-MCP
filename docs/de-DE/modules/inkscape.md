# Inkscape-Modul

**Status: ausprobiert in Inkscape 1.4 (Paket von Debian 13), gesteuert vom Hub über MCP auf Standardeingabe und
Standardausgabe.** Mit `/usr/bin/python3` (3.13.5) und `/usr/share/inkscape/extensions` auf `PYTHONPATH` lief das
Beispiel unten und lieferte in 141 ms `{"layers": ["Layer 1", "Notes"]}` zurück; `get_state` führte danach beide Ebenen
und eine PNG-Aufnahme (RGBA, Modus 600) auf. Ein Skript, das eine Ausnahme auslöste, lieferte seine Fehlerspur mit der
richtigen Zeile zurück, und ein zweites Skript fand das Dokument so vor, wie das erste es hinterlassen hatte. Aus
diesem Lauf ging ein Fehler hervor, der behoben ist: `import inkex` importiert numpy, und auf einer Maschine mit vielen
Kernen startete dessen BLAS-Bibliothek einen Thread je Kern, der unter der Adressraumgrenze von 2 GiB nie zu Ende
gestartet wurde (der Aufruf endete nach 30 s mit `timeout`). Das Modul setzt jetzt `OPENBLAS_NUM_THREADS=1` und
`OMP_NUM_THREADS=1`.

Unter Linux läuft jeder Prozess dieses Moduls in einer Sandbox. Ausprobiert unter Debian 13 mit bubblewrap 0.12.0: Die
Aufnahme eines Dokuments mit zwei Schriften ist Byte für Byte dieselbe wie die, die dasselbe Inkscape außerhalb der
Sandbox erzeugt; die 157 Systemerweiterungen sind aufgeführt, `inkex` wird aus dem System importiert, eine
Systemerweiterung und der Befehl `inkscape` laufen aus einem Skript; Schriften, Erweiterungen und Python-Module des
Home-Verzeichnisses erscheinen nur, wenn ihr Verzeichnis angegeben ist.

## Was es tut

Der Hub erreicht Inkscape im Modus `cli`: Es gibt keine Brücke und keinen dauerhaft laufenden Prozess. Jedes
`execute_script` startet einen Python-Prozess, der das Skript ausführt und endet; jedes `get_state` startet einen
Python-Prozess, der das Arbeitsdokument liest und danach einmal `inkscape` ausführt, um eine Aufnahme zu exportieren.
Unter Linux läuft jeder dieser Prozesse in einer Sandbox (siehe *Die Sandbox*).

Das Arbeitsdokument ist `current.svg` im privaten Arbeitsverzeichnis des Hubs für Inkscape,
Bei einem einzelnen Client ist das `<runtime>/libremodular-mcp/work/inkscape/`; laufen mehrere Clients gleichzeitig, hat
jeder sein eigenes, unter `<runtime>/libremodular-mcp/workspaces/<name>/work/inkscape/` (siehe *Mehrere Clients
gleichzeitig* in der README). Das erste Skript legt es an, privat (Modus 600), als leere SVG-Datei mit
einer Ebene namens `Layer 1`. Jedes Skript beginnt mit dieser Datei in dem Zustand, in dem das vorige Skript sie
hinterlassen hat: Sonst bleibt zwischen Skripten nichts erhalten. Ist `current.svg` ein symbolischer Link, gehört es
einem anderen Benutzer oder ist es für die Gruppe oder andere zugänglich, weigert sich der Hub, es zu verwenden, und
antwortet `unavailable`.

## Konfiguration

```toml
[apps.inkscape]
enabled = true
mode = "cli"
```

```toml
[security]
read_roots = ["/home/alice/drawings"]
extra_write_roots = ["/home/alice/exports"]
```

Beide Listen sind standardmäßig leer und öffnen dem Skript Verzeichnisse; anzupassen: Die Pfade sind Ihre.

Es gibt keinen Port. Die Programme, die das Modul startet, stehen beim Start des Hubs fest, und weder ein Skript noch
die Konfiguration kann sie ändern:

| Programm | Pfad |
|---|---|
| Python-Interpreter | `/usr/bin/python3` |
| Erweiterungen von Inkscape, auf `PYTHONPATH` gelegt, damit `import inkex` funktioniert | `/usr/share/inkscape/extensions` |
| Inkscape, für seine Version und für Aufnahmen | `/usr/bin/inkscape` |
| bubblewrap, das die Sandbox baut (Version 0.8 oder neuer) | `/usr/bin/bwrap` |

Auf einem frischen Debian 13 zieht das Paket `inkscape` `python3-tinycss2` nicht nach, das `import inkex` braucht: Installieren Sie beide mit `sudo apt install inkscape python3-tinycss2`. Ohne es endet ein Skript, das `inkex` importiert, mit `ModuleNotFoundError: No module named 'tinycss2'`.

## Was ein Skript sieht

Das Skript wird in eine private Datei des Arbeitsverzeichnisses geschrieben, nie auf der Befehlszeile übergeben und
entfernt, sobald der Prozess beendet ist. Der Befehl ist eine Argumentliste ohne Shell:
`python3 -c <fixed bootstrap> <script file> <limits>`. Der Bootstrap wendet die unten genannten Grenzwerte an und
kompiliert das Skript dann unter dem Namen `<libremodular>`; die Zeilennummern in einer Fehlerspur sind deshalb die
Zeilen des Skripts.

Der Prozess startet im Arbeitsverzeichnis, in der Sandbox, und zwar mit genau dieser Umgebung und
sonst nichts vom Hub (insbesondere nie mit dem Token):

| Variable | Wert |
|---|---|
| `PATH`, `HOME`, `LANG`, `LC_ALL` | Die Werte des Hubs, sofern der Hub sie hat; `HOME` ist ein leeres Verzeichnis unter diesem Pfad |
| `PYTHONPATH` | `/usr/share/inkscape/extensions` |
| `LMM_DOCUMENT` | Der Pfad von `current.svg` |
| `LMM_WORK_DIR` | Das Arbeitsverzeichnis |
| `LMM_SHARED_DIR` | Das gemeinsame Verzeichnis der Anwendungen eines Clients, um eine Datei von einer an die andere zu geben |
| `OPENBLAS_NUM_THREADS`, `OMP_NUM_THREADS` | `1`: numpy, das `inkex` importiert, würde sonst einen Thread je Kern starten |

Dateien, die das Skript anlegt, folgen der Erstellungsmaske des Hubs, `077`: Sie sind privat. Ein Skript, das
`current.svg` durch eine neue Datei ersetzt, hinterlässt deshalb eine private Datei, die das nächste Skript verwenden
kann; schreibt eines eine Datei, die andere lesen können, lehnt der Hub sie ab.

## Die Sandbox

[bubblewrap](https://github.com/containers/bubblewrap) baut einen Namensraum, in dem es nur diese gibt; Landlock
(wenn der Kernel es hat) und ein Filter für Systemaufrufe kommen darin hinzu.

| Inhalt | Skript | Zustand und Aufnahme |
|---|---|---|
| `/usr`, die Konfiguration und der Cache der Schriften, einige Dateien aus `/etc` | Lesen | Lesen |
| Das Arbeitsverzeichnis | Lesen und Schreiben | Lesen und Schreiben |
| Das Austauschverzeichnis | Lesen und Schreiben | Lesen |
| `read_roots` | Lesen | Lesen |
| `extra_write_roots` | Lesen und Schreiben | Lesen |
| Das Home-Verzeichnis und `/tmp` | Leer, im Arbeitsspeicher, je 256 MiB | Dieselben |
| Das Token, die Konfiguration und das Audit-Journal | Nichts, auch nicht unter einem angegebenen Verzeichnis | Nichts |
| Das Netzwerk und lokale Sockets | Nichts | Nichts |

Die Aufnahme bekommt auch die eine Datei, die sie schreibt. Sonst gibt es nichts: Eine Datei Ihres Home-Verzeichnisses,
Ihre Schriften (`~/.local/share/fonts`), Ihre Inkscape-Erweiterungen (`~/.config/inkscape/extensions`) und die
Python-Pakete in `~/.local` sind unsichtbar, solange ihr Verzeichnis nicht angegeben ist; die Erweiterungen Ihres
Home-Verzeichnisses lassen sich nach der Angabe importieren, doch der Hub fügt sie nicht zu `PYTHONPATH` hinzu. Das Wurzelverzeichnis selbst und die Dateisysteme
des Kernels (`/proc`, `/sys`, `/dev`) werden nie eingehängt, auch wenn sie angegeben sind. Die
Einstellungen Ihres Inkscape werden nicht gelesen. Eine eingehängte Datei behält ihren echten Pfad.

Die Skriptsperre des Hubs gilt nicht für ein Skript in der Sandbox: Das Audit-Journal vermerkt `"guard": "isolated"`.

Lässt sich die Sandbox nicht aufbauen (`bwrap` fehlt oder ist älter als 0.8, Benutzer-Namensräume sind von der
Distribution oder einem Container verboten, der Hub läuft als `root`, oder ein angegebenes Schreibverzeichnis enthält
einen symbolischen Link auf dem Weg zu einem anderen angegebenen Verzeichnis oder zur Konfiguration des Hubs), lautet die Antwort `unavailable` mit dem Grund, und
nichts läuft. Keine Einstellung startet Inkscape außerhalb der Sandbox.

Unter Windows, das diese Sandbox nicht hat, gilt nichts davon: Inkscape läuft mit den Rechten des Benutzers, unter den
Grenzen eines Job-Objekts, und die Skriptsperre gilt.

## Ergebnis und Fehler

- Die Antwort listet in `artifacts` die Dateien, die der Aufruf im Arbeits- und im Austauschverzeichnis
  angelegt oder geändert hat, das Arbeitsdokument eingeschlossen, jede mit `path`, `size` und `type`.
- Um einen Wert zurückzugeben, gibt ein Skript `LMM_RESULT: ` gefolgt von JSON als **letzte Zeile** seiner
  Standardausgabe aus. Der Hub entnimmt diese Zeile aus `stdout` und liefert den Wert als `result` zurück. Fehlt
  diese Zeile oder ist ihr JSON ungültig (die Zeile bleibt dann in `stdout`), ist `result` `null`. Überschreitet die
  Ausgabe `max_output_bytes`, gehen das Ende der Ausgabe und mit ihm die Ergebniszeile verloren, und die Antwort trägt `"truncated": true`.
- Löst das Skript eine Ausnahme aus (auch `SystemExit`), schreibt der Bootstrap `LMM_ERROR: ` gefolgt von
  `{"type", "message", "traceback"}` als letzte Zeile der Standardfehlerausgabe. Der Hub entnimmt diese Zeile aus
  `stderr` und liefert sie als `error` zurück, mit der eigenen Fehlerspur von Python.
- Ein Prozess, der ohne diese Zeile mit einem Exit-Code ungleich null oder durch ein Signal endet (z. B. weil ihn ein
  Grenzwert beendet hat), ergibt für `error.type` den Wert `ProcessError` und eine Meldung mit dem Exit-Code oder dem
  Signal; eine Fehlerspur gibt es nicht.

## Grenzwerte

| Grenzwert | Wert |
|---|---|
| Tatsächliche Laufzeit | `default_timeout_s` des Hubs (standardmäßig 30 s). Läuft sie ab, wird jeder Prozess der Sandbox, Kindprozesse eingeschlossen, mit `SIGKILL` beendet, und die Antwort lautet `timeout`. Ein Hintergrundauftrag läuft stattdessen höchstens `background_timeout_s` (standardmäßig 3600 s). |
| `RLIMIT_CPU` | Dieselbe Anzahl Sekunden; bei einem Hintergrundauftrag dessen Sekunden, multipliziert mit der Zahl der Prozessoren |
| `RLIMIT_AS` (Adressraum) | 2 GiB: Eine größere Speicheranforderung schlägt mit `MemoryError` fehl oder beendet den Prozess |
| `RLIMIT_NOFILE` | 256 offene Dateien |
| `RLIMIT_CORE` | 0: kein Core-Dump |
| Prozesse und Threads zugleich | 256 (Inkscape 1.4 brauchte zum Export auf 32 Prozessoren bis zu 38 Threads) |
| Ausgabe | `max_output_bytes` je Datenstrom; der Rest wird gelesen und verworfen, sodass der Prozess nie an einer vollen Pipe blockiert |

Die Aufnahme, die `get_state` erstellt, rendert das Dokument unter denselben Grenzen für Adressraum, offene Dateien
und Core-Dump und bricht nach 30 Sekunden ab.

Wenn ein Prozess endet, wird alles, was noch in seiner Sandbox läuft, mit beendet, auch ein Prozess, der seine Gruppe verlassen hat (z. B. mit `setsid`), und ebenso, wenn der Hub selbst stirbt. Es läuft jeweils nur ein Skript: Eine zweite Anfrage
in der Zwischenzeit erhält die Antwort `busy`.

## Zustand

`get_state("inkscape")` liest `current.svg` in einem Python-Prozess, der mit derselben Umgebung und denselben Grenzwerten
gestartet wird, und liefert unter `state`:

| Schlüssel | Inhalt |
|---|---|
| `width`, `height` | Die Attribute des Wurzelelements, wie geschrieben (z. B. `210mm`), oder `null` |
| `element_count` | Die Anzahl der Elemente, das Wurzelelement eingeschlossen |
| `layers` | Jedes `g`-Element, dessen `inkscape:groupmode` den Wert `layer` hat, in beliebiger Tiefe: `id`, `label` (`inkscape:label`) |

Solange `current.svg` nicht existiert, ist `state` gleich `{}`, und eine Warnung sagt, dass das Dokument noch nicht
existiert; die Abfrage des Zustands legt es nie an. Ein vorhandenes `current.svg` wird gelesen, gleichgültig, ob
seit dem Start des Hubs ein Skript gelaufen ist; so wird auch ein Dokument beschrieben, das ein früherer Lauf des Hubs
hinterlassen hat. Ein Dokument, das Entitäten deklariert, wird abgelehnt: `state` ist dann `{}`, und eine Warnung sagt
das. Nichts im Dokument wird aufgelöst oder abgerufen, und ein `DOCTYPE` ohne Entitätsdeklarationen wird gelesen, ohne
seine DTD abzurufen. Der Hub selbst parst kein XML.

Namen von Ebenen sind Dokumentinhalt: Sie werden unverändert zurückgegeben und nie interpretiert, gleich, was sie sagen.
Eine Ebene, die mit `inkex.Layer.new` erzeugt wurde, hat keine `id`, bis das Skript eine setzt, und wird mit `id: null`
aufgeführt.

Die Antwort von `get_state("inkscape")` enthält außerdem `usage`, einen Hinweis, wie man seine Skripte
schreibt, und `files`, die neuesten Dateien des Arbeits- und des Austauschverzeichnisses.

## Aufnahme

`inkscape --export-type=png --export-filename=<path chosen by the Hub> current.svg`, mit derselben Umgebung, in
derselben Art Sandbox und mit 30 Sekunden, um fertig zu werden, unter den Grenzwerten der Skripte. Ein Bild, auf das
das Dokument verweist, wird nur gezeichnet, wenn sein Verzeichnis in der Sandbox sichtbar ist. Fehlt Inkscape oder
schlägt es fehl, ist `screenshot` gleich `null`, und eine Warnung nennt den Grund. Der
Hub prüft die Datei dann, bevor er ihren Pfad zurückgibt.

## Verbindung und Version

`get_state("hub")` zeigt Inkscape als verbunden, wenn `/usr/bin/python3` existiert und `inkscape --version` innerhalb
von 5 Sekunden antwortet; die Version ist das Wort nach `Inkscape` in dieser Antwort (zum Beispiel `1.2.2`). Das Modul
behält keinen Prozess: Es freizugeben bewirkt nichts, und ein Inkscape-Fenster, das der Bediener geöffnet hat, wird nie
angefasst.

## Beispiel

Ein Skript, das über `inkex` eine Ebene mit einem Rechteck hinzufügt, das Dokument speichert und die Bezeichnungen der
Ebenen zurückgibt. Unverändert auf einem neuen Dokument ausgeführt, liefert es `{"layers": ["Layer 1", "Notes"]}` zurück.

```python
import json
import os

import inkex

document = inkex.load_svg(os.environ["LMM_DOCUMENT"])
svg = document.getroot()
layer = svg.add(inkex.Layer.new("Notes"))
layer.add(inkex.Rectangle.new(10, 10, 80, 40))
document.write(os.environ["LMM_DOCUMENT"])
labels = [node.label for node in svg.descendants().filter(inkex.Layer)]
print("LMM_RESULT: " + json.dumps({"layers": labels}))
```

## `inkex` 1.4: Fallen, die keinen Fehler auslösen

Beobachtet in Inkscape 1.4.

- `inkex.Circle.new(a, b)` und `inkex.Ellipse.new(a, b)` nehmen zwei Argumente, und das zweite ist nicht der
  Mittelpunkt: `inkex.Circle.new(64, 64)` ergibt `cx="64.0" cy="0.0" r="64.0"`, einen Kreis, der am oberen Rand des
  Dokuments klebt. Ein drittes Argument löst einen `TypeError` aus. Erzeugen Sie das Element und setzen Sie `cx` und
  `cy` danach ausdrücklich.
- `inkex.Path` hat keine Segmentmethoden (`M`, `L`, `C`, `Z`, `moveTo`, `lineTo`). Setzen Sie stattdessen das Attribut
  `d` eines `path`-Elements, zum Beispiel mit `lxml.etree.SubElement` und `.set("d", ...)`.
- Das Dokument bleibt zwischen zwei Skripten erhalten: Was ein Skript hinzugefügt hat, ist für das nächste noch da. Ein
  Skript, das die ganze Zeichnung neu aufbaut, entfernt zuerst die untergeordneten Elemente der Wurzel
  (`for child in list(svg): svg.remove(child)`).

## Grenzen des Schutzes

- Die Sandbox begrenzt, was ein Skript erreicht, nicht, was es mit dem Erreichten tut: Ein Skript kann alles in einem
  Verzeichnis von `extra_write_roots` überschreiben oder löschen.
- Die Grenzen gelten je Prozess: weder für den Speicher aller Prozesse zusammen noch für den Plattenplatz, den ein Skript
  in einem beschreibbaren Verzeichnis füllt.
- Unter Windows läuft ein Skript mit den Rechten des Benutzers; die Sperre ist dort ein Sicherheitsnetz gegen
  Versehen, keine Sandbox.
