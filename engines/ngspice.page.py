# Le moteur `ngspice`, à la suite de `media.page.py` et `png.page.py` : il ne fait que définir.
#
# ngspice sort à zéro sans rien calculer quand la netliste est vide, sans source ou sans analyse, ignore
# `.measure` quand il écrit ses résultats, et un transitoire au pas trop fin écrit des centaines de Mio : les
# résultats sont comptés, ces cartes refusées et le fichier borné.

ANALYSES = {
    "transient analysis": "tran", "ac analysis": "ac", "dc transfer characteristic": "dc", "operating point": "op",
}
CARDS = ("tran", "ac", "dc", "op", "noise", "tf", "sens", "pz", "disto")
# 64 Mio de doubles : huit millions de valeurs, que Python tient encore sous la borne de mémoire.
LARGEST_RAW = 64 * 1024 * 1024


def bound_raw():
    import resource

    # `cap` vient de la tête des limites, que le Hub met devant l'amorce.
    cap(resource.RLIMIT_FSIZE, LARGEST_RAW)


def checked_netlist(netlist):
    """La netliste et ses avertissements, ou l'erreur qui dit pourquoi elle ne sera pas simulée."""
    import re

    if not isinstance(netlist, str) or not netlist.strip():
        raise ValueError("a netlist is a text: its first line is the title, then elements and analysis cards")
    lines = netlist.strip("\n").splitlines()
    cards = [line.split()[0].lower() for line in lines[1:] if line.strip().startswith(".")]
    for card in cards:
        if card in (".control", ".endc"):
            raise ValueError("no .control block: give the analyses as cards (.tran, .ac, .dc, .op) and compute in "
                             "Python from the vectors that simulate() returns")
        if card.startswith(".meas"):
            raise ValueError("ngspice does not run .measure here: compute it in Python from the vectors that "
                             "simulate() returns")
    if not any(card[1:] in CARDS for card in cards):
        raise RenderError("the netlist asks for no analysis: add .tran, .ac, .dc or .op")
    warnings = []
    first = lines[0].strip()
    if first.startswith(".") or re.match(r"(?i)[rclvidq]\w*\s+\S+\s+\S+\s+(dc\s+|ac\s+)?[-+.]?\d", first):
        warnings.append("the first line of a netlist is its title and is not simulated: %r" % first)
    return "\n".join(lines) + "\n", warnings


def read_raw(path):
    """Les analyses d'un fichier de résultats binaire : pour chacune, ses vecteurs dans l'ordre du fichier."""
    import array
    import re

    results, seen = {}, {}
    with open(path, "rb") as handle:
        data = handle.read()
    at = 0
    while True:
        end = data.find(b"Binary:\n", at)
        if end < 0:
            return results
        header = data[at:end].decode("latin-1")
        try:
            plot = re.search(r"Plotname: (.*)", header).group(1).strip()
            is_complex = "complex" in re.search(r"Flags: (.*)", header).group(1)
            columns = int(re.search(r"No\. Variables: (\d+)", header).group(1))
            points = int(re.search(r"No\. Points: (\d+)", header).group(1))
            names = [line.split()[1] for line in header.split("Variables:\n")[-1].splitlines()[:columns]]
        except (AttributeError, IndexError, ValueError):
            raise RenderError("the results of ngspice cannot be read") from None
        width = 2 if is_complex else 1
        start = end + len(b"Binary:\n")
        at = start + 8 * width * columns * points
        if len(names) != columns or at > len(data):
            raise RenderError("the results of ngspice are cut short")
        values = array.array("d")
        values.frombytes(data[start:at])
        vectors = {}
        for rank, name in enumerate(names):
            picked = values[rank * width::columns * width]
            if is_complex and name != "frequency":
                vectors[name] = [complex(real, imag) for real, imag in zip(picked, values[rank * 2 + 1::columns * 2])]
            else:
                vectors[name] = picked.tolist()
        kind = ANALYSES.get(plot.lower(), plot.lower())
        seen[kind] = seen.get(kind, 0) + 1
        # Un circuit sans élément rend un axe des temps et aucune tension.
        if points and (kind not in ("tran", "ac", "dc") or columns > 1):
            results[kind if seen[kind] == 1 else "%s%d" % (kind, seen[kind])] = vectors


def simulate(netlist, *, timeout=None):
    """Simulates a SPICE netlist (first line: its title). Returns one entry per analysis, `"tran"`, `"ac"`,
    `"dc"` or `"op"`, each a dict of vectors (`"time"`, `"frequency"` or `"v(v-sweep)"` first, then `"v(out)"`,
    `"i(v1)"`...), complex numbers for `ac`, and `"warnings"`."""
    import os

    text, warnings = checked_netlist(netlist)
    work = os.environ["LMM_WORK_DIR"]
    source = os.path.join(work, HIDDEN + "circuit.cir")
    raw = os.path.join(work, HIDDEN + "circuit.raw")
    remove_if_there(raw)
    with open(source, "w", encoding="utf-8") as out:
        out.write(text)
    try:
        try:
            code, output, errors = launch([program_path(0), "-b", "-r", raw, source], "ngspice", timeout,
                                          before=bound_raw)
        except RenderError as error:
            if "SIGXFSZ" in str(error):
                raise RenderError("the results pass %d MiB: take a longer time step or a shorter run"
                                  % (LARGEST_RAW >> 20)) from None
            raise
        said = (errors + "\n" + output).replace(source, "netlist")
        marks = [line.strip() for line in said.splitlines()
                 if line.lstrip().lower().startswith(("error", "warning", "fatal"))]
        if code != 0:
            raise RenderError("ngspice ended with code %d: %s" % (code, told(said) or tail(said)))
        results = read_raw(raw) if os.path.isfile(raw) else {}
    finally:
        remove_if_there(source)
        remove_if_there(raw)
    if not results:
        raise RenderError("ngspice computed nothing: check that the circuit has elements and a source: %s"
                          % "\n".join(marks[:MOST_WARNINGS]))
    results["warnings"] = warnings + list(dict.fromkeys(marks))[:MOST_WARNINGS]
    return results


