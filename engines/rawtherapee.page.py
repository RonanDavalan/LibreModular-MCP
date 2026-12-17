# Le moteur `rawtherapee`, à la suite de `media.page.py` et de `raw.page.py` : il ne fait que définir.
#
# rawtherapee-cli sort à zéro en écartant une clé qu'il ne connaît pas et en remplaçant une valeur de liste qu'il
# ne connaît pas, et il change l'extension d'un nom qu'il n'écrit pas : `develop` lui fait réécrire le profil
# qu'il a appliqué (`-O`) et y relit chaque réglage demandé avant de donner son nom à l'image.

DEFAULT_BASE = "Auto-Matched Curve - ISO Low"


def bundled_directory():
    return ARGUMENTS[6]


def profiles():
    """The names of the profiles RawTherapee ships, usable as `base` or in `profiles`."""
    import os

    found = []
    for folder, _, names in os.walk(bundled_directory()):
        for name in names:
            if name.endswith(".pp3"):
                found.append(os.path.relpath(os.path.join(folder, name), bundled_directory())[:-4])
    return sorted(found)


def profile_path(profile):
    """Un nom livré avec RawTherapee, ou le chemin d'un fichier `.pp3`."""
    import os

    text = os.fspath(profile) if isinstance(profile, (str, os.PathLike)) else ""
    if not text:
        raise ValueError("a profile is a bundled name or the path of a .pp3 file, not %r" % (profile,))
    bundled = os.path.join(bundled_directory(), text + ".pp3")
    if os.path.isfile(bundled):
        return bundled, False
    path = os.path.abspath(os.path.join(shared(), text))
    if not path.endswith(".pp3") or not os.path.isfile(path):
        raise ValueError("%r is neither a bundled profile (see profiles()) nor a .pp3 file that can be read" % text)
    return path, True


def read_profile(path):
    """Un profil en `{section: {clé: texte}}` ; les clés gardent leur casse."""
    import configparser

    parser = configparser.RawConfigParser(strict=False, delimiters=("=",), comment_prefixes=("#",))
    parser.optionxform = str
    try:
        with open(path, encoding="utf-8") as handle:
            parser.read_file(handle)
    except (configparser.Error, UnicodeDecodeError) as error:
        raise ValueError("%s is not a readable profile: %s" % (path, error)) from None
    return {section: dict(parser.items(section)) for section in parser.sections()}


def profile_value(value):
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (list, tuple)):
        return "".join(profile_value(item) + ";" for item in value)
    if isinstance(value, (int, float)):
        return repr(value)
    if isinstance(value, str) and value.isprintable():
        return value
    raise ValueError("a setting is a boolean, a number, a text of one line or a list of them, not %r" % (value,))


def written_profile(settings, path):
    if not isinstance(settings, dict):
        raise ValueError("settings is {\"Section\": {\"Key\": value}}, not %r" % (settings,))
    lines = []
    wanted = {}
    for section, keys in settings.items():
        if (not isinstance(section, str) or not section.isprintable() or "[" in section or "]" in section
                or not isinstance(keys, dict)):
            raise ValueError("settings is {\"Section\": {\"Key\": value}}: %r is not a section" % (section,))
        lines.append("[%s]" % section)
        for key, value in keys.items():
            if not isinstance(key, str) or not key.isprintable() or "=" in key:
                raise ValueError("%r is not the name of a setting" % (key,))
            wanted.setdefault(section, {})[key] = profile_value(value)
            lines.append("%s=%s" % (key, wanted[section][key]))
    with open(path, "w", encoding="utf-8") as out:
        out.write("\n".join(lines) + "\n")
    return wanted


def same_value(asked, applied):
    if asked.rstrip(";") == applied.rstrip(";"):
        return True
    asked_items, applied_items = asked.rstrip(";").split(";"), applied.rstrip(";").split(";")
    if len(asked_items) != len(applied_items):
        return False
    try:
        return all(abs(float(one) - float(two)) <= 1e-6 * max(1.0, abs(float(one)))
                   for one, two in zip(asked_items, applied_items))
    except ValueError:
        return False


