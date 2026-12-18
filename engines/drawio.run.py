# drawio.run.py — l'amorce du moteur `drawio`, à la suite de `media.page.py`, `png.page.py` et `diagram.page.py`.
# Pourquoi : draw.io sort à zéro et rend une image pour presque tout dessin faux : une flèche dont la cible n'existe pas
# n'est pas tracée, une forme sans géométrie devient un carré de 23 pixels, une image distante manque, et un dessin
# démesuré tue le programme par un signal. L'amorce lit le dessin avant de le confier au programme, refuse ce qui
# n'aurait rien rendu de juste en disant pourquoi, puis exporte trois fichiers. Electron est lancé sans fenêtre
# (`--ozone-platform=headless`) et sans son propre bac (`--no-sandbox`) : celui de Chromium demande un assistant
# `setuid` ou des espaces de noms, que le bac du Hub ferme, et c'est ce bac qui borne le programme.
import base64
import json
import os
import re
import sys
import urllib.parse
import xml.etree.ElementTree as ElementTree
import zlib

program, script = sys.argv[1], sys.argv[2]
work = os.environ["LMM_WORK_DIR"]
directory = shared()
MARGIN = 16
LARGEST_FILE = 256 * 1024 * 1024
LARGEST_DRAWING = 32 * 1024 * 1024
LARGEST_IMAGE = 4000
# Ce qu'Electron écrit sur sa sortie d'erreur à chaque lancement et que le bac, sans bus ni réseau, rend inutile à lire.
NOISE = re.compile(r"(?i)fontconfig error|dbus|zygote|oom score|ozone|libva|vaapi|gpu|wayland|xdg|"
                   r"sandbox_linux|chrome_crashpad|crashpad|network_service|\[\d+:\d{4}/|^\s*$")
FLAGS = ["--no-sandbox", "--ozone-platform=headless", "--disable-gpu"]
# La balise d'un dessin qui lit autre chose que lui-même.
TAGS = re.compile(r"<\s*(script|iframe|object|embed|link|meta|base|form)\b", re.I)
SOURCES = re.compile(r"""<\s*(?:img|image|video|audio|source)\b[^>]*?\bsrc\s*=\s*["']?\s*([^"'\s>]*)""", re.I)


def inflate(text):
    """Le contenu d'une page compressée par draw.io : base64, puis deflate brut, puis une adresse codée."""
    try:
        raw = base64.b64decode("".join(text.split()), validate=True)
        engine = zlib.decompressobj(-15)
        data = engine.decompress(raw, LARGEST_DRAWING)
        if engine.unconsumed_tail:
            raise RenderError("a compressed page holds more than %d bytes once expanded" % LARGEST_DRAWING)
        return urllib.parse.unquote(data.decode("utf-8"))
    except (ValueError, zlib.error) as error:
        raise RenderError("a page of the diagram is neither XML nor draw.io's compressed form (%s)" % error) from None


def parse(text, what):
    if re.search(r"<!\s*(DOCTYPE|ENTITY)", text, re.I):
        raise RenderError("%s declares a DOCTYPE or an entity: draw.io files never need one" % what)
    try:
        return ElementTree.fromstring(text)
    except ElementTree.ParseError as error:
        raise RenderError("%s is not well-formed XML: %s" % (what, error)) from None


def models_of(root):
    """Les modèles de dessin du fichier, un par page, et le nom des pages."""
    if root.tag == "mxGraphModel":
        return [("Page-1", root)]
    if root.tag != "mxfile":
        raise RenderError("the root element is <%s>: a draw.io file is an <mxfile> (or a bare <mxGraphModel>)" % root.tag)
    pages = []
    for number_, page in enumerate(root.findall("diagram"), 1):
        name = page.get("name") or "Page-%d" % number_
        model = page.find("mxGraphModel")
        if model is None:
            if not (page.text or "").strip():
                raise RenderError("page %r of the diagram is empty" % name)
            model = parse(inflate(page.text), "the compressed page %r" % name)
            if model.tag != "mxGraphModel":
                raise RenderError("page %r holds <%s>, not an <mxGraphModel>" % (name, model.tag))
        pages.append((name, model))
    if not pages:
        raise RenderError("the file has no <diagram> page")
    return pages