def told(said):
    """Ce que ngspice dit d'une erreur : la ligne fautive et sa raison suivent « Error », sans marque."""
    kept = []
    for line in said.splitlines():
        if line.startswith(("Error: circuit not parsed", "Total ")):
            break
        if line.strip() and not line.startswith(("Note:", "Circuit:", "Doing ", "	or no active")):
            kept.append(line.strip())
    return "\n".join(list(dict.fromkeys(kept))[:MOST_WARNINGS])


def quoted(text):
    """Une chaîne de gnuplot entre apostrophes, où seule l'apostrophe se double."""
    if not isinstance(text, str) or any(ord(character) < 32 for character in text):
        raise ValueError("a title or a name is one line of text, not %r" % (text,))
    return "'%s'" % text.replace("'", "''")


def curve(analysis, vectors, output="curve.png", *, x=None, title="", ylabel="", log_x=None, decibels=None,
          phase=False, width=1600, height=900):
    """Draws `vectors` (names) of one analysis of `simulate` to a PNG, against its first vector (or `x`). An `ac`
    analysis is drawn on a logarithmic frequency axis in decibels (`decibels=False` for magnitude,
    `phase=True` for degrees). Returns `path`, `width`, `height`, `size_bytes`."""
    import cmath
    import math
    import os

    if not isinstance(analysis, dict) or not analysis:
        raise ValueError("give one analysis of simulate(), such as result['tran']")
    if isinstance(vectors, str):
        vectors = [vectors]
    x = x or next(iter(analysis))
    for name in [x] + list(vectors):
        if name not in analysis:
            raise ValueError("no vector %r; this analysis has: %s" % (name, ", ".join(analysis)))
    if not vectors or len(analysis[x]) < 2:
        raise ValueError("a curve needs a vector and two points at least")
    path = output_path(output)
    if not path.lower().endswith(".png"):
        raise ValueError("a curve is a .png")
    for value in (width, height):
        if type(value) is not int or not 200 <= value <= 7680:
            raise ValueError("a size is a whole number of pixels from 200 to 7680, not %r" % (value,))
    is_ac = x == "frequency"
    log_x = is_ac if log_x is None else log_x
    decibels = is_ac and not phase if decibels is None else decibels

    def ordinate(value):
        if phase:
            return math.degrees(cmath.phase(value))
        if isinstance(value, complex):
            value = abs(value)
        if decibels:
            return 20 * math.log10(max(abs(value), 1e-20))
        return value

    work = os.environ["LMM_WORK_DIR"]
    table = os.path.join(work, HIDDEN + "curve.dat")
    temporary = hidden_path(path)
    columns = [[abs(value) if isinstance(value, complex) else value for value in analysis[x]]]
    columns += [[ordinate(value) for value in analysis[name]] for name in vectors]
    with open(table, "w", encoding="utf-8") as out:
        for row in zip(*columns):
            out.write(" ".join("%.12g" % value for value in row) + "\n")
    unit = "degrees" if phase else "dB" if decibels else ""
    script = [
        "set terminal pngcairo noenhanced size %d,%d font 'sans,%d' linewidth 2" % (width, height, max(10, width // 90)),
        "set output %s" % quoted(temporary),
        "set grid", "set key outside top center horizontal",
        "set xlabel %s" % quoted(x), "set ylabel %s" % quoted(ylabel or unit),
    ]
    if title:
        script.append("set title %s" % quoted(title))
    if log_x:
        script.append("set logscale x")
    script.append("plot " + ", ".join(
        "%s using 1:%d with lines title %s" % (quoted(table), rank + 2, quoted(name))
        for rank, name in enumerate(vectors)))
    drawing = os.path.join(work, HIDDEN + "curve.gp")
    with open(drawing, "w", encoding="utf-8") as out:
        out.write("\n".join(script) + "\n")
    remove_if_there(temporary)
    try:
        code, _, errors = launch([program_path(1), drawing], "gnuplot")
        if code != 0 or not os.path.isfile(temporary) or os.path.getsize(temporary) == 0:
            raise RenderError("gnuplot drew no curve: %s" % tail(spoken_of(errors, temporary, path)))
        publish(temporary, path)
    finally:
        for leftover in (temporary, table, drawing):
            remove_if_there(leftover)
    return measure_output(path)


def provided_names():
    return {"simulate": simulate, "curve": curve, "shared": shared, "RenderError": RenderError}
