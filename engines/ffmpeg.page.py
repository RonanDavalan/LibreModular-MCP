# Le moteur `ffmpeg`, à la suite de `media.page.py` : il ne fait que définir.
#
# ffmpeg sort à zéro pour une suite d'images à trou, une image illisible au milieu d'une suite, une image
# d'une autre taille, qu'il redimensionne sans le dire, et un découpage qui ne laisse rien : `ffmpeg` contrôle la
# suite avant de lancer, lit les niveaux des messages et relit le fichier par ffprobe avant de lui donner son nom.

# Au-delà de seize processeurs, un encodage en 3840x2160 prend plus d'adresses que la borne du moteur.
MOST_PROCESSORS = 16
# `level+` met le niveau de chaque message en tête, `-xerror` arrête à la première erreur de décodage.
FIXED_ARGUMENTS = ["-hide_banner", "-nostdin", "-nostats", "-loglevel", "level+warning", "-xerror", "-y"]
FAILING_LEVELS = ("[error]", "[fatal]", "[panic]")
CHANGED_FRAMES = "Changing video frame properties"
# Un flux vide : ffmpeg écrit l'en-tête seul et sort à zéro.
NOTHING_ENCODED = ("Output file is empty", "No filtered frames for output stream")
# Les options qui feraient taire les messages que le moteur lit.
VERBOSITY = ("-v", "-loglevel")


def limit_processors():
    import os

    try:
        os.sched_setaffinity(0, sorted(os.sched_getaffinity(0))[:MOST_PROCESSORS])
    except (AttributeError, OSError):
        pass


def said(text, markers):
    """Les messages de ces niveaux, sans les adresses mémoire, chacun une fois."""
    import re

    lines = []
    for line in text.splitlines():
        if any(marker in line for marker in markers):
            line = re.sub(r" @ 0x[0-9a-f]+", "", line.strip())
            if line not in lines:
                lines.append(line)
    return lines[:MOST_WARNINGS]


def option_before(options, name):
    for rank in range(len(options) - 2, -1, -1):
        if options[rank] == name:
            return options[rank + 1]
    return None


def frames_asked(words):
    """Le nombre d'images de la suite qui seront lues, quand la commande le dit : une seule entrée, `-frames:v`
    après elle, et rien qui saute, ajoute ou change la cadence des images. Sinon `None`."""
    if words.count("-i") != 1:
        return None
    after = words[words.index("-i") + 2:]
    if any(word.startswith(("-vf", "-filter", "-r", "-ss", "-lavfi")) for word in after):
        return None
    asked = option_before(after, "-frames:v") or option_before(after, "-vframes")
    return int(asked) if asked is not None and asked.isdigit() and int(asked) > 0 else None


def mark_inputs(words):
    """`-reinit_filter 0` devant chaque entrée qui n'a pas son propre choix : une image d'une autre taille ou
    d'un autre format de pixels s'annonce au lieu d'être convertie."""
    marked, options = [], []
    for word in words:
        if word == "-i" and "-reinit_filter" not in options:
            marked += ["-reinit_filter", "0"]
        marked.append(word)
        # Les options d'une entrée commencent après le nom de la précédente.
        options = [] if len(options) and options[-1] == "-i" else options + [word]
    return marked


def check_sequences(words):
    """Une suite numérotée d'entrée n'a pas de trou : ffmpeg s'arrêterait là, sans erreur."""
    import os
    import re

    start_of_options = 0
    for rank, word in enumerate(words[:-1]):
        if word != "-i":
            continue
        name = words[rank + 1]
        options, start_of_options = words[start_of_options:rank], rank + 2
        if option_before(options, "-f") not in (None, "image2") or option_before(options, "-pattern_type") not in (None, "sequence"):
            continue
        directory, base = os.path.split(name)
        found = re.search(r"%(0\d+)?d", base)
        if not found or not os.path.isdir(directory or "."):
            continue
        shape = re.compile(re.escape(base[:found.start()]) + r"(\d+)" + re.escape(base[found.end():]) + r"\Z")
        present = set()
        for entry in os.listdir(directory or "."):
            match = shape.match(entry)
            if match and found.group() % int(match.group(1)) == match.group(1):
                present.add(int(match.group(1)))
        asked = option_before(options, "-start_number")
        if asked is not None and asked.isdigit():
            first = int(asked)
        else:
            first = min((number for number in present if number <= 4), default=None)
        if first is None:
            continue
        last = max(present, default=first)
        wanted = frames_asked(words)
        if wanted is not None:
            last = min(last, first + wanted - 1)
        for number in range(first, last + 1):
            if number not in present:
                raise RenderError(
                    "the image sequence %s has a gap: %s is missing while %s exists; ffmpeg would stop at the gap "
                    "without an error" % (name, base[:found.start()] + found.group() % number + base[found.end():],
                                          base[:found.start()] + found.group() % last + base[found.end():]))


def ratio(text):
    try:
        top, bottom = text.split("/")
        return round(int(top) / int(bottom), 3) if int(top) and int(bottom) else None
    except (AttributeError, ValueError):
        return None


def number_of(value, kind=float):
    try:
        return kind(value)
    except (TypeError, ValueError):
        return None


