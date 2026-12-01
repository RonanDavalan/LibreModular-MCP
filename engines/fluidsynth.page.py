# Ce que la lecture d'un fichier MIDI et le script du modèle partagent : l'écriture de la partition (`Score`),
# la lecture du fichier MIDI, la lecture des instruments d'une banque SoundFont, les contrôles du document et
# le rendu par fluidsynth. Le Hub met ce texte devant les limites : il ne fait que définir, et chaque import
# attend l'appel, quand le répertoire courant ne fournit plus aucun module.
#
# fluidsynth sort à zéro et écrit un WAV muet, ou le rendu d'une autre banque, quand la banque manque, quand le
# fichier MIDI est illisible, quand il n'a aucune note ou quand un instrument n'existe pas dans la banque :
# `render` refuse ce qu'il voit avant de lancer fluidsynth et lit la sortie de fluidsynth après.

# `sys` est intégré à l'interpréteur, le répertoire courant ne peut pas le remplacer ; l'amorce vide
# `sys.argv` avant de donner leurs noms au script, et les chemins du programme et de la banque par défaut sont à
# la suite des limites.
import sys

ARGUMENTS = list(sys.argv)

# Un fichier MIDI plus grand que cela n'est pas lu.
LARGEST_MIDI = 16 * 1024 * 1024
LONGEST_RENDER_S = 600
DIVISION = 480
# Le bloc `phdr` d'une banque : 38 octets par instrument, le dernier est la fin de liste.
PRESET_SIZE = 38
# La fin de la sortie de fluidsynth que l'erreur d'un rendu cite, et le nombre de lignes de problème citées.
OUTPUT_TAIL = 1500
MOST_PROBLEMS = 8
# Un rendu plus court que cela n'a rien joué : le fichier d'un MIDI illisible compte 64 échantillons.
SHORTEST_RENDER_S = 0.1
# La durée de la fin de la dernière note (la réverbération) que fluidsynth ajoute : le fichier ne finit jamais
# avant la fin de la dernière note.
TOLERANCE_S = 0.01
# Les notes d'un état au-delà de cette taille en JSON vont dans un fichier.
NOTES_BUDGET = 256 * 1024
PERCUSSION_CHANNEL = 9
PERCUSSION_BANK = 128


class RenderError(RuntimeError):
    pass


def number(value, label, low=None, high=None, whole=False):
    """Une valeur numérique du script, refusée en clair quand ce n'est pas un nombre fini de l'intervalle."""
    import math

    if isinstance(value, bool) or not isinstance(value, int if whole else (int, float)) or not math.isfinite(value):
        raise ValueError("%s is %s, not %r" % (label, "a whole number" if whole else "a number", value))
    if (low is not None and value < low) or (high is not None and value > high):
        raise ValueError("%s is between %s and %s, not %r" % (label, low, high, value))
    return value


def variable_length(value):
    """Un entier de MIDI à longueur variable."""
    octets = [value & 0x7F]
    value >>= 7
    while value:
        octets.append(0x80 | (value & 0x7F))
        value >>= 7
    return bytes(reversed(octets))


