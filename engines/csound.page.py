# Ce que la lecture d'un document Csound et le script du modèle partagent : la lecture du texte `.csd`, les
# contrôles du document et le rendu par csound. Le Hub met ce texte devant les limites : il ne fait que définir,
# et chaque import attend l'appel, quand le répertoire courant ne fournit plus aucun module.
#
# csound sort à zéro et écrit un WAV muet ou sans échantillon pour un instrument qui ne sort rien, une ligne de
# partition illisible, une note de durée négative ou des valeurs qui ne sont pas des nombres, et il écrit sans fin
# quand la partition est vide : `render` borne le fichier, mesure le son et refuse avant de lui donner son nom.

# `sys` est intégré à l'interpréteur, le répertoire courant ne peut pas le remplacer ; l'amorce vide
# `sys.argv` avant de donner leurs noms au script, et le chemin du programme est à la suite des limites.
import sys

ARGUMENTS = list(sys.argv)

LARGEST_DOCUMENT = 4 * 1024 * 1024
LONGEST_RENDER_S = 600
SHORTEST_RENDER_S = 0.05
# La borne de tout fichier que csound écrit : 600 s de stéréo à 192 kHz en 16 bits tiennent dessous.
LARGEST_FILE = 600 * 1024 * 1024
# La fin du journal de csound qui est relue, la fin citée par une erreur et le nombre de lignes citées.
LOG_TAIL = 256 * 1024
OUTPUT_TAIL = 1500
MOST_LINES = 10
LOG = "csound.log"
COPY = "lmm-render.csd"
# Les bibliothèques de greffons qu'une distribution ne sait pas charger ne disent rien du document.
PLUGIN_NOISE = "could not open library"
ENDLESS = "File size limit exceeded"


class RenderError(RuntimeError):
    pass


def document_text(path):
    """Le texte du document `path`, ou l'erreur qui dit pourquoi il n'est pas lu."""
    import os

    if not os.path.isfile(path) or os.path.getsize(path) == 0:
        raise RenderError("the working document %s does not exist or is empty: write a .csd text in it" % path)
    try:
        with open(path, "rb") as handle:
            content = handle.read(LARGEST_DOCUMENT + 1)
    except OSError as error:
        raise RenderError("%s cannot be read: %s" % (path, error.strerror or error)) from None
    if len(content) > LARGEST_DOCUMENT:
        raise RenderError("%s is larger than %d bytes" % (path, LARGEST_DOCUMENT))
    return content.decode("utf-8", "replace")


def without_comments(text):
    """Le texte sans les commentaires de Csound (`;`, `//` et `/* */`), hors des chaînes entre guillemets."""
    import re

    pattern = re.compile(r'"(?:[^"\\\n]|\\.)*"|/\*.*?\*/|;[^\n]*|//[^\n]*', re.S)
    return pattern.sub(lambda found: found.group() if found.group().startswith('"') else " ", text)


def without_options(text):
    """Le document sans ses sections `<CsOptions>`, au même nombre de lignes : `-+ignore_csopts` laisse passer
    des options du document, dont `--port`, `--daemon` et `--sample-rate`. csound reconnaît la balise en tête de
    ligne, après un retour chariot aussi, même dans un commentaire en bloc ; ailleurs, la balise seule est
    neutralisée et le texte reste."""
    import re

    text = re.sub(r"(?:\A|(?<=[\r\n]))[^\S\r\n]*<CsOptions>.*?(?:</CsOptions>|\Z)",
                  lambda found: "\n" * found.group().count("\n"), text, flags=re.S)
    return text.replace("<CsOptions>", "CsOptions")


def section(text, name):
    """Le contenu d'une section du document, ou rien quand elle n'est pas ouverte et fermée."""
    import re

    found = re.search(r"<%s>(.*?)</%s>" % (name, name), text, re.S)
    return None if found is None else found.group(1)


