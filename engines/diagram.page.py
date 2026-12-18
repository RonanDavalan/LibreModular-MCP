# Ce que les moteurs `drawio` et `dia` partagent, à la suite de `media.page.py` et `png.page.py` : il ne fait que définir.
#
# Trois sortes de fichiers : le PNG à regarder, le SVG et le PDF. Le nombre de pages d'un PDF se relit dans le fichier ;
# un SVG se reconnaît à sa racine.

measure_png = measure_output
# L'étendue au-delà de laquelle un dessin n'est pas rendu : un programme de dessin plante ou rend une image fausse.
MOST_EXTENT = 8000


def measure_output(path):
    import mmap
    import os
    import re

    kind = os.path.splitext(path)[1].lower()
    if kind == ".png":
        return measure_png(path)
    size = os.path.getsize(path)
    if size == 0:
        raise RenderError("%s is empty" % path)
    with open(path, "rb") as handle, mmap.mmap(handle.fileno(), 0, access=mmap.ACCESS_READ) as data:
        if kind == ".svg":
            if not re.search(rb"<svg[\s>]", data[:4096]) or b"</svg>" not in data[-256:]:
                raise RenderError("%s is not a complete SVG file" % path)
            return {"path": path, "size_bytes": size}
        if kind != ".pdf":
            raise RenderError("%s is neither a PNG, an SVG nor a PDF file" % path)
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
        state["document"] = {key: record[key] for key in ("pages", "shapes", "connectors", "warnings")}
    except (OSError, ValueError, KeyError):
        state["document"] = None


def refuse(message):
    sys.stderr.write(message + "\n")
    sys.exit(1)


def read_text(path):
    try:
        with open(path, encoding="utf-8", errors="replace") as handle:
            return handle.read()
    except FileNotFoundError:
        return ""


def number(text, what):
    """Un nombre fini d'un attribut du dessin ; un autre texte est une erreur que le modèle corrige."""
    import math

    try:
        value = float(text)
    except (TypeError, ValueError):
        raise RenderError("%s is %r, not a number" % (what, text)) from None
    if not math.isfinite(value):
        raise RenderError("%s is %r, not a finite number" % (what, text))
    return value


def check_extent(low_x, low_y, high_x, high_y, unit):
    if high_x - low_x > MOST_EXTENT or high_y - low_y > MOST_EXTENT:
        raise RenderError(
            "the drawing spans %.0f by %.0f %s, more than the %d the engine draws: move the shapes closer to each other"
            % (high_x - low_x, high_y - low_y, unit, MOST_EXTENT))


def hand_over(outputs, noted):
    """Donne leur nom aux fichiers exportés sous un nom caché, le dernier de la liste étant celui que l'état relit."""
    for index, (temporary, path) in enumerate(outputs):
        publish(temporary, path, noted if index == len(outputs) - 1 else None)
