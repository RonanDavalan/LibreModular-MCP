# dia.run.py — l'amorce du moteur `dia`, à la suite de `media.page.py`, `png.page.py` et `diagram.page.py`.
# Pourquoi : Dia sort à zéro et rend un fichier pour presque tout dessin faux : un type d'objet inconnu est laissé de côté
# avec un avertissement, un dossier de sortie absent ou un format inconnu n'écrivent rien, un fichier d'entrée absent
# fait mourir le programme par un signal, un dessin démesuré sort une image vide, et une image d'objet lit le fichier
# que son attribut désigne. L'amorce lit le dessin avant de le confier au programme, refuse ce qui n'aurait rien
# rendu de juste en disant pourquoi, relit les avertissements du programme, puis exporte trois fichiers. Dia est lancé
# sans fenêtre (`-n`) : il n'ouvre ni écran ni prise.
import json
import os
import re
import sys
import xml.etree.ElementTree as ElementTree

program, script = sys.argv[1], sys.argv[2]
work = os.environ["LMM_WORK_DIR"]
directory = shared()
NAMESPACE = "{http://www.lysator.liu.se/~alla/dia/}"
LARGEST_FILE = 256 * 1024 * 1024
# Dia dessine l'image à vingt pixels le centimètre : au-delà de 600 cm elle passe 12 000 pixels et sa mémoire 600 Mio ; au-delà
# de 1500 cm le fichier PNG est invalide.
MOST_EXTENT = 600
# Ce que Dia écrit à chaque lancement et qui ne dit rien du dessin : une feuille de formes de Debian qui nomme un
# objet absent, ses messages de calques et le démarrage de son greffon Python.
NOISE = re.compile(r"Unable to find object type: Electrical - Dispatch Panel|PyDia|Python: Couldn't find startup|"
                   r"\*\* Message:|^\s*$|^\S+ --> \S+$")
UNKNOWN = re.compile(r"Unknown types while reading diagram file\s*\n((?:(?!\S+ --> )[^\n]+\n?)+)")
# Un nom de fichier de l'objet image : lu comme un chemin.
FILE_ATTRIBUTES = ("file", "image_file", "image")
# Les formes à huit points de connexion, numérotés de haut en gauche à bas en droite, et ce que Dia fait d'une ligne dont
# l'extrémité n'est pas sur le point nommé : rien, elle reste où le fichier la met.
EIGHT_POINTS = ("Flowchart - Box", "Flowchart - Terminal", "Flowchart - Diamond", "Standard - Box")
ANCHOR_TOLERANCE = 0.5


def parse(text):
    if re.search(r"<!\s*(DOCTYPE|ENTITY)", text, re.I):
        raise RenderError("the diagram declares a DOCTYPE or an entity: Dia files never need one")
    try:
        return ElementTree.fromstring(text)
    except ElementTree.ParseError as error:
        raise RenderError("the diagram is not well-formed XML: %s" % error) from None


def inside(path):
    """Un fichier que l'objet image peut montrer : celui de l'atelier ou du répertoire d'échange, jamais un autre."""
    real = os.path.realpath(path)
    return os.path.isfile(real) and any(
        real.startswith(os.path.realpath(root) + os.sep) for root in {work, directory})


def attribute_of(item, name):
    for attribute in item.findall(NAMESPACE + "attribute"):
        if attribute.get("name") == name:
            return attribute
    return None


def points_of(item, name):
    """Les points `x,y` d'un attribut, ou une liste vide."""
    attribute = attribute_of(item, name)
    if attribute is None:
        return []
    try:
        return [tuple(float(value) for value in point.get("val").split(",")) for point in attribute.findall(NAMESPACE + "point")]
    except (AttributeError, ValueError):
        raise RenderError("object %r has a %s that is not made of <dia:point val=\"x,y\"/>" % (item.get("id"), name)) from None


def real_of(item, name):
    attribute = attribute_of(item, name)
    value = None if attribute is None else attribute.find(NAMESPACE + "real")
    return None if value is None else number(value.get("val"), "the %s of object %r" % (name, item.get("id")))


def anchor(item, index):
    """Où est le point de connexion `index` d'une forme à huit points, ou `None` si la forme ne le dit pas."""
    corner = points_of(item, "elem_corner")
    width, height = real_of(item, "elem_width"), real_of(item, "elem_height")
    if item.get("type") not in EIGHT_POINTS or not corner or width is None or height is None or not 0 <= index < 8:
        return None
    column, row = (index % 3 if index < 3 else (0 if index in (3, 5) else 2 if index in (4, 7) else 1)), (
        0 if index < 3 else 1 if index in (3, 4) else 2)
    return corner[0][0] + width * column / 2, corner[0][1] + height * row / 2


