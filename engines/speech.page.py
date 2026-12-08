# Ce que les moteurs de la voix partagent, à la suite de `sound.measure.py` et de `media.page.py` : le contrôle du
# texte et des réglages, puis un fichier écrit sous un nom caché, mesuré et refusé avant de prendre son nom. Le
# Hub met ce texte devant les limites : il ne fait que définir, et chaque import attend l'appel.
#
# Les synthétiseurs sortent à zéro pour un texte qui ne dit rien et pour une sortie impossible à écrire : seule la
# mesure du fichier dit qu'une phrase a été rendue.

MOST_CHARACTERS = 20000
LONGEST_SPEECH_S = 600
SHORTEST_SPEECH_S = 0.05
# La borne de tout fichier que le synthétiseur écrit : 600 s en mono 16 bits à 48 kHz tiennent dessous.
LARGEST_FILE = 64 * 1024 * 1024
TEXT_FILE = HIDDEN + "speech.txt"


def checked_text(text):
    """Le texte à dire : un synthétiseur ne reçoit ni texte vide, ni caractère de contrôle, ni suite de signes
    sans une lettre ni un chiffre."""
    if not isinstance(text, str) or not text.strip():
        raise ValueError("text is the sentence to say, not %r" % (text,))
    if len(text) > MOST_CHARACTERS:
        raise ValueError("text holds %d characters: at most %d in one file" % (len(text), MOST_CHARACTERS))
    for character in text:
        if (ord(character) < 32 and character not in "\n\t\r") or ord(character) == 127:
            raise ValueError("text holds the control character U+%04X" % ord(character))
    if not any(character.isalnum() for character in text):
        raise ValueError("text holds no letter and no digit: there is nothing to say")
    return text


def checked_number(name, value, lowest, highest):
    if isinstance(value, bool) or not isinstance(value, (int, float)) or not lowest <= value <= highest:
        raise ValueError("%s is a number from %s to %s, not %r" % (name, lowest, highest, value))
    return value


def speech_path(output):
    import os

    path = output_path(output)
    if os.path.splitext(path)[1].lower() != ".wav":
        raise ValueError("output %r: a voice is written as a .wav file" % os.path.basename(path))
    return path


def bound_files():
    """Avant le synthétiseur : aucun fichier ne dépasse la borne."""
    import resource

    # `cap` vient de la tête des limites, que le Hub met devant l'amorce.
    cap(resource.RLIMIT_FSIZE, LARGEST_FILE)


def measured_speech(path):
    """La mesure d'un fichier de voix, avec sa taille."""
    import os

    try:
        measured = measure(path)
    except ValueError as error:
        raise RenderError(str(error)) from None
    measured["size_bytes"] = os.path.getsize(path)
    return measured


def spoken_file(name, text, output, command, said, timeout, refused=None):
    """Lance le synthétiseur sur `text` et rend la mesure du fichier. `command(source, target)` donne la ligne
    de commande, `said` ce que l'état relira, `refused(errors)` la raison d'un échec que le code de sortie tait."""
    import os

    checked_number("timeout", timeout, 0.001, 86400)
    path = speech_path(output)
    temporary = hidden_path(path)
    source = os.path.join(os.environ["LMM_WORK_DIR"], TEXT_FILE)
    remove_if_there(temporary)
    try:
        with open(source, "w", encoding="utf-8") as out:
            out.write(text.rstrip() + "\n")
        code, printed, errors = launch(
            command(source, temporary), name, timeout, {"LC_ALL": "C.UTF-8"}, bound_files)
        errors = spoken_of(printed + errors, temporary, path)
        if code != 0:
            raise RenderError("%s ended with code %d: %s" % (name, code, tail(errors)))
        reason = refused(errors) if refused else None
        if reason:
            raise RenderError("%s: %s" % (name, reason))
        if not os.path.isfile(temporary) or not os.path.getsize(temporary):
            raise RenderError("%s wrote no sound: %s" % (name, tail(errors) or "no message"))
        measured = measured_speech(temporary)
        if measured["duration_s"] < SHORTEST_SPEECH_S:
            raise RenderError("%s wrote %s seconds of sound: nothing was said" % (name, measured["duration_s"]))
        if measured["duration_s"] > LONGEST_SPEECH_S:
            raise RenderError("the speech is %s seconds long: one file is at most %d, cut the text"
                              % (measured["duration_s"], LONGEST_SPEECH_S))
        if all(channel["peak_dbfs"] is None for channel in measured["channels"]):
            raise RenderError("%s wrote silence: the text says nothing this voice can pronounce" % name)
        publish(temporary, path, {"said": said})
    finally:
        remove_if_there(temporary)
        remove_if_there(source)
    warnings = []
    if any(channel["full_scale_samples"] for channel in measured["channels"]):
        warnings.append("samples reach full scale: lower the volume")
    measured.update(path=path, said=said, warnings=warnings)
    return measured


def measure_file(path):
    """What a PCM WAV file holds: `duration_s`, `sample_rate`, `bits`, `size_bytes` and, for each channel,
    `peak_dbfs`, `rms_dbfs` (null for silence) and `full_scale_samples`."""
    import os

    return measured_speech(os.path.abspath(os.fspath(path)))


def measure_output(path):
    return measured_speech(path)


def more_state(state, work_dir):
    """Les voix offertes et ce qui a été dit dans le dernier fichier, tant que personne ne l'a remplacé."""
    import json
    import os

    state["voices"] = voices()
    last = state["render"]
    state["said"] = None
    if last and last.get("changed") is False:
        with open(os.path.join(work_dir, RECORD), encoding="utf-8") as handle:
            state["said"] = json.load(handle).get("said")