class Score:
    """A tune written note by note: `Score(bpm=120)`, `program(channel, program, bank=0)`,
    `note(channel, pitch, beat, beats, velocity=96)`, then `save()`, which writes the working document.

    Positions and lengths are in beats, a beat being a quarter note; channels run from 0 to 15, channel 9 plays the
    General MIDI percussion; pitches and programs from 0 to 127 (60 is middle C).
    """

    def __init__(self, bpm=120):
        number(bpm, "bpm")
        if bpm <= 0 or not 1 <= round(60000000 / bpm) <= 0xFFFFFF:
            raise ValueError("bpm is above 3.58 (a MIDI tempo is 3 bytes of microseconds per beat), not %r" % (bpm,))
        self.bpm = bpm
        self.programs = {}
        self.notes = []

    def program(self, channel, program, bank=0):
        """The instrument a channel plays from the start: `program` 0 to 127 of the soundfont, in `bank` 0 to 127
        (a second call for the channel replaces the first). Channel 9 takes no bank: it plays the percussion kit
        `program`, from the bank of drum kits."""
        number(channel, "channel", 0, 15, whole=True)
        number(program, "program", 0, 127, whole=True)
        number(bank, "bank", 0, 127, whole=True)
        if channel == PERCUSSION_CHANNEL and bank:
            raise ValueError("channel 9 plays percussion kits, which have no bank: program selects the kit")
        self.programs[channel] = (bank, program)

    def note(self, channel, pitch, beat, beats, velocity=96):
        """A note of `channel` that starts at `beat` and lasts `beats`, `velocity` from 1 to 127."""
        number(channel, "channel", 0, 15, whole=True)
        number(pitch, "pitch", 0, 127, whole=True)
        number(beat, "beat", 0, 500000)
        number(beats, "beats", 0, 500000)
        number(velocity, "velocity", 1, 127, whole=True)
        if beats <= 0:
            raise ValueError("beats is above 0, not %r" % (beats,))
        start = round(beat * DIVISION)
        end = max(round((beat + beats) * DIVISION), start + 1)
        self.notes.append((channel, pitch, start, end, velocity))

    def midi(self):
        """The bytes of the Standard MIDI file: one track, the tempo, the programs, then the notes in time."""
        events = []
        for channel, (bank, program) in sorted(self.programs.items()):
            if bank:
                events.append((0, 0, bytes((0xB0 | channel, 0, bank))))
            events.append((0, 0, bytes((0xC0 | channel, program))))
        for channel, pitch, start, end, velocity in self.notes:
            events.append((start, 2, bytes((0x90 | channel, pitch, velocity))))
            events.append((end, 1, bytes((0x80 | channel, pitch, 0))))
        events.sort(key=lambda event: (event[0], event[1]))
        track = variable_length(0) + b"\xff\x51\x03" + round(60000000 / self.bpm).to_bytes(3, "big")
        tick = 0
        for moment, _, data in events:
            track += variable_length(moment - tick) + data
            tick = moment
        track += variable_length(0) + b"\xff\x2f\x00"
        return b"MThd" + (6).to_bytes(4, "big") + (0).to_bytes(2, "big") + (1).to_bytes(2, "big") + \
            DIVISION.to_bytes(2, "big") + b"MTrk" + len(track).to_bytes(4, "big") + track

    def save(self):
        """Writes the working document (the file named by LMM_DOCUMENT) and returns its path."""
        import os

        path = os.environ.get("LMM_DOCUMENT")
        if not path:
            raise RuntimeError("LMM_DOCUMENT is not set")
        with open(path, "wb") as out:
            out.write(self.midi())
        return path


def read_midi(path):
    """Ce que le fichier MIDI `path` joue : sa division, ses changements de tempo et ses notes (canal, hauteur,
    début et fin en ticks, vélocité, banque et programme du canal à cet instant). `ValueError` dit pourquoi
    fluidsynth n'en tirerait rien."""
    import os

    if not os.path.isfile(path) or os.path.getsize(path) == 0:
        raise ValueError("the working document %s does not exist or is empty: write a Score and call save()" % path)
    try:
        with open(path, "rb") as handle:
            data = handle.read(LARGEST_MIDI + 1)
    except OSError as error:
        raise ValueError("%s cannot be read: %s" % (path, error.strerror or error)) from None
    if len(data) > LARGEST_MIDI:
        raise ValueError("%s is larger than %d bytes" % (path, LARGEST_MIDI))
    if data[:4] != b"MThd" or len(data) < 14:
        raise ValueError("the document is not a Standard MIDI file: it does not start with `MThd`")
    length, kind, tracks, division = (int.from_bytes(data[4:8], "big"), int.from_bytes(data[8:10], "big"),
                                      int.from_bytes(data[10:12], "big"), int.from_bytes(data[12:14], "big"))
    if length < 6 or kind > 1:
        raise ValueError("the MIDI file is of format %d: only formats 0 and 1 are read" % kind)
    if division == 0 or division & 0x8000:
        raise ValueError("the MIDI file counts time in SMPTE frames, not in ticks per beat: it is not read")
    position, tempos, notes, end_tick, found = 8 + length, [], [], 0, 0
    while position + 8 <= len(data) and found < tracks:
        chunk, size = data[position:position + 4], int.from_bytes(data[position + 4:position + 8], "big")
        body = data[position + 8:position + 8 + size]
        position += 8 + size
        if chunk != b"MTrk":
            continue
        found += 1
        if len(body) < size:
            raise ValueError("track %d is cut short: %d bytes of %d" % (found, len(body), size))
        track_end = read_track(body, found, tempos, notes)
        end_tick = max(end_tick, track_end)
    if found < tracks:
        raise ValueError("the MIDI file announces %d tracks and holds %d" % (tracks, found))
    notes.sort(key=lambda note: (note[2], note[0], note[1]))
    tempos.sort()
    return {"division": division, "tempos": tempos, "notes": notes, "end_tick": end_tick}


