# Ce que les moteurs `ffmpeg`, `imagemagick`, `sox` et `lv2` partagent : le nom du fichier à produire, le lancement du
# programme sans interpréteur de commandes, l'écriture sous un nom caché puis le renommage, et la trace du
# dernier fichier produit que l'état relit. Le Hub met ce texte devant les limites : il ne fait que définir, et
# chaque import attend l'appel, quand le répertoire courant ne fournit plus aucun module.

# `sys` est intégré à l'interpréteur ; l'amorce vide `sys.argv` avant de donner leurs noms au script, et les
# chemins des programmes sont à la suite des quatre premiers arguments.
import sys

ARGUMENTS = list(sys.argv)
# La fin de la sortie d'un programme que l'erreur cite, et le nombre d'avertissements rendus.
OUTPUT_TAIL = 1500
MOST_WARNINGS = 10
HIDDEN = ".lmm-"
RECORD = "render.json"


class RenderError(RuntimeError):
    pass


def program_path(rank):
    return ARGUMENTS[5 + rank]


def shared(name=""):
    """The path of a file of the exchange directory, that every engine reads and writes."""
    import os

    directory = os.environ.get("LMM_SHARED_DIR") or os.environ["LMM_WORK_DIR"]
    return os.path.join(directory, name) if name else directory


def command_line(arguments, label="argument"):
    """Les arguments du script, en texte : un programme n'en reçoit jamais d'une autre sorte."""
    import os

    words = []
    for value in arguments:
        if isinstance(value, bool) or not isinstance(value, (str, int, float, os.PathLike)):
            raise ValueError("an %s is a text, a number or a path, not %r" % (label, value))
        words.append(os.fspath(value) if isinstance(value, os.PathLike) else str(value))
    return words


def output_path(output, forbidden=""):
    """Le fichier à produire : un nom relatif est pris dans le répertoire d'échange."""
    import os

    if not isinstance(output, (str, os.PathLike)) or not os.fspath(output):
        raise ValueError("output is the name of the file to produce, not %r" % (output,))
    path = os.path.abspath(os.path.join(shared(), os.fspath(output)))
    name = os.path.basename(path)
    for character in forbidden:
        if character in name:
            raise ValueError("output %r holds %r: one plain file name per call" % (name, character))
    if not os.path.splitext(name)[1]:
        raise ValueError("output %r has no extension, which says the format to write" % name)
    if os.path.isdir(path):
        raise ValueError("output %r is a directory" % path)
    if not os.path.isdir(os.path.dirname(path)):
        raise ValueError("the directory of output %r does not exist" % path)
    return path


def hidden_path(path):
    """Le nom sous lequel le programme écrit : même répertoire et même extension."""
    import os

    return os.path.join(os.path.dirname(path), HIDDEN + os.path.basename(path))


def remove_if_there(path):
    import os

    try:
        os.remove(path)
    except FileNotFoundError:
        pass
    except OSError as error:
        # Sur un système en lecture seule, retirer un nom absent échoue aussi : le programme dira pourquoi.
        if os.path.lexists(path):
            raise RenderError("%s cannot be replaced: %s" % (path, error)) from None


def tail(text):
    return text.strip()[-OUTPUT_TAIL:]


def launch(argv, name, timeout=None, environment=None, before=None):
    """Lance un programme et rend `(code, sortie, erreurs)` ; ce qui l'empêche de finir est une erreur."""
    import os
    import signal
    import subprocess

    env = dict(os.environ, **(environment or {}))
    try:
        done = subprocess.run(
            argv, stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace",
            timeout=timeout, env=env, preexec_fn=before,
        )
    except subprocess.TimeoutExpired:
        raise RenderError("%s did not finish in %s seconds" % (name, timeout)) from None
    except OSError as error:
        raise RenderError("%s could not be started: %s" % (name, error)) from None
    if done.returncode < 0:
        try:
            reason = signal.Signals(-done.returncode).name
        except ValueError:
            reason = "signal %d" % -done.returncode
        raise RenderError("%s was ended by %s: %s" % (name, reason, tail(done.stderr)))
    return done.returncode, done.stdout, done.stderr


def spoken_of(text, temporary, path):
    """Les messages d'un programme parlent du nom demandé, pas du nom caché."""
    return text.replace(temporary, path)


def digest(path):
    import hashlib

    summed = hashlib.sha256()
    with open(path, "rb") as handle:
        while True:
            block = handle.read(1 << 20)
            if not block:
                return summed.hexdigest()
            summed.update(block)


def publish(temporary, path, noted=None):
    """Donne au fichier contrôlé son nom et le note comme le dernier produit, avec ce que `noted` en dit."""
    import json
    import os

    os.replace(temporary, path)
    record = os.path.join(os.environ["LMM_WORK_DIR"], RECORD)
    with open(record + ".new", "w", encoding="utf-8") as out:
        json.dump(dict(noted or {}, path=path, sha256=digest(path)), out)
    os.replace(record + ".new", record)


def last_output(work_dir, measure_file):
    """La mesure du dernier fichier produit tel qu'il est : rien avant le premier, `changed` vrai quand un
    autre l'a remplacé depuis."""
    import json
    import os

    try:
        with open(os.path.join(work_dir, RECORD), encoding="utf-8") as handle:
            record = json.load(handle)
        path, written = record["path"], record["sha256"]
    except FileNotFoundError:
        return None
    except (OSError, ValueError, KeyError, TypeError) as error:
        return {"error": "the record of the last file cannot be read: %s" % error}
    if not isinstance(path, str) or not os.path.isfile(path):
        return {"path": path, "error": "the last file produced is no longer there"}
    try:
        measured = measure_file(path)
        measured["changed"] = digest(path) != written
    except (RenderError, OSError, ValueError) as error:
        return {"path": path, "error": str(error)}
    return measured
