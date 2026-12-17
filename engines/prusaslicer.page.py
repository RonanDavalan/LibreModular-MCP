# Le moteur `prusaslicer`, à la suite de `media.page.py` : il ne fait que définir.
#
# PrusaSlicer sort à zéro sans fichier pour une pièce hors du plateau ou une couche plus haute que la buse : le
# G-code n'est accepté que complet, jusqu'à la dernière ligne de sa configuration. Les vues sont tracées ici,
# à partir des trajets du G-code : la ligne de commande de PrusaSlicer n'en dessine aucune.

MODELS = (".stl", ".obj", ".3mf", ".amf", ".step", ".stp")
END = "; prusaslicer_config = end"
# La densité du PLA, en g/cm3 : sans elle PrusaSlicer annonce 0 g.
PLA_DENSITY = 1.24
RECORD_SLICE = "slice.json"
REPORTED = (
    "layer_height", "first_layer_height", "nozzle_diameter", "filament_diameter", "filament_density", "fill_density",
    "perimeters", "support_material", "brim_width", "bed_shape", "max_print_height",
)
# Les couleurs des trajets : les surplombs et les ponts en rouge, les supports en vert.
COLOURS = {
    "External perimeter": (235, 125, 50),
    "Perimeter": (245, 200, 90),
    "Overhang perimeter": (210, 30, 30),
    "Bridge infill": (170, 40, 160),
    "Internal infill": (150, 70, 60),
    "Solid infill": (120, 90, 170),
    "Top solid infill": (215, 70, 70),
    "Support material": (60, 165, 80),
    "Support material interface": (30, 110, 60),
    "Skirt/Brim": (80, 150, 165),
    "Gap fill": (240, 240, 240),
}
OTHER_COLOUR = (130, 130, 130)
BACKGROUND = (28, 30, 34)


def model_path(model):
    import os

    if not isinstance(model, (str, os.PathLike)):
        raise ValueError("a model is the path of a file, not %r" % (model,))
    path = os.path.abspath(os.path.join(shared(), os.fspath(model)))
    if os.path.splitext(path)[1].lower() not in MODELS:
        raise ValueError("a model is one of %s, not %s" % (", ".join(MODELS), path))
    if not os.path.isfile(path):
        raise RenderError("%s does not exist" % path)
    return path


def said_of(output, errors):
    """Après une option inconnue, PrusaSlicer écrit toute son aide : la raison est la ligne qui la nomme."""
    for line in (output + "\n" + errors).splitlines():
        if line.startswith("Unknown option"):
            return line.strip()
    return None


def messages(output, errors):
    """Ce que PrusaSlicer dit hors de sa progression, un avertissement par bloc."""
    import re

    kept = [
        line.strip() for line in (output + "\n" + errors).splitlines()
        if line.strip() and not re.match(r"\d+ => |Slicing result exported", line)
    ]
    blocks = []
    for line in kept:
        if line.startswith("print warning:"):
            blocks.append(line[len("print warning:"):].strip())
        elif blocks:
            blocks[-1] += " " + line
        else:
            blocks.append(line)
    return blocks[:MOST_WARNINGS]


def kept_inputs(words):
    """Sans `--output`, un export de PrusaSlicer réécrit le modèle qu'il a lu."""
    import os

    exporting, outputs, others = False, [], []
    previous = ""
    for word in words:
        name = word.partition("=")[0]
        if name == "--delete-after-load":
            raise ValueError("%s deletes a file: it is refused" % name)
        if name in ("-g", "-s", "--gcode", "--slice", "--sla", "--cut") or name.startswith("--export"):
            exporting = True
        if previous in ("-o", "--output"):
            outputs.append(word)
        elif name == "--output" and "=" in word:
            outputs.append(word.partition("=")[2])
        elif not word.startswith("-"):
            others.append(word)
        previous = word
    if exporting and not outputs:
        raise ValueError("an export without --output would replace the model that is read: give --output=<new file>")
    read = {os.path.realpath(word) for word in others}
    for path in outputs:
        if os.path.realpath(path) in read:
            raise ValueError("--output %s is a file that is read: give a new file" % path)


def prusa_slicer(*arguments, timeout=None):
    """Runs `prusa-slicer` with these words (`"--export-stl", "--rotate-x=90", "--output=turned.stl", model`) and
    returns what it printed. A relative path is taken in the work directory: use `shared(name)`. An export needs
    `--output`. Raises RenderError when it ends with an error."""
    words = command_line(arguments)
    kept_inputs(words)
    code, output, errors = launch([program_path(0)] + words, "prusa-slicer", timeout)
    if code != 0:
        raise RenderError("prusa-slicer ended with code %d: %s"
                          % (code, said_of(output, errors) or tail(errors or output)))
    return output


