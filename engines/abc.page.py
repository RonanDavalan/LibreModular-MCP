# Ce que la lecture d'un document ABC et le script du modèle partagent : les champs du morceau, le rendu en un
# fichier MIDI par abc2midi et en pages PNG par abcm2ps puis Ghostscript. Le Hub met ce texte devant les limites,
# à la suite de `sound.measure.py` et de `midi.read.py` : il ne fait que définir.
#
# abc2midi sort à zéro après ses propres erreurs, écrit un MIDI sans note pour un morceau vide, ne traite que le
# premier morceau du fichier et écrit tel quel un programme hors de 0 à 127 ; abcm2ps écrit sa page même quand il
# sort en erreur : `render` lit les deux sorties et le MIDI avant de donner leurs noms aux fichiers.

# `sys` est intégré à l'interpréteur, le répertoire courant ne peut pas le remplacer ; l'amorce vide
# `sys.argv` avant de donner leurs noms au script, et les chemins des programmes sont à la suite des limites.
import sys

ARGUMENTS = list(sys.argv)

LARGEST_DOCUMENT = 1024 * 1024
MOST_PAGES = 30
MOST_LINES = 10
OUTPUT_TAIL = 1500
MIDI_NAME = "abc.mid"
RECORD = "render.json"
FIELDS = {"T": "title", "C": "composer", "M": "meter", "L": "unit_length", "Q": "tempo", "K": "key"}


class RenderError(RuntimeError):
    pass


def document_text(path):
    """Le texte du document `path`, ou l'erreur qui dit pourquoi il n'est pas lu."""
    import os

    if not os.path.isfile(path) or os.path.getsize(path) == 0:
        raise RenderError("the working document %s does not exist or is empty: write an ABC tune in it" % path)
    try:
        with open(path, "rb") as handle:
            content = handle.read(LARGEST_DOCUMENT + 1)
    except OSError as error:
        raise RenderError("%s cannot be read: %s" % (path, error.strerror or error)) from None
    if len(content) > LARGEST_DOCUMENT:
        raise RenderError("%s is larger than %d bytes" % (path, LARGEST_DOCUMENT))
    return content.decode("utf-8", "replace")


def described_tune(text):
    """Les champs d'en-tête du morceau (jusqu'à `K:`, qui le ferme) et le nombre de morceaux du document."""
    import re

    described = {"tunes": len(re.findall(r"^X:", text, re.M))}
    described.update({name: None for name in FIELDS.values()})
    inside = False
    for line in text.splitlines():
        if line.startswith("X:"):
            if inside:
                break
            inside = True
        elif inside and line[1:2] == ":" and line[0] in FIELDS:
            name = FIELDS[line[0]]
            if described[name] is None:
                described[name] = line[2:].split("%")[0].strip()
            if line[0] == "K":
                break
    return described


def lost_lines(text):
    """Les lignes de musique qui suivent la ligne vide terminant le morceau : abc2midi les laisse sans le dire.
    Les commentaires et les blocs de texte (`%%begintext`) ne sont pas de la musique."""
    lost, inside, ended, block = [], False, False, False
    for number, line in enumerate(text.splitlines(), 1):
        if line.startswith("%%begin"):
            block = True
        elif line.startswith("%%end"):
            block = False
        elif block:
            continue
        elif line.startswith("X:"):
            inside, ended = True, False
        elif inside and not line.strip():
            ended = True
        elif ended and not line.startswith("%"):
            lost.append(number)
    return lost


def checked_tune(path):
    text = document_text(path)
    tunes = described_tune(text)["tunes"]
    if tunes == 1 and lost_lines(text):
        raise RenderError(
            "a blank line ends the tune: abc2midi would silently leave out line %d and what follows. Remove the "
            "blank line, or comment it with `%%`" % lost_lines(text)[0])
    if tunes != 1:
        raise RenderError(
            "the document holds %d tunes (lines starting with `X:`): it takes exactly one, since abc2midi would "
            "only play the first. Write the header as `X:1`, `T:`, `M:`, `L:`, `Q:`, `K:` then the notes" % tunes)


def run_program(argv, name, work, deadline):
    """Lance un programme de la chaîne dans le temps qui reste, et rend son code et ce qu'il a dit."""
    import os
    import subprocess
    import time

    left = deadline - time.monotonic()
    if left <= 0:
        raise RenderError("the render did not end in time: %s was not started" % name)
    try:
        done = subprocess.run(
            argv, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, cwd=work,
            env=dict(os.environ, LC_ALL="C"), timeout=left,
        )
    except subprocess.TimeoutExpired:
        raise RenderError("%s did not end in time and was stopped" % name) from None
    except OSError as error:
        raise RenderError("%s could not be started: %s" % (name, error)) from None
    said = done.stdout.decode("utf-8", "replace")
    if done.returncode < 0:
        raise RenderError("%s was ended by signal %d: %s" % (name, -done.returncode, said.strip()[-OUTPUT_TAIL:]))
    return done.returncode, said


