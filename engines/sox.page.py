# Le moteur `sox`, à la suite de `sound.measure.py` et de `media.page.py` : il ne fait que définir.
#
# sox sort à zéro pour une entrée tronquée et pour un découpage qui ne laisse aucun échantillon, avec un simple
# avertissement : `sox` refuse l'entrée coupée, mesure le fichier avant de lui donner son nom et refuse un son vide.
# Un écrêtage reste un avertissement : la mesure dit les échantillons à pleine échelle.

TRUNCATED = "Premature EOF"


def sox_info(path, option):
    code, output, errors = launch([program_path(0), "--info", option, path], "sox")
    if code != 0:
        raise RenderError("sox cannot read %s: %s" % (path, tail(errors)))
    return output.strip()


def measured_sound(path):
    """La mesure d'un fichier son : un format que `measure` ne lit pas est d'abord décodé en PCM 32 bits."""
    import os

    path = os.path.abspath(os.fspath(path))
    if not os.path.isfile(path):
        raise RenderError("%s is not a file" % path)
    kind = sox_info(path, "-t")
    bits = sox_info(path, "-b")
    result = None
    if kind == "wav" and bits in ("16", "32"):
        try:
            result = measure(path)
        except ValueError:
            pass
    if result is None:
        decoded = os.path.join(os.environ["LMM_WORK_DIR"], HIDDEN + "measure.wav")
        remove_if_there(decoded)
        try:
            code, _, errors = launch(
                [program_path(0), "-D", path, "-t", "wav", "-b", "32", "-e", "signed-integer", decoded], "sox")
            if code != 0:
                raise RenderError("sox cannot decode %s: %s" % (path, tail(errors)))
            try:
                result = measure(decoded)
            except ValueError as error:
                raise RenderError(str(error)) from None
        finally:
            remove_if_there(decoded)
    result["path"] = path
    result["format"] = kind
    result["bits"] = int(bits) if bits.isdigit() and int(bits) else None
    result["size_bytes"] = os.path.getsize(path)
    return result


def measure_file(path):
    """What a sound file holds: `format`, `duration_s`, `sample_rate`, `bits` (null for a lossy format) and, for
    each channel, `peak_dbfs`, `rms_dbfs` (null for silence) and `full_scale_samples`."""
    return measured_sound(path)


def run_sox(*arguments, output, effects=(), duration=None, timeout=None):
    """Runs `sox arguments output effects`: `arguments` are the inputs and the options before the output file,
    `effects` what follows it on the command line. A relative `output` is taken in the exchange directory. Returns
    the measure of the file, with `warnings`. `duration` (seconds), when given, is checked within 50 ms."""
    import os

    if isinstance(effects, str):
        raise ValueError('effects is a list of words, such as ["gain", "-3"], not one text')
    before, after = command_line(arguments), command_line(effects, "effect")
    for word in before:
        # `-V1` ou `-V0` ferait taire l'avertissement d'une entrée tronquée, que le moteur lit.
        if word.startswith("-V"):
            raise ValueError("%s is set by the engine, which reads the warnings of sox: leave it out" % word)
    path = output_path(output)
    temporary = hidden_path(path)
    remove_if_there(temporary)
    try:
        code, _, errors = launch([program_path(0), "-V2"] + before + [temporary] + after, "sox", timeout)
        errors = spoken_of(errors, temporary, path)
        if code != 0:
            raise RenderError("sox ended with code %d: %s" % (code, tail(errors)))
        warnings = [line.strip() for line in errors.splitlines() if line.strip()][:MOST_WARNINGS]
        if TRUNCATED in errors:
            raise RenderError("sox met the end of an input too soon (a truncated file, or an effect that starts "
                              "past the end): %s" % tail(errors))
        if not os.path.isfile(temporary):
            raise RenderError("sox wrote no file: %s" % tail(errors))
        measured = measured_sound(temporary)
        if not measured["duration_s"]:
            raise RenderError("sox wrote a file with no sound sample: %s" % tail(errors))
        if duration is not None and abs(measured["duration_s"] - duration) > 0.05:
            raise RenderError("a duration of %s s asked, %s s produced" % (duration, measured["duration_s"]))
        publish(temporary, path)
    finally:
        remove_if_there(temporary)
    measured["path"] = path
    measured["warnings"] = warnings
    return measured


def measure_output(path):
    return measured_sound(path)


def provided_names():
    return {"sox": run_sox, "measure": measure_file, "shared": shared, "RenderError": RenderError}