def check_model(name, model):
    """Contrôle une page ; rend ses nombres de formes et de liens."""
    holder = model.find("root")
    if holder is None:
        raise RenderError("page %r has no <root> in its <mxGraphModel>" % name)
    cells = {}
    for element in holder:
        cell = element if element.tag == "mxCell" else element.find("mxCell") if element.tag in ("object", "UserObject") else None
        if cell is None:
            raise RenderError("page %r: <%s> is not an <mxCell>, an <object> or a <UserObject>" % (name, element.tag))
        identifier = element.get("id")
        if not identifier:
            raise RenderError("page %r: a cell has no id" % name)
        if identifier in cells:
            raise RenderError("page %r: the id %r is used twice: every cell has its own id" % (name, identifier))
        cells[identifier] = (element, cell)
    if "0" not in cells or cells["0"][1].get("parent"):
        raise RenderError('page %r needs the root cell <mxCell id="0"/> and a layer <mxCell id="1" parent="0"/>' % name)
    shapes = connectors = 0
    boxes = {}
    for identifier, (element, cell) in cells.items():
        if identifier == "0":
            continue
        parent = cell.get("parent")
        if parent not in cells:
            raise RenderError("page %r: cell %r has parent %r, which does not exist (the layer is %r)"
                              % (name, identifier, parent, "1"))
        style = cell.get("style") or ""
        for found in re.findall(r"(?:^|;)\s*(?:image|backgroundImage)\s*=\s*([^;]*)", style):
            if not found.startswith("data:"):
                raise RenderError(
                    "page %r: cell %r takes the image %r: only a data: URI is drawn, because a file or an address is "
                    "not reached from the sandbox" % (name, identifier, found[:80]))
        label = urllib.parse.unquote(element.get("label") or cell.get("value") or "")
        if TAGS.search(label):
            raise RenderError("page %r: the label of cell %r holds a <%s> tag, which is never drawn" % (
                name, identifier, TAGS.search(label).group(1)))
        for source in SOURCES.findall(label):
            if not source.startswith("data:"):
                raise RenderError("page %r: the label of cell %r loads %r: only a data: URI is drawn" % (
                    name, identifier, source[:80]))
        geometry = cell.find("mxGeometry")
        if cell.get("vertex") == "1":
            shapes += 1
            if geometry is None or geometry.get("width") is None or geometry.get("height") is None:
                raise RenderError('page %r: shape %r has no <mxGeometry x= y= width= height= as="geometry"/>' % (name, identifier))
            width = number(geometry.get("width"), "the width of shape %r" % identifier)
            height = number(geometry.get("height"), "the height of shape %r" % identifier)
            left = number(geometry.get("x") or 0, "the x of shape %r" % identifier)
            top = number(geometry.get("y") or 0, "the y of shape %r" % identifier)
            if width < 0 or height < 0:
                raise RenderError("page %r: shape %r has a negative size" % (name, identifier))
            boxes[identifier] = (parent, left, top, width, height)
        elif cell.get("edge") == "1":
            connectors += 1
            for end in ("source", "target"):
                if cell.get(end) is not None and cell.get(end) not in cells:
                    raise RenderError("page %r: connector %r has %s=%r, which is no cell: it would not be drawn"
                                      % (name, identifier, end, cell.get(end)))
            points = [] if geometry is None else geometry.findall("mxPoint")
            named = {point.get("as") for point in points}
            for end, point in (("source", "sourcePoint"), ("target", "targetPoint")):
                if cell.get(end) is None and point not in named:
                    raise RenderError(
                        'page %r: connector %r has neither %s= nor <mxPoint as="%s"/>: it has no %s end'
                        % (name, identifier, end, point, end))
            if geometry is not None:
                for point in points:
                    number(point.get("x") or 0, "the x of a point of connector %r" % identifier)
                    number(point.get("y") or 0, "the y of a point of connector %r" % identifier)
    if not shapes and not connectors:
        raise RenderError("page %r has no shape and no connector: it would be an empty image" % name)
    low_x = low_y = float("inf")
    high_x = high_y = float("-inf")
    for identifier, (parent, left, top, width, height) in boxes.items():
        x, y, hops = left, top, 0
        while parent in boxes and hops < 64:
            parent, up_x, up_y, _, _ = boxes[parent]
            x, y, hops = x + up_x, y + up_y, hops + 1
        low_x, low_y = min(low_x, x), min(low_y, y)
        high_x, high_y = max(high_x, x + width), max(high_y, y + height)
    if boxes:
        check_extent(low_x, low_y, high_x, high_y, "units")
    return shapes, connectors, (high_x - low_x, high_y - low_y) if boxes else (0, 0)