def ignored_settings(wanted, applied):
    said = []
    for section, keys in wanted.items():
        for key, value in keys.items():
            found = applied.get(section, {}).get(key)
            if found is None:
                said.append("[%s] %s is not a setting of RawTherapee" % (section, key))
            elif not same_value(value, found):
                said.append("[%s] %s=%s was not taken: %s was applied" % (section, key, value, found))
    return said


def develop(input, output, base=DEFAULT_BASE, profiles=(), settings=None, long_edge=None, quality=90, bits=8,
            metadata=True, timeout=None):
    """Develops a photograph with `rawtherapee-cli` and writes `output` (.jpg, .png or .tif). The layers apply in
    order: `base` (a bundled profile, or None), each of `profiles` (partial .pp3 files or bundled names), then
    `settings`. The input is only read."""
    import os
    import shutil
    import tempfile

    source = input_path(input)
    path, extension = image_output(output)
    depth_asked(extension, bits)
    whole_number(quality, "quality", 1, 100)
    if isinstance(profiles, (str, os.PathLike)):
        profiles = [profiles]
    work = os.environ["LMM_WORK_DIR"]
    scratch = tempfile.mkdtemp(prefix="rawtherapee-", dir=work)
    wanted = {}
    layers = []
    temporary = hidden_path(path)
    sidecar = temporary + ".pp3"
    try:
        if base is not None:
            layers.append(profile_path(base)[0])
        for profile in profiles:
            layer, own = profile_path(profile)
            layers.append(layer)
            if own:
                for section, keys in read_profile(layer).items():
                    wanted.setdefault(section, {}).update(keys)
        own_layers = []
        if long_edge is not None:
            whole_number(long_edge, "long_edge", 16, 30000)
            own_layers.append({"Resize": {"Enabled": True, "AppliesTo": "Full image", "Method": "Lanczos",
                                          "DataSpecified": 3, "Width": long_edge, "Height": long_edge,
                                          "AllowUpscaling": False}})
        if settings:
            own_layers.append(settings)
        if not metadata:
            own_layers.append({"MetaData": {"Mode": 2}})
        for rank, layer in enumerate(own_layers):
            written = os.path.join(scratch, "layer%d.pp3" % rank)
            for section, keys in written_profile(layer, written).items():
                wanted.setdefault(section, {}).update(keys)
            layers.append(written)
        words = [program_path(0), "-q"]
        for layer in layers:
            words += ["-p", layer]
        if extension == "jpg":
            words += ["-j%d" % quality]
        elif extension == "png":
            words += ["-n", "-b%d" % bits]
        else:
            words += ["-tz", "-b%d" % bits]
        words += ["-Y", "-O", temporary, "-c", source]
        for leftover in (temporary, sidecar):
            remove_if_there(leftover)
        environment = {"RT_SETTINGS": os.path.join(work, "rawtherapee"),
                       "RT_CACHE": os.path.join(work, "rawtherapee-cache")}
        code, said, errors = launch(words, "rawtherapee-cli", timeout, environment=environment)
        messages = spoken_of(said + errors, temporary, path)
        if code != 0 or not os.path.isfile(temporary) or not os.path.isfile(sidecar):
            raise RenderError("rawtherapee-cli ended with code %d: %s" % (code, tail(messages)))
        ignored = ignored_settings(wanted, read_profile(sidecar))
        if ignored:
            raise RenderError("nothing was written: " + "; ".join(ignored[:MOST_WARNINGS]))
        measured = checked_image(temporary, extension, bits, long_edge)
        publish(temporary, path)
    finally:
        for leftover in (temporary, sidecar):
            remove_if_there(leftover)
        shutil.rmtree(scratch, ignore_errors=True)
    measured["path"] = path
    return measured


def more_state(state, work_dir):
    state["profiles"] = profiles()


def provided_names():
    return {"develop": develop, "profiles": profiles, "shared": shared, "measure": measured_image,
            "RenderError": RenderError}
