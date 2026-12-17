# Scribus engine

**Status: tried with Scribus 1.6.3 (Debian 13), driven by the Hub over MCP on stdio.** The answer to `get_state` before any script, the script
of this guide with a figure drawn by the `graphviz` engine, the PDF read again by the `pdf` engine (pages and words) and the page images that were
looked at, a PNG export, every refusal listed below, and attempts to read, write, connect and start programs from the script were observed through
the Hub. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The Hub runs each script in a new Scribus process inside a sandbox, without a window (`-platform offscreen`): the script is Python, run by the
interpreter of Scribus, and its whole scripting API is `import scribus` ([Scripter pages of the Scribus documentation](https://docs.scribus.net)).
The script lays out frames of text and pictures on pages, and exports the document to a PDF file for print or to a PNG image. The PDF goes to
the exchange directory, where the `pdf` engine reads it again and where the other engines write the pictures a page can use.

## Configuration

```toml
[apps.scribus]
enabled = true
```

`bubblewrap`, `python3` and the Debian package `scribus` must be installed (`sudo apt install bubblewrap python3 scribus`). The text needs
fonts: Scribus uses those of the machine (`fonts-dejavu` and `fonts-liberation` come with it by recommendation). Scribus is installed by you and
never redistributed by this project.

## What a script sees

| Content | Access |
|---|---|
| `/usr` with the application, its data and the fonts | Read |
| The work directory, `LMM_WORK_DIR`, and the exchange directory, `LMM_SHARED_DIR` | Read and write |
| The directories of `read_roots` | Read |
| The directories of `extra_write_roots` | Read and write |
| A home directory at the usual path, and `/tmp` | Empty at the start of each script, in memory, gone at the end |
| The token, the configuration and the audit journal of the Hub | None, even under a declared directory |
| The network, local sockets of the machine and your display | None |

The script runs in the interpreter of Scribus, which is a complete Python: it can read, write, start programs and open sockets like any
Python script. Nothing in the Hub sees inside it, and the sandbox alone holds it in the table above (a Scribus without the sandbox read a file of
the home directory, wrote under `/tmp`, started `/bin/echo` and connected to a local port).

## Writing a script

`shared`, `export_pdf`, `export_png` and `RenderError` are already defined; `import scribus` is the script's to write.

| Need | Line |
|---|---|
| A document, in millimetres, A4 | `scribus.newDocument(scribus.PAPER_A4_MM, (20, 20, 20, 20), scribus.PORTRAIT, 1, scribus.UNIT_MILLIMETERS, scribus.NOFACINGPAGES, scribus.FIRSTPAGERIGHT, 1)` |
| A text frame (x, y, width, height, name) | `scribus.createText(20, 20, 170, 20, "title")`, then `scribus.setText("...", "title")` |
| A font, by the name `getFontNames()` lists | `scribus.setFont("DejaVu Sans Bold", "title")`, `scribus.setFontSize(22, "title")` |
| Columns in a frame | `scribus.setColumns(2, "body")`, `scribus.setColumnGap(8, "body")` |
| Text that flows from one frame to the next | `scribus.linkTextFrames("first", "second")` |
| A picture | `scribus.createImage(20, 130, 170, 70, "figure")`, `scribus.loadImage(shared("graphviz.png"), "figure")`, `scribus.setScaleImageToFrame(True, True, "figure")` |
| Another page | `scribus.newPage(-1)` |
| The PDF, in the exchange directory | `export_pdf("page.pdf")` |
| One page as a PNG image, 1240 pixels wide | `export_png("page.png", width=1240, page=1)` |
| Keep a document for a later script | `scribus.saveDocAs(shared("page.sla"))`, then `scribus.openDoc(shared("page.sla"))` |
| A value in the answer | `print("LMM_RESULT: " + json.dumps(value))` as the last line |

Sizes and positions are in the unit of the document. A picture is a PNG, JPEG, TIFF or PDF file; an SVG file is not loaded. `print` and
the traceback of an error come back in `stdout` and `stderr`.

## Example

A page with a title, a text in two columns and a figure drawn by the `graphviz` engine. Draw the figure first, with a `graphviz` script:

```dot
digraph G {
  rankdir=LR;
  node [shape=box, style=filled, fillcolor="#fde8c8"];
  Script -> Scribus -> PDF;
  Script -> Graphviz -> Scribus;
}
```

Then the page, with the `scribus` engine:

```python
import json
import scribus

scribus.newDocument(scribus.PAPER_A4_MM, (20, 20, 20, 20), scribus.PORTRAIT, 1,
                    scribus.UNIT_MILLIMETERS, scribus.NOFACINGPAGES, scribus.FIRSTPAGERIGHT, 1)

scribus.createText(20, 20, 170, 20, "title")
scribus.setText("A page laid out by a script", "title")
scribus.setFont("DejaVu Sans Bold", "title")
scribus.setFontSize(22, "title")

scribus.createText(20, 45, 170, 70, "body")
scribus.setText("Scribus lays out pages for print. A model writes the frames, the text and the "
                "pictures; the Hub runs the script without a window and returns the PDF. " * 7, "body")
scribus.setFont("DejaVu Serif Book", "body")
scribus.setFontSize(10, "body")
scribus.setColumns(2, "body")
scribus.setColumnGap(8, "body")

scribus.createImage(20, 125, 170, 60, "figure")
scribus.loadImage(shared("graphviz.png"), "figure")
scribus.setScaleImageToFrame(True, True, "figure")

scribus.createText(20, 188, 170, 8, "caption")
scribus.setText("Figure: drawn by the graphviz engine.", "caption")
scribus.setFont("DejaVu Serif Italic", "caption")
scribus.setFontSize(8, "caption")

pdf = export_pdf("page.pdf")
export_png("page.png", width=1240)
print("LMM_RESULT: " + json.dumps(pdf))
```

The answer gives in `result` the path of the PDF, its pages, its size, the number of objects and the fonts of the text frames. Read the PDF
again with a `pdf` script (`shutil.copyfile(shared("page.pdf"), os.environ["LMM_DOCUMENT"])`, then `get_state("pdf")` gives the pages and their words), and open
the page images before you say the page is right: the words of the title, of the two columns and of the caption must be there, and the figure must be seen.

## The state

`get_state("scribus")` gives `state.render`: `null` before the first export, then `path`, `size_bytes` of the last file, its `pages` for a PDF
or its `width` and `height` for a PNG, with `changed` true when something else replaced it, or `error`; and `state.document`: the `pages`,
`objects` and `fonts` of the document at that export.

## What goes wrong

Scribus keeps silent about what the Hub refuses; each refusal is a `RenderError` whose message says what to change, and the file written by a
previous export stays as it was.

- A script that raises, has a syntax error or calls `sys.exit` with a code other than 0 is an error: Scribus alone would end with code 0 and
  throw away what the script printed.
- `export_pdf` and `export_png` refuse a document without any object, a picture frame whose file was not loaded (Scribus raises nothing for
  a missing file or a file that is not a picture: `loadImage` is followed by the export that says it), and a text that does not fit its frame
  (the rest would not be printed): enlarge the frame, shorten the text, link a frame, or pass `allow_overflow=True`.
- `scribus.newDocument(scribus.PAPER_A4, ...)` with `UNIT_MILLIMETERS` would make a page 595 mm wide: the `PAPER_*` constants are in points. Use the
  `PAPER_*_MM` constants, or `UNIT_POINTS`, or write the size, `(210, 297)`.
- The default font of Scribus, Arial, may not be installed: `scribus.setFont` with a name of `scribus.getFontNames()` raises when the name
  is unknown. The names carry the style (`DejaVu Serif Book`, `DejaVu Sans Bold`).
- An SVG file is not a picture of an image frame. Draw with `inkscape` or `graphviz` to a PNG file and load that.

## Limits

| Limit | Value |
|---|---|
| Wall-clock time | `default_timeout_s` (30 s by default); every process of the sandbox is then killed, and the answer is `timeout`. A first script of a work directory reads the fonts of the machine (13 s with 3 200 fonts) and later ones reuse that list (1 to 3 s). |
| `RLIMIT_CPU` | The seconds of the delay |
| `RLIMIT_AS` (address space) | 2 GiB by default (a run was measured at 0.8 GiB) per process |
| `RLIMIT_NOFILE` | 256 open files |
| `RLIMIT_CORE` | 0: no core dump |
| Processes and threads at once | 256 |
| Home directory, `/tmp` and `/dev/shm` | 256 MiB each |
| Output | `max_output_bytes` per stream; the rest is read and dropped |

Nothing outlives the call: every process started by a script ends with it, and with the Hub. The list of fonts is the only thing kept, in the
work directory (`checkfonts150.xml`, which `artifacts` lists).

## What does not work inside the sandbox

- Scribus windows, dialogs and its own settings: there is no window, and the home directory of the sandbox is empty.
- Fonts that are in your home directory (`~/.fonts`): only those of the system are seen.
- Pictures and documents outside the directories of the table above.

## When the engine answers `unavailable`

`/usr/bin/scribus` is missing, or `bubblewrap` is not installed or too old (version 0.8 or later). `reason` says which.
