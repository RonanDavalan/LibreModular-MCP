# pdf.state.py — l'état du moteur `pdf` : les champs, les signatures et les pages d'un PDF, une image par page.
# Pourquoi : un modèle remplit un formulaire sans le voir : il lit ici ce que le document contient, sous les limites d'un script, et reçoit du JSON.
import html
import json
import os
import re
import subprocess
import tempfile

# Le nombre de pages rendues en image, et le grand côté d'une image en points d'écran.
RENDERED_PAGES = 50
LONG_SIDE = 1200
# Les rendus menés à la fois, au plus : chacun prend une soixantaine de Mio.
RENDERERS = 8
# Le texte des pages donné dans l'état, en octets de JSON ; au-delà, il va dans un fichier par page.
WORDS_BUDGET = 256 * 1024
# La profondeur d'un arbre de champs : au-delà, le document est malformé ou boucle.
DEPTH = 32
# Bits de la clé /Ff d'un champ (ISO 32000, tableaux 221, 226, 228 et 230).
READ_ONLY, REQUIRED = 1 << 0, 1 << 1
MULTILINE = 1 << 12
RADIO, PUSH_BUTTON = 1 << 15, 1 << 16
COMBO = 1 << 17


def report(kind, message):
    line = json.dumps({"type": kind, "message": message, "traceback": ""})
    sys.stderr.write("\nLMM_ERROR: " + line + "\n")
    sys.stderr.flush()


def plain(value):
    """Une valeur de champ en types JSON."""
    value = resolved(value)
    if value is None:
        return None
    if isinstance(value, list):
        return [plain(item) for item in value]
    if isinstance(value, bytes):
        return value.decode("utf-8", "replace")
    return str(value)


def on_states(widget):
    appearances = resolved(widget.get("/AP"))
    normal = resolved(appearances.get("/N")) if appearances else None
    if not hasattr(normal, "keys"):
        return []
    return [str(name) for name in normal.keys() if name != "/Off"]


def field_type(kind, flags):
    if kind == "/Tx":
        return "text"
    if kind == "/Btn":
        if flags & PUSH_BUTTON:
            return "button"
        return "radio" if flags & RADIO else "checkbox"
    if kind == "/Ch":
        return "combo" if flags & COMBO else "list"
    if kind == "/Sig":
        return "signature"
    return "unknown"


def choices(options):
    listed = []
    for option in resolved(options) or []:
        option = resolved(option)
        if isinstance(option, list) and len(option) == 2:
            listed.append({"value": plain(option[0]), "label": plain(option[1])})
        else:
            listed.append({"value": plain(option), "label": plain(option)})
    return listed


def page_numbers(reader):
    numbers = {}
    for number, page in enumerate(reader.pages, 1):
        for annotation in resolved(page.get("/Annots")) or []:
            numbers.setdefault(getattr(annotation, "idnum", None), number)
    numbers.pop(None, None)
    return numbers


def described(name, node, widgets, inherited, numbers):
    flags = int(inherited.get("/Ff") or 0)
    kind = field_type(inherited.get("/FT"), flags)
    pages = sorted({numbers[number] for number, _ in widgets if number in numbers})
    field = {"name": name, "type": kind, "page": pages[0] if pages else None}
    if len(pages) > 1:
        field["pages"] = pages
    if kind == "signature":
        field["signed"] = resolved(inherited.get("/V")) is not None
        return field
    field["value"] = plain(inherited.get("/V"))
    if kind in ("checkbox", "radio"):
        states = []
        for _, widget in widgets:
            states += [state for state in on_states(widget) if state not in states]
        field["options"] = ["/Off"] + states
        stored = inherited.get("/V")
        if stored is None:
            field["value"] = "/Off"
        elif type(stored).__name__ != "NameObject":
            # Un lecteur de PDF attend un nom : la page se dessine juste, le formulaire n'a rien de coché.
            field["value_stored_as_text"] = True
    elif kind in ("combo", "list"):
        field["options"] = choices(inherited.get("/Opt"))
    elif kind == "text":
        if flags & MULTILINE:
            field["multiline"] = True
        if inherited.get("/MaxLen") is not None:
            field["max_length"] = int(inherited["/MaxLen"])
    if flags & READ_ONLY:
        field["read_only"] = True
    if flags & REQUIRED:
        field["required"] = True
    return field


