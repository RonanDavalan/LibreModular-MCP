# draw.io engine

**Status: tried with draw.io Desktop 32.8.8 (the .deb of the publisher, on Debian 13), driven by the Hub over MCP on stdio.** The answer to `get_state` before any script,
the six-box flow chart of this guide exported to PNG, SVG and PDF and looked at as an image, the same diagram placed in a page by the `scribus` engine and read again
by the `pdf` engine, multi-page and compressed files, a diagram of 720 shapes and 700 connectors, the largest drawing the engine accepts, a dozen diagrams that
draw.io would have drawn wrong without saying so, and attempts to read the token and a file of the home directory, to write outside the declared directories and to reach the
network were observed through the Hub. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script is the diagram: the XML of a `.drawio` file. The Hub reads it, refuses with the reason what draw.io would have drawn wrong without a word (see "What is refused"),
then starts draw.io Desktop three times, inside a sandbox, without a window, to export `LMM_SHARED_DIR/drawio.svg`, `drawio.pdf` (every page, cropped to the drawing) and `drawio.png`
(the first page, twice its size and at most 4000 pixels wide). Each call replaces these files; a failed call leaves the previous ones. The call prints `LMM_RESULT:` with the number of
pages, shapes and connectors, and takes 4 to 10 seconds, most of it the start of Electron.

The diagram you write opens unchanged in draw.io, in the desktop application and in `app.diagrams.net`.

## Configuration

The Hub packages the bridge, not draw.io: the operator installs the official Debian package of the publisher, then declares it.

```bash
sudo apt install bubblewrap python3 libgtk-3-0t64 libnotify4 libnss3 libxss1 libxtst6 xdg-utils libatspi2.0-0 libuuid1 libsecret-1-0 libasound2t64 libgbm1 libcups2t64 libatk-bridge2.0-0t64 libxkbcommon0 libdrm2 libxcomposite1 libxdamage1 libxfixes3 libxrandr2 fonts-dejavu-core
sudo apt install ./draw.io-amd64-32.8.8.deb
libremodular-mcp engines
```

```toml
[apps.drawio]
enabled = true
mode = "cli"

[apps.drawio.paths]
application = "/usr/bin/drawio"

[security]
read_roots = ["/opt/drawio"]
```

The package is on `github.com/jgraph/drawio-desktop/releases` (GPL-3.0). `/usr/bin/drawio` is a link to `/opt/drawio/drawio`, which the sandbox cannot see unless the directory is a `read_root`.
`bubblewrap`, `python3` and the libraries the package depends on (`libgtk-3-0t64`, `libnss3`, `libxss1`, `libxtst6`, `libatspi2.0-0`, `libsecret-1-0`, `libnotify4`, `libuuid1`,
`xdg-utils`) and the ones its Depends line forgets (`libasound2t64`, `libgbm1`, `libcups2t64`, `libatk-bridge2.0-0t64`, `libxkbcommon0`, `libdrm2`, `libxcomposite1`, `libxdamage1`, `libxfixes3`, `libxrandr2`) must be installed: the first line installs them all. `fonts-dejavu-core` gives the default font. `libremodular-mcp engines` says whether the program is found.

Electron runs with `--no-sandbox`. Chromium's own sandbox needs a `setuid` helper or user namespaces, and the Hub's sandbox closes both, so Chromium aborts without the flag. The bubblewrap
sandbox of the Hub is what bounds the program: no network, no display, no home, a read-only system and the write access listed below. The flags `--ozone-platform=headless` and `--disable-gpu`
keep it from opening a window or a graphics device.

## What a script sees

| Content | Access |
|---|---|
| `/usr`, the directory of draw.io (`read_roots`), `/etc/fonts` and `/var/cache/fontconfig` | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and the display | None |

At each start draw.io tries to reach the network (DNS and Google addresses, measured outside the sandbox with `strace`); inside the sandbox every attempt fails at once and the export is the same.

## Writing a script

The diagram is the whole script: `<mxfile><diagram name="Page-1"><mxGraphModel><root>`, the cell `<mxCell id="0"/>`, a layer `<mxCell id="1" parent="0"/>`, your cells, then the closing tags.

