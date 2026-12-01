# PDF form engine

**Status: tried with pypdf 5.4.0 and Poppler 25.03.0 (Debian 13), driven by the Hub over MCP on stdio.**
On dummy forms made for the trial, the field list, the page images, the filling of text, check box,
radio button, drop-down and list fields with accented values, a copy handed to the operator, and the
refusal of XFA and password-protected documents were observed through the Hub. The filled copy was
opened in Okular 25.04.2, with its form shown. It is not available on Windows.

Engine documentation is written in English only: its readers are mostly models, and keeping it in
several languages takes resources better spent on the engines.

## What it does

The model fills the fields of a PDF form (an AcroForm) with a Python script and
[pypdf](https://pypdf.readthedocs.io/). The operator reads the filled copy in a PDF reader such as
Okular, signs it and sends it: the engine does neither.

Each workspace keeps one working document, `current.pdf`. A first script copies the form into it, the
next ones fill it. `get_state("pdf")` describes that document and renders its pages to images. Each
script is one process of `/usr/bin/python3` inside the [sandbox](python.md) of the process engines.

## What leaves the machine

**Every value the model reads or writes is sent to the company that provides that model**: the field
values listed by `get_state`, the scripts it writes, the pages it opens as images. A form holds
personal data: use this engine only with a provider you accept to give them to, or with a model that
runs on your machine.

The audit journal of the Hub records each call, with the size and the fingerprint of the script, and
never its text, even with `audit_script_text = true`. The working document and the page images stay
in the private runtime directory of your session.

## Configuration

```bash
sudo apt install bubblewrap python3-pypdf poppler-utils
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
| `pages` | `number` and `image`, the path of a PNG file whose long side is 1200 pixels, for the first 50 pages |
| `render_error` | Present when `pdftoppm` failed |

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
writer.update_page_form_field_values(None, {
    "nom": "Lefèvre-Œuillet",
    "prénom": "Zoé",
    "civilite": "/madame",
    "pays": "Côte d’Ivoire",
    "case_logement": "/Yes",
    "case_santé": "/Yes",
    "observations": "Première ligne : été, où, ça.\nSeconde ligne.",
    "adresse.rue": "12, allée des Frênes",
    "adresse.ville": "Orléans",
}, auto_regenerate=False)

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

# pypdf 5.4.0 stores the value of radio buttons as text; a PDF reader expects a name.
for page in writer.pages:
    for annotation in page.get("/Annots", []):
        parent = annotation.get_object().get("/Parent")
        if parent is None:
            continue
        field = parent.get_object()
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
- Some characters outside the Western European set (`ő`, `ź`, Greek letters) are stored correctly
  and drawn wrong or without their accent. The French accents, `œ`, `Ÿ` and `€` were drawn correctly.
  Look at the image.
- A field name given without its parent (`rue` for `adresse.rue`) also fills every other field that
  ends with that name: give the full name.
- Writing the document breaks any signature it already carries. If `signatures` shows `signed`, tell
  the operator before filling it.
- `shutil.copy` and `copy2` also copy the rights of the original; the Hub makes the working document
  private again after each script.

## Limits

The limits of time, memory, processes and output are those of the [Python engine](python.md#limits).
A form is read within `default_timeout_s` (30 s by default). A list of fields larger than
`max_output_bytes` (1 MiB by default) comes back as `[truncated]`.
