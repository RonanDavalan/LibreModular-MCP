# Le moteur `espeak`, à la suite de `speech.page.py` : il ne fait que définir.
#
# espeak-ng ignore sans le dire une variante qu'il n'a pas et un réglage hors bornes : la voix, la variante et les
# réglages sont vérifiés contre ce qu'il offre avant le lancement. Le texte passe par un fichier, jamais par la
# ligne de commande, et sans `-m` : le balisage SSML fait lire à espeak-ng les fichiers que le texte nomme. Les
# voix MBROLA (`mb/`) ne sont pas offertes : leurs paquets ne sont pas libres.

VARIANT_PREFIX = "!v/"


def listed(option):
    code, output, errors = launch([program_path(0), option], "espeak-ng", 20, {"LC_ALL": "C.UTF-8"})
    if code != 0:
        raise RenderError("espeak-ng cannot list its voices: %s" % tail(errors))
    return output.splitlines()[1:]


def offered_voices():
    """Les voix libres, par code de langue. espeak-ng refuse certains codes qu'il liste lui-même : la ligne de
    commande reçoit le fichier de la voix."""
    found = {}
    for line in listed("--voices"):
        words = line.split()
        if len(words) >= 5 and not words[4].startswith("mb/"):
            found.setdefault(words[1], words)
    return found


def voices():
    """The voices that can be asked: `voice` (the value to give to `say`), `name` and `gender`. MBROLA voices are
    not offered."""
    return [{"voice": code, "name": words[3], "gender": words[2].split("/")[-1]}
            for code, words in offered_voices().items()]


def variants():
    """The variants of timbre that a voice can take."""
    import re

    pattern = re.compile(r"\s%s(.+?)(?:\s+\(.*)?\s*$" % VARIANT_PREFIX)
    return sorted(found.group(1) for found in map(pattern.search, listed("--voices=variant")) if found)


def say(text, voice="en-us", variant=None, speed=175, pitch=50, volume=100, output="espeak.wav", timeout=20):
    """Says `text` into `output` (a .wav file, in the exchange directory when the name is relative) and returns its
    measure with `said` and `warnings`. `speed` is in words per minute (80 to 450), `pitch` 0 to 99, `volume` 1 to
    200 (100 is the normal level). Raises RenderError, and leaves the previous file in place, when nothing is said."""
    text = checked_text(text)
    offered = offered_voices()
    if voice not in offered:
        raise ValueError("no voice %r: voices() lists %d of them, such as %s"
                         % (voice, len(offered), ", ".join(list(offered)[:8])))
    asked = offered[voice][4]
    if variant is not None:
        known = variants()
        if variant not in known:
            raise ValueError("no variant %r: variants() lists them, such as %s" % (variant, ", ".join(known[:12])))
        asked += "+" + variant
    numbers = [
        int(checked_number("speed", speed, 80, 450)),
        int(checked_number("pitch", pitch, 0, 99)),
        int(checked_number("volume", volume, 1, 200)),
    ]

    def command(source, target):
        return [program_path(0), "-v", asked, "-s", str(numbers[0]), "-p", str(numbers[1]), "-a", str(numbers[2]),
                "-b", "1", "-f", source, "-w", target]

    said = {"text": text, "voice": voice, "variant": variant, "speed": numbers[0], "pitch": numbers[1],
            "volume": numbers[2]}
    return spoken_file("espeak-ng", text, output, command, said, timeout)


def provided_names():
    return {"say": say, "voices": voices, "variants": variants, "measure": measure_file, "shared": shared,
            "RenderError": RenderError}