def info(model):
    """The measures of a model (stl, obj, 3mf, amf, step): `size` in millimetres, `volume`, `facets`, `parts`,
    `manifold` (False when the mesh has holes, then `open_edges`)."""
    path = model_path(model)
    said = prusa_slicer("--info", path)
    read = {}
    for line in said.splitlines():
        key, sign, value = line.partition("=")
        if sign:
            read.setdefault(key.strip(), value.strip())
    try:
        return {
            "size": [round(float(read["size_" + axis]), 3) for axis in "xyz"],
            "volume": round(float(read["volume"]), 3),
            "facets": int(read["number_of_facets"]),
            "parts": int(read["number_of_parts"]),
            "manifold": read["manifold"] == "yes",
            "open_edges": int(read.get("open_edges", 0)),
        }
    except (KeyError, ValueError):
        raise RenderError("prusa-slicer gave no measure of %s: %s" % (path, tail(said))) from None


def options(settings):
    """Les réglages du script en options `--nom=valeur` : un nombre négatif séparé serait lu comme une option."""
    import re

    words = []
    for key, value in (settings or {}).items():
        if not isinstance(key, str) or not re.fullmatch(r"[a-z][a-z0-9_]*", key):
            raise ValueError("a setting is a name of PrusaSlicer such as layer_height, not %r" % (key,))
        if key in ("output", "binary_gcode", "datadir", "load", "save"):
            raise ValueError("%s is not a setting of the print (use the arguments of slice)" % key)
        if isinstance(value, bool):
            value = int(value)
        if not isinstance(value, (str, int, float)):
            raise ValueError("the value of %s is a text, a number or a boolean, not %r" % (key, value))
        words.append("--%s=%s" % (key.replace("_", "-"), value))
    return words


def seconds_of(text):
    import re

    units = {"d": 86400, "h": 3600, "m": 60, "s": 1}
    return sum(int(number) * units[unit] for number, unit in re.findall(r"(\d+)([dhms])", text))


def read_gcode(path):
    """Les comptes qu'un G-code porte sur lui-même ; `RenderError` quand il n'est pas entier."""
    import os

    comments, layers, height, complete = {}, 0, 0.0, False
    with open(path, encoding="utf-8", errors="replace") as handle:
        for line in handle:
            if not line.startswith(";"):
                continue
            line = line.rstrip("\n")
            if line == ";LAYER_CHANGE":
                layers += 1
            elif line.startswith(";Z:"):
                height = max(height, float(line[3:]))
            elif line == END:
                complete = True
            else:
                key, sign, value = line[1:].partition(" = ")
                if sign:
                    comments[key.strip()] = value.strip()
    if not complete or not layers:
        raise RenderError("%s is not a complete G-code of PrusaSlicer" % path)

    def number(key):
        try:
            return float(comments[key])
        except (KeyError, ValueError):
            return None

    time = comments.get("estimated printing time (normal mode)", "")
    density = number("filament_density")
    return {
        "path": path,
        "size_bytes": os.path.getsize(path),
        "time": time,
        "seconds": seconds_of(time),
        "filament_mm": number("filament used [mm]"),
        "filament_cm3": number("filament used [cm3]"),
        "filament_g": number("total filament used [g]") if density else None,
        "cost": number("total filament cost") or None,
        "layers": layers,
        "height_mm": height,
        "settings": {key: comments[key] for key in REPORTED if key in comments},
    }


