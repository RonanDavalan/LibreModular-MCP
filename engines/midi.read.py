# La lecture d'un fichier MIDI (Standard MIDI File), que partagent les moteurs qui en lisent un : le Hub met ce
# texte devant leur amorce, il ne fait que définir.

# Un fichier MIDI plus grand que cela n'est pas lu.
LARGEST_MIDI = 16 * 1024 * 1024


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
