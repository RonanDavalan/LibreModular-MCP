# Ce que la lecture d'un patch Pure Data et le script du modèle partagent : la lecture du texte du patch,
# les contrôles du document et le rendu par pd. Le Hub met ce texte devant les limites : il ne fait que
# définir, et chaque import attend l'appel, quand le répertoire courant ne fournit plus aucun module.
#
# pd sort à zéro et écrit un WAV muet, ou aucun fichier, quand un objet n'existe pas, quand une connexion
# vise un objet absent, quand le patch ne nourrit aucun bus ou quand il envoie `pd quit` avant le patch
# enregistreur : `render` refuse ce qu'il voit avant de lancer pd et lit la sortie de pd après.

# `sys` est intégré à l'interpréteur, le répertoire courant ne peut pas le remplacer ; l'amorce vide
# `sys.argv` avant de donner leurs noms au script, et le chemin du programme est à la suite des limites.
import sys

ARGUMENTS = list(sys.argv)

# Un fichier de patch plus grand que cela n'est pas lu.
LARGEST_PATCH = 16 * 1024 * 1024
# La fin de la sortie de pd que l'erreur d'un rendu cite, et le nombre de lignes de problème citées.
OUTPUT_TAIL = 1500
MOST_PROBLEMS = 8
LONGEST_RENDER_S = 600
# Les deux tableaux du patch enregistreur tiennent en mémoire (16 octets par échantillon de chaque canal :
# 457 Mio mesurés pour ce nombre d'échantillons, sous la limite de mémoire du bac).
MOST_FRAMES = 28800000
BUSES = ("lmm-left", "lmm-right")
RECORDER = "lmm-recorder.pd"
RENDERED = "lmm-render.wav"
TOLERANCE_S = 0.001


class RenderError(RuntimeError):
    pass


def statements(text):
    """Les phrases d'un fichier de patch : le texte jusqu'à chaque `;` qui n'est pas précédé d'une barre
    oblique inverse, les blancs réduits à une espace. Les retours à la ligne que pd insère dans une phrase
    longue n'en changent pas le sens."""
    found, current, position = [], [], 0
    while position < len(text):
        character = text[position]
        if character == "\\" and position + 1 < len(text):
            current.append(text[position:position + 2])
            position += 2
            continue
        if character == ";":
            found.append(" ".join("".join(current).split()))
            current = []
        else:
            current.append(character)
        position += 1
    rest = " ".join("".join(current).split())
    if rest:
        found.append(rest)
    return found


def patch_text(path):
    """Le texte du patch `path`, ou l'erreur qui dit pourquoi pd n'en tirerait rien."""
    import os

    if not os.path.isfile(path) or os.path.getsize(path) == 0:
        raise RenderError("the working document %s does not exist or is empty" % path)
    try:
        with open(path, "rb") as handle:
            content = handle.read(LARGEST_PATCH + 1)
    except OSError as error:
        raise RenderError("%s cannot be read: %s" % (path, error.strerror or error)) from None
    if len(content) > LARGEST_PATCH:
        raise RenderError("%s is larger than %d bytes" % (path, LARGEST_PATCH))
    text = content.decode("utf-8", "replace")
    if not text.lstrip().startswith("#N canvas"):
        raise RenderError("the document is not a Pure Data patch: its first statement is not `#N canvas`")
    return text