def described_document(text):
    """Ce que le script a écrit : l'en-tête de l'orchestre, les instruments, les opcodes définis et les
    évènements de la partition."""
    import re

    clean = without_comments(text)
    orchestra, score = section(clean, "CsInstruments") or "", section(clean, "CsScore") or ""
    header = {}
    for name in ("sr", "kr", "ksmps", "nchnls", "0dbfs"):
        found = re.search(r"^[ \t]*%s[ \t]*=[ \t]*([^\s]+)" % name, orchestra, re.M)
        header[name] = None if found is None else found.group(1)
    return {
        "header": header,
        "instruments": [name.strip() for name in re.findall(r"^[ \t]*instr[ \t]+(.+)$", orchestra, re.M)],
        "opcodes": re.findall(r"^[ \t]*opcode[ \t]+([A-Za-z_]\w*)", orchestra, re.M),
        "score": {
            "i_statements": len(re.findall(r"^[ \t]*i", score, re.M)),
            "f_statements": len(re.findall(r"^[ \t]*f", score, re.M)),
        },
    }


def checked_document(path):
    """Le texte que csound rendra. Refuse avant de le lancer un document sans ses sections ou à la partition
    vide : csound écrirait sans fin."""
    text = without_options(document_text(path))
    clean = without_comments(text)
    for name in ("CsoundSynthesizer", "CsInstruments", "CsScore"):
        if section(clean, name) is None:
            raise RenderError("the document is not a .csd file: it has no <%s> ... </%s> section" % (name, name))
    if not section(clean, "CsScore").strip():
        raise RenderError(
            "the score is empty: csound would write sound without end. Write `i` statements, or `f 0 seconds` "
            "when the orchestra schedules its own notes"
        )
    return text


def log_lines(path):
    """Les dernières lignes du journal de csound, débarrassées des caractères de contrôle."""
    import os
    import re

    with open(path, "rb") as handle:
        handle.seek(max(0, os.path.getsize(path) - LOG_TAIL))
        said = handle.read().decode("utf-8", "replace")
    return [re.sub(r"\x1b\[[0-9;]*m|[\x00-\x08\x0b-\x1f]", "", line).rstrip() for line in said.splitlines()]


def problems_of(lines):
    """Les lignes qui disent ce que csound refuse, avec la suite qui désigne l'endroit."""
    wanted = ("error:", "ERROR", "note deleted", "sread:", "Parsing failed", "Reading CSD failed",
              "cannot open", "failed to", "not found", "undefined", " >>> ", "from file", "Unexpected")
    return [line.strip() for line in lines
            if PLUGIN_NOISE not in line and any(word in line for word in wanted)]


def warnings_of(lines):
    found = []
    for line in lines:
        line = line.strip()
        if line.startswith("WARNING") and PLUGIN_NOISE not in line and line not in found:
            found.append(line)
    return found[:MOST_LINES]


def summary_of(lines):
    """Les amplitudes maximales par canal et le nombre d'échantillons hors bornes que csound annonce à la fin."""
    amplitudes, outside = [], 0
    for line in lines:
        words = line.split()
        if "overall amps:" in line:
            amplitudes = [float(word) for word in line.split("overall amps:")[1].split()]
        elif "overall samples out of range:" in line:
            outside = sum(int(word) for word in words[words.index("range:") + 1:])
    return amplitudes, outside


def bound_files():
    """Avant csound : aucun fichier ne dépasse la borne, une partition sans fin s'arrête là."""
    import resource

    # `cap` vient de la tête des limites, que le Hub met devant l'amorce.
    cap(resource.RLIMIT_FSIZE, LARGEST_FILE)


def checked_sound(path, lines):
    """La mesure du son écrit, ou l'erreur qui dit pourquoi ce n'est pas un rendu."""
    import math

    try:
        measured = measure(path)
    except ValueError as error:
        raise RenderError("csound wrote a file that cannot be measured: %s" % error) from None
    if measured["duration_s"] < SHORTEST_RENDER_S:
        raise RenderError(
            "csound wrote %s seconds of sound: no note played (a score line that cannot be read, a negative "
            "duration, or `e` before the notes)" % measured["duration_s"])
    if measured["duration_s"] > LONGEST_RENDER_S:
        raise RenderError("the score is %s seconds long: a render is at most %d"
                          % (measured["duration_s"], LONGEST_RENDER_S))
    amplitudes, outside = summary_of(lines)
    if any(not math.isfinite(value) for value in amplitudes):
        raise RenderError("the orchestra produced infinite values (a division by zero, log(0)...)")
    # Une valeur qui n'est pas un nombre devient un échantillon à pleine échelle, sans compter dans l'amplitude.
    for rank, (amplitude, channel) in enumerate(zip(amplitudes, measured["channels"])):
        if amplitude == 0 and channel["peak_dbfs"] is not None:
            raise RenderError("channel %d holds values that are not numbers (sqrt of a negative value, 0/0...)"
                              % (rank + 1))
    if all(channel["peak_dbfs"] is None for channel in measured["channels"]):
        raise RenderError(
            "the render is silent on every channel: does an instrument send its signal with `out` or `outs`, "
            "with an amplitude above zero for the 0dbfs of the orchestra?")
    warnings = warnings_of(lines)
    if outside:
        warnings.append("%d samples out of range were clipped: lower the amplitudes" % outside)
    return measured, warnings


