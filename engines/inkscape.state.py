# inkscape.state.py — l'état du moteur `inkscape` : la taille, les calques et le nombre d'éléments du SVG du document.
# Pourquoi : un document peut déclarer des entités XML, qui lisent des fichiers ou gonflent la mémoire : l'amorce les refuse avant de lire, sous les limites d'un script.
import json
from xml.etree import ElementTree
from xml.parsers import expat

SVG = "{http://www.w3.org/2000/svg}"
INKSCAPE = "{http://www.inkscape.org/namespaces/inkscape}"


def report(kind, message):
    line = json.dumps({"type": kind, "message": message, "traceback": ""})
    sys.stderr.write("\nLMM_ERROR: " + line + "\n")
    sys.stderr.flush()


class Refused(Exception):
    pass


def refuse(*arguments):
    raise Refused("the document declares entities")


try:
    document = sys.argv[1]
    bound(*sys.argv[2:5])
    with open(document, "rb") as handle:
        data = handle.read()
except Exception as error:
    report("LimitError", "the process could not be prepared: %s" % error)
    sys.exit(3)
try:
    scanner = expat.ParserCreate()
    scanner.SetParamEntityParsing(expat.XML_PARAM_ENTITY_PARSING_NEVER)
    scanner.EntityDeclHandler = refuse
    scanner.UnparsedEntityDeclHandler = refuse
    scanner.ExternalEntityRefHandler = refuse
    scanner.Parse(data, True)
    root = ElementTree.fromstring(data)
except Refused as error:
    report("DocumentRefused", str(error))
    sys.exit(1)
except Exception as error:
    report(type(error).__name__, str(error))
    sys.exit(1)
layers = [
    {"id": node.get("id"), "label": node.get(INKSCAPE + "label")}
    for node in root.iter(SVG + "g")
    if node.get(INKSCAPE + "groupmode") == "layer"
]
state = {
    "width": root.get("width"),
    "height": root.get("height"),
    "element_count": sum(1 for _ in root.iter()),
    "layers": layers,
}
print(json.dumps(state))