def midi_summary(path):
    """Ce que le fichier MIDI joue : sa durée, son tempo et, par canal, ses instruments, ses notes et leurs
    hauteurs extrêmes. `ValueError` dit pourquoi il n'est pas lu."""
    song = read_midi(path)
    channels = {}
    for channel, pitch, _, _, _, _, program in song["notes"]:
        entry = channels.setdefault(
            channel, {"channel": channel, "programs": [], "notes": 0, "lowest": pitch, "highest": pitch})
        entry["notes"] += 1
        entry["lowest"] = min(entry["lowest"], pitch)
        entry["highest"] = max(entry["highest"], pitch)
        if program not in entry["programs"]:
            entry["programs"].append(program)
    last = max((note[3] for note in song["notes"]), default=0)
    return {
        "path": path,
        "duration_s": round(seconds_at(last, song["division"], song["tempos"]), 3),
        "tempo": round(60000000 / song["tempos"][0][1], 3) if song["tempos"] else 120.0,
        "notes": len(song["notes"]),
        "channels": [channels[number] for number in sorted(channels)],
    }


def png_size(path):
    """La largeur et la hauteur lues dans l'en-tête d'un fichier PNG."""
    with open(path, "rb") as handle:
        head = handle.read(24)
    if head[:8] != b"\x89PNG\r\n\x1a\n" or len(head) < 24:
        raise ValueError("%s is not a PNG file" % path)
    return int.from_bytes(head[16:20], "big"), int.from_bytes(head[20:24], "big")


def page_summary(path):
    import os

    width, height = png_size(path)
    return {"path": path, "width": width, "height": height, "size_bytes": os.path.getsize(path)}


def written_midi(program, document, output, work, deadline):
    """Le MIDI du morceau, et les avertissements d'abc2midi."""
    import os

    code, said = run_program([program, document, "-o", output], "abc2midi", work, deadline)
    lines = [line.strip() for line in said.splitlines()]
    errors = [line for line in lines if line.startswith("Error")]
    if code != 0 or errors:
        raise RenderError("abc2midi reported: %s" % (
            " | ".join(errors[:MOST_LINES]) or said.strip()[-OUTPUT_TAIL:]))
    if not os.path.isfile(output):
        raise RenderError("abc2midi wrote no MIDI file: %s" % said.strip()[-OUTPUT_TAIL:])
    try:
        summary = midi_summary(output)
    except ValueError as error:
        raise RenderError("abc2midi wrote a file that is not read: %s" % error) from None
    if not summary["notes"]:
        raise RenderError("the tune has no note: the MIDI file would be silent")
    wrong = sorted({value for channel in summary["channels"] for value in channel["programs"] if value > 127})
    if wrong:
        raise RenderError("`%%%%MIDI program` takes 0 to 127, not %s" % ", ".join(str(value) for value in wrong))
    return summary, [line for line in lines if line.startswith("Warning")]


def remove_intermediates(work):
    """Retire ce que la chaîne a écrit dans le répertoire de travail : le Hub le dirait produit."""
    import os

    for name in os.listdir(work):
        if name.startswith("lmm-abc"):
            os.unlink(os.path.join(work, name))


def engraved_pages(engraver, raster, document, work, deadline):
    """Les pages du morceau en PNG dans le répertoire de travail, et les avertissements d'abcm2ps. L'option `-S`
    écarte le PostScript qu'un document porterait."""
    import os
    import re

    drawing = os.path.join(work, "lmm-abc.ps")
    code, said = run_program([engraver, "-S", document, "-O", drawing], "abcm2ps", work, deadline)
    lines = said.splitlines()
    if code != 0:
        # abcm2ps montre sous chaque erreur la ligne fautive et la place.
        raise RenderError("abcm2ps reported: %s" % "\n".join(
            line for line in lines if not line.startswith(("abcm2ps-", "File ", "Output written")))[-OUTPUT_TAIL:])
    found = re.search(r"\((\d+) pages?\b", said)
    if found is None or not os.path.isfile(drawing):
        raise RenderError("abcm2ps wrote no page: %s" % said.strip()[-OUTPUT_TAIL:])
    pages = int(found.group(1))
    if pages > MOST_PAGES:
        raise RenderError("the score is %d pages long: a render is at most %d" % (pages, MOST_PAGES))
    code, said = run_program(
        [raster, "-q", "-dSAFER", "-dBATCH", "-dNOPAUSE", "-sDEVICE=png16m", "-r150", "-dTextAlphaBits=4",
         "-dGraphicsAlphaBits=4", "-sOutputFile=lmm-abc-%d.png", drawing], "Ghostscript", work, deadline)
    drawn = [os.path.join(work, "lmm-abc-%d.png" % rank) for rank in range(1, pages + 1)]
    if code != 0 or not all(os.path.isfile(page) for page in drawn):
        raise RenderError("Ghostscript did not draw the %d pages: %s" % (pages, said.strip()[-OUTPUT_TAIL:]))
    return drawn, [line.strip() for line in lines if "warning:" in line]


def last_record(work):
    import json
    import os

    try:
        with open(os.path.join(work, RECORD), encoding="utf-8") as handle:
            record = json.load(handle)
        return record if isinstance(record.get("files"), dict) else None
    except (OSError, ValueError, AttributeError):
        return None


