# Ce que les moteurs `rawtherapee` et `darktable` partagent, à la suite de `media.page.py` : l'entrée lue, le
# nom et la mesure de l'image produite. Il ne fait que définir.

# Les extensions écrites, avec le format que l'en-tête du fichier doit annoncer.
FORMATS = {"jpg": "JPEG", "png": "PNG", "tif": "TIFF"}


def input_path(input):
    """La photographie à développer : un nom relatif est pris dans le répertoire d'échange. Le programme ne
    fait que la lire."""
    import os

    if not isinstance(input, (str, os.PathLike)) or not os.fspath(input):
        raise ValueError("input is the path of the photograph to develop, not %r" % (input,))
    path = os.path.abspath(os.path.join(shared(), os.fspath(input)))
    if not os.path.isfile(path):
        raise ValueError("%s is not a file this script can see: its directory must be LMM_SHARED_DIR or be "
                         "declared in security.read_roots" % path)
    return path


def image_output(output):
    """Le fichier à produire et son extension. `$` est refusé : darktable le lirait comme une variable."""
    import os

    path = output_path(output, forbidden="$")
    extension = os.path.splitext(path)[1][1:]
    if extension not in FORMATS:
        raise ValueError("output is a .jpg, .png or .tif file, not %r" % os.path.basename(path))
    return path, extension


def whole_number(value, name, lowest, highest):
    if isinstance(value, bool) or not isinstance(value, int) or not lowest <= value <= highest:
        raise ValueError("%s is a whole number from %d to %d, not %r" % (name, lowest, highest, value))
    return value


def jpeg_size(handle):
    import struct

    while True:
        marker = handle.read(2)
        if len(marker) < 2 or marker[0] != 0xFF:
            raise ValueError("the JPEG file holds no frame")
        kind = marker[1]
        if kind == 0x01 or 0xD0 <= kind <= 0xD9:
            continue
        length = struct.unpack(">H", handle.read(2))[0]
        if 0xC0 <= kind <= 0xCF and kind not in (0xC4, 0xC8, 0xCC):
            depth, height, width = struct.unpack(">BHH", handle.read(5))
            return width, height, depth
        handle.seek(length - 2, 1)


def tiff_size(handle):
    import struct

    handle.seek(0)
    order = {b"II": "<", b"MM": ">"}[handle.read(2)]
    handle.seek(4)
    handle.seek(struct.unpack(order + "I", handle.read(4))[0])
    found = {}
    for _ in range(struct.unpack(order + "H", handle.read(2))[0]):
        tag, kind, count, value = struct.unpack(order + "HHI4s", handle.read(12))
        if tag not in (256, 257, 258):
            continue
        if kind == 3 and count > 2:
            back = handle.tell()
            handle.seek(struct.unpack(order + "I", value)[0])
            value = handle.read(2)
            handle.seek(back)
        found[tag] = struct.unpack(order + ("H" if kind == 3 else "I"), value[: 2 if kind == 3 else 4])[0]
    return found[256], found[257], found[258]


def measured_image(path):
    """`format`, `width`, `height`, `depth_bits` et `size_bytes`, lus dans l'en-tête du fichier."""
    import os
    import struct

    with open(path, "rb") as handle:
        head = handle.read(26)
        try:
            if head.startswith(b"\x89PNG\r\n\x1a\n"):
                width, height, depth = struct.unpack(">IIB", head[16:25])
                kind = "PNG"
            elif head.startswith(b"\xff\xd8"):
                handle.seek(2)
                width, height, depth = jpeg_size(handle)
                kind = "JPEG"
            elif head[:4] in (b"II*\x00", b"MM\x00*"):
                width, height, depth = tiff_size(handle)
                kind = "TIFF"
            else:
                raise ValueError("%s is not a JPEG, PNG or TIFF file" % path)
        except (KeyError, IndexError, struct.error):
            raise ValueError("the header of %s cannot be read" % path) from None
    return {"path": path, "format": kind, "width": width, "height": height, "depth_bits": depth,
            "size_bytes": os.path.getsize(path)}


def checked_image(temporary, extension, bits, long_edge):
    """La mesure de l'image écrite, refusée si elle n'est pas celle qui était demandée."""
    measured = measured_image(temporary)
    if measured["format"] != FORMATS[extension] or measured["depth_bits"] != bits:
        raise RenderError("a %d-bit %s was asked, a %d-bit %s came out"
                          % (bits, FORMATS[extension], measured["depth_bits"], measured["format"]))
    if long_edge is not None and max(measured["width"], measured["height"]) > long_edge:
        raise RenderError("a long edge of %d was asked, %dx%d came out"
                          % (long_edge, measured["width"], measured["height"]))
    return measured


def depth_asked(extension, bits):
    if bits not in (8, 16) or (extension == "jpg" and bits != 8):
        raise ValueError("bits is 8, or 16 for a .png or .tif file, not %r" % (bits,))
    return bits


def measure_output(path):
    return measured_image(path)