- A **shape** is `<mxCell id="a" value="Read" style="rounded=1;whiteSpace=wrap;html=1;" vertex="1" parent="1">` with `<mxGeometry x="40" y="40" width="120" height="50" as="geometry"/>` inside. Units are pixels and y grows downwards; the drawing spans at most 8000 units.
- A **connector** is `<mxCell id="e1" style="endArrow=classic;html=1;" edge="1" parent="1" source="a" target="b">` with `<mxGeometry relative="1" as="geometry"/>` inside; `value="yes"` writes a label on it. Without `source` and `target`, give `<mxPoint x= y= as="sourcePoint"/>` and `<mxPoint ... as="targetPoint"/>` in its geometry.
- **Styles** are those of draw.io: `shape=rhombus`, `ellipse`, `cylinder3`, `actor`, `document`, `hexagon`; `fillColor=#dae8fc;strokeColor=#6c8ebf;`; `fontSize=14;fontStyle=1;`; `edgeStyle=orthogonalEdgeStyle;`; `dashed=1;`; `swimlane;` for a container, whose children name it as `parent`.
- Write `&amp;`, `&lt;`, `&gt;` and `&quot;` in values; with `html=1` a value may hold `<b>`, `<i>`, `<br>`.
- **Pages** are several `<diagram name="...">` elements. A page may also be draw.io's compressed form (base64 of a deflated, URL-encoded model); write it plain, it is easier to correct.
- **Images**: only a `data:` URI (`style="shape=image;image=data:image/png,iVBOR..."`) is drawn.
- Give every cell its own id.

## Example

A flow chart of six boxes, written by the script and exported to PNG, SVG and PDF.

```xml
<mxfile host="app.diagrams.net"><diagram name="Page-1" id="p1"><mxGraphModel dx="800" dy="600" grid="1" gridSize="10" page="1" pageWidth="827" pageHeight="1169"><root><mxCell id="0"/><mxCell id="1" parent="0"/>
<mxCell id="a" value="Start" style="rounded=1;whiteSpace=wrap;html=1;fillColor=#dae8fc;strokeColor=#6c8ebf;" vertex="1" parent="1"><mxGeometry x="40" y="40" width="120" height="50" as="geometry"/></mxCell>
<mxCell id="b" value="Read" style="rounded=1;whiteSpace=wrap;html=1;" vertex="1" parent="1"><mxGeometry x="220" y="40" width="120" height="50" as="geometry"/></mxCell>
<mxCell id="c" value="Valid?" style="rhombus;whiteSpace=wrap;html=1;" vertex="1" parent="1"><mxGeometry x="400" y="30" width="120" height="70" as="geometry"/></mxCell>
<mxCell id="d" value="Render" style="rounded=1;whiteSpace=wrap;html=1;" vertex="1" parent="1"><mxGeometry x="580" y="40" width="120" height="50" as="geometry"/></mxCell>
<mxCell id="e" value="Error" style="rounded=1;whiteSpace=wrap;html=1;fillColor=#f8cecc;strokeColor=#b85450;" vertex="1" parent="1"><mxGeometry x="400" y="160" width="120" height="50" as="geometry"/></mxCell>
<mxCell id="f" value="Done" style="rounded=1;whiteSpace=wrap;html=1;fillColor=#d5e8d4;strokeColor=#82b366;" vertex="1" parent="1"><mxGeometry x="580" y="160" width="120" height="50" as="geometry"/></mxCell>
<mxCell id="e1" style="endArrow=classic;html=1;" edge="1" parent="1" source="a" target="b"><mxGeometry relative="1" as="geometry"/></mxCell>
<mxCell id="e2" style="endArrow=classic;html=1;" edge="1" parent="1" source="b" target="c"><mxGeometry relative="1" as="geometry"/></mxCell>
<mxCell id="e3" value="yes" style="endArrow=classic;html=1;" edge="1" parent="1" source="c" target="d"><mxGeometry relative="1" as="geometry"/></mxCell>
<mxCell id="e4" value="no" style="endArrow=classic;html=1;" edge="1" parent="1" source="c" target="e"><mxGeometry relative="1" as="geometry"/></mxCell>
<mxCell id="e5" style="endArrow=classic;html=1;" edge="1" parent="1" source="d" target="f"><mxGeometry relative="1" as="geometry"/></mxCell>
</root></mxGraphModel></diagram></mxfile>
```