def check_diagram(root):
    """Contrôle le dessin ; rend le nombre de formes, celui des lignes et la taille du dessin en centimètres."""
    if root.tag != NAMESPACE + "diagram":
        raise RenderError('the root element is <%s>: a Dia file is a <dia:diagram xmlns:dia="%s">' % (
            root.tag, NAMESPACE[1:-1]))
    layers = root.findall(NAMESPACE + "layer")
    if not layers:
        raise RenderError('the diagram has no <dia:layer name="Background" visible="true" active="true">')
    identifiers = {}
    objects = []

    def walk(element):
        for child in element:
            if child.tag == NAMESPACE + "object":
                objects.append(child)
                walk(child)
            elif child.tag == NAMESPACE + "group":
                walk(child)

    for layer in layers:
        walk(layer)
    for item in objects:
        identifier, kind = item.get("id"), item.get("type")
        if not identifier or not kind:
            raise RenderError("an <dia:object> has no id or no type")
        if identifier in identifiers:
            raise RenderError("the id %r is used twice: every object has its own id" % identifier)
        identifiers[identifier] = kind
    if not objects:
        raise RenderError("the diagram has no <dia:object>: it would be an empty image")
    low_x = low_y = float("inf")
    high_x = high_y = float("-inf")
    by_id = {item.get("id"): item for item in objects}
    for item in objects:
        identifier = item.get("id")
        ends = points_of(item, "conn_endpoints")
        for connection in item.iter(NAMESPACE + "connection"):
            if connection.get("to") not in identifiers:
                raise RenderError("object %r is connected to %r, which is no object: the line would float free"
                                  % (identifier, connection.get("to")))
            if not (connection.get("handle") or "").isdigit() or not (connection.get("connection") or "").isdigit():
                raise RenderError("object %r has a <dia:connection> without a numeric handle and connection" % identifier)
            wanted = anchor(by_id[connection.get("to")], int(connection.get("connection")))
            handle = int(connection.get("handle"))
            if wanted is not None and handle < len(ends) and max(abs(ends[handle][0] - wanted[0]), abs(ends[handle][1] - wanted[1])) > ANCHOR_TOLERANCE:
                raise RenderError(
                    "object %r ends at %g,%g, but connection point %s of %r is at %g,%g: Dia draws a line where the file puts it, "
                    "so write conn_endpoints on the point" % (identifier, ends[handle][0], ends[handle][1], connection.get("connection"),
                                                              connection.get("to"), wanted[0], wanted[1]))
        for attribute in item.findall(NAMESPACE + "attribute"):
            name = attribute.get("name")
            if name == "obj_bb":
                rectangle = attribute.find(NAMESPACE + "rectangle")
                try:
                    (x1, y1), (x2, y2) = [tuple(float(v) for v in part.split(",")) for part in rectangle.get("val").split(";")]
                except (AttributeError, ValueError):
                    raise RenderError("object %r has an obj_bb that is not <dia:rectangle val=\"x1,y1;x2,y2\"/>" % identifier) from None
                for value in (x1, y1, x2, y2):
                    number(value, "a corner of the obj_bb of object %r" % identifier)
                low_x, low_y, high_x, high_y = min(low_x, x1), min(low_y, y1), max(high_x, x2), max(high_y, y2)
            elif name in FILE_ATTRIBUTES:
                value = "".join(attribute.itertext()).strip().strip("#")
                if value and not inside(value if os.path.isabs(value) else os.path.join(work, value)):
                    raise RenderError(
                        "object %r shows the image file %r: only a file of the work or exchange directory is drawn" % (identifier, value[:80]))
    size = (0, 0)
    if low_x != float("inf"):
        check_extent(low_x, low_y, high_x, high_y, "cm")
        size = (high_x - low_x, high_y - low_y)
    connectors = sum(1 for item in objects if "Line" in item.get("type"))
    return len(objects) - connectors, connectors, size


def clean(text):
    return "\n".join(line for line in text.splitlines() if not NOISE.search(line)).replace(work + "/", "")