def read_track(body, number_of, tempos, notes):
    """Lit les évènements d'une piste : change `tempos` et `notes`, rend le dernier instant de la piste."""
    position, tick, status = 0, 0, 0
    banks, programs, opened = {}, {}, {}

    def fail():
        raise ValueError("track %d stops in the middle of an event" % number_of)

    def variable():
        nonlocal position
        value = 0
        for _ in range(4):
            if position >= len(body):
                fail()
            octet = body[position]
            position += 1
            value = (value << 7) | (octet & 0x7F)
            if not octet & 0x80:
                return value
        raise ValueError("track %d holds a time that is not a MIDI one" % number_of)

    while position < len(body):
        tick += variable()
        if position >= len(body):
            fail()
        first = body[position]
        if first & 0x80:
            status = first
            position += 1
        elif not status:
            raise ValueError("track %d starts with a byte that is not an event" % number_of)
        if status == 0xFF:
            if position >= len(body):
                fail()
            meta = body[position]
            position += 1
            size = variable()
            content = body[position:position + size]
            if len(content) < size:
                fail()
            position += size
            if meta == 0x51 and size == 3:
                tempos.append((tick, int.from_bytes(content, "big")))
            elif meta == 0x2F:
                break
            continue
        if status in (0xF0, 0xF7):
            position += variable()
            if position > len(body):
                fail()
            continue
        kind, channel = status & 0xF0, status & 0x0F
        size = 1 if kind in (0xC0, 0xD0) else 2
        content = body[position:position + size]
        if len(content) < size:
            fail()
        position += size
        if kind == 0xC0:
            programs[channel] = content[0]
        elif kind == 0xB0 and content[0] == 0:
            banks[channel] = content[1]
        elif kind == 0x90 and content[1]:
            opened.setdefault((channel, content[0]), []).append(
                (tick, content[1], banks.get(channel, 0), programs.get(channel, 0)))
        elif kind in (0x80, 0x90):
            started = opened.get((channel, content[0]))
            if started:
                begin, velocity, bank, program = started.pop(0)
                notes.append((channel, content[0], begin, tick, velocity, bank, program))
    for (channel, pitch), started in opened.items():
        for begin, velocity, bank, program in started:
            notes.append((channel, pitch, begin, tick, velocity, bank, program))
    return tick


def seconds_at(tick, division, tempos):
    """Le temps, en secondes, de l'instant `tick` selon les changements de tempo du fichier (500 000 microsecondes
    par noire tant qu'aucun n'est donné)."""
    elapsed, previous, current = 0.0, 0, 500000
    for moment, microseconds in tempos:
        if moment >= tick:
            break
        elapsed += (moment - previous) * current / division / 1000000
        previous, current = moment, microseconds
    return elapsed + (tick - previous) * current / division / 1000000


