# Le moteur `piper`, à la suite de `speech.page.py` : il ne fait que définir.
#
# Piper et ses voix sont installés par l'opérateur, qui déclare l'exécutable et le dossier des voix : le Hub ne
# les livre pas. Piper ignore sans le dire un réglage hors bornes, un numéro de locuteur absent et une longueur
# de phonème nulle (un fichier presque vide), et sort à zéro : la voix, le locuteur et les réglages sont vérifiés
# avant le lancement. Le modèle est désigné par son chemin et sa configuration par le sien, jamais par un nom : un
# nom ferait chercher la voix ailleurs. Le texte passe par un fichier.

NO_VOICE_HELP = (
    "no voice is installed: download one into the voices directory, for example "
    "`<piper environment>/bin/python -m piper.download_voices fr_FR-siwis-medium --download-dir <voices directory>` "
    "(the voices directory is the `voices` path declared for piper in the configuration of the Hub)")


def voices_directory():
    return program_path(1)


def listed_voices():
    """Les voix du dossier déclaré : un modèle `.onnx` et sa configuration `.onnx.json` côte à côte ; sans l'une ou l'autre, la voix n'est pas offerte."""
    import json
    import os

    directory = voices_directory()
    try:
        names = sorted(os.listdir(directory))
    except OSError as error:
        raise RenderError("the voices directory cannot be read: %s" % error) from None
    found = {}
    for name in names:
        if not name.endswith(".onnx"):
            continue
        try:
            with open(os.path.join(directory, name + ".json"), encoding="utf-8") as handle:
                config = json.load(handle)
            audio = config.get("audio") or {}
            found[name[:-5]] = {
                "voice": name[:-5],
                "language": (config.get("language") or {}).get("code"),
                "sample_rate": audio.get("sample_rate"),
                "quality": audio.get("quality"),
                "speakers": int(config.get("num_speakers") or 1),
            }
        except (OSError, ValueError, TypeError, AttributeError):
            continue
    return found


def voices():
    """The voices the operator installed: `voice` (the value to give to `say`), `language`, `sample_rate`,
    `quality` and `speakers`."""
    return list(listed_voices().values())


def say(text, voice=None, speaker=0, length_scale=1.0, noise_scale=None, noise_w_scale=None, sentence_silence=0.2,
        volume=0.9, output="piper.wav", timeout=20):
    """Says `text` into `output` (a .wav file, in the exchange directory when the name is relative) and returns its
    measure with `said` and `warnings`. `length_scale` 0.25 to 4 (above 1 is slower), `noise_scale` and `noise_w_scale`
    0 to 2 (None keeps the values of the voice), `sentence_silence` 0 to 10 seconds, `volume` 0.01 to 1. Raises
    RenderError, and leaves the previous file in place, when nothing is said."""
    import os

    text = checked_text(text)
    offered = listed_voices()
    if not offered:
        raise ValueError(NO_VOICE_HELP)
    if voice is None:
        voice = next(iter(offered))
    if not isinstance(voice, str) or voice not in offered:
        raise ValueError("no voice %r: voices() lists %d of them, such as %s"
                         % (voice, len(offered), ", ".join(list(offered)[:8])))
    if isinstance(speaker, bool) or not isinstance(speaker, int) or not 0 <= speaker < offered[voice]["speakers"]:
        raise ValueError("speaker is a whole number from 0 to %d for the voice %s, not %r"
                         % (offered[voice]["speakers"] - 1, voice, speaker))
    numbers = {
        "--length-scale": checked_number("length_scale", length_scale, 0.25, 4),
        "--sentence-silence": checked_number("sentence_silence", sentence_silence, 0, 10),
        "--volume": checked_number("volume", volume, 0.01, 1),
    }
    if noise_scale is not None:
        numbers["--noise-scale"] = checked_number("noise_scale", noise_scale, 0, 2)
    if noise_w_scale is not None:
        numbers["--noise-w-scale"] = checked_number("noise_w_scale", noise_w_scale, 0, 2)
    model = os.path.join(voices_directory(), voice + ".onnx")

    def command(source, target):
        line = [program_path(0), "-m", model, "-c", model + ".json", "-i", source, "-f", target,
                "-s", str(speaker)]
        for option, value in numbers.items():
            line += [option, repr(float(value))]
        return line

    said = {"text": text, "voice": voice, "speaker": speaker, "length_scale": numbers["--length-scale"],
            "noise_scale": noise_scale, "noise_w_scale": noise_w_scale,
            "sentence_silence": numbers["--sentence-silence"], "volume": numbers["--volume"]}
    return spoken_file("piper", text, output, command, said, timeout)


def provided_names():
    return {"say": say, "voices": voices, "measure": measure_file, "shared": shared, "RenderError": RenderError}


_more_state = more_state


def more_state(state, work_dir):
    """Les voix du dossier et, quand il n'y en a pas, la commande qui en télécharge une."""
    _more_state(state, work_dir)
    if not state["voices"]:
        state["voices_help"] = NO_VOICE_HELP
