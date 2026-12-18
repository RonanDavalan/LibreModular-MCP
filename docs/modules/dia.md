# Dia engine

**Status: tried with Dia 0.98.0 (the `dia` package of Debian 13), driven by the Hub over MCP on stdio.** The answer to `get_state` before any script, the six-box flow chart of this guide exported to PNG, SVG and PDF
and looked at as an image, the same diagram placed in a page by the `scribus` engine and read again by the `pdf` engine, a dozen diagrams that Dia would have drawn wrong without saying so, and attempts to read the token
and a file of the home directory, to write outside the declared directories and to reach the network were observed through the Hub. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The script is the diagram: the XML of a `.dia` file (Dia also writes it compressed with gzip; write it plain). The Hub reads it, refuses with the reason what Dia would have drawn wrong without a word (see "What is refused"),
then starts `/usr/bin/dia` three times, inside a sandbox, without a window (`-n`), to export `LMM_SHARED_DIR/dia.svg`, `dia.pdf` and `dia.png` (20 pixels a centimetre). Each call replaces these files; a failed call leaves the
previous ones. The call prints `LMM_RESULT:` with the number of shapes and lines, and takes about a second.

The diagram you write opens unchanged in Dia.

## Configuration

```toml
[apps.dia]
enabled = true
mode = "cli"
```

`bubblewrap` and the Debian packages `python3` and `dia` must be installed (`sudo apt install bubblewrap python3 dia`). `libremodular-mcp engines` says whether the program is found.

## What a script sees

| Content | Access |
|---|---|
| `/usr` with Dia and its sheets, `/etc/fonts` and `/var/cache/fontconfig` | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and the display | None |

In `-n` mode Dia opens no window and no network socket; it only tries one local socket, a GTK "broadway" display in its own home directory, which does not exist (measured with `strace`).

## Writing a script

The diagram is the whole script: `<dia:diagram xmlns:dia="http://www.lysator.liu.se/~alla/dia/">`, a `<dia:diagramdata>` with the background (and, if you want it, a `paper`: without one the PDF is scaled down to one A4 page, landscape when the drawing is wider than high), then a `<dia:layer name="Background" visible="true" active="true">` of `<dia:object type="..." version="0" id="O0">` elements.
Units are centimetres, y grows downwards, and the drawing spans at most 600 of them.

- A **box** (`Flowchart - Box`, `Flowchart - Terminal`, `Flowchart - Diamond`, `Standard - Box`, `Standard - Ellipse`) has the attributes `obj_pos`, `obj_bb` (`<dia:rectangle val="x1,y1;x2,y2"/>`), `elem_corner`, `elem_width`, `elem_height`, `inner_color` with `show_background` true,
  and `text`: a `<dia:composite type="text">` of `string` (`<dia:string>#Read#</dia:string>`: the text is between two `#`), `font`, `height` (0.8), `pos` (where the text is centred), `color` and `alignment` (`<dia:enum val="1"/>`, centred).
- A **line** is `Standard - Line` (or `Standard - ZigZagLine`): `obj_pos`, `obj_bb`, `conn_endpoints` (two points), `numcp` 1, `end_arrow` 3 (a filled arrow), `end_arrow_length` and `end_arrow_width`, and
  `<dia:connections><dia:connection handle="0" to="O0" connection="4"/><dia:connection handle="1" to="O1" connection="3"/></dia:connections>`. Handle 0 is its start, handle 1 its end, `to` the id of an object and `connection`
  the number of a connection point of it. A box has eight, numbered 0 top left, 1 top middle, 2 top right, 3 middle left, 4 middle right, 5 bottom left, 6 bottom middle, 7 bottom right. `conn_endpoints` is where the line is drawn: Dia does not move it to the point on export, so put each end on the point it names (the Hub refuses a line that is more than half a centimetre away from it, for a `Standard - Box`, `Flowchart - Box`, `Flowchart - Terminal` or `Flowchart - Diamond`).