def soundfont_presets(path):
    """Les instruments de la banque SoundFont `path`, dans un dictionnaire (banque, programme) -> nom. Seul le bloc
    `phdr` est lu, la banque n'est pas chargée en mémoire. `ValueError` dit pourquoi ce n'est pas une banque."""
    import os

    if not os.path.isfile(path):
        raise ValueError("the soundfont %s does not exist or is not a file" % path)
    try:
        with open(path, "rb") as handle:
            head = handle.read(12)
            if head[:4] != b"RIFF" or head[8:12] != b"sfbk":
                raise ValueError("%s is not a SoundFont file: it does not start with RIFF and sfbk" % path)
            end = min(8 + int.from_bytes(head[4:8], "little"), os.fstat(handle.fileno()).st_size)
            position = 12
            while position + 12 <= end:
                handle.seek(position)
                header = handle.read(12)
                size = int.from_bytes(header[4:8], "little")
                if header[:4] == b"LIST" and header[8:12] == b"pdta":
                    return phdr_of(handle, position + 12, min(position + 8 + size, end), path)
                position += 8 + size + (size & 1)
    except OSError as error:
        raise ValueError("the soundfont %s cannot be read: %s" % (path, error.strerror or error)) from None
    raise ValueError("%s is a SoundFont file without the list of its instruments (`pdta`)" % path)


def phdr_of(handle, position, end, path):
    """Le bloc `phdr` de la liste `pdta` de la banque."""
    while position + 8 <= end:
        handle.seek(position)
        header = handle.read(8)
        size = int.from_bytes(header[4:8], "little")
        if header[:4] == b"phdr":
            if size % PRESET_SIZE or size < 2 * PRESET_SIZE or size > 10000 * PRESET_SIZE:
                raise ValueError("%s holds a list of instruments of %d bytes, which is not one" % (path, size))
            block = handle.read(size)
            presets = {}
            for offset in range(0, size - PRESET_SIZE, PRESET_SIZE):
                entry = block[offset:offset + PRESET_SIZE]
                name = entry[:20].split(b"\0")[0].decode("latin-1").strip()
                presets.setdefault((int.from_bytes(entry[22:24], "little"), int.from_bytes(entry[20:22], "little")), name)
            return presets
        position += 8 + size + (size & 1)
    raise ValueError("%s is a SoundFont file without the list of its instruments (`phdr`)" % path)


def preset_of(presets, channel, bank, program):
    """Le nom de l'instrument que fluidsynth joue pour ce canal, cette banque et ce programme, ou rien : le canal
    des percussions joue les kits de la banque 128."""
    return presets.get((PERCUSSION_BANK if channel == PERCUSSION_CHANNEL else bank, program))


def problem_lines(said):
    """Les lignes de la sortie de fluidsynth qui disent qu'il n'a pas joué ce que le fichier décrit."""
    found = []
    for line in said.splitlines():
        line = line.strip()
        if line.startswith(("fluidsynth: error", "fluidsynth: warning", "fluidsynth: panic")) or "No midi file" in line:
            found.append(line)
    return found


def last_lines(text):
    return text.strip()[-OUTPUT_TAIL:]


