# PDF form engine

**Status: tried with pypdf 5.4.0, Poppler 25.03.0 and reportlab 4.3.1 (Debian 13), driven by the Hub
over MCP on stdio.** On dummy forms made for the trial, the field list, the page images, the filling of
text, check box, radio button, drop-down and list fields with accented values, a copy handed to the
operator, and the refusal of XFA and password-protected documents were observed through the Hub. So were,
on a two-page form without fields, the page sizes, words and grid images, and text and crosses laid over
the pages; the overlay was also checked on cropped and rotated pages. The filled copies were opened in
Okular 25.04.2. It is not available on Windows.

With the pypdf of other distributions, in containers and without the Hub, the filling script below was
checked with pypdf 4.0.2, 4.2.0, 6.20.1 and 7.2.0. It does not run with pypdf 3.4.1 (Debian 12), which
has neither `clone_from` nor `auto_regenerate`; there `get_state` reads the form and `Overlay` writes on
the pages.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The model fills a PDF form with a Python script and [pypdf](https://pypdf.readthedocs.io/): the fields
of an AcroForm, or, on a form without fields, text and crosses laid over its pages. The operator reads the filled copy in a PDF reader such as
Okular, signs it and sends it: the engine does neither.

Each workspace keeps one working document, `current.pdf`. A first script copies the form into it, the
next ones fill it. `get_state("pdf")` describes that document and renders its pages to images. Each
script is one process of `/usr/bin/python3` inside the [sandbox](python.md) of the process engines.

## What leaves the machine

**Every value the model reads or writes is sent to the company that provides that model**: the field
values and the words of the pages listed by `get_state`, the scripts it writes, the pages it opens as
images. A form holds
personal data: use this engine only with a provider you accept to give them to, or with a model that
runs on your machine.

The audit journal of the Hub records each call, with the size and the fingerprint of the script, and
never its text, even with `audit_script_text = true`. The working document and the page images stay
in the private runtime directory of your session.

## Configuration

```bash
sudo apt install bubblewrap python3-pypdf python3-reportlab poppler-utils fonts-dejavu-core
mkdir -p /home/alice/Documents/forms /home/alice/Documents/filled
```

```toml
[apps.pdf]
enabled = true
mode = "cli"

[security]
read_roots = ["/home/alice/Documents/forms"]
extra_write_roots = ["/home/alice/Documents/filled"]
```

What to adapt: the two directories are yours. `read_roots` holds the forms the model may read;
`extra_write_roots` receives the filled copies. Keep the originals out of every write directory: the
sandbox then makes them impossible to rewrite.

## Reading the form

`get_state("pdf")` returns, in `state`:

| Key | Content |
|---|---|
| `page_count`, `form`, `encrypted` | `form` is `acroform` when the document has fields, `none` otherwise |
| `fields` | One entry per field: `name` (the full name, `parent.child` for a nested field), `type` (`text`, `checkbox`, `radio`, `combo`, `list`, `button`, `signature`), `page`, `value`, and when they apply `options`, `multiline`, `max_length`, `required`, `read_only`, `pages`, `value_stored_as_text` |
| `signatures` | The signature fields, with `name`, `page` and `signed` |
| `pages` | One entry per page: `number`, `width`, `height`, `image` and `grid`, and `words` or `words_file` |
| `render_error`, `grid_error`, `text_error` | Present when the page images, the grid images or the words could not be made |

Lengths are in points (1/72 inch), counted **from the top left corner of the page as a reader displays
it**, after its cropping and rotation: x to the right, y downward. For the first 50 pages:

- `image` is the path of a PNG file of the page, whose long side is 1200 pixels;
- `grid` is the path of the same image under a coordinate grid: a line every 10 points, a stronger,
  numbered line every 50;
- `words` lists the text the page carries, one `[x0, y0, x1, y1, word]` per word, with the left, top,
  right and bottom of its box. A scanned page carries no text. Past 256 KiB of words in all, a page has
  `words_file` instead, the path of a JSON file with the same list, which a script can read.

Later pages have `width` and `height` only.

For a check box or a radio button, `options` lists the values it takes, `/Off` included. For a
drop-down or a list, each option has the `value` to write and the `label` shown.
`value_stored_as_text: true` says that the value of a button was stored as text: the page image shows it,
the form of a PDF reader does not. The filling script below corrects it.

`state` is empty, and `warnings` gives the reason, when the document cannot be used:

- `EmptyDocument`: no form was copied yet.
- `XfaForm`: an XFA form. Its fields and appearance live in an XML layer that pypdf does not fill and
  the page images do not show. Ask the operator for an AcroForm version.
- `PasswordProtected`: the document asks for a password to be opened. A document encrypted with an
  empty password is opened; the copy that pypdf writes is no longer encrypted.

## The three scripts

Copy the form. Use `copyfile`, which copies the content only:

```python
import os
import shutil

shutil.copyfile("/home/alice/Documents/forms/request.pdf", os.environ["LMM_DOCUMENT"])
```

Read `get_state("pdf")`, then fill the fields with the names and options it gave. This example uses
the fields of one particular form:

```python
import os

from pypdf import PdfWriter
from pypdf.generic import ArrayObject, NameObject, NumberObject, TextStringObject

document = os.environ["LMM_DOCUMENT"]
writer = PdfWriter(clone_from=document)

# Text, drop-down, check box and radio button fields: full name and value.
values = {
    "nom": "Lefèvre-Œuillet",
    "prénom": "Zoé",
    "civilite": "/madame",
    "pays": "Côte d’Ivoire",
    "case_logement": "/Yes",
    "case_santé": "/Yes",
    "observations": "Première ligne : été, où, ça.\nSeconde ligne.",
    "adresse.rue": "12, allée des Frênes",
    "adresse.ville": "Orléans",
}
for page in writer.pages:
    if "/Annots" in page:
        writer.update_page_form_field_values(page, values, auto_regenerate=False)

# List fields are set by hand: the value and the position of its option.
lists = {"langue": "de"}
for page in writer.pages:
    for annotation in page.get("/Annots", []):
        field = annotation.get_object()
        name = field.get("/T")
        if name in lists:
            options = [option.get_object() for option in field["/Opt"]]
            values = [option[0] if isinstance(option, list) else option for option in options]
            field[NameObject("/V")] = TextStringObject(lists[name])
            field[NameObject("/I")] = ArrayObject([NumberObject(values.index(lists[name]))])
            field.pop("/AP", None)

# pypdf 5.4.0 stores the value of radio buttons as text, pypdf 4 that of check boxes too; a PDF
# reader expects a name.
for page in writer.pages:
    for annotation in page.get("/Annots", []):
        field = annotation.get_object()
        if "/T" not in field and "/Parent" in field:
            field = field["/Parent"].get_object()
        value = field.get("/V")
        if field.get("/FT") == "/Btn" and isinstance(value, TextStringObject) and value.startswith("/"):
            field[NameObject("/V")] = NameObject(value)

writer.write(document)
```

Then call `get_state("pdf")` again: compare every `value`, and **open every page image** before you
say the form is filled.

Hand the copy to the operator under a new name. `"xb"` refuses to replace a file:

```python
import os
import shutil

with open(os.environ["LMM_DOCUMENT"], "rb") as filled:
    with open("/home/alice/Documents/filled/request-filled.pdf", "xb") as copy:
        shutil.copyfileobj(filled, copy)
```

The operator then opens that copy, checks every field, signs it and sends it.

## Forms without fields

A form made to be printed has lines and boxes but no field: `fields` is empty and `form` is `none`. The
script writes over the pages. The text of the page stays text, and nothing is turned into an image.

Every script of this engine receives `Overlay`, which draws with
[reportlab](https://docs.reportlab.com/) and merges with pypdf:

| Call | Effect |
|---|---|
| `sheet = Overlay()` | Opens the working document; `Overlay(path)` opens another file of a write directory |
| `sheet.size(page)` | The `(width, height)` of a page; pages are numbered from 1 |
| `sheet.text(page, x, y, text, size=11, max_width=None, align="left")` | Writes black text. `y` is the **baseline**, the line the letters stand on. `align` is `left`, `center` or `right`: what `x` is for each line. `\n` starts a new line 1.2 sizes lower. With `max_width`, the size shrinks until the longest line fits. Returns the `size` and `width` used |
| `sheet.tick(page, (x0, y0, x1, y1))` | Draws a cross inside the box with these top left and bottom right corners |
| `sheet.save()` | Merges everything into the document. Nothing is written before it |

To find the positions, open the `grid` image of each page and read the coordinates of its lines and
boxes; `words` gives the place of each label exactly. Write on a line with `y` 2 to 4 points above it.

Copy the form and write everything **in one script**. This example is for one particular form of two
pages:

```python
import os
import shutil

shutil.copyfile("/home/alice/Documents/forms/printed.pdf", os.environ["LMM_DOCUMENT"])

sheet = Overlay()
# Page 1: the baseline of a text sits a few points above its line.
sheet.text(1, 100, 101, "Lefèvre-Œuillet", max_width=226)
sheet.text(1, 400, 101, "Zoé", max_width=132)
sheet.text(1, 117, 136, "14/03/1987", max_width=130)
sheet.text(1, 288, 136, "Saint-Étienne-du-Rouvray", max_width=244)
sheet.tick(1, (140, 167, 152, 179))
sheet.text(1, 117, 216, "12, allée des Frênes", max_width=415)
sheet.text(1, 64, 246, "Bâtiment B, escalier 2 — porte « Œillet »", max_width=468)
sheet.text(1, 135, 281, "45000", max_width=83)
sheet.text(1, 303, 281, "Orléans", max_width=229)
# One character per box: boxes 18 points wide, every 22 points.
for index, character in enumerate("A7Q2-0958K"):
    sheet.text(1, 69 + 22 * index, 354, character, size=14, align="center")
# Page 2.
sheet.tick(2, (80, 110, 92, 122))
sheet.tick(2, (80, 162, 92, 174))
sheet.text(2, 66, 280, "Demande de logement après un déménagement.\n"
           "Joindre l’avis d’imposition ; coût : 120 €.\n"
           "Correspondant polonais : Łukasz Źródło.", max_width=462)
sheet.text(2, 106, 420, "Orléans", max_width=170)
sheet.text(2, 326, 420, "01/12/2026", max_width=120)
sheet.save()
```

Call `get_state("pdf")` and **open every page image**: each text must stand in its line or its box,
without touching a label. To correct a position, run the whole script again with new numbers: it starts
from a fresh copy of the form, so nothing is written twice. Then hand the copy to the operator, as in the
last of the three scripts above.

## What goes wrong

- A check box or radio button given a value that is not one of its `options` is left unchecked,
  without an error.
- Without the last loop of the filling script, a radio button filled by pypdf 5.4.0 is drawn in the
  page image and read back by pypdf, yet no button is selected when Okular shows the form. Keep the
  loop, and check that no field has `value_stored_as_text`.
- pypdf 5.4.0 raises `TypeError` when `update_page_form_field_values` sets a list field whose options
  are pairs of value and label: set list fields as in the example.
- Do not use `auto_regenerate=True`: in the page images made with it during the trial, the selected
  radio button did not show.
- In a **field**, some characters outside the Western European set (`ő`, `ź`, Greek letters) are
  stored correctly and drawn wrong or without their accent. The French accents, `œ`, `Ÿ` and `€` were
  drawn correctly. Look at the image.
- `Overlay` writes those characters with DejaVu Sans, the whole text of the call included, and raises
  `ValueError` for a character that neither Helvetica nor DejaVu Sans has, Chinese for instance.
- `Overlay` raises `ValueError` for a text or a box that leaves the page, a text that does not fit its
  `max_width` at size 5, a tab or another control character, and an XFA or password-protected document.
  It does not know where the lines of the form are: only the page image shows a text over a label.
- A script that ends without `save()` writes nothing, and says so in `stderr`.
- Where the standard PDF fonts are not installed, the page images draw Helvetica with a substitute font,
  whose spacing differs a little from what a PDF reader shows. With no font at all, as in a bare Arch
  Linux container, the text is missing from the images: install DejaVu.
- `save()` called twice on new calls writes both layers; to move a text, start again from a fresh copy.
- A field name given without its parent (`rue` for `adresse.rue`) also fills every other field that
  ends with that name: give the full name.
- Writing the document breaks any signature it already carries. If `signatures` shows `signed`, tell
  the operator before filling it.
- `shutil.copy` and `copy2` also copy the rights of the original; the Hub makes the working document
  private again after each script.

## Limits

The limits of time, memory, processes and output are those of the [Python engine](python.md#limits).
A form is read within `default_timeout_s` (30 s by default): 50 dense pages, each rendered twice, took
8 s on 32 processors and 20 s on 2. A list of fields larger than
`max_output_bytes` (1 MiB by default) comes back as `[truncated]`.
