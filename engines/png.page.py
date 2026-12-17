# La relecture d'une image des moteurs `asymptote` et `godot`, à la suite de `media.page.py` : il ne fait que définir.
#
# Les dimensions se lisent dans l'en-tête du PNG, sans lancer de programme.


def measure_output(path):
    import os

    with open(path, "rb") as handle:
        head = handle.read(24)
    if len(head) != 24 or head[:8] != b"\x89PNG\r\n\x1a\n":
        raise RenderError("%s is not a PNG image" % path)
    return {
        "path": path, "width": int.from_bytes(head[16:20], "big"), "height": int.from_bytes(head[20:24], "big"),
        "size_bytes": os.path.getsize(path),
    }