- Write `&amp;`, `&lt;` and `&gt;` in text. Give every object its own id.
- **Object types** are the ones of Dia's sheets (`Standard - ...`, `Flowchart - ...`, `UML - ...`, `Network - ...`, `Circuit - ...`, `BPMN - ...`, `Cisco - ...`); the list is in `/usr/share/dia/sheets/*.sheet`
  (`grep -h 'object name=' /usr/share/dia/sheets/*.sheet` in the `bash` engine). A type that Dia does not know is left out of the drawing with a warning: the call fails and names it.
- An image is `Standard - Image` with `obj_pos`, `obj_bb`, `elem_corner`, `elem_width`, `elem_height` and a `file` attribute (`<dia:string>#/path/to/logo.png#</dia:string>`): the absolute path of a file of the work or exchange directory, which `get_state` lists.

## Example

A flow chart of six boxes, written by the script and exported to PNG, SVG and PDF.

```xml
<?xml version="1.0" ?>
<dia:diagram xmlns:dia="http://www.lysator.liu.se/~alla/dia/">
  <dia:diagramdata>
    <dia:attribute name="background">
      <dia:color val="#ffffff"/>
    </dia:attribute>
  </dia:diagramdata>
  <dia:layer name="Background" visible="true" active="true">
    <dia:object type="Flowchart - Terminal" version="0" id="O0">
      <dia:attribute name="obj_pos">
        <dia:point val="1,1"/>
      </dia:attribute>
      <dia:attribute name="obj_bb">
        <dia:rectangle val="1,1;6,3.5"/>
      </dia:attribute>
      <dia:attribute name="elem_corner">
        <dia:point val="1,1"/>
      </dia:attribute>
      <dia:attribute name="elem_width">
        <dia:real val="5"/>
      </dia:attribute>
      <dia:attribute name="elem_height">
        <dia:real val="2.5"/>
      </dia:attribute>
      <dia:attribute name="inner_color">
        <dia:color val="#ffffff"/>
      </dia:attribute>
      <dia:attribute name="show_background">
        <dia:boolean val="true"/>
      </dia:attribute>
      <dia:attribute name="text">
        <dia:composite type="text">
          <dia:attribute name="string">
            <dia:string>#Start#</dia:string>
          </dia:attribute>
          <dia:attribute name="font">
            <dia:font family="sans" style="0" name="Helvetica"/>
          </dia:attribute>
          <dia:attribute name="height">
            <dia:real val="0.8"/>
          </dia:attribute>
          <dia:attribute name="pos">
            <dia:point val="3.5,2.5"/>
          </dia:attribute>
          <dia:attribute name="color">
            <dia:color val="#000000"/>
          </dia:attribute>
          <dia:attribute name="alignment">
            <dia:enum val="1"/>
          </dia:attribute>
        </dia:composite>
      </dia:attribute>
    </dia:object>
    <dia:object type="Flowchart - Box" version="0" id="O1">
      <dia:attribute name="obj_pos">
        <dia:point val="9,1"/>
      </dia:attribute>
      <dia:attribute name="obj_bb">
        <dia:rectangle val="9,1;14,3.5"/>
      </dia:attribute>
      <dia:attribute name="elem_corner">
        <dia:point val="9,1"/>
      </dia:attribute>
      <dia:attribute name="elem_width">
        <dia:real val="5"/>
      </dia:attribute>
      <dia:attribute name="elem_height">
        <dia:real val="2.5"/>
      </dia:attribute>
      <dia:attribute name="inner_color">
        <dia:color val="#ffffff"/>
      </dia:attribute>
      <dia:attribute name="show_background">
        <dia:boolean val="true"/>
      </dia:attribute>
      <dia:attribute name="text">
        <dia:composite type="text">
          <dia:attribute name="string">
            <dia:string>#Read#</dia:string>
          </dia:attribute>
          <dia:attribute name="font">
            <dia:font family="sans" style="0" name="Helvetica"/>
          </dia:attribute>
          <dia:attribute name="height">
            <dia:real val="0.8"/>
          </dia:attribute>
          <dia:attribute name="pos">
            <dia:point val="11.5,2.5"/>
          </dia:attribute>
          <dia:attribute name="color">
            <dia:color val="#000000"/>
          </dia:attribute>
          <dia:attribute name="alignment">
            <dia:enum val="1"/>
          </dia:attribute>
        </dia:composite>
      </dia:attribute>
    </dia:object>
    <dia:object type="Flowchart - Diamond" version="0" id="O2">
      <dia:attribute name="obj_pos">
        <dia:point val="17,0.5"/>
      </dia:attribute>
      <dia:attribute name="obj_bb">
        <dia:rectangle val="17,0.5;23,4.0"/>
      </dia:attribute>
      <dia:attribute name="elem_corner">
        <dia:point val="17,0.5"/>
      </dia:attribute>
      <dia:attribute name="elem_width">
        <dia:real val="6"/>
      </dia:attribute>
      <dia:attribute name="elem_height">
        <dia:real val="3.5"/>
      </dia:attribute>
      <dia:attribute name="inner_color">
        <dia:color val="#ffffff"/>
      </dia:attribute>
      <dia:attribute name="show_background">
        <dia:boolean val="true"/>
      </dia:attribute>
      <dia:attribute name="text">
        <dia:composite type="text">
          <dia:attribute name="string">
            <dia:string>#Valid?#</dia:string>
          </dia:attribute>
          <dia:attribute name="font">
            <dia:font family="sans" style="0" name="Helvetica"/>
          </dia:attribute>
          <dia:attribute name="height">
            <dia:real val="0.8"/>
          </dia:attribute>
          <dia:attribute name="pos">
            <dia:point val="20.0,2.5"/>
          </dia:attribute>
          <dia:attribute name="color">
            <dia:color val="#000000"/>
          </dia:attribute>
          <dia:attribute name="alignment">
            <dia:enum val="1"/>
          </dia:attribute>
        </dia:composite>
      </dia:attribute>
    </dia:object>
    <dia:object type="Flowchart - Box" version="0" id="O3">
      <dia:attribute name="obj_pos">
        <dia:point val="27,1"/>
      </dia:attribute>
      <dia:attribute name="obj_bb">
        <dia:rectangle val="27,1;32,3.5"/>
      </dia:attribute>
      <dia:attribute name="elem_corner">
        <dia:point val="27,1"/>
      </dia:attribute>
      <dia:attribute name="elem_width">
        <dia:real val="5"/>
      </dia:attribute>
      <dia:attribute name="elem_height">
        <dia:real val="2.5"/>
      </dia:attribute>
      <dia:attribute name="inner_color">
        <dia:color val="#ffffff"/>
      </dia:attribute>
      <dia:attribute name="show_background">
        <dia:boolean val="true"/>
      </dia:attribute>
      <dia:attribute name="text">
        <dia:composite type="text">
          <dia:attribute name="string">
            <dia:string>#Render#</dia:string>
          </dia:attribute>
          <dia:attribute name="font">
            <dia:font family="sans" style="0" name="Helvetica"/>
          </dia:attribute>
          <dia:attribute name="height">
            <dia:real val="0.8"/>
          </dia:attribute>
          <dia:attribute name="pos">
            <dia:point val="29.5,2.5"/>
          </dia:attribute>
          <dia:attribute name="color">
            <dia:color val="#000000"/>
          </dia:attribute>
          <dia:attribute name="alignment">
            <dia:enum val="1"/>
          </dia:attribute>
        </dia:composite>
      </dia:attribute>
    </dia:object>
    <dia:object type="Flowchart - Box" version="0" id="O4">
      <dia:attribute name="obj_pos">
        <dia:point val="17,8"/>
      </dia:attribute>
      <dia:attribute name="obj_bb">
        <dia:rectangle val="17,8;23,10.5"/>
      </dia:attribute>
      <dia:attribute name="elem_corner">
        <dia:point val="17,8"/>
      </dia:attribute>
      <dia:attribute name="elem_width">
        <dia:real val="6"/>
      </dia:attribute>
      <dia:attribute name="elem_height">
        <dia:real val="2.5"/>
      </dia:attribute>
      <dia:attribute name="inner_color">
        <dia:color val="#ffcccc"/>
      </dia:attribute>
      <dia:attribute name="show_background">
        <dia:boolean val="true"/>
      </dia:attribute>
      <dia:attribute name="text">
        <dia:composite type="text">
          <dia:attribute name="string">
            <dia:string>#Error#</dia:string>
          </dia:attribute>
          <dia:attribute name="font">
            <dia:font family="sans" style="0" name="Helvetica"/>
          </dia:attribute>
          <dia:attribute name="height">
            <dia:real val="0.8"/>
          </dia:attribute>
          <dia:attribute name="pos">
            <dia:point val="20.0,9.5"/>
          </dia:attribute>
          <dia:attribute name="color">
            <dia:color val="#000000"/>
          </dia:attribute>
          <dia:attribute name="alignment">
            <dia:enum val="1"/>
          </dia:attribute>
        </dia:composite>
      </dia:attribute>
    </dia:object>
    <dia:object type="Flowchart - Terminal" version="0" id="O5">
      <dia:attribute name="obj_pos">
        <dia:point val="27,8"/>
      </dia:attribute>
      <dia:attribute name="obj_bb">
        <dia:rectangle val="27,8;32,10.5"/>
      </dia:attribute>
      <dia:attribute name="elem_corner">
        <dia:point val="27,8"/>
      </dia:attribute>
      <dia:attribute name="elem_width">
        <dia:real val="5"/>
      </dia:attribute>
      <dia:attribute name="elem_height">
        <dia:real val="2.5"/>
      </dia:attribute>
      <dia:attribute name="inner_color">
        <dia:color val="#ccffcc"/>
      </dia:attribute>
      <dia:attribute name="show_background">
        <dia:boolean val="true"/>
      </dia:attribute>
      <dia:attribute name="text">
        <dia:composite type="text">
          <dia:attribute name="string">
            <dia:string>#Done#</dia:string>
          </dia:attribute>
          <dia:attribute name="font">
            <dia:font family="sans" style="0" name="Helvetica"/>
          </dia:attribute>
          <dia:attribute name="height">
            <dia:real val="0.8"/>
          </dia:attribute>
          <dia:attribute name="pos">
            <dia:point val="29.5,9.5"/>
          </dia:attribute>
          <dia:attribute name="color">
            <dia:color val="#000000"/>
          </dia:attribute>
          <dia:attribute name="alignment">
            <dia:enum val="1"/>
          </dia:attribute>
        </dia:composite>
      </dia:attribute>
    </dia:object>
    <dia:object type="Standard - Line" version="0" id="O6">
      <dia:attribute name="obj_pos">
        <dia:point val="6,2.25"/>
      </dia:attribute>
      <dia:attribute name="obj_bb">
        <dia:rectangle val="6,2.25;9,2.25"/>
      </dia:attribute>
      <dia:attribute name="conn_endpoints">
        <dia:point val="6,2.25"/>
        <dia:point val="9,2.25"/>
      </dia:attribute>
      <dia:attribute name="numcp">
        <dia:int val="1"/>
      </dia:attribute>
      <dia:attribute name="end_arrow">
        <dia:enum val="3"/>
      </dia:attribute>
      <dia:attribute name="end_arrow_length">
        <dia:real val="0.5"/>
      </dia:attribute>
      <dia:attribute name="end_arrow_width">
        <dia:real val="0.5"/>
      </dia:attribute>
      <dia:connections>
        <dia:connection handle="0" to="O0" connection="4"/>
        <dia:connection handle="1" to="O1" connection="3"/>
      </dia:connections>
    </dia:object>
    <dia:object type="Standard - Line" version="0" id="O7">
      <dia:attribute name="obj_pos">
        <dia:point val="14,2.25"/>
      </dia:attribute>
      <dia:attribute name="obj_bb">
        <dia:rectangle val="14,2.25;17,2.25"/>
      </dia:attribute>
      <dia:attribute name="conn_endpoints">
        <dia:point val="14,2.25"/>
        <dia:point val="17,2.25"/>
      </dia:attribute>
      <dia:attribute name="numcp">
        <dia:int val="1"/>
      </dia:attribute>
      <dia:attribute name="end_arrow">
        <dia:enum val="3"/>
      </dia:attribute>
      <dia:attribute name="end_arrow_length">
        <dia:real val="0.5"/>
      </dia:attribute>
      <dia:attribute name="end_arrow_width">
        <dia:real val="0.5"/>
      </dia:attribute>
      <dia:connections>
        <dia:connection handle="0" to="O1" connection="4"/>
        <dia:connection handle="1" to="O2" connection="3"/>
      </dia:connections>
    </dia:object>
    <dia:object type="Standard - Line" version="0" id="O8">
      <dia:attribute name="obj_pos">
        <dia:point val="23,2.25"/>
      </dia:attribute>
      <dia:attribute name="obj_bb">
        <dia:rectangle val="23,2.25;27,2.25"/>
      </dia:attribute>
      <dia:attribute name="conn_endpoints">
        <dia:point val="23,2.25"/>
        <dia:point val="27,2.25"/>
      </dia:attribute>
      <dia:attribute name="numcp">
        <dia:int val="1"/>
      </dia:attribute>
      <dia:attribute name="end_arrow">
        <dia:enum val="3"/>
      </dia:attribute>
      <dia:attribute name="end_arrow_length">
        <dia:real val="0.5"/>
      </dia:attribute>
      <dia:attribute name="end_arrow_width">
        <dia:real val="0.5"/>
      </dia:attribute>
      <dia:connections>
        <dia:connection handle="0" to="O2" connection="4"/>
        <dia:connection handle="1" to="O3" connection="3"/>
      </dia:connections>
    </dia:object>
    <dia:object type="Standard - Line" version="0" id="O9">
      <dia:attribute name="obj_pos">
        <dia:point val="20,4"/>
      </dia:attribute>
      <dia:attribute name="obj_bb">
        <dia:rectangle val="20,4;20,8"/>
      </dia:attribute>
      <dia:attribute name="conn_endpoints">
        <dia:point val="20,4"/>
        <dia:point val="20,8"/>
      </dia:attribute>
      <dia:attribute name="numcp">
        <dia:int val="1"/>
      </dia:attribute>
      <dia:attribute name="end_arrow">
        <dia:enum val="3"/>
      </dia:attribute>
      <dia:attribute name="end_arrow_length">
        <dia:real val="0.5"/>
      </dia:attribute>
      <dia:attribute name="end_arrow_width">
        <dia:real val="0.5"/>
      </dia:attribute>
      <dia:connections>
        <dia:connection handle="0" to="O2" connection="6"/>
        <dia:connection handle="1" to="O4" connection="1"/>
      </dia:connections>
    </dia:object>
    <dia:object type="Standard - Line" version="0" id="O10">
      <dia:attribute name="obj_pos">
        <dia:point val="29.5,3.5"/>
      </dia:attribute>
      <dia:attribute name="obj_bb">
        <dia:rectangle val="29.5,3.5;29.5,8"/>
      </dia:attribute>
      <dia:attribute name="conn_endpoints">
        <dia:point val="29.5,3.5"/>
        <dia:point val="29.5,8"/>
      </dia:attribute>
      <dia:attribute name="numcp">
        <dia:int val="1"/>
      </dia:attribute>
      <dia:attribute name="end_arrow">
        <dia:enum val="3"/>
      </dia:attribute>
      <dia:attribute name="end_arrow_length">
        <dia:real val="0.5"/>
      </dia:attribute>
      <dia:attribute name="end_arrow_width">
        <dia:real val="0.5"/>
      </dia:attribute>
      <dia:connections>
        <dia:connection handle="0" to="O3" connection="6"/>
        <dia:connection handle="1" to="O5" connection="1"/>
      </dia:connections>
    </dia:object>
  </dia:layer>
</dia:diagram>
```