def described_patch(text):
    """Ce que le script a écrit : les objets du patch (rang, genre, texte), le nombre de connexions, les
    tableaux. Un sous-patch ou un tableau est un objet du patch qui le contient, avec ce qu'il porte."""
    canvases = [{"objects": [], "connections": 0}]
    arrays = []
    started = False
    for statement in statements(text):
        words = statement.split(" ")
        if words[:2] == ["#N", "canvas"]:
            if started:
                canvases.append({"objects": [], "connections": 0})
            started = True
            continue
        if words[0] != "#X" or len(words) < 2:
            continue
        kind, current = words[1], canvases[-1]
        if kind in ("obj", "msg", "text", "floatatom", "symbolatom"):
            current["objects"].append({"rank": len(current["objects"]), "kind": "comment" if kind == "text" else kind,
                                       "text": " ".join(words[4:])})
        elif kind == "connect":
            current["connections"] += 1
        elif kind == "array" and len(words) > 3:
            try:
                size = int(words[3])
            except ValueError:
                size = None
            arrays.append({"name": words[2], "size": size})
        elif kind == "restore" and len(canvases) > 1:
            inside = canvases.pop()
            nested = sum(entry.get("inside", {}).get("objects", 0) for entry in inside["objects"])
            parent = canvases[-1]
            parent["objects"].append({
                "rank": len(parent["objects"]),
                "kind": "graph" if words[4:5] == ["graph"] else "subpatch",
                "text": " ".join(words[4:]),
                "inside": {"objects": len(inside["objects"]) + nested, "connections": inside["connections"]
                           + sum(entry.get("inside", {}).get("connections", 0) for entry in inside["objects"])},
            })
    while len(canvases) > 1:
        canvases[-2]["objects"].extend(canvases.pop()["objects"])
    return {"objects": canvases[0]["objects"], "connections": canvases[0]["connections"], "arrays": arrays}


def checked_patch(path):
    """Le texte du patch quand pd en tirera du son : il commence par `#N canvas` et envoie son son à l'un des
    deux bus ; sinon l'erreur dit ce qui manque."""
    text = patch_text(path)
    fed = [
        entry for entry in statements(text)
        if entry.split(" ")[1:2] == ["obj"] and entry.split(" ")[4:6] in (["throw~", BUSES[0]], ["throw~", BUSES[1]])
    ]
    if not fed:
        raise RenderError(
            "the patch sends no sound to the buses: add `[throw~ lmm-left]` and `[throw~ lmm-right]`, which the "
            "recorder reads (`#X obj 20 20 throw~ lmm-left;`)"
        )
    return text


def recorder(frames, seconds):
    """Le patch enregistreur : il reçoit les deux bus dans des tableaux, lance le calcul, écrit le WAV par
    `soundfiler` (écriture synchrone, au contraire de `writesf~` que `pd quit` coupe) et quitte pd. Le fichier
    est nommé sans chemin : pd le place à côté de ce patch, dans le répertoire de travail."""
    objects = [
        "obj 20 20 loadbang",
        "obj 20 50 t b b b b",
        "msg 320 90 \\; pd dsp 1",
        "obj 20 130 delay %d" % (round(1000 * seconds) + 20),
        "obj 20 160 t b b",
        "msg 140 190 write -wave -bytes 2 -nframes %d %s %s %s" % (frames, RENDERED, BUSES[0], BUSES[1]),
        "obj 140 220 soundfiler",
        "msg 20 260 \\; pd quit",
        "obj 400 40 catch~ %s" % BUSES[0],
        "obj 400 70 tabwrite~ %s" % BUSES[0],
        "obj 560 40 catch~ %s" % BUSES[1],
        "obj 560 70 tabwrite~ %s" % BUSES[1],
    ]
    links = [(2, 0, 3, 0), (3, 3, 4, 0), (3, 2, 11, 0), (3, 1, 13, 0), (3, 0, 5, 0), (5, 0, 6, 0), (6, 1, 7, 0),
             (6, 0, 9, 0), (7, 0, 8, 0), (10, 0, 11, 0), (12, 0, 13, 0)]
    lines = ["#N canvas 0 0 800 400 12;"]
    for rank, bus in enumerate(BUSES):
        lines.append("#N canvas 0 0 450 300 %s 0;" % bus)
        lines.append("#X array %s %d float 2;" % (bus, frames))
        lines.append("#X restore %d 150 graph;" % (400 + 160 * rank))
    lines.extend("#X %s;" % entry for entry in objects)
    lines.extend("#X connect %d %d %d %d;" % link for link in links)
    return "\n".join(lines) + "\n"


def problem_lines(said):
    """Les lignes de la sortie de pd qui disent qu'il n'a pas construit ce que le patch décrit."""
    import re

    clean = re.sub(r"\x1b\[[0-9;]*m", "", said)
    lines = [line.strip() for line in clean.splitlines()]
    found = []
    for position, line in enumerate(lines):
        if line.startswith("error:") or "connection failed" in line or "multiply defined" in line:
            # pd écrit le texte de l'objet qu'il n'a pas créé sur la ligne qui précède `error: ... couldn't create`.
            if line.endswith("couldn't create") and position:
                line = "%s -> %s" % (lines[position - 1], line)
            found.append(line)
    return found


