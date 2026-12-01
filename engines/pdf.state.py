import json
import os
import subprocess

# Le nombre de pages rendues en image, et le grand côté d'une image en points d'écran.
RENDERED_PAGES = 50
LONG_SIDE = 1200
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


class Refused(Exception):
    def __init__(self, kind, message):
        super().__init__(message)
        self.kind = kind


def opened(path):
    from pypdf import PdfReader

    if os.path.getsize(path) == 0:
        raise Refused("EmptyDocument", "the working document is empty: a script copies the form into LMM_DOCUMENT")
    reader = PdfReader(path)
    if reader.is_encrypted and not reader.decrypt(""):
        raise Refused("PasswordProtected", "the document asks for a password to be opened")
    return reader


def resolved(value):
    return value.get_object() if hasattr(value, "get_object") else value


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
    form = resolved(reader.trailer["/Root"].get("/AcroForm"))
    if not form:
        return []
    if "/XFA" in form:
        raise Refused(
            "XfaForm",
            "this is an XFA form: its fields and its appearance are defined by an XML layer that pypdf does not "
            "fill and the page images do not show; ask the operator for an AcroForm version",
        )
    numbers = page_numbers(reader)
    found, seen = [], set()
    for reference in resolved(form.get("/Fields")) or []:
        walk(reference, "", {}, numbers, seen, 0, found)
    return found


def rendered(renderer, document, work_dir, count):
    """Les pages en PNG sous `pages/`, refaites à chaque lecture."""
    folder = os.path.join(work_dir, "pages")
    if os.path.islink(folder):
        os.unlink(folder)
    os.makedirs(folder, exist_ok=True)
    for name in os.listdir(folder):
        if name.startswith("page-") and name.endswith(".png"):
            os.unlink(os.path.join(folder, name))
    last = min(count, RENDERED_PAGES)
    if last == 0:
        return {}, None
    command = [renderer, "-png", "-scale-to", str(LONG_SIDE), "-f", "1", "-l", str(last)]
    done = subprocess.run(command + [document, os.path.join(folder, "page")], capture_output=True)
    images = {}
    for name in os.listdir(folder):
        digits = name[len("page-"):-len(".png")]
        if name.startswith("page-") and name.endswith(".png") and digits.isdigit():
            images[int(digits)] = os.path.join(folder, name)
    failure = None
    if done.returncode != 0:
        said = done.stderr.decode("utf-8", "replace").strip().splitlines()
        failure = said[-1] if said else "pdftoppm ended with code %d" % done.returncode
    return images, failure


try:
    document = sys.argv[1]
    bound(*sys.argv[2:5])
    renderer, work_dir = sys.argv[5:7]
except Exception as error:
    report("LimitError", "the process could not be prepared: %s" % error)
    sys.exit(3)
try:
    try:
        import pypdf  # noqa: F401
    except ImportError:
        raise Refused("MissingLibrary", "pypdf is not installed: it comes with the package python3-pypdf")
    reader = opened(document)
    fields = fields_of(reader)
    count = len(reader.pages)
    images, failure = rendered(renderer, document, work_dir, count)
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
        "pages": [{"number": number, "image": images.get(number)} for number in range(1, count + 1)],
    }
    if failure is not None:
        state["render_error"] = failure
except Refused as error:
    report(error.kind, str(error))
    sys.exit(1)
except Exception as error:
    report(type(error).__name__, str(error))
    sys.exit(1)
print(json.dumps(state))