The call answers `{"pages": 1, "shapes": 6, "connectors": 5, "files": ["dia.png", "dia.svg", "dia.pdf"]}` and leaves `dia.png` (625 by 204 pixels). Open it and compare it with what you meant: which box is where, which arrow joins which boxes.
Correct only the discrepancy you can name.

## Passing the diagram to another engine

The three files are in the exchange directory, where every engine reads. A page of the `scribus` engine takes the PNG, and a LaTeX document takes the PDF (`\includegraphics[width=\textwidth]{shared/dia.pdf}`).

```python
import json
import scribus

scribus.newDocument(scribus.PAPER_A4_MM, (20, 20, 20, 20), scribus.PORTRAIT, 1,
                    scribus.UNIT_MILLIMETERS, scribus.NOFACINGPAGES, scribus.FIRSTPAGERIGHT, 1)
scribus.createText(20, 20, 170, 20, "title")
scribus.setText("A diagram in a page", "title")
scribus.setFont("DejaVu Sans Bold", "title")
scribus.setFontSize(22, "title")
scribus.createImage(20, 50, 170, 55, "figure")
scribus.loadImage(shared("dia.png"), "figure")
scribus.setScaleImageToFrame(True, True, "figure")
pdf = export_pdf("page-with-diagram.pdf")
print("LMM_RESULT: " + json.dumps(pdf))
```

