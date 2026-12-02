# Ce que la lecture d'un morceau Hydrogen et le script du modèle partagent : les contrôles du document
# et le rendu par h2cli. Le Hub met ce texte devant les limites : il ne fait que définir, et chaque
# import attend l'appel, quand le répertoire courant ne fournit plus aucun module.
#
# h2cli sort à zéro et écrit un WAV muet quand le morceau est illisible, absent, sans motif ou avec un
# échantillon absent : `render` refuse ces cas avant de le lancer.

# `sys` est intégré à l'interpréteur, le répertoire courant ne peut pas le remplacer ; l'amorce vide
# `sys.argv` avant de donner leurs noms au script, et les chemins du moteur sont à la suite des limites.
import sys

ARGUMENTS = list(sys.argv)

# Un fichier de morceau plus grand que cela n'est pas lu.
LARGEST_SONG = 16 * 1024 * 1024
# La fin de la sortie d'h2cli que l'erreur d'un rendu cite.
OUTPUT_TAIL = 1500
SHORTEST_RENDER_S = 0.1


class RenderError(RuntimeError):
    pass


def kit_names(data):
    """Les kits installés : les répertoires de `<data>/drumkits` qui portent un `drumkit.xml`."""
    import os

    folder = os.path.join(data, "drumkits")
    try:
        names = sorted(os.listdir(folder))
    except OSError:
        return []
    return [name for name in names if os.path.isfile(os.path.join(folder, name, "drumkit.xml"))]


def kit_instruments(data, kit):
    """Les instruments d'un kit : `id` et `name`, ou `error` quand son `drumkit.xml` ne se lit pas."""
    import os

    try:
        root = parsed(os.path.join(data, "drumkits", kit, "drumkit.xml"), bare=True)
    except RenderError as error:
        return {"error": str(error)}
    return [
        {"id": whole(node.findtext("id")), "name": node.findtext("name")}
        for node in root.findall("instrumentList/instrument")
    ]


def parsed(path, bare=False):
    """L'arbre d'un fichier XML d'Hydrogen. Un fichier qui déclare des entités est refusé. Un morceau dont un
    élément est dans un espace de noms est refusé aussi : h2cli ne lit pas `ns0:instrument` et rend du
    silence. `bare` retire l'espace de noms, pour lire un fichier de kit."""
    import xml.etree.ElementTree as tree

    try:
        with open(path, "rb") as handle:
            content = handle.read(LARGEST_SONG + 1)
    except OSError as error:
        raise RenderError("%s cannot be read: %s" % (path, error.strerror or error)) from None
    if len(content) > LARGEST_SONG:
        raise RenderError("%s is larger than %d bytes" % (path, LARGEST_SONG))
    if b"<!DOCTYPE" in content or b"<!ENTITY" in content:
        raise RenderError("%s declares XML entities, which a Hydrogen file never does" % path)
    try:
        root = tree.fromstring(content)
    except tree.ParseError as error:
        raise RenderError("%s is not well-formed XML: %s" % (path, error)) from None
    for node in root.iter():
        if "}" in node.tag:
            if not bare:
                raise RenderError(
                    "the element %s is in an XML namespace, which Hydrogen does not read: write the song without "
                    "namespaces (remove the namespace of the tags of a kit file before copying them)" % node.tag
                )
            node.tag = node.tag.rpartition("}")[2]
    return root


def whole(text):
    try:
        return int(text)
    except (TypeError, ValueError):
        return None


def kit_of(instrument):
    return (instrument.findtext("drumkit") or "").strip()


def sample_path(data, instrument, filename):
    """Où h2cli lit un échantillon : son chemin absolu, ou son nom dans le kit de l'instrument."""
    import os

    if os.path.isabs(filename):
        return filename
    kit = kit_of(instrument)
    if not kit:
        return None
    return os.path.join(data, "drumkits", kit, filename)


def checked_song(path, data):
    """L'arbre du morceau, quand h2cli en tirera un son ; sinon l'erreur dit ce qui manque."""
    import os

    if not os.path.isfile(path) or os.path.getsize(path) == 0:
        raise RenderError("the working document %s does not exist or is empty" % path)
    root = parsed(path)
    if root.tag != "song":
        raise RenderError("the document is not a Hydrogen song: its root element is <%s>, not <song>" % root.tag)
    try:
        bpm = float(root.findtext("bpm"))
    except (TypeError, ValueError):
        bpm = 0
    if not bpm > 0:
        raise RenderError("the song has no valid <bpm>: %r" % root.findtext("bpm"))
    instruments = {}
    for instrument in root.findall("instrumentList/instrument"):
        number = whole(instrument.findtext("id"))
        if number is None or number in instruments:
            raise RenderError(
                "an instrument has no <id> or repeats one: %r is not a whole number or is already taken"
                % instrument.findtext("id")
            )
        instruments[number] = instrument
    patterns = {pattern.findtext("name"): pattern for pattern in root.findall("patternList/pattern")}
    if not patterns:
        raise RenderError("the song has no pattern: <patternList> holds no <pattern>")
    groups = root.findall("patternSequence/group")
    if not groups:
        raise RenderError("the pattern sequence is empty: <patternSequence> holds no <group>, and the song plays nothing")
    played = []
    for group in groups:
        for name in (node.text for node in group.findall("patternID")):
            if name not in patterns:
                raise RenderError(
                    "the sequence names the pattern %r, which the song does not define (its patterns: %s)"
                    % (name, ", ".join(repr(known) for known in patterns))
                )
            played.append(patterns[name])
    wanted = set()
    for pattern in played:
        for note in pattern.findall("noteList/note"):
            number = whole(note.findtext("instrument"))
            if number not in instruments:
                raise RenderError(
                    "a note of the pattern %r plays the instrument %r, which the song does not define (its ids: %s)"
                    % (pattern.findtext("name"), note.findtext("instrument"), ", ".join(str(known) for known in instruments))
                )
            wanted.add(number)
    if not wanted:
        raise RenderError("the patterns of the sequence hold no note")
    installed = None
    for number, instrument in instruments.items():
        name = instrument.findtext("name")
        layers = instrument.findall("instrumentComponent/layer") or instrument.findall("layer")
        if number in wanted and not layers:
            raise RenderError("the instrument %r is played and has no sample layer" % name)
        kit = kit_of(instrument)
        if kit:
            if "/" in kit or kit.startswith("."):
                raise RenderError("the kit %r of the instrument %r is a directory name, without a path" % (kit, name))
            if not os.path.isdir(os.path.join(data, "drumkits", kit)):
                installed = installed if installed is not None else kit_names(data)
                raise RenderError(
                    "the kit %r of the instrument %r is not installed: the installed kits are %s"
                    % (kit, name, ", ".join(repr(known) for known in installed))
                )
        for layer in layers:
            filename = (layer.findtext("filename") or "").strip()
            location = sample_path(data, instrument, filename) if filename else None
            if location is None:
                raise RenderError(
                    "the sample %r of the instrument %r has no kit to be found in: write its absolute path"
                    % (filename, name)
                )
            if not os.path.isfile(location):
                raise RenderError("the sample %r of the instrument %r does not exist: %s" % (filename, name, location))
    return root


