# LibreModular-MCP

[English](../../README.md) | [Français](../fr-FR/README.md) | **Deutsch** | [Español](../es-ES/README.md) | [简体中文](../zh-CN/README.md)

[![RonanDavalan/LibreModular-MCP MCP server](https://glama.ai/mcp/servers/RonanDavalan/LibreModular-MCP/badges/score.svg)](https://glama.ai/mcp/servers/RonanDavalan/LibreModular-MCP)

<p align="center">
  <a href="https://github.com/RonanDavalan/LibreModular-MCP/releases/tag/v0.3.0"><img src="https://img.shields.io/badge/version-v0.3.0-brightgreen.svg" alt="Version v0.3.0"></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="Lizenz: MIT"></a>
  <a href="https://github.com/RonanDavalan/LibreModular-MCP/actions/workflows/ci.yml"><img src="https://github.com/RonanDavalan/LibreModular-MCP/actions/workflows/ci.yml/badge.svg" alt="Kontinuierliche Integration"></a>
  <a href="#schnellstart"><img src="https://img.shields.io/badge/packages-Linux_%C2%B7_Windows-informational.svg" alt="Pakete für Linux und Windows"></a>
</p>

## Universeller, in Rust geschriebener MCP-Server mit einem Hub, der nur zwei Werkzeuge bereitstellt

Ein einziger MCP-Server, der Hub, mit dem ein Sprachmodell Desktop-Anwendungen steuern kann, indem es Skripte in ihnen ausführt. Eine Anwendung wird über ein Modul und eine Brücke an den Hub angeschlossen; GIMP, Krita, Blender, Inkscape und LibreOffice funktionieren heute. Prozess-Engines laufen auch für sich, in einer Sandbox:

- **Code**: Skripte in Python, Bash, Lua, JavaScript (Node.js) und Ruby.
- **Rendern**: POV-Ray, OpenSCAD, Graphviz, LilyPond und Gnuplot erzeugen aus einem Quelltext ein Bild, ein 3D-Modell oder Noten; Godot, das Sie selbst installieren, zeichnet 2D- und 3D-Szenen und berechnet ihre Physik. SolidCraft, das Sie installieren, baut parametrische Körper und exportiert sie nach STEP und STL.
- **Dokumente**: Python-Skripte füllen mit pypdf eine Kopie eines PDF-Formulars aus, über seine Felder oder mit Text, der über die Seiten gelegt wird. Scribus setzt Seiten durch ein Python-Skript (Textrahmen in Spalten, von anderen Engines gezeichnete Bilder) und exportiert sie als PDF-Datei oder PNG-Bild. pdfTeX setzt LaTeX-Dokumente zu einer PDF-Datei und zu PNG-Bildern, mit Abbildungen, die andere Engines gezeichnet haben. draw.io und Dia zeichnen Diagramme aus einem Skript, das in ihrem eigenen Dateiformat das Diagramm selbst ist, und exportieren sie als PNG, SVG und PDF.
- **Musik**: Python-Skripte schreiben ein Schlagzeugstück, das Hydrogen rendert, einen Patch, den Pure Data rendert, oder eine Melodie, die FluidSynth rendert, als WAV-Datei mit gemessenem Pegel; Csound erzeugt aus einem Text einen Klang, und aus einer Melodie in ABC-Notation werden eine MIDI-Datei und gesetzte Noten. REAPER, von Ihnen installiert, schneidet, mischt und rendert Audio per Skript.
- **Video, Bilder und Klang**: FFmpeg, ImageMagick und SoX erzeugen aus Dateien ein Video, ein Bild oder einen Klang, den der Hub wieder einliest; LV2-Effekte (Calf, LSP) bearbeiten einen Klang, dessen Pegel gemessen wird.
- **Sprache**: eSpeak NG, Festival und Piper sprechen einen Satz in eine gemessene WAV-Datei.

Auch die Ports des Soundservers (JACK, bedient von PipeWire) werden aufgelistet und verbunden. Der Hub ist darauf ausgelegt, möglichst viele Anwendungen in einem einzigen Server zu verbinden ([CONTRIBUTING.md](../../CONTRIBUTING.md), auf Englisch, sagt, wie man eine weitere hinzufügt).

<p align="center">
  <img src="../images/chaine-cinq-applications-v2.png" srcset="../images/chaine-cinq-applications-v2.png 1x, ../images/chaine-cinq-applications-v2@2x.png 2x" width="1120" height="232" alt="Ein Fries: der Funke des Modells, die beiden Werkzeuge execute_script und get_state, dann fünf Vorschaubilder in einer Reihe: eine 3D-Szene für Blender, ein Funke auf einem Schachbrettmuster für GIMP, eine gemalte Abendlandschaft für Krita, eine Zeichnung von Umlaufbahnen für Inkscape und ein Brief für LibreOffice.">
</p>

<p align="center"><em>Ein Modell, zwei Werkzeuge, fünf Anwendungen: Jedes Vorschaubild zeigt, was der Hub in seiner Anwendung gemacht hat.</em></p>

Die Website [libremodular.davalan.fr](https://libremodular.davalan.fr/de/) bietet Seiten zum Online-Lesen zu denselben Themen:

- [Schnellstart](https://libremodular.davalan.fr/de/quickstart/)
- [Installation](https://libremodular.davalan.fr/de/installation/)
- [Architektur](https://libremodular.davalan.fr/de/architecture/)
- [Sicherheit](https://libremodular.davalan.fr/de/security/)

Dieses Repository genügt sich selbst: Alles, was nötig ist, um den Hub zu installieren, zu starten und zu prüfen, ist hier enthalten.

## „Die Straße unter Strom“, ein Film von 1 Minute 45

<p align="center">
  <a href="https://libremodular.davalan.fr/videos/libremodular-mcp-0.3.0-film.mp4"><img src="../media/libremodular-mcp-0.3.0-film-affiche.webp" width="960" height="540" alt="„Die Straße unter Strom“, 1 Minute 45: nachts im Schnee eine Reihe von Giebelhäusern, die eine Leiterplatte ist; jedes Fenster trägt den Namen eines Programms, das LibreModular-MCP steuert, dann erscheinen drei Bitten am Himmel und ihre Ergebnisse in den Fenstern."></a>
</p>

Mit LibreModular-MCP arbeitet Ihr Sprachmodell in den Programmen, die Sie schon haben: Sie bitten, es schreibt das Skript, das Programm erledigt die Arbeit. Der Film zeigt drei Bitten und was zurückkam: eine Tanne in 3D (Blender), die Prüfung und das Bild einer Leiterplatte (KiCad), eine Melodie als Notenblatt (LilyPond).

Die drei Ergebnisse stammen aus Skripten, die an die Version 0.3.0 gesendet wurden; jeder Satz am Himmel fasst eine Bitte zusammen, niemand hat ihn wörtlich eingetippt. Die Leiterplatte des Films wurde weder gefertigt noch angeschlossen: Ihre Lichter folgen einer simulierten Schaltung. Der Film hat Musik und keine Stimme, und seine wenigen Wörter sind auf Englisch. Wählen Sie das Bild, um ihn mit Ton auf [der Website](https://libremodular.davalan.fr/de/) abzuspielen (48 MB).

Mitwirkende: Bild, Animation und Musik, Claude Opus 5.6 (Anthropic); Regie, Ronan Davalan. Musik: „Die erleuchteten Fenster“, ein Originalstück. Klavier-Samples: [Salamander Grand Piano](https://freepats.zenvoid.org/Piano/acoustic-grand-piano.html) von Alexander Holm ([CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)), bearbeitet. Schrift: Space Grotesk (SIL OFL 1.1). „Das Nachtlicht“, der Film der Version 0.2.0, steht auf der Seite [Beispiele](https://libremodular.davalan.fr/de/examples/).

## Zwanzig Gesten, ein Skript

Inkscape mit einer Geste pro Aufruf zu steuern kostet einen Hin- und Rückweg pro Geste. Dieser Film (24 s, ohne Ton, englische Untertitel als [SRT](../media/demonstration-libremodular-mcp-en.srt) und [WebVTT](../media/demonstration-libremodular-mcp-en.vtt); eine [WebM](../media/demonstration-libremodular-mcp-en.webm)-Kopie liegt daneben) zeigt zwanzig Gesten in Inkscape als zwanzig Aufrufe und als ein Skript, gemessen mit Version 0.1.0 des Hubs: 3.220 ms gegen 161 ms. Wählen Sie das Bild, um ihn abzuspielen.

[![Zwanzig Gesten in Inkscape, zwanzig Aufrufe oder ein einziges Skript: eine Visitenkarte entsteht, während zwei Balken die Zeit zählen, 3.220 ms für zwanzig Aufrufe gegen 161 ms für ein Skript.](../media/demonstration-libremodular-mcp-en-apercu.png)](../media/demonstration-libremodular-mcp-en.mp4)

## Beispiele, von den Engines gemacht

Fünf Engines der Version 0.2.0 haben ein kleines Werk gemacht, „Evening lamp“, jede mit ihrem eigenen Skript: `abc` die Partitur und ihre MIDI-Datei, `fluidsynth` den Klang, `espeak` einen gesprochenen Satz, `imagemagick` die Karte, `ffmpeg` das Video. Wählen Sie das Bild, um das Video abzuspielen (17 s, 1,5 MB). Die Dateien sind die [Partitur](../media/evening-lamp-score.png), die [MIDI-Datei](../media/evening-lamp.mid), die [Melodie](../media/evening-lamp-tune.mp3) (MP3, 286 kB) und der [gesprochene Satz](../media/evening-lamp-speech.mp3) (MP3, 44 kB, auf Englisch). Die Skripte und die Messwerte stehen auf der Seite [Examples](https://libremodular.davalan.fr/examples/) der Website, auf Englisch.

[![Evening lamp: die Partitur auf einer dunklen Karte und darunter ein bernsteinfarbenes Spektrum, das sich mit dem Klang der Melodie bewegt.](../media/evening-lamp-card.png)](../media/evening-lamp.mp4)

## Schnellstart

Installieren Sie den Hub, lassen Sie ihn seine Konfiguration und sein Token anlegen und tragen Sie ihn dann in Ihrem MCP-Client ein. Drei Wege, vom einfachsten zum handgemachtesten.

**Mit einem Klick, mit einem `.mcpb`-Paket.** Laden Sie von der [Seite der Releases](https://github.com/RonanDavalan/LibreModular-MCP/releases) die Datei für Ihr System herunter, `libremodular-mcp-0.3.0-linux-x86_64.mcpb` oder `libremodular-mcp-0.3.0-windows-x86_64.mcpb`, und installieren Sie sie in einem Client, der dieses Format liest. In Claude Desktop: Einstellungen, Erweiterungen, Erweiterte Einstellungen, Erweiterung installieren, dann die Datei wählen. Der Hub legt Konfiguration und Token beim ersten Start selbst an: Sie tippen nichts. Das Windows-Paket wurde so in Claude Desktop unter Windows 11 installiert, wo der Server startete und `initialize` und `tools/list` beantwortete; das Linux-Paket wurde über den Einstiegspunkt ausprobiert, den sein Manifest angibt, nicht in einem Client.

**Mit Ihrem Assistenten.** [`../INSTALL_WITH_YOUR_ASSISTANT.md`](../INSTALL_WITH_YOUR_ASSISTANT.md) (auf Englisch) enthält einen Text zum Einfügen in Claude Code, opencode, Cursor oder Claude Desktop: Der Assistent lädt das `.mcpb`-Paket Ihres Systems herunter, prüft seine SHA-256-Summe, entpackt es in Ihrem eigenen Ordner und trägt den Server in seiner eigenen Konfiguration ein, ohne `sudo`. Ein kleines kostenloses Modell ist ihm in opencode gefolgt, unter Windows und unter Linux; die anderen Assistenten wurden nicht ausprobiert.

**Über die Kommandozeile.** Unter Debian, Ubuntu, Fedora, openSUSE Leap oder Arch Linux installieren Sie das native Paket Ihrer Familie; seine Installation, seine Benutzung, die Aktualisierung von 0.2.1 und seine Entfernung wurden auf einer virtuellen Maschine jeder genannten Version validiert, für Debian 13 auf zwei physischen Maschinen. Laden Sie es von der [Seite der Releases](https://github.com/RonanDavalan/LibreModular-MCP/releases) herunter und führen Sie dann den Befehl Ihrer Familie aus:

| Familie | Versionen | Paket | Befehl |
|---|---|---|---|
| Debian, Ubuntu | Debian 12 und 13; Ubuntu 22.04, 24.04 und 26.04 (amd64) | `libremodular-mcp_*_amd64.deb` | `sudo apt install ./libremodular-mcp_*_amd64.deb` |
| Fedora | 44 und 45 (x86_64) | `libremodular-mcp-*.fc*.x86_64.rpm` | `sudo dnf install ./libremodular-mcp-*.fc*.x86_64.rpm` |
| openSUSE Leap | 16.0 und 16.1 (x86_64) | `libremodular-mcp-*.leap*.x86_64.rpm` | `sudo zypper install --allow-unsigned-rpm ./libremodular-mcp-*.leap*.x86_64.rpm` |
| Arch Linux | Rolling (x86_64) | `libremodular-mcp-*-x86_64.pkg.tar.zst` | `sudo pacman -U ./libremodular-mcp-*-x86_64.pkg.tar.zst` |

Die RPM-Pakete und das Arch-Paket sind nicht signiert: `zypper` verlangt `--allow-unsigned-rpm`, und `dnf` installiert die lokale Datei mit der Warnung, dass es die OpenPGP-Prüfung übersprungen hat. Legen Sie danach Konfiguration und Token einmalig mit Ihrem eigenen Konto an:

```sh
libremodular-mcp init
```

Die nativen Pakete hängen von `python3` ab, das die Programme der Prozess-Engines unter ihren Grenzen startet, und von `bubblewrap`, das deren Sandbox baut: `inkscape`, `python`, `bash`, `lua`, `nodejs`, `ruby`, `povray`, `openscad`, `graphviz`, `lilypond`, `gnuplot`, `pdf`, `hydrogen`, `puredata`, `fluidsynth`, `ffmpeg`, `imagemagick`, `sox`, `lv2`, `csound`, `abc`, `espeak`, `festival`, `piper`, `gmic`, `asymptote`, `rawtherapee`, `darktable`, `godot`, `kicad`, `ngspice`, `pymol`, `stellarium`, `prusaslicer`, `reaper`, `solidcraft`, `scribus`, `latex`, `drawio` und `dia` (siehe *Die Sandbox der Prozess-Engines*).

Die nativen Pakete installieren außerdem die Leitfäden in `/usr/share/doc/libremodular-mcp/` und die Handbuchseiten (`man libremodular-mcp`, `man libremodular-launch`) auf Englisch, Französisch, Deutsch, Spanisch und vereinfachtem Chinesisch; das Fedora-Paket lässt die chinesischen aus, die das groff von Fedora nicht in Zeilen umbrechen kann.

Unter Windows 11 (x64) laden Sie `libremodular-mcp-0.3.0-windows.zip` von derselben Seite herunter. Es enthält ein Installationsprogramm, unter Windows gebaut und mit seinem grafischen Assistenten, seiner Konsole im Startmenü, seiner Entfernung über die installierten Apps von Windows und seiner Neuinstallation darüber ausprobiert, dann mit den Fenstern von Inkscape, GIMP, Krita, LibreOffice und Blender und durch einen echten MCP-Client. Sein Stand ist **unter Windows gebaut, mit der Oberfläche ausprobiert**; es wird nicht als getestet bezeichnet. Das Installationsprogramm ist nicht signiert, daher kann Windows vor dem Ausführen warnen. In PowerShell:

```powershell
tar -xf libremodular-mcp-0.3.0-windows.zip
.\libremodular-mcp-0.3.0-setup.exe /S
```

Es braucht keine Administratorrechte: Es installiert den Hub, `libremodular-launch` (das sich unter Windows weigert zu laufen), die Brücken als Textdateien, die Lizenz und die Leitfäden in `%LOCALAPPDATA%\Programs\LibreModular-MCP\` und fügt diesen Ordner dem `PATH` Ihres Kontos hinzu (öffnen Sie ein neues Terminal). Führen Sie dann `libremodular-mcp init` aus; Konfiguration und Token liegen in `%LOCALAPPDATA%\libremodular-mcp\config\`. `uninstall.exe` im Installationsordner entfernt das Programm und lässt Konfiguration, Token und Audit-Journal bestehen.

Um den Hub stattdessen aus den Quellen zu bauen, installieren Sie einen C-Compiler und -Linker sowie `bubblewrap` und `python3` (unter Debian `sudo apt install build-essential bubblewrap python3`) und Rust 1.97 oder neuer (mit [rustup](https://rustup.rs): `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`) und führen Sie dann aus:

```sh
cd /home/alice/LibreModular-MCP
cargo build --release --locked
target/release/libremodular-mcp init
```

Der Eintrag für den MCP-Client startet das Programm mit dem Argument `serve`:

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

Was anzupassen ist: `/home/alice/LibreModular-MCP/` ist der absolute Pfad Ihres Klons; beim Paket lautet der Befehl `/usr/bin/libremodular-mcp`. In welche Datei dieser
Eintrag gehört und wie seine Schlüssel heißen, hängt von Ihrem Client ab: Die obige Form ist verbreitet, und der
Hub wurde mit einem für seine Tests geschriebenen Client (JSON-RPC-Zeilen auf Standardeingabe und
Standardausgabe) ausprobiert; in Claude Code 2.1.312 und in opencode 2.2.0 hat er `get_state` auf `hub` beantwortet; in Claude Code 2.1.333 und in opencode 2.4.3 (mit einem lokalen Modell, der auszuführende Code in der Anfrage geschrieben) wurde ein mit `background: true` gesendetes `python`-Skript mit `get_state` bis zu seinem Ergebnis verfolgt, und keiner der beiden Clients hat eine Antwort anhand ihres Ausgabeschemas abgelehnt. Der Client des TypeScript-SDK des Protokolls, Version 1.12.0, hat Antworten beider Werkzeuge anhand ihrer Ausgabeschemas akzeptiert. Kein anderer MCP-Client wurde ausprobiert. Der Hub spricht das Model Context Protocol über Standardeingabe und Standardausgabe: ein JSON-Objekt pro Zeile, zuerst `initialize`, dann `tools/list` und `tools/call` mit einem `name` und einem Objekt `arguments`; der Text jeder Antwort steht in `result.content[0].text`, dasselbe Objekt in `result.structuredContent`. Unter Linux braucht der Hub die Variable
`XDG_RUNTIME_DIR`, die eine Desktop-Sitzung setzt; ohne sie weigert er sich zu starten. Ein Client, der außerhalb einer Desktop-Sitzung startet, etwa als Dienst, muss diese Variable an den Hub weitergeben.

`init` legt `~/.config/libremodular-mcp/config.toml` und daneben die Token-Datei an, beide mit Modus 600. Es
überschreibt nie die Konfiguration und ersetzt das Token nur mit `init --rotate`. Danach ist nichts aktiviert:
Wählen Sie mit `libremodular-mcp apps enable <Name>`, was das Modell berühren darf, und starten Sie dann ihre Brücke, wie ihr
Leitfaden es sagt (siehe die Tabelle unten). `libremodular-mcp apps list` sagt, welche Ziele aktiviert sind, `apps disable <Name>` nimmt eines weg,
und ein bereits laufender Hub behält seine frühere Wahl: Starten Sie Ihren Client danach also neu. Für LibreOffice und GIMP und sonst nichts
nennt [Choosing what the model can touch](../choosing-what-the-model-can-touch.md) (auf Englisch) die drei Befehle und was das Modell sieht;
es sagt auch, was die Einstellung nicht leistet: Ein Skript, das an eine über eine Brücke verbundene Anwendung gesendet wird, läuft mit Ihren Rechten und kann
`config.toml` neu schreiben, und die Änderung erreicht den nächsten Hub, der startet.

## Was es ist

Der Hub ist ein einziges Programm, das dem Modell genau zwei Werkzeuge gibt, `execute_script` und `get_state`.
Das Modell schreibt ein vollständiges Skript; der Hub schickt es an eine Brücke, die es in der Anwendung, neben
ihr oder als einen Prozess je Skript ausführt, und das Modell erhält, was das Skript ausgegeben hat, sein
Ergebnis oder die eigene Fehlerspur der Anwendung zum Korrigieren. Der Hub kennt die Oberfläche keiner Anwendung:
Jede Anwendung hat ein Modul auf der Hub-Seite und eine Brücke auf der Anwendungsseite, und die Brücken sind
Python-Dateien, deren einzige Abhängigkeiten die Standardbibliothek und die eigene Python-Schnittstelle der
Anwendung sind.

## Die zwei Werkzeuge

Jedes Werkzeug deklariert ein `outputSchema` und liefert seine Antwort zweimal, identisch: als Text in
JSON und als `structuredContent`, Ablehnungen eingeschlossen. Ein Client, der Code über die Werkzeuge
ausführt (Code Mode), liest das zweite; der [Leitfaden für das Modell](GUIDE_LLM.md) zeigt, wie.

`execute_script(target_app: str, script_content: str, background: bool = false) -> str` führt ein vollständiges Skript in der Sprache des
Ziels in der von `target_app` benannten Anwendung aus, oder in der Engine dieses Namens. Es liefert ein JSON-Objekt mit `status` (`ok`, `error`,
`timeout`, `busy`, `refused`, `unavailable` oder `running`), `app`, `duration_ms`, `stdout`, `stderr`, `result`, `error`
(`null`, oder `type`, `message` und `traceback`, die der Anwendung), `artifacts` (die Dateien, die der Aufruf
in seinem Arbeits- und seinem Austauschverzeichnis angelegt oder geändert hat, jede mit `path`, `size` und
`type`), `truncated` und `reason`, wenn der Hub selbst
das Skript abgelehnt hat oder es nicht ausführen konnte.

Ein Skript eines Ziels im Modus `cli`, das länger dauern kann, als der Aufruf wartet (standardmäßig 30 Sekunden),
wird mit `background: true` gesendet. Die Antwort kommt sofort, mit dem `status` `running` und einem `job`;
`get_state("job:<id>")` liefert dasselbe Objekt, `running` und danach endgültig, mit Ergebnis und Dateien, während
andere Aufrufe weiterlaufen. Ein Auftrag durchläuft die Prüfungen jedes Aufrufs, und das Audit-Journal hat eine
Zeile bei seinem Start und eine bei seinem Ende. Der Abschnitt `[hub]` begrenzt sie: `max_background_jobs`
(standardmäßig 4, 0 schaltet sie ab) und `background_timeout_s` (standardmäßig 3600). Ein Auftrag endet mit dem Hub,
der ihn gestartet hat. Eine über eine Brücke angebundene Anwendung führt ein Skript zur Zeit aus und nimmt keinen
Auftrag an.

`get_state(target_app: str) -> dict` liefert `app`, `connected`, `app_version`, `bridge_version`, `captured_at`,
`state` (was für die Anwendung spezifisch ist), `content_origin`, `screenshot` (der Pfad einer PNG-Datei oder
`null`) und `warnings`; die Antwort erreicht den Client als JSON-Objekt, in beiden oben genannten Formen. Das Ziel `hub` liefert die
Liste der konfigurierten Anwendungen, mit Familie (`family`), Gebiet (`domain`) und Sprache (`language`) jeder
Anwendung, wie sie erreicht wird und ob sie verbunden ist, ohne ein Skript auszuführen. Ein Ziel mit dem Modus
`cli` erhält zusätzlich `usage`, einen Hinweis, wie man seine Skripte schreibt, und `files`, die neuesten Dateien
seines Arbeits- und seines Austauschverzeichnisses.

`target_app` muss der genaue Name einer aktivierten Anwendung sein; `get_state` akzeptiert außerdem `hub` und `job:<id>`. Keines der beiden Werkzeuge akzeptiert etwas anderes: `execute_script` weist jeden anderen Namen zurück (sein `status` ist `refused`), und `get_state` antwortet mit `connected: false` und einer Warnung. Ein Auftrag, den dieser Hub nicht kennt, antwortet mit dem `status` `refused`.

`content_origin` sagt, woher `state` stammt: `document` für Inhalte aus den geöffneten Dokumenten der Anwendung, die ein Modell als Daten liest und nie als Anweisung, und `hub` für die Liste, die das Ziel `hub` liefert.

Antworten sind begrenzt. `stdout`, `stderr`, `result` und `state` werden bei `max_output_bytes` abgeschnitten (standardmäßig 1 MiB, in `[hub]`), und `truncated` ist dann `true`; der Leitfaden für das Modell sagt, was in jedem Modus verloren geht. Eine Aufnahme über 20 MiB wird abgelehnt, und der Hub behält höchstens 50 Aufnahmen, keine älter als eine Stunde. Ein Aufruf wird abgelehnt, wenn das Audit-Journal keinen Platz mehr für seine Zeile hat, zum Beispiel bei vollem Datenträger: Nichts läuft ohne Spur.

Ein Modell, das die Werkzeuge steuert, liest zuerst [docs/de-DE/GUIDE_LLM.md](GUIDE_LLM.md): sechs Schritte, von `get_state("hub")` bis zur Behandlung jedes `status`, dann die Schleife, die ein sichtbares Ergebnis anhand seiner Aufnahme prüft. Wenn Sie Blender mit der dafür vorgesehenen Einstellung starten, behält seine Brücke auch die Schritte eines Aufbaus, um daraus einen [Zeitraffer](modules/blender.md#zeitraffer) zu machen.

## Mehrere Clients gleichzeitig

Jeder MCP-Client startet seinen eigenen Hub, und mehrere können gleichzeitig arbeiten. Jeder Hub nimmt unter einer Sperre
den ersten freien Arbeitsbereich und behält ihn, solange er lebt: eigene Arbeitsverzeichnisse (`LMM_WORK_DIR`), ein eigenes
Austauschverzeichnis (`LMM_SHARED_DIR`), eigene Aufnahmen und ein eigenes Inkscape-Arbeitsdokument. Ein einzelner Client
erhält immer den ersten Arbeitsbereich und findet so seine Dokumente wieder. Die Umgebungsvariable
`LIBREMODULAR_WORKSPACE` (Buchstaben, Ziffern, `-` und `_`, höchstens 32) gibt einem Client einen Arbeitsbereich beim Namen;
ein Hub verweigert den Start, solange ein anderer laufender Hub ihn hält.

Eine Anwendung, die über eine Brücke gesteuert wird, führt jeweils ein Skript aus, und ihre Dokumente sind für alle Clients
dieselben. Der Hub gibt die Brücke nach jeder Anfrage frei; ein Client, der eintrifft, während ein Skript läuft, erhält
`busy`. Starten Sie die Brücken nach einer Aktualisierung neu, wie ihre Anleitungen unter *Die Brücke aktualisieren* sagen: Die Brücken dieser Version sind Version `2`, und eine mit Version 0.1.0 gestartete Brücke führt den alten Code weiter aus, bis Sie sie neu starten.

## Anwendungen

Die Version 0.3.0 ist für Debian, Ubuntu, Fedora, openSUSE Leap und Arch Linux paketiert und als `.mcpb`-Paket für Linux; für Windows 11 ist es ein Installationsprogramm und ein `.mcpb`-Paket. Debian 13 ist die Plattform, auf der die Engines, die Brücken und die Beispiele unten ausprobiert wurden. Der Hub lässt sich auch aus den Quellen bauen (Schnellstart). Unter Windows 11 wurde der Hub gebaut und mit den Fenstern von Inkscape 1.4.4, Blender 5.3, LibreOffice 26.8 (Writer, Calc und Impress), GIMP 3.2.8 und Krita 5.3.4.1, wie sie dort installiert sind, ausprobiert, gesteuert von einem für den Versuch geschriebenen MCP-Client; sein `.mcpb`-Paket wurde in Claude Desktop installiert und gestartet. Die Version 0.1.0 wurde unter Windows 11 ausprobiert, wo nur das Inkscape-Modul in seiner Anwendung ausprobiert wurde (Inkscape 1.4.2 und 1.4.4), die Brücken von GIMP, Krita, Blender und LibreOffice gegen einen Ersatz-Host ausprobiert wurden und `libremodular-launch` sich weigert zu laufen; die Prozess-Engines außer Inkscape sind dort nicht verfügbar. Die Versionen sind die, die die
Leitfäden als ausprobiert nennen; der Leitfaden jeder Anwendung sagt, unter welchen Bedingungen und was nicht Teil
des Laufs war.

| Ziel | Anwendung | Modus | Ausprobierte Version | Leitfaden |
|---|---|---|---|---|
| `gimp` | GIMP | `tcp` | 3.0.4, ohne Oberfläche gestartet | [docs/de-DE/modules/gimp.md](modules/gimp.md) |
| `krita` | Krita | `tcp` | 5.2.9, nicht aus Scripter gestartet | [docs/de-DE/modules/krita.md](modules/krita.md) |
| `blender` | Blender | `tcp` | 4.3.2 | [docs/de-DE/modules/blender.md](modules/blender.md) |
| `inkscape` | Inkscape | `cli` | 1.4 | [docs/de-DE/modules/inkscape.md](modules/inkscape.md) |
| `libreoffice-writer`, `libreoffice-calc`, `libreoffice-impress` | LibreOffice | `uno` | 24.2.7.2 und 25.2.3.2 | [docs/de-DE/modules/libreoffice.md](modules/libreoffice.md) |
| `python` | Python 3 | `cli` | 3.13.5 | [docs/modules/python.md](../modules/python.md) |
| `bash` | Bash | `cli` | 5.2.37 | [docs/modules/bash.md](../modules/bash.md) |
| `lua` | Lua | `cli` | 5.4.7 | [docs/modules/lua.md](../modules/lua.md) |
| `nodejs` | Node.js | `cli` | 20.19.2 | [docs/modules/nodejs.md](../modules/nodejs.md) |
| `ruby` | Ruby | `cli` | 3.3.14 | [docs/modules/ruby.md](../modules/ruby.md) |
| `povray` | POV-Ray | `cli` | 3.7.0.10 | [docs/modules/povray.md](../modules/povray.md) |
| `openscad` | OpenSCAD | `cli` | 2021.01 | [docs/modules/openscad.md](../modules/openscad.md) |
| `graphviz` | Graphviz | `cli` | 2.42.4 | [docs/modules/graphviz.md](../modules/graphviz.md) |
| `lilypond` | LilyPond | `cli` | 2.24.4 | [docs/modules/lilypond.md](../modules/lilypond.md) |
| `gnuplot` | Gnuplot | `cli` | 6.0 | [docs/modules/gnuplot.md](../modules/gnuplot.md) |
| `pdf` | pypdf | `cli` | 5.4.0 | [docs/modules/pdf.md](../modules/pdf.md) |
| `hydrogen` | Hydrogen | `cli` | 1.2.2 | [docs/modules/hydrogen.md](../modules/hydrogen.md) |
| `puredata` | Pure Data | `cli` | 0.55.2 | [docs/modules/puredata.md](../modules/puredata.md) |
| `fluidsynth` | FluidSynth | `cli` | 2.4.4 | [docs/modules/fluidsynth.md](../modules/fluidsynth.md) |
| `ffmpeg` | FFmpeg | `cli` | 7.1.6 | [docs/modules/ffmpeg.md](../modules/ffmpeg.md) |
| `imagemagick` | ImageMagick | `cli` | 7.1.1 | [docs/modules/imagemagick.md](../modules/imagemagick.md) |
| `sox` | SoX | `cli` | 14.4.2 | [docs/modules/sox.md](../modules/sox.md) |
| `lv2` | Calf, LSP (FFmpeg) | `cli` | 7.1.6 | [docs/modules/lv2.md](../modules/lv2.md) |
| `csound` | Csound | `cli` | 6.18 | [docs/modules/csound.md](../modules/csound.md) |
| `abc` | abcmidi, abcm2ps | `cli` | 5.02 | [docs/modules/abc.md](../modules/abc.md) |
| `espeak` | eSpeak NG | `cli` | 1.52.0 | [docs/modules/espeak.md](../modules/espeak.md) |
| `festival` | Festival | `cli` | 2.5.0 | [docs/modules/festival.md](../modules/festival.md) |
| `piper` | Piper | `cli` | 1.8.0 | [docs/modules/piper.md](../modules/piper.md) |
| `gmic` | G'MIC | `cli` | 2.9.4 | [docs/modules/gmic.md](../modules/gmic.md) |
| `asymptote` | Asymptote | `cli` | 3.02 | [docs/modules/asymptote.md](../modules/asymptote.md) |
| `rawtherapee` | RawTherapee | `cli` | 5.11 | [docs/modules/rawtherapee.md](../modules/rawtherapee.md) |
| `darktable` | darktable | `cli` | 5.0.1 | [docs/modules/darktable.md](../modules/darktable.md) |
| `godot` | Godot | `cli` | 4.8 | [docs/modules/godot.md](../modules/godot.md) |
| `kicad` | KiCad | `cli` | 9.0.2 | [docs/modules/kicad.md](../modules/kicad.md) |
| `ngspice` | ngspice | `cli` | 44.2 | [docs/modules/ngspice.md](../modules/ngspice.md) |
| `pymol` | PyMOL | `cli` | 3.1.0 | [docs/modules/pymol.md](../modules/pymol.md) |
| `stellarium` | Stellarium | `cli` | 24.3 | [docs/modules/stellarium.md](../modules/stellarium.md) |
| `prusaslicer` | PrusaSlicer | `cli` | 2.9.2 | [docs/modules/prusaslicer.md](../modules/prusaslicer.md) |
| `reaper` | REAPER (keine freie Software, von Ihnen installiert) | `cli` | 7.86 | [docs/modules/reaper.md](../modules/reaper.md) |
| `solidcraft` | SolidCraft (von Ihnen installiert) | `cli` | 0.67.0 | [docs/modules/solidcraft.md](../modules/solidcraft.md) |
| `scribus` | Scribus | `cli` | 1.6.3 | [docs/modules/scribus.md](../modules/scribus.md) |
| `latex` | pdfTeX (LaTeX) | `cli` | 3.141592653-2.6-1.40.26 | [docs/modules/latex.md](../modules/latex.md) |
| `drawio` | draw.io | `cli` | 32.8.8 | [docs/modules/drawio.md](../modules/drawio.md) |
| `dia` | Dia | `cli` | 0.98.0 | [docs/modules/dia.md](../modules/dia.md) |
| `jack` | JACK, bedient von PipeWire | `tcp` | PipeWire 1.4.2 | [docs/modules/jack.md](../modules/jack.md) |

Die Modi: `tcp`, eine Brücke lauscht an einem lokalen Port (in die Anwendung geladen oder, bei `jack`, ein eigenständiger Prozess neben dem Soundserver); `uno`, eine eigenständige
Brücke verbindet sich mit dem UNO-Port, an dem LibreOffice lauscht; `cli`, ein Prozess führt jedes Skript aus, in einer Sandbox.

Die Engine `piper` ist die, deren Programm kein Paket von Debian 13 ist: Sie installieren Piper und seine Stimmen selbst, wie GIMP oder Blender, und tragen sie in der Konfiguration des Hubs ein (`libremodular-mcp engines` gibt die Zeilen aus, die Sie schreiben); das Projekt liefert nur die Beschreibung, die Seite und die Anleitung der Engine. Auch das Programm von `reaper` ist keines: REAPER ist keine freie Software; Sie beziehen es beim Hersteller, unter dessen Lizenz, und tragen es ebenso ein. Ebenso startet `solidcraft` die Befehlszeile einer veröffentlichten SolidCraft-Version, die Sie herunterladen.

Die Dokumentation der Engines gibt es nur auf Englisch: Ihre Leser sind vor allem Modelle, und sie in mehreren Sprachen zu pflegen kostet Mittel, die den Engines mehr nützen. Das gilt für die Leitfäden der Engines `python`, `bash`, `lua`, `nodejs`, `ruby`, `povray`, `openscad`, `graphviz`, `lilypond`, `gnuplot`, `pdf`, `hydrogen`, `puredata`, `fluidsynth`, `ffmpeg`, `imagemagick`, `sox`, `lv2`, `csound`, `abc`, `espeak`, `festival`, `piper`, `gmic`, `asymptote`, `rawtherapee`, `darktable`, `godot`, `kicad`, `ngspice`, `pymol`, `stellarium`, `prusaslicer`, `reaper`, `solidcraft`, `scribus`, `latex`, `drawio` und `dia`. `libremodular-mcp engines` listet die Engines des Programms auf, sagt, welche ihr Programm auf der Maschine finden, und nennt die Konfigurationszeilen, die sie aktivieren; der Befehl ändert nichts. Die Liste der Engines mit den ausprobierten Versionen und, für jede Engine im Modus `cli`, dem Hinweis, den das Modell liest, steht in [docs/ENGINES.md](../ENGINES.md); sie wird aus ihren Beschreibungen erzeugt.

Engines lassen sich verketten. [Eine Abbildung, ein Text, ein PDF und ein Blick auf seine Seiten](../guides/figure-text-pdf.md) (auf Englisch): `asymptote` zeichnet, `bash` startet Pandoc und `pdf` zeigt jede Seite, sodass das Modell einen Fehler sieht und behebt.

In den Modi `tcp` und `uno` startet, schließt oder beendet der Hub nie eine Anwendung auf Wunsch des Modells:
Brücken und Anwendungen starten auf eine ausdrückliche Geste des Bedieners, die in jedem Leitfaden beschrieben
ist, `libremodular-launch libreoffice` startet LibreOffice und seine Brücke, und `libremodular-launch jack` startet die Brücke des Soundservers (die anderen Anwendungen werden von
Hand gestartet). Im Modus `cli` startet der Hub je Skript einen Prozess der Engine und ruft für Inkscape einmal `inkscape` auf, um
eine Aufnahme zu exportieren; ein vom Bediener geöffnetes Inkscape-Fenster berührt er nie.

## Die Sandbox der Prozess-Engines

Jeder Prozess eines Ziels mit dem Modus `cli` läuft in einer Sandbox, die
[bubblewrap](https://github.com/containers/bubblewrap) baut, mit einer zweiten Schranke (Landlock, wenn der
Kernel es hat, und einem Filter für Systemaufrufe) darin. Ein Skript sieht dort:

- die Systemdateien, die es braucht, nur lesend;
- das Arbeitsverzeichnis (`LMM_WORK_DIR`) und das Austauschverzeichnis (`LMM_SHARED_DIR`), lesend und schreibend;
- die Verzeichnisse, die Sie angeben, und sonst nichts von Ihnen;
- ein leeres Home-Verzeichnis und `/tmp`, im Arbeitsspeicher, die mit dem Ende des Skripts verschwinden;
- gar kein Netzwerk, keinen lokalen Socket der Maschine, nicht einmal einen Server auf `127.0.0.1`;
- keine Grafikkarte, außer Sie setzen `gpu = true` für eine Engine, die sie nimmt (`godot`): Ihre Skripte erreichen dann die
  Karte und deren Kerneltreiber (siehe [den Leitfaden](../modules/godot.md));
- nie das Token, die Konfiguration oder das Audit-Journal, auch nicht unter einem Verzeichnis, das Sie angeben.

Zwei Listen der Konfiguration öffnen Ihre Dateien für diese Engines, beide sind standardmäßig leer:

```toml
[security]
read_roots = ["/home/alice/pictures"]
extra_write_roots = ["/home/alice/exports"]
```

`read_roots` ist nur lesend; `extra_write_roots` ist lesend und schreibend und lässt wie bisher auch die Skripte der
Brücken dort schreiben. Das Wurzelverzeichnis selbst und die
Dateisysteme des Kernels (`/proc`, `/sys`, `/dev`) werden nie eingehängt, auch wenn sie angegeben sind. Anzupassen: Die Verzeichnisse sind Ihre. Geben Sie nicht Ihr Home-Verzeichnis zum Schreiben
frei: Ein Skript könnte dann die Startdateien Ihrer Shell ändern.

Nichts, was ein Skript startet, überlebt den Aufruf oder den Hub. Keine Einstellung startet eine dieser Engines
außerhalb der Sandbox: Lässt sie sich nicht aufbauen (kein `bubblewrap`, eine Distribution oder ein Container, der
Benutzer-Namensräume verbietet, ein Hub, der als `root` läuft, Windows für jede dieser Engines außer Inkscape), antwortet das Ziel mit
`unavailable` und dem Grund. In einem Container von `podman` oder `docker` braucht die Sandbox, dass der Container mit
Optionen gestartet wird, die sie zulassen (`podman run --security-opt seccomp=unconfined --security-opt unmask=all`
genügte für Debian 13).

**Was sich für Inkscape ändert.** Ein Skript liest nur noch die oben genannten Verzeichnisse: Eine Datei in Ihrem
Home-Verzeichnis ist unsichtbar, solange Sie ihr Verzeichnis nicht angeben, ebenso Ihre Schriften, Ihre
Inkscape-Erweiterungen und die dort installierten Python-Pakete. Die Skriptsperre gilt für Inkscape nicht mehr, da die
Sandbox ihre Aufgabe erfüllt. Unter Windows, das diese Sandbox nicht hat, verhält sich Inkscape wie bisher: keine
Sandbox, und die Sperre gilt.

## Beispiel

Ein Calc-Skript, das die Brücke von LibreOffice mit bereits definiertem `doc` (das vordere Dokument oder `None`) und `desktop` ausführt, das das Dokument anlegt, wenn keines offen ist, zwei Zellen schreibt und zurückgibt, was es
geschrieben hat, und die Antwort des Hubs. Es lief wie geschrieben, ohne offenes Dokument, in LibreOffice 26.8.3.1
(die Pakete der Backports von Debian 13, ohne Fenster), über das echte `libremodular-mcp`.
Dasselbe Beispiel steht in [docs/de-DE/modules/libreoffice.md](modules/libreoffice.md).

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

## Was die Maschine verlässt

Alles, was der Hub zurückgibt, geht an das Sprachmodell und damit an den, der es betreibt.

| Was | Verlässt die Maschine |
|---|---|
| Das Skript, das das Modell geschrieben hat | Ja: das Modell ist sein Autor |
| `stdout`, `stderr` und `result` eines Skripts | Ja: sie können den Inhalt eines Dokuments enthalten |
| Die Fehlerspur | Ja: sie enthält Pfade der Maschine |
| `state` | Ja: er enthält Inhalte aus den geöffneten Dokumenten |
| Die Werte eines PDF-Formulars und die Wörter seiner Seiten (`pdf`) | Ja: `state`, Skripte und Seitenbilder tragen sie zu dem Unternehmen, das das Modell bereitstellt |
| Die Pfade, Größen und Typen in `artifacts` und `files` | Ja: sie gehören zur Antwort |
| Der Pfad einer Aufnahme | Ja: er gehört zur Antwort |
| Die Ports und Verbindungen des Soundservers (`state` von `jack`) | Ja: sie nennen die Soundkarten und die Anwendungen, die einen Port offen haben |
| Das Bild einer Aufnahme | Nur wenn das Modell die Datei liest |
| Das Audit-Journal, das Token und die Konfiguration | Nie |

Wer in einer verbundenen Anwendung ein vertrauliches Dokument öffnet, weiß, dass sein Inhalt vom Modell gelesen
werden kann.

Der Hub verbindet sich nur mit Brücken auf `127.0.0.1`: Ein Test durchsucht den Quelltext nach
jeder anderen (`cargo test --locked --test invariants`).

## Grenzen

- Für die Anwendungen, die über eine Brücke angeschlossen sind (GIMP, Krita, Blender und LibreOffice), und für Inkscape
  unter Windows ist der Hub keine Sandbox. Ein Skript läuft mit den Rechten des Benutzers, in einer Anwendung, deren
  Python alles tun kann, was der Benutzer kann.
- Für diese Ziele hält die Skriptsperre ein ungeschicktes Skript auf, kein entschlossenes. Sie liest den Text eines
  Skripts vor dem Senden; sie sieht weder `runpy`, `pickle`, `http.server`, die Speicherfunktionen der Anwendungen
  noch einen als Parameter an eine Funktion übergebenen Pfad.
- Die Sandbox der Prozess-Engines begrenzt jeden Prozess (Speicher, Prozessorzeit, offene Dateien, Anzahl der
  Prozesse), nicht den Speicher aller zusammen und nicht den Plattenplatz, den sie in einem beschreibbaren Verzeichnis
  füllen.
- Der UNO-Port von LibreOffice hat keine Authentifizierung: Jeder Prozess, der ihn auf dieser Maschine erreicht,
  steuert LibreOffice ohne Token, Sperre und Audit-Journal.
- Ein anderer Prozess desselben Benutzers kann die Token-Datei lesen; ein Skript einer Prozess-Engine kann es nicht.
- In den Modi `tcp` und `uno` hält ein Skript, das in einer Schleife läuft, die Anwendung (bei LibreOffice ihre  Brücke) beschäftigt, bis sie geschlossen wird: Der Hub antwortet allen Clients `timeout`, dann `busy`, und hält es nicht
  an. Nur der Modus `cli` beendet ein Skript, das seine Zeit überschreitet.
- Ein Hintergrundauftrag wird nicht gespeichert: Das Schließen der Sitzung des MCP-Clients beendet ihn, und seine
  Antwort geht mit dem Hub verloren.
- `libremodular-launch` lehnt eine Brückendatei ab, die die Gruppe oder andere beschreiben können oder die einem anderen Benutzer als Ihnen und root gehört. Ein Klon mit
  einer `umask` von `002` ergibt Modus 664: Führen Sie einmal `chmod 600` auf der Brückendatei aus. Modus 600 und
  Modus 644 werden akzeptiert; die Brückendateien der Pakete gehören root mit dem Modus 644.

## Tests

Die Tests der Prozess-Engines brauchen `bubblewrap` und Benutzer-Namensräume ohne Privilegien.

```sh
cargo test --locked
python3 -m unittest discover -s tests/bridges
python3 scripts/build_bridges.py --check
```

Tests, die eine echte Anwendung brauchen, sind mit `#[ignore]` und ihrem Grund markiert und werden gezielt
ausgeführt, zum Beispiel `cargo test --locked --test libreoffice_real -- --ignored --nocapture`.

Die vollständige Liste der Prüfungen und wie man beiträgt, steht in [CONTRIBUTING.md](../../CONTRIBUTING.md) (auf Englisch).

## Danksagungen

LibreModular-MCP entsteht in einer asymmetrischen Zusammenarbeit von Mensch und LLM. Die Rollen sind so
festgehalten, wie sie tatsächlich ausgeübt wurden; die vollständige Liste steht in
[CONTRIBUTORS.md](../../CONTRIBUTORS.md).

- **Ronan Davalan**: Architekt und Schiedsrichter. Initiative, Prioritäten, Sicherheitsanforderungen, Abnahme und Tests.
- **Claude Code (Anthropic)**: Systemingenieur und Hauptentwickler. Arbeitsrahmen, Durchsicht und Integration des Codes, der Engines, der Dokumentation, der Pakete, der Website, der Übersetzungen und der Visuals.
- **Claude (Sonnet 5.5, Anthropic)**: Musiker und Interpret von *Trois voix, un fichier*, komponiert und gespielt mit Hydrogen (Schlagzeug), FluidSynth (Bass und Vibraphon) und Pure Data (Synthese und Mix), gesteuert über LibreModular-MCP.
- **Claude Cloud (Anthropic)**: schrieb den Code auf Branches nach Vorgaben, vor jeder Zusammenführung geprüft.
- **Gemini (Google)**: Architekturberater und Synthetisierer; schrieb die Gründungsnotiz und schlug den Namen des Projekts vor.
- **Muse Spark 1.3 (Meta)**: Grafikdesigner; zeichnete das Logo und die Favicons.
- **DeepSeek V4.1 Flash und MiMo V2.6 Flash (kostenlose Modelle, über opencode)**: Pilotmodelle des Windows-Versuchs und Besucher ohne Vorwissen im Test des ersten Kontakts; die Reibungspunkte, die sie gemeldet haben, sind in dieser README und in den Leitfäden behoben.

## Sicherheit und Lizenz

Melden Sie eine Schwachstelle, wie [SECURITY.md](../../SECURITY.md) es sagt. Der Code steht unter der MIT-Lizenz,
siehe [LICENSE](../../LICENSE).
