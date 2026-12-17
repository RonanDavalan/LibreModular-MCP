# Le moteur `kicad`, à la suite de `media.page.py` et `png.page.py` : il ne fait que définir.
#
# Le script construit sa carte avec `pcbnew`, le module Python de KiCad ; ces fonctions la contrôlent et la
# rendent par `kicad-cli`. Une empreinte absente ou une carte illisible y donnent `None` sans erreur, et le
# rendu vers un chemin non inscriptible sort à zéro sans image : chaque résultat est relu.

SIDES = ("top", "bottom", "left", "right", "front", "back")
QUALITIES = ("basic", "high")
BACKGROUNDS = ("opaque", "transparent")
IMAGES = {".png": b"\x89PNG\r\n\x1a\n", ".jpg": b"\xff\xd8\xff", ".jpeg": b"\xff\xd8\xff"}
MOST_ITEMS = 50
CHECKS = "drc.json"


def kicad_cli(*arguments, timeout=None):
    """Runs `kicad-cli` with these words (`"pcb", "export", "gerbers", "-o", folder, board`) and returns what it
    printed. Raises RenderError when it ends with an error."""
    code, output, errors = launch([program_path(0)] + command_line(arguments), "kicad-cli", timeout)
    if code != 0:
        raise RenderError("kicad-cli ended with code %d: %s" % (code, tail(errors or output)))
    return output


def footprint(library, name):
    """A footprint of the libraries of KiCad, to place with `board.Add`: `footprint("Resistor_SMD",
    "R_0805_2012Metric")`. Raises RenderError, with the closest names, when there is none."""
    import difflib
    import os

    root = program_path(1)
    for word in (library, name):
        if not isinstance(word, str) or not word or "/" in word or word.startswith("."):
            raise ValueError("a library and a footprint are plain names, not %r" % (word,))
    folder = os.path.join(root, library + ".pretty")
    if not os.path.isdir(folder):
        known = [entry[:-len(".pretty")] for entry in os.listdir(root) if entry.endswith(".pretty")]
        raise RenderError("no footprint library %r; closest: %s"
                          % (library, ", ".join(difflib.get_close_matches(library, known, 5, 0.4)) or "none"))
    found = None
    if os.path.isfile(os.path.join(folder, name + ".kicad_mod")):
        # Importé ici : les refus qui précèdent ne demandent pas KiCad.
        import pcbnew

        found = pcbnew.FootprintLoad(folder, name)
    if found is None:
        known = [entry[:-len(".kicad_mod")] for entry in os.listdir(folder) if entry.endswith(".kicad_mod")]
        raise RenderError("no footprint %r in %s; closest: %s"
                          % (name, library, ", ".join(difflib.get_close_matches(name, known, 5, 0.4)) or "none"))
    return found


def board_path(board):
    import os

    if not isinstance(board, (str, os.PathLike)):
        raise ValueError("give the path of a saved board (`pcbnew.SaveBoard(path, board)`), not %r" % (board,))
    path = os.path.abspath(os.path.join(shared(), os.fspath(board)))
    if not path.endswith(".kicad_pcb") or not os.path.isfile(path):
        raise RenderError("%s is not a saved .kicad_pcb file" % path)
    return path


def drc(board):
    """The design rules check of a saved board: `errors`, `warnings`, `unconnected` (counts) and `violations`
    (`severity`, `type`, `description`, `items` with their position in millimetres)."""
    import json
    import os

    path = board_path(board)
    work = os.environ["LMM_WORK_DIR"]
    report = os.path.join(work, HIDDEN + "drc-report.json")
    remove_if_there(report)
    try:
        kicad_cli("pcb", "drc", "--format", "json", "--severity-all", "-o", report, path)
        try:
            with open(report, encoding="utf-8") as handle:
                read = json.load(handle)
            found = read["violations"] + read["unconnected_items"]
        except (OSError, ValueError, KeyError) as error:
            raise RenderError("kicad-cli gave no readable report for %s: %s" % (path, error)) from None
    finally:
        remove_if_there(report)
    violations = [
        {
            "severity": entry.get("severity"), "type": entry.get("type"), "description": entry.get("description"),
            "items": [
                {"description": item.get("description"), "x": item.get("pos", {}).get("x"),
                 "y": item.get("pos", {}).get("y")}
                for item in entry.get("items", [])
            ],
        }
        for entry in found
    ]
    summary = {
        "path": path,
        "errors": sum(entry["severity"] == "error" for entry in violations),
        "warnings": sum(entry["severity"] == "warning" for entry in violations),
        "unconnected": len(read["unconnected_items"]),
    }
    with open(os.path.join(work, CHECKS), "w", encoding="utf-8") as out:
        json.dump(summary, out)
    return dict(summary, violations=violations[:MOST_ITEMS], shown=min(len(violations), MOST_ITEMS))


