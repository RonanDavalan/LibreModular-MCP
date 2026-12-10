# Le moteur `gmic`, à la suite de `media.page.py` : il ne fait que définir.
#
# gmic sort à zéro sans rien écrire quand la liste d'images est vide ou qu'aucune sortie n'est demandée, écrit
# `nom_000000.png`, `nom_000001.png` au lieu du nom demandé quand il reste plusieurs images, garde une seule
# tranche d'un volume, et écrit en noir des valeurs comprises entre 0 et 1 : `gmic` compte les images avant
# d'écrire, relit le fichier par gmic lui-même et signale une image uniforme.

# Les extensions écrites, avec les premiers octets que le fichier doit porter.
FORMATS = {
    "png": (b"\x89PNG\r\n\x1a\n",), "jpg": (b"\xff\xd8\xff",), "jpeg": (b"\xff\xd8\xff",),
    "tif": (b"II*\x00", b"MM\x00*"), "tiff": (b"II*\x00", b"MM\x00*"), "bmp": (b"BM",),
}
MARK = "lmm:"


def writing(path, extension):
    """Les mots qui écrivent le fichier. gmic écrit un TIFF en flottants, que les autres programmes lisent
    autrement : en 8 ou 16 bits quand les valeurs le permettent, comme il le fait pour un PNG."""
    if extension not in ("tif", "tiff"):
        return ["output", path]
    return ["if", "{im>=0&&iM<=255}", "output", path + ",uchar",
            "elif", "{im>=0&&iM<=65535}", "output", path + ",ushort", "else", "output", path, "endif"]


def plain(text):
    """gmic colore ses messages même sans terminal."""
    import re

    return re.sub(r"\x1b\[[0-9;]*m", "", text)


def gmic_run(words, timeout):
    code, output, errors = launch([program_path(0)] + words, "gmic", timeout)
    return code, plain(output), plain(errors)


def marked(output):
    """Les champs de la dernière ligne que le moteur a fait écrire, et les autres lignes de la sortie."""
    fields, printed = None, []
    for line in output.splitlines():
        if line.startswith(MARK):
            fields = line[len(MARK):].split(",")
        else:
            printed.append(line)
    return fields, printed


def identify(path):
    """What G'MIC reads back from an image file: `width`, `height`, `depth` (slices), `channels`, `min`, `max`,
    `mean`, `uniform` (every value the same) and `size_bytes`."""
    import math
    import os

    path = os.path.abspath(os.fspath(path))
    if not os.path.isfile(path):
        raise RenderError("%s is not a file" % path)
    code, output, errors = gmic_run(["v", "-", path, "echo_stdout", MARK + "{$!},{w},{h},{d},{s},{im},{iM},{ia}"], None)
    fields, _ = marked(output)
    if code != 0 or fields is None or len(fields) != 8:
        raise RenderError("gmic cannot read %s: %s" % (path, tail(errors)))
    number = lambda text: float(text) if math.isfinite(float(text)) else None
    try:
        images, width, height, depth, channels = (int(field) for field in fields[:5])
        low, high, mean = (number(field) for field in fields[5:])
    except ValueError:
        raise RenderError("gmic gave no readable answer for %s: %r" % (path, fields)) from None
    return {
        "path": path, "width": width, "height": height, "depth": depth, "channels": channels, "images": images,
        "min": low, "max": high, "mean": mean, "uniform": low is not None and low == high,
        "size_bytes": os.path.getsize(path),
    }


def numbered_leftovers(temporary):
    """Les fichiers `nom_000000.png`… que gmic écrit à la place du nom quand il reste plusieurs images."""
    import os
    import re

    directory, base = os.path.split(temporary)
    stem, extension = os.path.splitext(base)
    shape = re.compile(re.escape(stem) + r"_\d+" + re.escape(extension) + r"\Z")
    return [os.path.join(directory, name) for name in os.listdir(directory) if shape.match(name)]


def gmic(*arguments, output, width=None, height=None, timeout=None):
    """Runs gmic with `arguments` (the words of its command line, without the final output) and writes `output`
    (png, jpg, tif or bmp), a relative name being taken in the exchange directory. Returns what `identify` reads
    back, with `warnings` and `printed` (what `echo_stdout` wrote). `width` and `height`, when given, are checked."""
    import os

    words = command_line(arguments)
    path = output_path(output, forbidden=",[]{}$:")
    extension = os.path.splitext(path)[1][1:].lower()
    if extension not in FORMATS:
        raise ValueError("the extension .%s is not one this engine writes: %s"
                         % (extension, ", ".join(sorted(FORMATS))))
    temporary = hidden_path(path)
    for leftover in [temporary] + numbered_leftovers(temporary):
        remove_if_there(leftover)
    try:
        code, said, errors = gmic_run(words + ["echo_stdout", MARK + "{$!},{d}"] + writing(temporary, extension), timeout)
        errors = spoken_of(errors, temporary, path)
        if code != 0:
            raise RenderError("gmic ended with code %d: %s" % (code, tail(errors)))
        fields, printed = marked(said)
        if fields is None:
            raise RenderError("gmic stopped before the output was written (`quit` or `return` in the pipeline)")
        images, depth = int(fields[0]), int(fields[1])
        if images == 0:
            raise RenderError("no image is left in the list: nothing can be written")
        if images > 1:
            raise RenderError("%d images are left in the list and one file was asked: join them (`append x`, "
                              "`montage`, `blend alpha`) or keep one (`keep[-1]`)" % images)
        if depth > 1:
            raise RenderError("the image is a volume of %d slices and a .%s file keeps one: `append_tiles`, "
                              "`slices` or `append z`" % (depth, extension))
        if not os.path.isfile(temporary):
            raise RenderError("gmic wrote no file: %s" % tail(errors))
        with open(temporary, "rb") as handle:
            head = handle.read(8)
        if not head.startswith(FORMATS[extension]):
            raise RenderError("gmic did not write a .%s file under that name" % extension)
        measured = identify(temporary)
        for name, wanted in (("width", width), ("height", height)):
            if wanted is not None and measured[name] != wanted:
                raise RenderError("%s %s asked, %s produced" % (name, wanted, measured[name]))
        publish(temporary, path)
    finally:
        for leftover in [temporary] + numbered_leftovers(temporary):
            remove_if_there(leftover)
    measured["path"] = path
    warnings = [line.strip() for line in errors.splitlines() if "Warning" in line][:MOST_WARNINGS]
    if measured["uniform"]:
        warnings.append("the image is uniform, every value is %g: values between 0 and 1 are written as black "
                        "(`normalize 0,255` before the end)" % measured["min"])
    if extension in ("tif", "tiff") and (measured["min"] is None or measured["min"] < 0 or measured["max"] > 65535):
        warnings.append("the values go from %s to %s: the TIFF is written in floating point, which other programs "
                        "read differently" % (measured["min"], measured["max"]))
    measured["warnings"] = warnings
    measured["printed"] = printed
    return measured


def measure_output(path):
    return identify(path)


def provided_names():
    return {"gmic": gmic, "identify": identify, "shared": shared, "RenderError": RenderError}
