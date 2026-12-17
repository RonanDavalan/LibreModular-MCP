# Le moteur `latex`, à la suite de `media.page.py` et `png.page.py` : il ne fait que définir.
#
# Deux sortes de fichiers : le PDF et le PNG que l'amorce écrit. Le nombre de pages d'un PDF se relit dans le fichier :
# l'amorce coule les objets de pdfTeX en clair (`\pdfobjcompresslevel=0`), sans quoi l'arbre des pages serait dans un
# flux compressé que cette lecture ne voit pas.

measure_png = measure_output


def measure_output(path):
    import mmap
    import os
    import re

    kind = os.path.splitext(path)[1].lower()
    if kind == ".png":
        return measure_png(path)
    if kind != ".pdf":
        raise RenderError("%s is neither a PDF file nor a PNG image" % path)
    size = os.path.getsize(path)
    if size == 0:
        raise RenderError("%s is empty" % path)
    with open(path, "rb") as handle, mmap.mmap(handle.fileno(), 0, access=mmap.ACCESS_READ) as data:
        if data[:5] != b"%PDF-" or b"%%EOF" not in data[-1024:]:
            raise RenderError("%s is not a complete PDF file" % path)
        pages = len(re.findall(rb"/Type\s*/Page(?![A-Za-z])", data))
    return {"path": path, "pages": pages or None, "size_bytes": size}


def more_state(state, work_dir):
    import json
    import os

    try:
        with open(os.path.join(work_dir, RECORD), encoding="utf-8") as handle:
            record = json.load(handle)
        state["document"] = {key: record[key] for key in ("pages", "passes", "warnings")}
    except (OSError, ValueError, KeyError):
        state["document"] = None
