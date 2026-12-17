# Le moteur `pymol`, à la suite de `media.page.py` et `png.page.py` : il ne fait que définir.
#
# PyMOL sans affichage ne dessine que par lancer de rayons. Un fichier qui n'est pas une structure s'y charge
# en objet sans atome, et une image impossible à écrire ne lève rien : chaque rendu est contrôlé.

FIRST_VIEWPORT = (1600, 1200)
SMALLEST, LARGEST = 16, 4096
# Au-delà, le gain mesuré d'un fil de plus ne paie plus sa réserve d'adresses.
MOST_THREADS = 8
MOST_OBJECTS = 50


def one_colour(path):
    """Vrai quand tous les pixels du PNG sont égaux : les octets filtrés d'une ligne unie sont connus
    d'avance pour chacun des cinq filtres."""
    import zlib

    with open(path, "rb") as handle:
        data = handle.read()
    width, depth, colour = int.from_bytes(data[16:20], "big"), data[24], data[25]
    channels = {0: 1, 2: 3, 4: 2, 6: 4}.get(colour)
    if channels is None or depth != 8 or data[28] != 0:
        return False
    at, packed = 8, []
    while at + 8 <= len(data):
        size = int.from_bytes(data[at:at + 4], "big")
        if data[at + 4:at + 8] == b"IDAT":
            packed.append(data[at + 8:at + 8 + size])
        at += size + 12
    rows = zlib.decompress(b"".join(packed))
    stride = width * channels + 1
    if len(rows) < stride:
        return False
    pixel = rows[1:1 + channels]
    # Ce que le filtre soustrait au premier pixel, puis aux suivants, sur la première ligne et les autres.
    half = bytes((value - value // 2) % 256 for value in pixel)
    zero = bytes(channels)
    flat = pixel * width
    first = (flat, pixel + zero * (width - 1), flat, pixel + half * (width - 1), pixel + zero * (width - 1))
    below = (flat, pixel + zero * (width - 1), zero * width, half + zero * (width - 1), zero * width)
    for index, start in enumerate(range(0, len(rows), stride)):
        kind = rows[start]
        expected = (first if index == 0 else below)
        if kind > 4 or rows[start + 1:start + stride] != expected[kind]:
            return False
    return True


def described(cmd):
    """Chaque objet chargé, avec son type et son nombre d'atomes."""
    found = []
    for name in cmd.get_names("objects")[:MOST_OBJECTS]:
        kind = cmd.get_type(name)
        entry = {"name": name, "type": kind}
        if kind == "object:molecule":
            entry["atoms"] = cmd.count_atoms("%" + name)
        found.append(entry)
    return found


def render(cmd, output="pymol.png", *, width=None, height=None):
    """Draws the scene by ray tracing to a PNG, a relative name being taken in the exchange directory. The
    size is that of `cmd.viewport` unless given. Returns `path`, `width`, `height`, `size_bytes` and
    `objects`."""
    import os

    path = output_path(output)
    if os.path.splitext(path)[1].lower() != ".png":
        raise ValueError("an image is a .png, not %r" % os.path.basename(path))
    view = cmd.get_viewport()
    width = view[0] if width is None else width
    height = view[1] if height is None else height
    for value in (width, height):
        if isinstance(value, bool) or not isinstance(value, int) or not SMALLEST <= value <= LARGEST:
            raise ValueError("width and height are integers from %d to %d, not %r" % (SMALLEST, LARGEST, value))
    objects = described(cmd)
    if not objects:
        raise RenderError("nothing is loaded: load a structure with cmd.load(shared('file.pdb'))")
    empty = [entry["name"] for entry in objects if entry.get("atoms") == 0]
    if empty:
        raise RenderError("no atom in %s: the file is not a structure PyMOL can read, or its name does not say "
                          "its format; delete the object or load the right file" % ", ".join(empty))
    temporary = hidden_path(path)
    remove_if_there(temporary)
    cmd.png(temporary, width, height, ray=1, quiet=1)
    cmd.sync()
    if not os.path.isfile(temporary):
        raise RenderError("PyMOL wrote no image to %s" % path)
    if one_colour(temporary):
        remove_if_there(temporary)
        raise RenderError("the image is a single colour: nothing is visible (show a representation, then "
                          "cmd.zoom() or cmd.orient())")
    measured = measure_output(temporary)
    publish(temporary, path, {"objects": objects})
    return dict(measured, path=path, objects=objects)


def more_state(state, work_dir):
    import json
    import os

    try:
        with open(os.path.join(work_dir, RECORD), encoding="utf-8") as handle:
            state["objects"] = json.load(handle)["objects"]
    except (OSError, ValueError, KeyError):
        state["objects"] = []


def provided_names():
    """PyMOL démarré sans fenêtre ni fichier de démarrage, avant la première ligne du script."""
    import functools
    import os

    import pymol2

    # Gardé à portée du module : un objet ramassé arrêterait PyMOL.
    global SESSION
    SESSION = pymol2.SingletonPyMOL()
    # PyMOL écrit sa bannière à chaque démarrage, depuis le code C : la sortie est détournée le temps qu'il parte.
    sys.stdout.flush()
    kept, quiet = os.dup(1), os.open(os.devnull, os.O_WRONLY)
    os.dup2(quiet, 1)
    try:
        SESSION.start()
        from pymol import cmd

        cmd.sync()
        sys.stdout.flush()
    finally:
        os.dup2(kept, 1)
        os.close(kept)
        os.close(quiet)

    cmd.set("max_threads", min(os.cpu_count() or 1, MOST_THREADS))
    cmd.set("ray_opaque_background", 1)
    cmd.viewport(*FIRST_VIEWPORT)
    return {"cmd": cmd, "render": functools.partial(render, cmd), "shared": shared,
            "RenderError": RenderError}
