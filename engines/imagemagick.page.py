# Le moteur `imagemagick`, à la suite de `media.page.py` : il ne fait que définir.
#
# magick sort à zéro et écrit le format de l'entrée sous une extension qu'il ne connaît pas, écrit `nom-0.png`,
# `nom-1.png` au lieu du nom demandé quand il a plusieurs images, et compare sans rien dire deux images de tailles
# différentes : `magick` n'accepte que les extensions que le moteur sait relire, relit le fichier par `identify`
# avant de lui donner son nom, et `compare` refuse des tailles différentes.

# Les extensions écrites, avec le format qu'`identify` doit leur reconnaître.
FORMATS = {
    "png": ("PNG",), "jpg": ("JPEG",), "jpeg": ("JPEG",), "gif": ("GIF",), "tif": ("TIFF",), "tiff": ("TIFF",),
    "webp": ("WEBP",), "bmp": ("BMP", "BMP3"), "ppm": ("PPM", "PNM"), "pgm": ("PGM", "PNM"),
    "pbm": ("PBM", "PNM"), "exr": ("EXR",),
}
METRICS = ("AE", "MAE", "MSE", "RMSE", "PAE", "PSNR", "SSIM", "NCC")
FAILING_LINES = ("@ error/", "@ fatal/")


def magick_run(words, timeout):
    import os

    # Le cache de pixels d'une grande image va dans le répertoire de travail, pas dans le `/tmp` du bac.
    return launch([program_path(0)] + words, "magick", timeout,
                  environment={"MAGICK_TEMPORARY_PATH": os.environ["LMM_WORK_DIR"]})


def identified(path):
    import os

    path = os.path.abspath(os.fspath(path))
    if not os.path.isfile(path):
        raise RenderError("%s is not a file" % path)
    code, output, errors = magick_run(["identify", "-quiet", "-format", "%m|%w|%h|%z|%[colorspace]|%A\n", path], None)
    lines = output.splitlines()
    if code != 0 or not lines:
        raise RenderError("identify cannot read %s: %s" % (path, tail(errors)))
    try:
        kind, width, height, depth, colorspace, alpha = lines[0].split("|")
        return {
            "path": path, "format": kind, "width": int(width), "height": int(height), "depth_bits": int(depth),
            "colorspace": colorspace, "alpha": alpha not in ("Undefined", "False"), "images": len(lines),
            "size_bytes": os.path.getsize(path),
        }
    except ValueError:
        raise RenderError("identify gave no readable answer for %s: %r" % (path, lines[0])) from None


def identify(path):
    """What ImageMagick says of an image file: `format`, `width`, `height`, `depth_bits`, `colorspace`, `alpha`,
    `images` (how many it holds: frames of an animation, layers) and `size_bytes`."""
    return identified(path)


def written_extension(path):
    import os

    extension = os.path.splitext(path)[1][1:].lower()
    if extension not in FORMATS:
        raise ValueError("the extension .%s is not one this engine writes: %s"
                         % (extension, ", ".join(sorted(FORMATS))))
    return extension


def numbered_leftovers(temporary):
    """Les fichiers `nom-0.png`, `nom-1.png`… que magick écrit à la place du nom quand il a plusieurs images."""
    import os
    import re

    directory, base = os.path.split(temporary)
    stem, extension = os.path.splitext(base)
    shape = re.compile(re.escape(stem) + r"-\d+" + re.escape(extension) + r"\Z")
    return [os.path.join(directory, name) for name in os.listdir(directory) if shape.match(name)]


