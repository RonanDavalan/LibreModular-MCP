# Le moteur `darktable`, à la suite de `media.page.py` et de `raw.page.py` : il ne fait que définir.
#
# darktable-cli n'applique un style que s'il est déjà importé dans sa base, et sort à zéro sans rien écrire sinon ;
# il lit un paramètre de mauvaise taille dans de la mémoire non initialisée et ignore un module inconnu, sans code
# d'erreur. `develop` écrit donc lui-même l'historique (XMP) à partir des structures de darktable 5.0, traduit un
# fichier `.dtstyle` en entrées de cet historique, puis relit dans l'image l'historique appliqué.

# Chaque module : sa version et ses champs dans l'ordre de la structure, `(nom, "f" ou "i", défaut, minimum,
# maximum)`. Un champ sans bornes (`None`) garde sa valeur : le script ne le change pas.
def fixed(name, kind, value):
    return (name, kind, value, None, None)


def ranged(name, default, lowest, highest, kind="f"):
    return (name, kind, default, lowest, highest)


MODULES = {
    "exposure": (6, (
        fixed("mode", "i", 0), ranged("black", -0.000244140625, -1, 1), ranged("exposure", 0.7, -18, 18),
        fixed("deflicker_percentile", "f", 50), fixed("deflicker_target_level", "f", -4),
        ranged("compensate_exposure_bias", 1, 0, 1, "i"))),
    "sigmoid": (3, (
        ranged("contrast", 1.5, 0.1, 10), ranged("skew", 0, -1, 1), ranged("target_white", 100, 20, 1600),
        ranged("target_black", 0.0152, 0, 15), ranged("color_processing", 0, 0, 1, "i"),
        ranged("preserve_hue", 100, 0, 100), fixed("red_attenuation", "f", 0), fixed("red_rotation", "f", 0),
        fixed("green_attenuation", "f", 0), fixed("green_rotation", "f", 0), fixed("blue_attenuation", "f", 0),
        fixed("blue_rotation", "f", 0), fixed("recover_purity", "f", 0), fixed("base_primaries", "i", 0))),
    "colorbalancergb": (5, tuple(
        ranged("%s_%s" % (zone, part), 0, -1 if part == "Y" else 0, 360 if part == "H" else 1)
        for zone in ("shadows", "midtones", "highlights", "global") for part in ("Y", "C", "H")) + (
        ranged("shadows_weight", 1, 0, 3), ranged("white_fulcrum", 0, -16, 16),
        ranged("highlights_weight", 1, 0, 3), ranged("chroma_shadows", 0, -1, 1),
        ranged("chroma_highlights", 0, -1, 1), ranged("chroma_global", 0, -1, 1),
        ranged("chroma_midtones", 0, -1, 1), ranged("saturation_global", 0, -1, 1),
        ranged("saturation_highlights", 0, -1, 1), ranged("saturation_midtones", 0, -1, 1),
        ranged("saturation_shadows", 0, -1, 1), ranged("hue_angle", 0, -180, 180),
        ranged("brilliance_global", 0, -1, 1), ranged("brilliance_highlights", 0, -1, 1),
        ranged("brilliance_midtones", 0, -1, 1), ranged("brilliance_shadows", 0, -1, 1),
        fixed("mask_grey_fulcrum", "f", 0.1845), ranged("vibrance", 0, -1, 1),
        ranged("grey_fulcrum", 0.1845, 0, 1), ranged("contrast", 0, -1, 1),
        fixed("saturation_formula", "i", 1))),
    "velvia": (2, (ranged("strength", 25, 0, 100), ranged("bias", 1, 0, 1))),
    "vibrance": (2, (ranged("amount", 25, 0, 100),)),
    "monochrome": (2, (ranged("a", 0, -128, 128), ranged("b", 0, -128, 128), ranged("size", 2, 0, 10),
                       ranged("highlights", 0, 0, 1))),
    "sharpen": (1, (ranged("radius", 2, 0, 99), ranged("amount", 0.5, 0, 2), ranged("threshold", 0.5, 0, 100))),
    "bloom": (1, (ranged("size", 20, 0, 100), ranged("threshold", 90, 0, 100), ranged("strength", 25, 0, 100))),
    "grain": (2, (fixed("channel", "i", 2), ranged("scale", 1600 / 213.2, 20 / 213.2, 6400 / 213.2),
                  ranged("strength", 25, 0, 100), ranged("midtones_bias", 100, 0, 100))),
    "vignette": (4, (
        ranged("scale", 80, 0, 200), ranged("falloff_scale", 50, 0, 200), ranged("brightness", -0.5, -1, 1),
        ranged("saturation", -0.5, -1, 1), ranged("center_x", 0, -1, 1), ranged("center_y", 0, -1, 1),
        fixed("autoratio", "i", 0), ranged("whratio", 1, 0, 2), ranged("shape", 1, 0, 5),
        fixed("dithering", "i", 0), fixed("unbound", "i", 1))),
    "crop": (1, (ranged("left", 0, 0, 1), ranged("top", 0, 0, 1), ranged("right", 1, 0, 1),
                 ranged("bottom", 1, 0, 1),
                 # 0 et 0 : cadre libre ; -1 et -1, les défauts de la source, l'imposent carré.
                 fixed("ratio_n", "i", 0), fixed("ratio_d", "i", 0))),
}
# Le rendu filmique que darktable pose par défaut, à éteindre quand `sigmoid` le remplace.
FILMIC_OFF = ("filmicrgb", 0, 6, "gz02eJybNXOy49kzXw60vp7owAAGDkD6hBMEQ8AsoBr9ZRU2IDG1yHQHruvKQHaDPUz+7BkfO2YgzQLEjFAxRiQ2"
              "DDBBaQC8LhQY")