def render(soundfont=None, gain=0.2, rate=44100, timeout=20):
    """Renders the working document to LMM_SHARED_DIR/fluidsynth.wav and returns its measure.

    `soundfont` is the path of a SoundFont file (`.sf2` or `.sf3`), by default the general MIDI one of the system;
    `gain` is the master gain, above 0 and at most 10; `rate` runs from 8000 to 96000. Raises RenderError when
    FluidSynth would write silence or the wrong sound: no soundfont, no note in the document, an instrument that
    the soundfont lacks, a document that is not a MIDI file, a score longer than 600 s, an error line, no file or a
    file that is too short, or a render that does not end within `timeout` seconds. A render that fails leaves the
    previous file alone.
    """
    import json
    import os
    import subprocess

    try:
        number(gain, "gain", 0, 10)
        if not gain:
            raise ValueError("gain is above 0 and at most 10, not %r" % (gain,))
        number(rate, "rate", 8000, 96000, whole=True)
    except ValueError as error:
        raise RenderError(str(error)) from None
    program = ARGUMENTS[5]
    document, shared, work = (os.environ.get(name) for name in ("LMM_DOCUMENT", "LMM_SHARED_DIR", "LMM_WORK_DIR"))
    if not (document and shared and work):
        raise RenderError("LMM_DOCUMENT, LMM_SHARED_DIR and LMM_WORK_DIR must be set")
    if soundfont is None:
        soundfont = ARGUMENTS[6]
    elif not isinstance(soundfont, (str, os.PathLike)) or not str(soundfont):
        raise RenderError("soundfont is the path of a SoundFont file, not %r" % (soundfont,))
    soundfont = os.path.abspath(os.fspath(soundfont))
    try:
        presets = soundfont_presets(soundfont)
        song = read_midi(document)
    except ValueError as error:
        raise RenderError(str(error)) from None
    if not song["notes"]:
        raise RenderError("the document has no note: fluidsynth would write a file with nothing in it")
    missing = sorted({(channel, bank, program) for channel, _, _, _, _, bank, program in song["notes"]
                      if preset_of(presets, channel, bank, program) is None})
    if missing:
        raise RenderError("the soundfont %s has no instrument for %s: fluidsynth would play nothing on %s" % (
            soundfont,
            ", ".join("channel %d (%s %d%s)" % (
                channel, "kit" if channel == PERCUSSION_CHANNEL else "program", program,
                "" if channel == PERCUSSION_CHANNEL else ", bank %d" % bank) for channel, bank, program in missing),
            "them" if len(missing) > 1 else "it"))
    last = max(note[3] for note in song["notes"])
    length = seconds_at(last, song["division"], song["tempos"])
    if length > LONGEST_RENDER_S:
        raise RenderError("the score is %.1f seconds long: a render is at most %d" % (length, LONGEST_RENDER_S))
    final = os.path.join(shared, "fluidsynth.wav")
    hidden = os.path.join(shared, ".lmm-fluidsynth.wav")
    if os.path.lexists(hidden):
        os.unlink(hidden)
    try:
        try:
            done = subprocess.run(
                [program, "-ni", "-F", hidden, "-T", "wav", "-O", "s16", "-r", str(rate), "-g", repr(float(gain)),
                 soundfont, document],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                cwd=work,
                timeout=timeout,
            )
        except subprocess.TimeoutExpired:
            raise RenderError("fluidsynth did not end within %s seconds and was stopped" % timeout) from None
        said = done.stdout.decode("utf-8", "replace")
        if done.returncode != 0:
            raise RenderError("fluidsynth ended with code %d: %s" % (done.returncode, last_lines(said)))
        problems = problem_lines(said)
        if problems:
            raise RenderError("fluidsynth reported %d problem%s: %s" % (
                len(problems), "" if len(problems) == 1 else "s", "; ".join(problems[:MOST_PROBLEMS])))
        if not os.path.isfile(hidden):
            raise RenderError("fluidsynth wrote no file. Output: %s" % last_lines(said))
        try:
            measured = measure(hidden)
        except ValueError as error:
            raise RenderError("fluidsynth wrote a file that cannot be measured: %s" % error) from None
        if measured["duration_s"] < max(SHORTEST_RENDER_S, length - TOLERANCE_S):
            raise RenderError("fluidsynth wrote %s seconds of sound for a score of %.3f seconds: %s" % (
                measured["duration_s"], length, last_lines(said)))
        os.replace(hidden, final)
    finally:
        if os.path.lexists(hidden):
            os.unlink(hidden)
    record_render(os.path.join(work, "render.json"), document)
    with open(os.path.join(work, "soundfont.json"), "w", encoding="utf-8") as out:
        json.dump({"soundfont": soundfont}, out)
    measured["path"] = final
    measured["stale"] = False
    return measured


def provided_names():
    """Les noms que le script du moteur reçoit."""
    return {"render": render, "RenderError": RenderError, "Score": Score}