def preferences(data):
    """Les préférences du paquet avec le pilote de son nul et aucun pilote MIDI : h2cli n'essaie ni JACK ni
    ALSA, qui prennent vingt-cinq secondes et lancent un serveur de son. Hydrogen 1.2.6 et suivants ne
    reconnaissent plus ce nom et reviennent à JACK : le rendu interdit alors le démarrage de `jackd`."""
    import os
    import re

    try:
        with open(os.path.join(data, "hydrogen.default.conf"), encoding="utf-8") as handle:
            text = handle.read()
    except OSError as error:
        raise RenderError("the default preferences of Hydrogen cannot be read: %s" % (error.strerror or error)) from None
    text, audio = re.subn(r"<audio_driver>[^<]*</audio_driver>", "<audio_driver>NullDriver</audio_driver>", text)
    text, midi = re.subn(r"<driverName>[^<]*</driverName>", "<driverName>None</driverName>", text)
    if audio != 1 or midi != 1:
        raise RenderError("the default preferences of Hydrogen do not have the audio and MIDI drivers h2cli expects")
    return text


def last_lines(text):
    import re

    return re.sub(r"\x1b\[[0-9;]*m", "", text).strip()[-OUTPUT_TAIL:]


def render(rate=44100, bits=16, timeout=20):
    """Renders the working document to LMM_SHARED_DIR/hydrogen.wav and returns its measure.

    Raises RenderError when Hydrogen would write a silent file or none: the song cannot be read, has
    no pattern or no note, names a pattern, an instrument, a kit or a sample that does not exist, or
    h2cli fails or does not end within `timeout` seconds. A render that fails leaves the previous
    file alone.
    """
    import os
    import subprocess

    if isinstance(rate, bool) or not isinstance(rate, int) or not 8000 <= rate <= 192000:
        raise RenderError("rate is a whole number of hertz between 8000 and 192000, not %r" % (rate,))
    if bits not in (16, 24, 32) or isinstance(bits, bool):
        raise RenderError("bits is 16, 24 or 32, not %r" % (bits,))
    program, data = ARGUMENTS[5:7]
    document, shared, work = (os.environ.get(name) for name in ("LMM_DOCUMENT", "LMM_SHARED_DIR", "LMM_WORK_DIR"))
    home = os.environ.get("HOME")
    if not (document and shared and work and home):
        raise RenderError("LMM_DOCUMENT, LMM_SHARED_DIR, LMM_WORK_DIR and HOME must be set")
    checked_song(document, data)
    settings = preferences(data)
    folder = os.path.join(home, ".hydrogen")
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, "hydrogen.conf"), "w", encoding="utf-8") as out:
        out.write(settings)
    final = os.path.join(shared, "hydrogen.wav")
    output = os.path.join(shared, ".lmm-hydrogen.wav")
    if os.path.lexists(output):
        os.unlink(output)
    try:
        try:
            done = subprocess.run(
                [program, "-s", document, "-o", output, "-r", str(rate), "-b", str(bits)],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                cwd=work,
                env=dict(os.environ, JACK_NO_START_SERVER="1"),
                timeout=timeout,
            )
        except subprocess.TimeoutExpired:
            raise RenderError("h2cli did not end within %s seconds and was stopped" % timeout) from None
        said = last_lines(done.stdout.decode("utf-8", "replace"))
        if done.returncode != 0:
            raise RenderError("h2cli ended with code %d: %s" % (done.returncode, said))
        if "could not be loaded" in said:
            raise RenderError("h2cli could not load a drum kit: %s" % said)
        if not os.path.isfile(output):
            raise RenderError("h2cli wrote no file: %s" % said)
        try:
            measured = measure(output)
        except ValueError as error:
            raise RenderError("h2cli wrote a file that cannot be measured: %s" % error) from None
        if measured["duration_s"] < SHORTEST_RENDER_S:
            raise RenderError("h2cli wrote an empty sound (%s seconds): %s" % (measured["duration_s"], said))
        os.replace(output, final)
    finally:
        if os.path.lexists(output):
            os.unlink(output)
    record_render(os.path.join(work, "render.json"), document)
    measured["path"] = final
    measured["stale"] = False
    return measured


def provided_names():
    """Les noms que le script du moteur reçoit."""
    return {"render": render, "RenderError": RenderError}