def slice(model, output="part.gcode", *, settings=None, config=None, timeout=None):
    """Slices a model into G-code (a relative name is taken in the exchange directory). `settings` are options of
    PrusaSlicer (`{"layer_height": 0.2, "fill_density": "30%", "support_material": True, "rotate_x": 90}`), `config`
    one or several .ini files of a printer; settings win. Returns `time`, `seconds`, `filament_mm`, `filament_cm3`,
    `filament_g`, `layers`, `height_mm`, `settings`, `model` (as `info`), `warnings` and `assumed`. Raises
    RenderError with the reason when PrusaSlicer gives no G-code: the part does not print as asked."""
    import json
    import os

    source = model_path(model)
    path = output_path(output)
    if os.path.splitext(path)[1].lower() != ".gcode":
        raise ValueError("output is a .gcode file, not %s" % path)
    files = [] if config is None else [config] if isinstance(config, (str, os.PathLike)) else list(config)
    loaded = []
    for name in files:
        full = os.path.abspath(os.path.join(shared(), os.fspath(name)))
        if not os.path.isfile(full):
            raise RenderError("the configuration %s does not exist" % full)
        loaded += ["--load", full]
    words = options(settings)
    assumed = {}
    # Une densité ajoutée en option l'emporterait sur celle d'un fichier de réglages.
    if not files and "filament_density" not in (settings or {}):
        assumed["filament_density"] = PLA_DENSITY
        words.append("--filament-density=%s" % PLA_DENSITY)
    measures = info(source)
    temporary = hidden_path(path)
    remove_if_there(temporary)
    try:
        argv = [program_path(0), "--export-gcode"] + loaded + words
        code, said, errors = launch(
            argv + ["--binary-gcode=0", "--output=" + temporary, source], "prusa-slicer", timeout)
        said, errors = spoken_of(said, temporary, path), spoken_of(errors, temporary, path)
        warnings = messages(said, errors)
        if code != 0 or not os.path.isfile(temporary):
            why = said_of(said, errors) or tail("\n".join(warnings) or errors or said)
            raise RenderError("prusa-slicer gave no G-code: %s" % why)
        report = read_gcode(temporary)
        report.update(path=path, model=measures, warnings=warnings, assumed=assumed)
        if not measures["manifold"]:
            report["warnings"] = ["The mesh of the model is not closed: %d open edges." % measures["open_edges"]] \
                + report["warnings"]
        if report["filament_g"] is None:
            report["warnings"].append("No filament_density in the configuration: the mass is not known.")
        publish(temporary, path, {"model": source})
    finally:
        remove_if_there(temporary)
    with open(os.path.join(os.environ["LMM_WORK_DIR"], RECORD_SLICE), "w", encoding="utf-8") as out:
        json.dump(report, out)
    return report


def moves(path, layer=None):
    """Les segments extrudés d'un G-code : `(type, départ, arrivée)`, `layer` comptant à partir de 1."""
    import math

    position = [0.0, 0.0, 0.0]
    extruder, relative, kind, current = 0.0, False, "Custom", 0
    found = []
    with open(path, encoding="utf-8", errors="replace") as handle:
        for line in handle:
            if line.startswith(";TYPE:"):
                kind = line[6:].strip()
            elif line.startswith(";LAYER_CHANGE"):
                current += 1
            words = line.split(";", 1)[0].split()
            if not words:
                continue
            if words[0] in ("M82", "M83"):
                relative = words[0] == "M83"
            values = {}
            for word in words[1:]:
                try:
                    values[word[0]] = float(word[1:])
                except ValueError:
                    pass
            if words[0] == "G92":
                extruder = values.get("E", extruder)
            if words[0] not in ("G0", "G1", "G2", "G3"):
                continue
            end = [values.get(axis, position[rank]) for rank, axis in enumerate("XYZ")]
            pushed = 0.0
            if "E" in values:
                pushed = values["E"] if relative else values["E"] - extruder
                extruder = extruder + values["E"] if relative else values["E"]
            drawn = pushed > 0 and kind != "Custom" and math.dist(position[:2], end[:2]) > 0
            if drawn and (layer is None or current == layer):
                found.append((kind, tuple(position), tuple(end)))
            position = end
    return found