def probed(path, count_frames=False):
    import json
    import os

    path = os.path.abspath(os.fspath(path))
    if not os.path.isfile(path):
        raise RenderError("%s is not a file" % path)
    argv = [program_path(1), "-v", "error", "-of", "json", "-show_format", "-show_streams"]
    if count_frames:
        argv.append("-count_frames")
    code, output, errors = launch(argv + [path], "ffprobe", before=limit_processors)
    if code != 0:
        raise RenderError("ffprobe cannot read %s: %s" % (path, tail(errors)))
    try:
        read = json.loads(output)
        container = read["format"]
        streams = []
        for stream in read.get("streams", []):
            entry = {"type": stream.get("codec_type"), "codec": stream.get("codec_name")}
            if entry["type"] == "video":
                counted = stream.get("nb_read_frames") if count_frames else stream.get("nb_frames")
                entry.update(width=stream.get("width"), height=stream.get("height"), pix_fmt=stream.get("pix_fmt"),
                             fps=ratio(stream.get("avg_frame_rate")), frames=number_of(counted, int))
            elif entry["type"] == "audio":
                entry.update(sample_rate=number_of(stream.get("sample_rate"), int), channels=stream.get("channels"))
            entry["duration_s"] = number_of(stream.get("duration"))
            streams.append(entry)
    except (ValueError, KeyError, TypeError, AttributeError) as error:
        raise RenderError("ffprobe gave no readable answer for %s: %s" % (path, error)) from None
    return {
        "path": path,
        "format": container.get("format_name"),
        "duration_s": number_of(container.get("duration")),
        "size_bytes": number_of(container.get("size"), int),
        "streams": streams,
    }


def probe(path, count_frames=False):
    """What ffprobe says of a file: `format`, `duration_s`, `size_bytes` and, for each stream, `type`, `codec`,
    `duration_s`, with `width`, `height`, `pix_fmt`, `fps`, `frames` for video and `sample_rate`, `channels` for
    audio. `count_frames=True` decodes the file to count the frames its container does not announce."""
    return probed(path, count_frames)


def check_expected(measured, path, width, height, duration, frames):
    video = next((stream for stream in measured["streams"] if stream["type"] == "video"), None)
    for name, wanted in (("width", width), ("height", height)):
        if wanted is not None and (video is None or video[name] != wanted):
            raise RenderError("%s %s asked, %s produced" % (name, wanted, video and video[name]))
    if frames is not None:
        counted = video and video["frames"]
        if video is not None and counted is None:
            counted = probed(path, count_frames=True)["streams"][measured["streams"].index(video)]["frames"]
        if counted != frames:
            raise RenderError("%s frames asked, %s produced" % (frames, counted))
    if duration is not None:
        # Une image de tolérance pour une vidéo, un bloc de son compressé sinon.
        slack = 1.0 / video["fps"] if video and video["fps"] else 0.05
        produced = measured["duration_s"]
        if produced is None or abs(produced - duration) > slack + 0.001:
            raise RenderError("a duration of %s s asked, %s s produced" % (duration, produced))


def ffmpeg(*arguments, output, width=None, height=None, duration=None, frames=None, timeout=None):
    """Runs ffmpeg with `arguments` (inputs and options, as on its command line, without the output file) and
    writes `output`, a relative name being taken in the exchange directory. Returns what `probe` says of the
    file, with `warnings`. `width`, `height`, `duration` (seconds) and `frames`, when given, are checked
    on the file produced."""
    import os

    words = command_line(arguments)
    path = output_path(output, forbidden="%")
    for word in words:
        if word in VERBOSITY:
            raise ValueError("%s is set by the engine, which reads the messages of ffmpeg: leave it out" % word)
    check_sequences(words)
    words = mark_inputs(words)
    temporary = hidden_path(path)
    remove_if_there(temporary)
    try:
        code, _, errors = launch(
            [program_path(0)] + FIXED_ARGUMENTS + words + [temporary], "ffmpeg", timeout, before=limit_processors)
        errors = spoken_of(errors, temporary, path)
        if code != 0:
            raise RenderError("ffmpeg ended with code %d: %s" % (code, tail(errors)))
        failures = said(errors, FAILING_LEVELS)
        if failures:
            raise RenderError("ffmpeg ended with code 0 but reported: %s" % " | ".join(failures))
        if CHANGED_FRAMES in errors:
            raise RenderError("the frames of an input change of size or pixel format: make them all alike "
                              "(ffmpeg would convert them without saying)")
        warnings = said(errors, ("[warning]",))
        if not os.path.isfile(temporary) or os.path.getsize(temporary) == 0:
            raise RenderError("ffmpeg wrote no file: %s" % tail(errors))
        if any(marker in errors for marker in NOTHING_ENCODED):
            raise RenderError("nothing was encoded for a stream: %s" % " | ".join(warnings))
        measured = probed(temporary)
        if not measured["streams"] or any(s["type"] == "video" and s["frames"] == 0 for s in measured["streams"]):
            raise RenderError("nothing was encoded: %s" % (" | ".join(warnings) or "the file holds no stream"))
        check_expected(measured, temporary, width, height, duration, frames)
        publish(temporary, path)
    finally:
        remove_if_there(temporary)
    measured["path"] = path
    measured["warnings"] = warnings
    return measured


def measure_output(path):
    return probed(path)


def provided_names():
    return {"ffmpeg": ffmpeg, "probe": probe, "shared": shared, "RenderError": RenderError}