NAMESPACE = ('<?xml version="1.0" encoding="UTF-8"?><x:xmpmeta xmlns:x="adobe:ns:meta/">'
             '<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" '
             'xmlns:darktable="http://darktable.sf.net/" darktable:xmp_version="5" darktable:raw_params="0" '
             'darktable:auto_presets_applied="0" darktable:history_end="%d" darktable:iop_order_version="4">'
             '<darktable:history><rdf:Seq>%s</rdf:Seq></darktable:history></rdf:Description></rdf:RDF></x:xmpmeta>')


def styles_directory():
    return ARGUMENTS[6]


def styles(pattern=""):
    """The names of the styles darktable ships whose name holds `pattern` (camera looks, one per camera)."""
    import os

    wanted = pattern.lower()
    return sorted(name[:-8] for name in os.listdir(styles_directory())
                  if name.endswith(".dtstyle") and wanted in name.lower())


def modules():
    """The modules `settings` can write: for each, its fields with their default and range."""
    return {name: {field: {"default": default, "min": lowest, "max": highest}
                   for field, _, default, lowest, highest in fields if lowest is not None}
            for name, (_, fields) in MODULES.items()}


def packed(module, values):
    import struct

    if module not in MODULES:
        raise ValueError("%r is not a module this engine writes: %s" % (module, ", ".join(sorted(MODULES))))
    version, fields = MODULES[module]
    if not isinstance(values, dict):
        raise ValueError("the settings of %s are a dictionary, not %r" % (module, values))
    known = {field[0]: field for field in fields if field[3] is not None}
    for name, value in values.items():
        if name not in known:
            raise ValueError("%s has no field %r: %s" % (module, name, ", ".join(known)))
        _, kind, _, lowest, highest = known[name]
        number = isinstance(value, (bool, int) if kind == "i" else (int, float)) and value == value
        if not number or not lowest <= value <= highest:
            raise ValueError("%s %s is a %s from %g to %g, not %r"
                             % (module, name, "whole number" if kind == "i" else "number", lowest, highest, value))
    if module == "crop":
        for low, high in (("left", "right"), ("top", "bottom")):
            # darktable élargit sans le dire un cadre plus étroit qu'un dixième.
            if values.get(high, 1) - values.get(low, 0) < 0.1:
                raise ValueError("crop keeps at least a tenth of the image: %s must exceed %s by 0.1" % (high, low))
    shape = "<" + "".join(field[1] for field in fields)
    return version, struct.pack(shape, *[values.get(field[0], field[2]) for field in fields]).hex()