def preview(gcode, output="preview.png", *, width=1600, height=1200, layer=None, rotate=25, tilt=55):
    """The toolpaths of a G-code as a PNG: a three-quarter view (`rotate` around the vertical, `tilt` from above, in
    degrees), or with `layer=n` (from 1) that layer seen from above. Overhangs are red, bridges purple, supports
    green. Returns `path`, `width`, `height`, `segments` and `colours`."""
    import math
    import os
    import struct
    import zlib

    source = os.path.abspath(os.path.join(shared(), os.fspath(gcode)))
    if not os.path.isfile(source):
        raise RenderError("%s does not exist" % source)
    path = output_path(output)
    if os.path.splitext(path)[1].lower() != ".png":
        raise ValueError("a preview is a .png file, not %s" % path)
    for name, value in (("width", width), ("height", height)):
        if type(value) is not int or not 64 <= value <= 4096:
            raise ValueError("%s is a whole number of pixels from 64 to 4096, not %r" % (name, value))
    segments = moves(source, layer)
    if not segments:
        raise RenderError("%s has no extrusion%s" % (source, "" if layer is None else " in layer %r" % (layer,)))
    turn = 0.0 if layer is not None else math.radians(float(rotate))
    lean = 0.0 if layer is not None else math.radians(float(tilt))
    cos_turn, sin_turn, cos_lean, sin_lean = math.cos(turn), math.sin(turn), math.cos(lean), math.sin(lean)

    def view(point):
        x = point[0] * cos_turn + point[1] * sin_turn
        y = -point[0] * sin_turn + point[1] * cos_turn
        # Le troisième nombre est la proximité : plus il est grand, plus le point est devant.
        return (x, y * cos_lean + point[2] * sin_lean, -y * sin_lean + point[2] * cos_lean)

    seen = [(kind, view(a), view(b)) for kind, a, b in segments]
    xs = [p[0] for _, a, b in seen for p in (a, b)]
    ys = [p[1] for _, a, b in seen for p in (a, b)]
    margin = max(4, min(width, height) // 30)
    scale = min((width - 2 * margin) / max(max(xs) - min(xs), 1e-9),
                (height - 2 * margin) / max(max(ys) - min(ys), 1e-9))
    left = width / 2 - scale * (max(xs) + min(xs)) / 2
    top = height / 2 + scale * (max(ys) + min(ys)) / 2
    # La largeur d'un trait suit celle d'un cordon de 0,45 mm.
    pen = max(1, min(24, round(0.45 * scale)))
    picture = bytearray(bytes(BACKGROUND) * (width * height))
    nearest = [-math.inf] * (width * height)
    for kind, a, b in seen:
        colour = COLOURS.get(kind, OTHER_COLOUR)
        x0, y0 = left + scale * a[0], top - scale * a[1]
        x1, y1 = left + scale * b[0], top - scale * b[1]
        # Les trajets d'une direction sont un peu plus sombres que ceux d'une autre, ce qui donne le relief.
        shade = 0.72 + 0.28 * abs(math.cos(math.atan2(y1 - y0, x1 - x0) - 0.6))
        ink = bytes(int(channel * shade) for channel in colour)
        steps = int(max(abs(x1 - x0), abs(y1 - y0)) / max(1, pen // 2)) + 1
        for step in range(steps + 1):
            part = step / steps
            column, row = int(x0 + (x1 - x0) * part) - pen // 2, int(y0 + (y1 - y0) * part) - pen // 2
            depth = a[2] + (b[2] - a[2]) * part
            for line in range(max(0, row), min(height, row + pen)):
                for index in range(line * width + max(0, column), line * width + min(width, column + pen)):
                    if depth >= nearest[index]:
                        nearest[index] = depth
                        picture[3 * index : 3 * index + 3] = ink

    def chunk(name, data):
        body = name + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    raw = b"".join(b"\0" + bytes(picture[3 * width * row : 3 * width * (row + 1)]) for row in range(height))
    temporary = hidden_path(path)
    remove_if_there(temporary)
    try:
        with open(temporary, "wb") as handle:
            handle.write(b"\x89PNG\r\n\x1a\n"
                         + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
                         + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b""))
        publish(temporary, path, {"gcode": source})
    finally:
        remove_if_there(temporary)
    drawn = sorted({kind for kind, _, _ in segments})
    return dict(measure_output(path), segments=len(segments),
                colours={kind: list(COLOURS.get(kind, OTHER_COLOUR)) for kind in drawn})


def measure_output(path):
    """La mesure du dernier fichier produit : les comptes d'un G-code, les dimensions d'une vue."""
    import os

    if path.lower().endswith(".gcode"):
        return read_gcode(path)
    with open(path, "rb") as handle:
        head = handle.read(24)
    if len(head) != 24 or head[:8] != b"\x89PNG\r\n\x1a\n":
        raise RenderError("%s is not a PNG image" % path)
    return {
        "path": path, "width": int.from_bytes(head[16:20], "big"), "height": int.from_bytes(head[20:24], "big"),
        "size_bytes": os.path.getsize(path),
    }


def more_state(state, work_dir):
    """Le dernier tranchage, à côté du dernier fichier produit."""
    import json
    import os

    try:
        with open(os.path.join(work_dir, RECORD_SLICE), encoding="utf-8") as handle:
            state["slice"] = json.load(handle)
    except FileNotFoundError:
        state["slice"] = None
    except (OSError, ValueError) as error:
        state["slice"] = {"error": "the record of the last slice cannot be read: %s" % error}


def provided_names():
    return {
        "info": info, "slice": slice, "preview": preview, "prusa_slicer": prusa_slicer, "shared": shared,
        "RenderError": RenderError,
    }
