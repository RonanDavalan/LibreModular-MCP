# Le moteur `festival`, à la suite de `speech.page.py` : il ne fait que définir.
#
# Festival sort à zéro après une erreur de son interpréteur (`SIOD ERROR`) en laissant un fichier vide ou absent,
# et tombe sur un signal pour un texte sans lettre latine : le texte est ramené à l'ASCII avant le lancement et la
# sortie d'erreur est lue après. Le script ne passe aucune expression Scheme : la voix est prise dans une liste
# fermée et la durée est un nombre.

# Les voix anglaises dont le paquet est dans la section principale de Debian ; les autres (RAB, DON, MBROLA, lexique
# OALD) sont dans `contrib` ou `non-free`. Les voix HTS ignorent l'étirement de durée.
FREE_VOICES = (
    ("kal_diphone", "en-us", True),
    ("ked_diphone", "en-us", True),
    ("cmu_us_slt_arctic_hts", "en-us", False),
)
PUNCTUATION = {
    0x2018: "'", 0x2019: "'", 0x201C: '"', 0x201D: '"', 0x00AB: '"', 0x00BB: '"', 0x2013: "-", 0x2014: " - ",
    0x2026: "...", 0x00A0: " ", 0x202F: " ", 0x0153: "oe", 0x0152: "OE", 0x00E6: "ae", 0x00C6: "AE",
}


def voices():
    """The installed free voices: `voice` (the value to give to `say`), `language` and `stretch`, false when the
    voice ignores it."""
    import glob
    import os

    directory = glob.escape(program_path(2))
    return [{"voice": name, "language": language, "stretch": stretches}
            for name, language, stretches in FREE_VOICES
            if glob.glob(os.path.join(directory, "*", name))]


def plain_text(text):
    """Le texte en ASCII et ce qui a changé : Festival lit des octets, une lettre accentuée est mal dite."""
    import unicodedata

    folded = unicodedata.normalize("NFKD", text.translate(PUNCTUATION))
    folded = "".join(character for character in folded if not unicodedata.combining(character))
    others = sorted({character for character in folded if ord(character) > 126})
    if others:
        raise ValueError(
            "Festival has English voices only and cannot read %s: write the text in English, or use the espeak "
            "engine for another language" % " ".join("U+%04X" % ord(character) for character in others[:8]))
    return folded, folded != text


def siod_errors(errors):
    found = [line.strip() for line in errors.splitlines() if "SIOD ERROR" in line]
    return " | ".join(found[:MOST_WARNINGS]) or None


def say(text, voice=None, stretch=1.0, output="festival.wav", timeout=20):
    """Says an English `text` into `output` (a .wav file, in the exchange directory when the name is relative) and
    returns its measure with `said` and `warnings`. `voice` is one of `voices()`, the first by default. `stretch`
    (0.5 to 3) lengthens the speech. Raises RenderError, and leaves the previous file in place, when Festival fails."""
    checked_text(text)
    spoken, changed = plain_text(text)
    installed = voices()
    if not installed:
        raise RenderError("no free Festival voice is installed (Debian packages festvox-kallpc16k, "
                          "festvox-kdlpc16k, festvox-us-slt-hts)")
    if voice is None:
        voice = installed[0]["voice"]
    chosen = next((entry for entry in installed if entry["voice"] == voice), None)
    if chosen is None:
        raise ValueError("no voice %r: the installed voices are %s"
                         % (voice, ", ".join(entry["voice"] for entry in installed)))
    stretch = float(checked_number("stretch", stretch, 0.5, 3))
    if stretch != 1 and not chosen["stretch"]:
        raise ValueError("the voice %s ignores stretch: leave it at 1, or choose a voice whose stretch is true" % voice)

    def command(source, target):
        words = [program_path(1), "-eval", "(voice_%s)" % voice]
        if stretch != 1:
            words += ["-eval", "(Parameter.set 'Duration_Stretch %r)" % stretch]
        return words + ["-o", target, source]

    said = {"text": spoken, "voice": voice, "stretch": stretch}
    result = spoken_file("festival", spoken, output, command, said, timeout, siod_errors)
    if changed:
        result["warnings"].append("accents and typographic signs were replaced by ASCII: read said.text")
    return result


def provided_names():
    return {"say": say, "voices": voices, "measure": measure_file, "shared": shared, "RenderError": RenderError}