def last_lines(text):
    import re

    return re.sub(r"\x1b\[[0-9;]*m", "", text).strip()[-OUTPUT_TAIL:]


def render(seconds, rate=44100, timeout=20):
    """Renders the working document to LMM_SHARED_DIR/puredata.wav and returns its measure.

    `seconds` is the length of the file, up to 600. Raises RenderError when Pure Data would write a silent
    file or none: the document is not a patch or sends nothing to the buses, pd reports an error, a failed
    connection or a bus defined twice, writes no file or one of another length, or does not end within
    `timeout` seconds. A render that fails leaves the previous file alone.
    """
    import math
    import os
    import shutil
    import subprocess

    if isinstance(seconds, bool) or not isinstance(seconds, (int, float)) or not math.isfinite(seconds) or not 0 < seconds <= LONGEST_RENDER_S:
        raise RenderError("seconds is a number above 0 and at most %d, not %r" % (LONGEST_RENDER_S, seconds))
    if isinstance(rate, bool) or not isinstance(rate, int) or not 8000 <= rate <= 192000:
        raise RenderError("rate is a whole number of hertz between 8000 and 192000, not %r" % (rate,))
    frames = round(seconds * rate)
    if frames < 1 or frames > MOST_FRAMES:
        raise RenderError("seconds times rate is %d samples; the recorder holds from 1 to %d" % (frames, MOST_FRAMES))
    program = ARGUMENTS[5]
    document, shared, work = (os.environ.get(name) for name in ("LMM_DOCUMENT", "LMM_SHARED_DIR", "LMM_WORK_DIR"))
    if not (document and shared and work):
        raise RenderError("LMM_DOCUMENT, LMM_SHARED_DIR and LMM_WORK_DIR must be set")
    checked_patch(document)
    recorder_path = os.path.join(work, RECORDER)
    with open(recorder_path, "w", encoding="utf-8") as out:
        out.write(recorder(frames, seconds))
    final = os.path.join(shared, "puredata.wav")
    hidden = os.path.join(shared, ".lmm-puredata.wav")
    output = os.path.join(work, RENDERED)
    for stale in (output, hidden):
        if os.path.lexists(stale):
            os.unlink(stale)
    try:
        try:
            done = subprocess.run(
                [program, "-batch", "-nogui", "-noaudio", "-nomidi", "-noprefs", "-r", str(rate),
                 "-open", document, "-open", recorder_path],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                cwd=work,
                timeout=timeout,
            )
        except subprocess.TimeoutExpired:
            raise RenderError("pd did not end within %s seconds and was stopped" % timeout) from None
        said = done.stdout.decode("utf-8", "replace")
        if done.returncode != 0:
            raise RenderError("pd ended with code %d: %s" % (done.returncode, last_lines(said)))
        problems = problem_lines(said)
        if problems:
            raise RenderError("pd reported %d problem%s: %s" % (
                len(problems), "" if len(problems) == 1 else "s", "; ".join(problems[:MOST_PROBLEMS])))
        if not os.path.isfile(output):
            raise RenderError(
                "pd wrote no file: a patch that sends `pd quit` ends pd before the recorder writes. Output: %s"
                % last_lines(said)
            )
        try:
            measured = measure(output)
        except ValueError as error:
            raise RenderError("pd wrote a file that cannot be measured: %s" % error) from None
        if abs(measured["duration_s"] - frames / rate) > TOLERANCE_S:
            raise RenderError("pd wrote %s seconds of sound, not the %s asked for: %s" % (
                measured["duration_s"], round(frames / rate, 3), last_lines(said)))
        shutil.copyfile(output, hidden)
        os.replace(hidden, final)
    finally:
        for temporary in (output, hidden):
            if os.path.lexists(temporary):
                os.unlink(temporary)
    record_render(os.path.join(work, "render.json"), document)
    measured["path"] = final
    measured["stale"] = False
    return measured


def provided_names():
    """Les noms que le script du moteur reçoit."""
    return {"render": render, "RenderError": RenderError}