def style_entries(style):
    """Les entrées d'un fichier `.dtstyle`, dans l'ordre de son historique."""
    import os
    import xml.etree.ElementTree as tree

    text = os.fspath(style) if isinstance(style, (str, os.PathLike)) else ""
    path = os.path.join(styles_directory(), text + ".dtstyle")
    if not os.path.isfile(path):
        path = os.path.abspath(os.path.join(shared(), text))
    if not text or not path.endswith(".dtstyle") or not os.path.isfile(path):
        raise ValueError("%r is neither a shipped style (see styles()) nor a .dtstyle file that can be read" % (style,))
    try:
        plugins = tree.parse(path).getroot().findall("./style/plugin")
        entries = [(int(one.findtext("num")), {
            "operation": one.findtext("operation") or "", "enabled": int(one.findtext("enabled")),
            "modversion": int(one.findtext("module")), "params": one.findtext("op_params") or "",
            "multi_priority": int(one.findtext("multi_priority") or 0),
            "multi_name": one.findtext("multi_name") or "",
            "blendop_version": one.findtext("blendop_version"), "blendop_params": one.findtext("blendop_params"),
        }) for one in plugins]
    except (tree.ParseError, TypeError, ValueError, OSError) as error:
        raise ValueError("%s is not a readable style: %s" % (path, error)) from None
    if not entries:
        raise ValueError("the style %s holds no module" % path)
    return [entry for _, entry in sorted(entries, key=lambda pair: pair[0])]


def entry(operation, enabled, modversion, params):
    return {"operation": operation, "enabled": enabled, "modversion": modversion, "params": params,
            "multi_priority": 0, "multi_name": "", "blendop_version": None, "blendop_params": None}


def history_of(style, settings):
    entries = [] if style is None else style_entries(style)
    if settings is not None:
        if not isinstance(settings, dict):
            raise ValueError("settings is {\"module\": {\"field\": value}}, not %r" % (settings,))
        if "sigmoid" in settings and "filmicrgb" not in [one["operation"] for one in entries]:
            entries.append(entry(*FILMIC_OFF))
        for module, values in settings.items():
            version, params = packed(module, values)
            entries.append(entry(module, 1, version, params))
    return entries


def sidecar_text(entries):
    from xml.sax.saxutils import quoteattr

    items = []
    for number, one in enumerate(entries):
        words = ['darktable:num="%d"' % number]
        words += ["darktable:%s=%s" % (name, quoteattr(str(value))) for name, value in one.items() if value is not None]
        items.append("<rdf:li %s/>" % " ".join(words))
    return NAMESPACE % (len(items), "".join(items))


def applied_history(path):
    """L'historique que darktable a écrit dans l'image exportée."""
    import xml.etree.ElementTree as tree

    with open(path, "rb") as handle:
        data = handle.read()
    mark = data.find(b"<darktable:history>")
    start, end = data.rfind(b"<x:xmpmeta", 0, mark), data.find(b"</x:xmpmeta>", mark)
    if mark < 0 or start < 0 or end < 0:
        raise RenderError("the exported image carries no history: what was applied cannot be checked")
    space = "{http://darktable.sf.net/}"
    packet = tree.fromstring(data[start:end + len(b"</x:xmpmeta>")])
    return [{name[len(space):]: value for name, value in item.attrib.items() if name.startswith(space)}
            for item in packet.iter("{http://www.w3.org/1999/02/22-rdf-syntax-ns#}li") if space + "operation" in item.attrib]


def parameter_bytes(text):
    """Un bloc de paramètres tel que darktable l'écrit : en hexadécimal, ou compressé (`gz` + deux chiffres,
    puis le zlib en base64) quand il est long."""
    import base64
    import binascii
    import zlib

    try:
        if text.startswith("gz"):
            return zlib.decompress(base64.b64decode(text[4:]))
        return bytes.fromhex(text)
    except (ValueError, binascii.Error, zlib.error):
        raise ValueError("%r is not a parameter block" % text[:40]) from None


def missing_entries(asked, applied):
    said = []
    for one in asked:
        found = [other for other in applied
                 if other["operation"] == one["operation"] and int(other["enabled"]) == one["enabled"]]
        # darktable convertit les paramètres d'une version plus ancienne du module : ils ne se comparent pas.
        same = [other for other in found if int(other["modversion"]) != one["modversion"]
                or parameter_bytes(other["params"]) == parameter_bytes(one["params"])]
        if not same:
            said.append(one["operation"])
    return said