def produce_image(words, path, timeout, width, height, accepted=(0,)):
    """Lance magick vers un nom caché, contrôle l'image, la publie ; rend `(mesure, code, erreurs)`."""
    import os

    extension = written_extension(path)
    temporary = hidden_path(path)
    for leftover in [temporary] + numbered_leftovers(temporary):
        remove_if_there(leftover)
    try:
        code, _, errors = magick_run(words + [temporary], timeout)
        errors = spoken_of(errors, temporary, path)
        if code not in accepted or any(marker in errors for marker in FAILING_LINES):
            raise RenderError("magick ended with code %d: %s" % (code, tail(errors)))
        if not os.path.isfile(temporary):
            several = len(numbered_leftovers(temporary))
            if several:
                raise RenderError("%d images came out and one file was asked: join them (-append, +append, montage), "
                                  "pick one (input.gif[0]) or write an animated format" % several)
            raise RenderError("magick wrote no file: %s" % tail(errors))
        measured = identified(temporary)
        if measured["format"] not in FORMATS[extension]:
            raise RenderError("magick wrote %s under the extension .%s" % (measured["format"], extension))
        for name, wanted in (("width", width), ("height", height)):
            if wanted is not None and measured[name] != wanted:
                raise RenderError("%s %s asked, %s produced" % (name, wanted, measured[name]))
        publish(temporary, path)
    finally:
        for leftover in [temporary] + numbered_leftovers(temporary):
            remove_if_there(leftover)
    measured["path"] = path
    return measured, code, errors


def magick(*arguments, output, width=None, height=None, timeout=None):
    """Runs magick with `arguments` (as on its command line, `"montage"` first for a contact sheet, without the
    output file) and writes `output`, a relative name being taken in the exchange directory. Returns what
    `identify` says of the image, with `warnings`. `width` and `height`, when given, are checked."""
    words = command_line(arguments)
    measured, _, errors = produce_image(words, output_path(output, forbidden="%[]:"), timeout, width, height)
    measured["warnings"] = [line.strip() for line in errors.splitlines() if line.strip()][:MOST_WARNINGS]
    return measured


def compare(first, second, metric="RMSE", output=None, fuzz=None, timeout=None):
    """The difference between two images of the same size: `value`, the figure of `metric` (AE counts the pixels
    that differ), `normalized` between 0 and 1 when ImageMagick gives it, `same` true when ImageMagick holds them
    alike (within `fuzz`, such as "5%"). `output` also writes an image that marks the differences."""
    import math
    import re

    if metric not in METRICS:
        raise ValueError("metric is one of %s, not %r" % (", ".join(METRICS), metric))
    first, second = command_line([first, second], "image")
    sizes = [(measured["width"], measured["height"]) for measured in (identified(first), identified(second))]
    if sizes[0] != sizes[1]:
        raise RenderError("the images differ in size, %dx%d and %dx%d: compare would measure a part of them"
                          % (sizes[0] + sizes[1]))
    words = ["compare", "-metric", metric]
    if fuzz is not None:
        words += ["-fuzz"] + command_line([fuzz], "fuzz")
    words += [first, second]
    if output is None:
        code, _, errors = magick_run(words + ["null:"], timeout)
        if code not in (0, 1) or any(marker in errors for marker in FAILING_LINES):
            raise RenderError("compare ended with code %d: %s" % (code, tail(errors)))
        marked = None
    else:
        marked, code, errors = produce_image(
            words, output_path(output, forbidden="%[]:"), timeout, None, None, accepted=(0, 1))
        marked = marked["path"]
    number = r"([-+]?(?:inf|\d+(?:\.\d+)?(?:e[-+]?\d+)?))"
    found = re.search(number + r"(?:\s*\(" + number + r"\))?\s*\Z", errors)
    if not found:
        raise RenderError("compare gave no figure: %s" % tail(errors))
    finite = lambda text: float(text) if text is not None and math.isfinite(float(text)) else None
    return {"metric": metric, "value": finite(found.group(1)), "normalized": finite(found.group(2)),
            "same": code == 0, "output": marked}


def measure_output(path):
    return identified(path)


def provided_names():
    return {"magick": magick, "compare": compare, "identify": identify, "shared": shared, "RenderError": RenderError}