The call answers `{"pages": 1, "shapes": 6, "connectors": 5, "files": ["drawio.png", "drawio.svg", "drawio.pdf"]}` and leaves `drawio.png` (1389 by 429 pixels). Open it and compare it with what you meant:
which box is where, which arrow joins which boxes, whether each label fits its shape. Correct only the discrepancy you can name.

## Passing the diagram to another engine

The three files are in the exchange directory, where every engine reads. A page of the `scribus` engine takes the PNG, and a LaTeX document takes the PDF.

```python
import json
import scribus

scribus.newDocument(scribus.PAPER_A4_MM, (20, 20, 20, 20), scribus.PORTRAIT, 1,
                    scribus.UNIT_MILLIMETERS, scribus.NOFACINGPAGES, scribus.FIRSTPAGERIGHT, 1)
scribus.createText(20, 20, 170, 20, "title")
scribus.setText("A diagram in a page", "title")
scribus.setFont("DejaVu Sans Bold", "title")
scribus.setFontSize(22, "title")
scribus.createImage(20, 50, 170, 60, "figure")
scribus.loadImage(shared("drawio.png"), "figure")
scribus.setScaleImageToFrame(True, True, "figure")
pdf = export_pdf("page-with-diagram.pdf")
print("LMM_RESULT: " + json.dumps(pdf))
```

In LaTeX, `\includegraphics[width=\textwidth]{shared/drawio.pdf}` places the vector page. The SVG keeps its labels as HTML in a `foreignObject`: a browser shows them, Inkscape and Office show no text for them.

## The state

`get_state("drawio")` answers `{"render": null, "document": null}` before any script. Then `render` is the last file, `drawio.png` (`path`, `width`, `height`, `size_bytes`, and `changed`, true if something else replaced it since), and `document` gives the
`pages`, `shapes` and `connectors` of the last diagram.

## What is refused

The file is read before draw.io starts, and the call is `error` with the reason, line by line, for: a text that is not XML, a DOCTYPE or an entity, a root that is not `<mxfile>` or `<mxGraphModel>`, a page without cells, a missing root cell or layer, a cell whose
`parent` does not exist, a repeated id, a shape without `width` and `height` in its geometry or with a number that is not one, a connector whose `source` or `target` is not a cell (draw.io leaves it out silently), a connector with no end at all,
an image that is not a `data:` URI, a label that loads a file or an address (`<img src=...>`) or holds `<script>`, `<iframe>`, `<object>`, `<embed>`, `<link>`, `<meta>`, `<base>` or `<form>`, and a drawing wider than 8000 units (draw.io ends by a signal).
Connectors written without a geometry are drawn: the export normalises them.

## What goes wrong

- A label too long for its shape, two shapes on top of each other, an arrow that crosses a box and a style name that draw.io does not know (the shape is a plain rectangle) are not errors: look at the PNG.
- `status` `error` with `draw.io could not export the PNG (code 1)`: the message is draw.io's own, with its fontconfig and dbus noise removed. A diagram that passes the checks and still fails is a draw.io fault: reduce it until it draws.
- `draw.io was ended by SIGTRAP`: the program ran out of memory or of shared memory (`/dev/shm` holds 256 MiB). Draw fewer shapes or a smaller area.
- An unknown character is drawn with the fallback font; CJK text needs `fonts-noto-cjk` or a similar package.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. 720 shapes and 700 connectors take 10 s |
| `RLIMIT_CPU` | The seconds of the delay |
| `RLIMIT_DATA` (data segment) | 2 GiB per process (Chromium reserves much more address space than it uses, so the address space is not bounded) |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_FSIZE` | 256 MiB per file |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Script | `max_script_bytes` (256 KiB by default): about 1500 cells |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub.

## What does not work inside the sandbox

- Images by file or address, fonts that the system does not have, and links: a link is drawn as a link and never followed.
- The editor: no window opens, no file is opened for the operator, and the application's own files (`~/.config/draw.io`) are neither read nor written.
- Mermaid and CSV input, which draw.io Desktop accepts: the engine takes the draw.io XML only.
- Windows: the engine is not available there.

## When the engine answers `unavailable`

`/usr/bin/drawio` is missing or is not the one declared, `/opt/drawio` is not in `read_roots` (the link leads nowhere), or `bubblewrap` is not installed or too old (version 0.8 or later). `reason` says which.