## The state

`get_state("dia")` answers `{"render": null, "document": null}` before any script. Then `render` is the last file, `dia.png` (`path`, `width`, `height`, `size_bytes`, and `changed`, true if something else replaced it since), and `document` gives
the `pages` (always 1), `shapes`, `connectors` and `warnings` of the last diagram.

## What is refused

The file is read before Dia starts, and the call is `error` with the reason for: a text that is not XML, a DOCTYPE or an entity, a root that is not `<dia:diagram>`, no layer, no object, an object without id or type, a repeated id, a connection to an object
that does not exist, a connection without numeric `handle` and `connection`, an `obj_bb` that is not a rectangle, a line whose end is more than half a centimetre from the connection point it names, an image file outside the work and exchange directories, and a drawing wider than 600 centimetres (Dia then writes an image that is empty).
After the export, an object type that Dia reports as unknown fails the call and is named, and a file that Dia did not write (it exits 0 for a format or a folder it cannot use) is an error, never a success.

## What goes wrong

- A label longer than its box and two boxes on top of each other are not errors: look at the PNG.
- `Dia does not know the object type 'X'`: write one of the types of the sheets.
- `Dia was ended by SIGABRT`: Dia ends by a signal when its input file is missing; the engine always gives it one, so this is a fault of Dia itself on the diagram. Reduce it until it draws.
- The PNG of Dia is 20 pixels a centimetre and cannot be enlarged by an option of the export. For a larger picture use the SVG or the PDF.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout` |
| `RLIMIT_CPU` | The seconds of the delay |
| `RLIMIT_AS` (address space) | 2 GiB per process |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_FSIZE` | 256 MiB per file |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Script | `max_script_bytes` (256 KiB by default) |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub.

## What does not work inside the sandbox

- Images outside the work and exchange directories, and every address.
- The editor and its plug-ins: no window opens, and Dia's Python plug-in is not used.
- Other export formats of Dia (`eps`, `tex`, `dxf`...): the engine writes PNG, SVG and PDF.
- Windows: the engine is not available there.

## When the engine answers `unavailable`

`/usr/bin/dia` is missing (`sudo apt install dia`), or `bubblewrap` is not installed or too old (version 0.8 or later). `reason` says which.