def walk(reference, prefix, inherited, numbers, seen, depth, found):
    number = getattr(reference, "idnum", None)
    node = resolved(reference)
    if depth > DEPTH or number in seen or not hasattr(node, "keys"):
        return
    if number is not None:
        seen.add(number)
    own = dict(inherited)
    for key in ("/FT", "/Ff", "/V", "/Opt", "/MaxLen"):
        if key in node:
            own[key] = resolved(node[key])
    part = node.get("/T")
    name = prefix if part is None else (str(part) if not prefix else "%s.%s" % (prefix, part))
    kids = list(resolved(node.get("/Kids")) or [])
    named = [kid for kid in kids if "/T" in resolved(kid)]
    if named:
        for kid in named:
            walk(kid, name, own, numbers, seen, depth + 1, found)
        return
    # Un champ sans enfant nommé : ses enfants sont ses cases à l'écran, sinon il en est une.
    widgets = [(getattr(kid, "idnum", None), resolved(kid)) for kid in kids] or [(number, node)]
    if own.get("/FT") is not None:
        found.append(described(name, node, widgets, own, numbers))


def fields_of(reader):
    form = acroform(reader)
    if not form:
        return []
    numbers = page_numbers(reader)
    found, seen = [], set()
    for reference in resolved(form.get("/Fields")) or []:
        walk(reference, "", {}, numbers, seen, 0, found)
    return found


def prepared(work_dir):
    """Le répertoire des pages, vidé de ce qu'une lecture précédente a écrit."""
    folder = os.path.join(work_dir, "pages")
    if os.path.islink(folder):
        os.unlink(folder)
    os.makedirs(folder, exist_ok=True)
    for name in os.listdir(folder):
        if name.startswith(("page-", "grid-")) or name == "grid.pdf":
            os.unlink(os.path.join(folder, name))
    return folder