def clean(text):
    return "\n".join(line for line in text.splitlines() if not NOISE.search(line)).replace(work + "/", "")


def export(kind, target, extra):
    """Un export de draw.io sous un nom caché de l'atelier ; rend ce nom."""
    temporary = os.path.join(directory, HIDDEN + "drawio." + kind)
    remove_if_there(temporary)
    command = [program] + FLAGS + ["--export", "--normalize", "--format", kind, "--output", temporary] + extra + [target]
    code, said, wrong = launch(command, "draw.io", timeout=300, environment=ENVIRONMENT)
    if code != 0 or not os.path.isfile(temporary) or os.path.getsize(temporary) == 0:
        remove_if_there(temporary)
        detail = clean(wrong) or clean(said) or "no message"
        refuse("draw.io could not export the %s (code %d): %s" % (kind.upper(), code, tail(detail)))
    try:
        measure_output(temporary)
    except RenderError as error:
        remove_if_there(temporary)
        refuse("draw.io wrote a %s that is not one: %s" % (kind.upper(), str(error).split(": ", 1)[-1]))
    return temporary


# Le domicile est celui du bac ; ni écran, ni bus, ni serveur de sons ne sont joints.
ENVIRONMENT = {"LC_ALL": "C.UTF-8", "LANGUAGE": "en", "PATH": "/usr/bin:/bin", "DBUS_SESSION_BUS_ADDRESS": "disabled:",
               "ELECTRON_DISABLE_SECURITY_WARNINGS": "1"}
cap(resource.RLIMIT_FSIZE, LARGEST_FILE)
for key in ("DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY", "XDG_RUNTIME_DIR"):
    os.environ.pop(key, None)
if directory != work and not os.path.isdir(directory):
    refuse("The exchange directory %s does not exist." % directory)
text = read_text(script)
if not text.strip():
    refuse("The diagram is empty: write a draw.io file, an <mxfile> with a <diagram> that holds an <mxGraphModel>.")
try:
    pages = models_of(parse(text, "the diagram"))
    checked = [check_model(name, model) for name, model in pages]
except RenderError as error:
    refuse("The diagram cannot be drawn: " + str(error))
shapes = sum(entry[0] for entry in checked)
connectors = sum(entry[1] for entry in checked)
widest = max(max(entry[2]) for entry in checked)
# L'image mesure deux fois le dessin, et jamais plus de quatre mille pixels : au-delà Chromium ne peut plus la tenir.
scale = "%.4g" % min(2.0, LARGEST_IMAGE / max(widest, 1.0))
size = ["--border", str(MARGIN)]
outputs = []
try:
    outputs.append((export("svg", script, size), os.path.join(directory, "drawio.svg")))
    outputs.append((export("pdf", script, ["--all-pages", "--crop", "--border", str(MARGIN)]), os.path.join(directory, "drawio.pdf")))
    outputs.append((export("png", script, size + ["--scale", scale]), os.path.join(directory, "drawio.png")))
except BaseException:
    for temporary, _ in outputs:
        remove_if_there(temporary)
    raise
noted = {"pages": len(pages), "shapes": shapes, "connectors": connectors, "warnings": []}
hand_over(outputs, noted)
print("LMM_RESULT: " + json.dumps(dict(noted, files=["drawio.png", "drawio.svg", "drawio.pdf"])))