def export(kind, target):
    """Un export de Dia sous un nom caché du répertoire d'échange ; rend ce nom."""
    temporary = os.path.join(directory, HIDDEN + "dia." + kind)
    remove_if_there(temporary)
    command = [program, "-n", "-t", kind, "-e", temporary, target]
    code, said, wrong = launch(command, "Dia", timeout=300, environment=ENVIRONMENT)
    report = clean(wrong + "\n" + said)
    unknown = UNKNOWN.search(wrong)
    if unknown:
        names = [line.strip() for line in unknown.group(1).splitlines() if line.strip()]
        remove_if_there(temporary)
        refuse("Dia does not know the object type%s %s: they would be left out of the drawing. Use the types "
               "of its sheets (`Standard - Box`, `Standard - Line`, `Flowchart - Diamond`...)." % (
                   "s" if len(names) > 1 else "", ", ".join(repr(name) for name in names)))
    if code != 0 or not os.path.isfile(temporary) or os.path.getsize(temporary) == 0:
        remove_if_there(temporary)
        refuse("Dia could not export the %s (code %d): %s" % (kind.upper(), code, tail(report or "no message")))
    try:
        measure_output(temporary)
    except RenderError as error:
        remove_if_there(temporary)
        refuse("Dia wrote a %s that is not one: %s" % (kind.upper(), str(error).split(": ", 1)[-1]))
    return temporary, report


# A4 de 29,7 sur 21 cm, marges de 1 cm : la place où Dia dessine. Son option « tenir sur une page » ne joue pas à l'export en
# ligne de commande (mesuré : trois pages), la mise à l'échelle est donc calculée ici.
PAPER = """<dia:attribute xmlns:dia="%s" name="paper"><dia:composite type="paper"><dia:attribute name="name"><dia:string>#A4#</dia:string></dia:attribute>
<dia:attribute name="tmargin"><dia:real val="1"/></dia:attribute><dia:attribute name="bmargin"><dia:real val="1"/></dia:attribute>
<dia:attribute name="lmargin"><dia:real val="1"/></dia:attribute><dia:attribute name="rmargin"><dia:real val="1"/></dia:attribute>
<dia:attribute name="is_portrait"><dia:boolean val="%s"/></dia:attribute><dia:attribute name="scaling"><dia:real val="%.4f"/></dia:attribute>
<dia:attribute name="fitto"><dia:boolean val="false"/></dia:attribute></dia:composite></dia:attribute>"""
PAGE = (27.0, 19.0)


def one_page(root, size):
    """Une copie du dessin dont le papier tient tout sur une page A4, si le dessin n'a pas choisi son papier ; sinon `None`.

    Sans cela Dia coupe un dessin large en autant de pages A4 que son étendue en demande.
    """
    data = root.find(NAMESPACE + "diagramdata")
    if data is None or any(item.get("name") == "paper" for item in data.findall(NAMESPACE + "attribute")):
        return None
    landscape = size[0] >= size[1]
    room = PAGE if landscape else PAGE[::-1]
    scale = min(1.0, 0.98 * room[0] / max(size[0], 0.01), 0.98 * room[1] / max(size[1], 0.01))
    ElementTree.register_namespace("dia", NAMESPACE[1:-1])
    data.append(ElementTree.fromstring(PAPER % (NAMESPACE[1:-1], "false" if landscape else "true", scale)))
    staged = os.path.join(work, HIDDEN + "one-page.dia")
    ElementTree.ElementTree(root).write(staged, encoding="UTF-8", xml_declaration=True)
    return staged


ENVIRONMENT = {"LC_ALL": "C.UTF-8", "LANGUAGE": "en", "PATH": "/usr/bin:/bin"}
cap(resource.RLIMIT_FSIZE, LARGEST_FILE)
for key in ("DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY", "XDG_RUNTIME_DIR"):
    os.environ.pop(key, None)
if directory != work and not os.path.isdir(directory):
    refuse("The exchange directory %s does not exist." % directory)
text = read_text(script)
if not text.strip():
    refuse("The diagram is empty: write a Dia file, a <dia:diagram> with a <dia:layer> that holds <dia:object> elements.")
try:
    tree = parse(text)
    shapes, connectors, size = check_diagram(tree)
except RenderError as error:
    refuse("The diagram cannot be drawn: " + str(error))
staged = one_page(tree, size)
outputs = []
warnings = []
try:
    for kind, name in (("svg", "dia.svg"), ("pdf", "dia.pdf"), ("png", "dia.png")):
        temporary, report = export(kind, staged if kind == "pdf" and staged else script)
        outputs.append((temporary, os.path.join(directory, name)))
        if report and not warnings:
            warnings = [line for line in report.splitlines()][:MOST_WARNINGS]
except BaseException:
    for temporary, _ in outputs:
        remove_if_there(temporary)
    raise
finally:
    if staged:
        remove_if_there(staged)
noted = {"pages": 1, "shapes": shapes, "connectors": connectors, "warnings": warnings}
hand_over(outputs, noted)
if warnings:
    sys.stderr.write("Dia said:\n" + "\n".join(warnings) + "\n")
print("LMM_RESULT: " + json.dumps(dict(noted, files=["dia.png", "dia.svg", "dia.pdf"])))