def rendered(renderer, document, folder, prefix, count):
    """Les pages affichées en PNG, `<prefix>-<numéro>.png`, réparties entre les processeurs."""
    if count == 0:
        return {}, None
    command = [renderer, "-png", "-cropbox", "-scale-to", str(LONG_SIDE)]
    share = -(-count // min(RENDERERS, len(os.sched_getaffinity(0))))
    running = []
    for first in range(1, count + 1, share):
        pages = ["-f", str(first), "-l", str(min(first + share - 1, count))]
        said = tempfile.TemporaryFile()
        process = subprocess.Popen(
            command + pages + [document, os.path.join(folder, prefix)], stdout=subprocess.DEVNULL, stderr=said
        )
        running.append((process, said))
    failure = None
    for process, said in running:
        process.wait()
        if process.returncode != 0 and failure is None:
            said.seek(0)
            failure = last_line(process.returncode, said.read(), renderer)
        said.close()
    images = {}
    for name in os.listdir(folder):
        digits = name[len(prefix) + 1:-len(".png")]
        if name.startswith(prefix + "-") and name.endswith(".png") and digits.isdigit():
            images[int(digits)] = os.path.join(folder, name)
    return images, failure


def last_line(code, errors, program):
    said = errors.decode("utf-8", "replace").strip().splitlines()
    return said[-1] if said else "%s ended with code %d" % (os.path.basename(program), code)


def grid(sheet, width, height):
    """Le repère : un trait tous les 10 points, un trait chiffré tous les 50."""
    for step, red, green, blue, alpha in ((10, 0.0, 0.35, 0.9, 0.16), (50, 0.0, 0.25, 0.8, 0.55)):
        sheet.setLineWidth(0.4)
        sheet.setStrokeColorRGB(red, green, blue, alpha=alpha)
        for x in range(0, int(width) + 1, step):
            sheet.line(x, 0, x, height)
        for y in range(0, int(height) + 1, step):
            sheet.line(0, height - y, width, height - y)
    sheet.setFont("Helvetica", 6)
    # Les valeurs de x le long du haut et celles de y le long de la gauche, reprises à droite et en bas.
    labels = [(x, 0, str(x)) for x in range(50, int(width) - 10, 50)]
    labels += [(x, height - 8, str(x)) for x in range(50, int(width) - 10, 50)]
    labels += [(x, y, str(y)) for y in range(50, int(height) - 5, 50) for x in (0, width - 15)]
    for x, y, label in labels:
        sheet.setFillColorRGB(1, 1, 1, alpha=0.85)
        sheet.rect(x + 0.5, height - y - 7, 3.5 * len(label) + 1.5, 6.5, stroke=0, fill=1)
        sheet.setFillColorRGB(0.0, 0.15, 0.6, alpha=1)
        sheet.drawString(x + 1.5, height - y - 5.5, label)


def gridded(reader, renderer, folder, count):
    """Les mêmes pages sous le repère, depuis une copie jetée aussitôt rendue."""
    if count == 0:
        return {}, None
    marked = os.path.join(folder, "grid.pdf")
    try:
        writer = writer_of(reader)
        stamped(writer, {number: [grid] for number in range(1, count + 1)})
        writer.write(marked)
        return rendered(renderer, marked, folder, "grid", count)
    except ImportError:
        return {}, "reportlab is not installed: it comes with the package python3-reportlab"
    except Exception as error:
        return {}, "%s: %s" % (type(error).__name__, error)
    finally:
        if os.path.exists(marked):
            os.unlink(marked)


def words_of(reader, program, document, count):
    """Les mots de chaque page, `[x0, y0, x1, y1, mot]` dans le repère de la page affichée."""
    if count == 0:
        return {}, None
    done = subprocess.run([program, "-bbox", "-f", "1", "-l", str(count), document, "-"], capture_output=True)
    if done.returncode != 0:
        return {}, last_line(done.returncode, done.stderr, program)
    # Les métadonnées du document précèdent <doc>, échappées comme les mots.
    body = done.stdout.decode("utf-8", "replace").rpartition("<doc>")[2]
    found = {}
    for number, content in enumerate(re.findall(r"<page [^>]*>(.*?)</page>", body, re.S), 1):
        page = reader.pages[number - 1]
        across, down = shown_origin(page)
        width, height = size_of(page)
        words = []
        pattern = r'<word xMin="([-\d.]+)" yMin="([-\d.]+)" xMax="([-\d.]+)" yMax="([-\d.]+)">(.*?)</word>'
        for x0, y0, x1, y1, text in re.findall(pattern, content, re.S):
            box = [float(x0) - across, float(y0) - down, float(x1) - across, float(y1) - down]
            # Un mot hors de la partie affichée ne se voit pas.
            if box[2] > 0 and box[3] > 0 and box[0] < width and box[1] < height:
                words.append([round(value, 1) for value in box] + [html.unescape(text)])
        found[number] = words
    return found, None


def described_pages(reader, count, images, grids, words, folder):
    pages, budget = [], WORDS_BUDGET
    for number in range(1, count + 1):
        width, height = size_of(reader.pages[number - 1])
        entry = {
            "number": number,
            "image": images.get(number),
            "width": round(width, 1),
            "height": round(height, 1),
            "grid": grids.get(number),
        }
        if number in words:
            text = json.dumps(words[number])
            if len(text) <= budget:
                budget -= len(text)
                entry["words"] = words[number]
            else:
                path = os.path.join(folder, "page-%d.words.json" % number)
                with open(path, "x", encoding="utf-8") as out:
                    out.write(text)
                entry["words_file"] = path
        pages.append(entry)
    return pages


try:
    document = sys.argv[1]
    bound(*sys.argv[2:5])
    renderer, work_dir, text_program = sys.argv[5:8]
except Exception as error:
    report("LimitError", "the process could not be prepared: %s" % error)
    sys.exit(3)
try:
    reader = opened(document)
    fields = fields_of(reader)
    count = len(reader.pages)
    shown = min(count, RENDERED_PAGES)
    folder = prepared(work_dir)
    images, failure = rendered(renderer, document, folder, "page", shown)
    grids, grid_failure = gridded(reader, renderer, folder, shown)
    words, text_failure = words_of(reader, text_program, document, shown)
    state = {
        "page_count": count,
        "form": "acroform" if fields else "none",
        "encrypted": reader.is_encrypted,
        "fields": fields,
        "signatures": [
            {"name": field["name"], "page": field["page"], "signed": field["signed"]}
            for field in fields
            if field["type"] == "signature"
        ],
        "pages": described_pages(reader, count, images, grids, words, folder),
    }
    for key, reason in (("render_error", failure), ("grid_error", grid_failure), ("text_error", text_failure)):
        if reason is not None:
            state[key] = reason
except Refused as error:
    report(error.kind, str(error))
    sys.exit(1)
except Exception as error:
    report(type(error).__name__, str(error))
    sys.exit(1)
print(json.dumps(state))