def publish(files, document, shared, work):
    """Donne aux fichiers contrôlés leurs noms dans le répertoire d'échange, retire les pages que le rendu
    précédent avait et que celui-ci n'a plus, et note ce qui vient d'être produit."""
    import json
    import os
    import shutil

    # Tous les fichiers sont écrits sous un nom caché avant que le premier ne prenne le sien : un disque plein ou
    # un nom impossible à prendre laisse le rendu précédent entier.
    waiting = [(os.path.join(shared, ".lmm-" + name), os.path.join(shared, name), source) for source, name in files]
    try:
        for hidden, final, source in waiting:
            if os.path.isdir(final):
                raise RenderError("%s cannot be written: it is a directory" % final)
            try:
                shutil.copyfile(source, hidden)
            except OSError as error:
                raise RenderError("%s cannot be written: %s" % (final, error)) from None
        for hidden, final, _ in waiting:
            try:
                os.replace(hidden, final)
            except OSError as error:
                raise RenderError("%s cannot be written: %s" % (final, error)) from None
    finally:
        for hidden, _, _ in waiting:
            if os.path.lexists(hidden):
                os.unlink(hidden)
    previous = last_record(work)
    names = {name for _, name in files}
    for name in (previous or {}).get("files", {}):
        if name not in names and name.startswith("abc") and name.endswith(".png") and os.sep not in name:
            try:
                os.unlink(os.path.join(shared, name))
            except FileNotFoundError:
                pass
    record = os.path.join(work, RECORD)
    with open(record + ".new", "w", encoding="utf-8") as out:
        json.dump({"document_sha256": fingerprint(document),
                   "files": {name: fingerprint(os.path.join(shared, name)) for _, name in files}}, out)
    os.replace(record + ".new", record)


def render(timeout=20):
    """Writes the MIDI file and the engraved pages of the working document to LMM_SHARED_DIR and returns
    `midi`, `pages` and `warnings`.

    Raises RenderError, with the reason, when the document does not hold exactly one tune, abc2midi or abcm2ps
    report an error, the tune has no note, a MIDI program is above 127, the score is longer than 30 pages or the
    render does not end within `timeout` seconds. A render that fails leaves the previous files alone.
    """
    import math
    import os
    import time

    if isinstance(timeout, bool) or not isinstance(timeout, (int, float)) or not math.isfinite(timeout) or timeout <= 0:
        raise RenderError("timeout is a number of seconds above 0, not %r" % (timeout,))
    midi_program, engraver, raster = ARGUMENTS[5:8]
    document, shared, work = (os.environ.get(name) for name in ("LMM_DOCUMENT", "LMM_SHARED_DIR", "LMM_WORK_DIR"))
    if not (document and shared and work):
        raise RenderError("LMM_DOCUMENT, LMM_SHARED_DIR and LMM_WORK_DIR must be set")
    checked_tune(document)
    deadline = time.monotonic() + timeout
    midi = os.path.join(work, "lmm-abc.mid")
    # Une chaîne interrompue avant a pu laisser des fichiers : rien d'ancien ne passe pour le rendu d'aujourd'hui.
    remove_intermediates(work)
    try:
        summary, warnings = written_midi(midi_program, document, midi, work, deadline)
        pages, engraving = engraved_pages(engraver, raster, document, work, deadline)
        names = ["abc.png"] if len(pages) == 1 else ["abc-page%d.png" % rank for rank in range(1, len(pages) + 1)]
        publish([(midi, MIDI_NAME)] + list(zip(pages, names)), document, shared, work)
    finally:
        remove_intermediates(work)
    summary["path"] = os.path.join(shared, MIDI_NAME)
    return {
        "midi": summary,
        "pages": [page_summary(os.path.join(shared, name)) for name in names],
        "warnings": (warnings + engraving)[:MOST_LINES],
        "stale": False,
    }


def last_output(document, shared, work):
    """Ce que le dernier rendu a laissé, relu sur les fichiers tels qu'ils sont : rien avant le premier rendu,
    `stale` vrai quand le document a changé depuis, `changed` vrai quand un fichier a été remplacé."""
    import os

    record = last_record(work)
    if record is None:
        return None
    found = {"stale": record.get("document_sha256") != fingerprint(document), "changed": False, "midi": None,
             "pages": []}
    for name in sorted(record["files"], key=lambda name: (len(name), name)):
        path = os.path.join(shared, name)
        try:
            if fingerprint(path) != record["files"][name]:
                found["changed"] = True
            if name == MIDI_NAME:
                found["midi"] = midi_summary(path)
            else:
                found["pages"].append(page_summary(path))
        except (OSError, ValueError) as error:
            found["changed"] = True
            failed = {"path": path, "error": str(error)}
            if name == MIDI_NAME:
                found["midi"] = failed
            else:
                found["pages"].append(failed)
    return found


def provided_names():
    """Les noms que le script du moteur reçoit."""
    return {"render": render, "RenderError": RenderError}