def without_metadata(path, extension):
    """Retire d'un JPEG ou d'un PNG ce qui nomme l'auteur et décrit la prise de vue ; le profil de couleur reste."""
    import struct

    with open(path, "rb") as handle:
        data = handle.read()
    if extension == "jpg":
        kept, place = [data[:2]], 2
        while place + 4 <= len(data) and data[place] == 0xFF and data[place + 1] != 0xDA:
            end = place + 2 + struct.unpack(">H", data[place + 2:place + 4])[0]
            # APP1 porte Exif et XMP, APP13 IPTC, 0xFE un commentaire.
            if data[place + 1] not in (0xE1, 0xED, 0xFE):
                kept.append(data[place:end])
            place = end
        kept.append(data[place:])
    else:
        kept, place = [data[:8]], 8
        while place + 12 <= len(data):
            end = place + 12 + struct.unpack(">I", data[place:place + 4])[0]
            if data[place + 4:place + 8] not in (b"eXIf", b"iTXt", b"tEXt", b"zTXt"):
                kept.append(data[place:end])
            place = end
    with open(path, "wb") as out:
        out.write(b"".join(kept))


def develop(input, output, settings=None, style=None, xmp=None, long_edge=None, quality=90, bits=8, metadata=True,
            timeout=None):
    """Develops a photograph with `darktable-cli` and writes `output` (.jpg, .png or .tif): darktable's default
    processing, then the entries of `style` (a shipped name or a .dtstyle file), then `settings`; or the history of
    a `xmp` sidecar. The input is only read."""
    import os
    import shutil
    import tempfile

    source = input_path(input)
    path, extension = image_output(output)
    depth_asked(extension, bits)
    whole_number(quality, "quality", 5, 100)
    if not metadata and extension == "tif":
        raise ValueError("metadata=False is for a .jpg or a .png file")
    if long_edge is not None:
        whole_number(long_edge, "long_edge", 16, 30000)
    if xmp is not None and (style is not None or settings is not None):
        raise ValueError("xmp is a whole history: give it alone, without style or settings")
    work = os.environ["LMM_WORK_DIR"]
    scratch = tempfile.mkdtemp(prefix="darktable-", dir=work)
    temporary = hidden_path(path)
    try:
        asked = []
        if xmp is None:
            asked = history_of(style, settings)
            history = os.path.join(scratch, "history.xmp")
            with open(history, "w", encoding="utf-8") as out:
                out.write(sidecar_text(asked))
        else:
            history = input_path(xmp)
        remove_if_there(temporary)
        words = [program_path(0), source, history, temporary]
        if long_edge is not None:
            words += ["--width", str(long_edge), "--height", str(long_edge)]
        words += ["--core", "--configdir", os.path.join(work, "darktable"),
                  "--cachedir", os.path.join(work, "darktable-cache"), "--tmpdir", scratch,
                  "--library", ":memory:", "--disable-opencl",
                  "--conf", "plugins/imageio/format/jpeg/quality=%d" % quality,
                  "--conf", "plugins/imageio/format/png/bpp=%d" % bits,
                  "--conf", "plugins/imageio/format/tiff/bpp=%d" % bits]
        # Une borne de fils posée par le script rendrait une image en partie noire.
        for name in ("OMP_NUM_THREADS", "OMP_THREAD_LIMIT", "OMP_DYNAMIC"):
            os.environ.pop(name, None)
        code, said, errors = launch(words, "darktable-cli", timeout)
        messages = spoken_of(said + errors, temporary, path)
        if code != 0 or not os.path.isfile(temporary):
            raise RenderError("darktable-cli ended with code %d and wrote no image: %s" % (code, tail(messages)))
        applied = applied_history(temporary)
        missing = missing_entries(asked, applied)
        if missing:
            raise RenderError("nothing was written: darktable did not apply %s: %s"
                              % (", ".join(missing), tail(messages)))
        measured = checked_image(temporary, extension, bits, long_edge)
        if not metadata:
            without_metadata(temporary, extension)
            measured = checked_image(temporary, extension, bits, long_edge)
        publish(temporary, path)
    finally:
        remove_if_there(temporary)
        shutil.rmtree(scratch, ignore_errors=True)
    measured["path"] = path
    measured["history"] = [one["operation"] for one in applied if int(one["enabled"])]
    return measured


def more_state(state, work_dir):
    state["modules"] = modules()
    state["shipped_styles"] = len(styles())


def provided_names():
    return {"develop": develop, "styles": styles, "modules": modules, "shared": shared, "measure": measured_image,
            "RenderError": RenderError}