def render(board, output="board.png", *, side="top", width=1600, height=900, rotate=None, zoom=1,
           perspective=False, floor=False, quality="high", background="opaque", timeout=None):
    """The 3D image of a saved board (png or jpg), a relative name being taken in the exchange directory.
    `rotate` is `(x, y, z)` in degrees. Returns `path`, `width`, `height` (KiCad rounds the size down to its own
    steps), `size_bytes` and `warnings`."""
    import os

    source = board_path(board)
    path = output_path(output)
    extension = os.path.splitext(path)[1].lower()
    if extension not in IMAGES:
        raise ValueError("an image is a .png or a .jpg, not %s" % extension)
    for name, value, known in (("side", side, SIDES), ("quality", quality, QUALITIES),
                               ("background", background, BACKGROUNDS)):
        if value not in known:
            raise ValueError("%s is one of %s, not %r" % (name, ", ".join(known), value))
    for name, value in (("width", width), ("height", height)):
        if type(value) is not int or not 64 <= value <= 7680:
            raise ValueError("%s is a whole number of pixels from 64 to 7680, not %r" % (name, value))
    words = ["pcb", "render", "--side", side, "--width", str(width), "--height", str(height),
             "--quality", quality, "--background", background, "--zoom", str(float(zoom))]
    if rotate is not None:
        angles = [float(value) % 360 for value in rotate]
        if len(angles) != 3:
            raise ValueError("rotate is (x, y, z) in degrees, not %r" % (rotate,))
        # Un nombre négatif serait lu comme une option.
        words.append("--rotate=" + ",".join("%g" % value for value in angles))
    words += ["--perspective"] * bool(perspective) + ["--floor"] * bool(floor)
    temporary = hidden_path(path)
    remove_if_there(temporary)
    try:
        code, said, errors = launch([program_path(0)] + words + ["-o", temporary, source], "kicad-cli", timeout)
        if code != 0:
            raise RenderError("kicad-cli ended with code %d: %s" % (code, tail(errors or said)))
        head = b""
        if os.path.isfile(temporary):
            with open(temporary, "rb") as handle:
                head = handle.read(8)
        if not head.startswith(IMAGES[extension]):
            raise RenderError("kicad-cli wrote no image: %s" % tail(spoken_of(errors or said, temporary, path)))
        publish(temporary, path)
    finally:
        remove_if_there(temporary)
    warnings = []
    if not os.path.isdir(os.environ.get("KICAD_PACKAGES3D", "")):
        warnings.append("the 3D models are not installed (package kicad-packages3d): components have no body")
    return dict(measure_output(path), warnings=warnings)


def more_state(state, work_dir):
    """Le dernier contrôle des règles, à côté de la dernière image."""
    import json
    import os

    try:
        with open(os.path.join(work_dir, CHECKS), encoding="utf-8") as handle:
            state["drc"] = json.load(handle)
    except FileNotFoundError:
        state["drc"] = None
    except (OSError, ValueError) as error:
        state["drc"] = {"error": "the record of the last check cannot be read: %s" % error}


def provided_names():
    return {
        "footprint": footprint, "drc": drc, "render": render, "kicad_cli": kicad_cli, "shared": shared,
        "RenderError": RenderError,
    }