def render(timeout=20):
    """Renders the working document to LMM_SHARED_DIR/csound.wav and returns its measure with `warnings`.

    Raises RenderError, with the reason, when Csound fails or would leave a sound that is not what the document
    describes: a section missing, an empty score, an orchestra that does not compile, a note on an instrument that
    does not exist, no sample, silence, values that are not numbers, a render longer than 600 s or that does not
    end within `timeout` seconds. A render that fails leaves the previous file alone.
    """
    import math
    import os
    import signal
    import subprocess

    if isinstance(timeout, bool) or not isinstance(timeout, (int, float)) or not math.isfinite(timeout) or timeout <= 0:
        raise RenderError("timeout is a number of seconds above 0, not %r" % (timeout,))
    program = ARGUMENTS[5]
    document, shared, work = (os.environ.get(name) for name in ("LMM_DOCUMENT", "LMM_SHARED_DIR", "LMM_WORK_DIR"))
    if not (document and shared and work):
        raise RenderError("LMM_DOCUMENT, LMM_SHARED_DIR and LMM_WORK_DIR must be set")
    text = checked_document(document)
    # La copie rendue est à côté du document : ses chemins relatifs se lisent de même.
    copy = os.path.join(work, COPY)
    final = os.path.join(shared, "csound.wav")
    hidden = os.path.join(shared, ".lmm-csound.wav")
    log = os.path.join(work, LOG)
    try:
        if os.path.lexists(hidden):
            os.unlink(hidden)
        with open(copy, "w", encoding="utf-8") as out:
            out.write(text)
        # Les sons, les analyses et les fichiers inclus que le document nomme sans chemin sont cherchés dans le
        # répertoire d'échange ; les messages sont en anglais.
        environment = dict(os.environ, LC_ALL="C", SSDIR=shared, SADIR=shared, INCDIR=shared)
        with open(log, "wb") as out:
            try:
                done = subprocess.run(
                    [program, "-+msg_color=false", "-d", "-m0", "--format=wav:short", "-o", hidden, copy],
                    stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT, cwd=work, env=environment,
                    timeout=timeout, preexec_fn=bound_files,
                )
            except subprocess.TimeoutExpired:
                raise RenderError(
                    "csound did not end within %s seconds and was stopped: shorten the score, or pass a longer "
                    "`timeout` and launch the script with `background: true`" % timeout) from None
        # Les messages de csound parlent du document, non de la copie qu'il a lue.
        lines = [line.replace(COPY, os.path.basename(document)) for line in log_lines(log)]
        said = "\n".join(line for line in lines if PLUGIN_NOISE not in line).strip()[-OUTPUT_TAIL:]
        # La borne de fichier arrête csound par son signal, ou par le message qu'il écrit quand il le prend.
        if done.returncode == -signal.SIGXFSZ or any(ENDLESS in line for line in lines):
            raise RenderError("csound reached %d bytes in one file and was stopped: a score that does not end, or "
                              "a file far too large" % LARGEST_FILE)
        if done.returncode < 0:
            raise RenderError("csound was ended by signal %d: %s" % (-done.returncode, said))
        if done.returncode != 0:
            problems = problems_of(lines)
            raise RenderError("csound ended with code %d: %s" % (
                done.returncode, " | ".join(problems[:MOST_LINES]) or said))
        if not os.path.isfile(hidden):
            raise RenderError("csound wrote no file. Output: %s" % said)
        measured, warnings = checked_sound(hidden, lines)
        os.replace(hidden, final)
    finally:
        for temporary in (hidden, log, copy):
            if os.path.lexists(temporary):
                os.unlink(temporary)
    record_render(os.path.join(work, "render.json"), document)
    measured["path"] = final
    measured["warnings"] = warnings
    measured["stale"] = False
    return measured


def provided_names():
    """Les noms que le script du moteur reçoit."""
    return {"render": render, "RenderError": RenderError}
