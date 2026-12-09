# hydrogen.state.py — l'état du moteur `hydrogen` : le morceau du document, les kits installés et le dernier rendu.
# Pourquoi : un modèle lit le tempo, les instruments et les motifs que son script a écrits avant de rendre ; l'amorce les lit sous les limites d'un script et ne rend que du JSON.
import json
import os


def report(kind, message):
    line = json.dumps({"type": kind, "message": message, "traceback": ""})
    sys.stderr.write("\nLMM_ERROR: " + line + "\n")
    sys.stderr.flush()


def described_song(root):
    """Ce que le script a écrit : le tempo, les instruments, les motifs et l'ordre dans lequel ils jouent."""
    return {
        "name": root.findtext("name"),
        "bpm": float(root.findtext("bpm") or 0),
        "instruments": [
            {"id": whole(node.findtext("id")), "name": node.findtext("name"), "kit": kit_of(node)}
            for node in root.findall("instrumentList/instrument")
        ],
        "patterns": [
            {
                "name": node.findtext("name"),
                "size": whole(node.findtext("size")),
                "notes": len(node.findall("noteList/note")),
            }
            for node in root.findall("patternList/pattern")
        ],
        "sequence": [[node.text for node in group.findall("patternID")] for group in root.findall("patternSequence/group")],
    }


try:
    document = sys.argv[1]
    bound(*sys.argv[2:5])
    work_dir, data = sys.argv[5:7]
except Exception as error:
    report("LimitError", "the process could not be prepared: %s" % error)
    sys.exit(3)
try:
    state = described_song(parsed(document))
    state["kits"] = [{"name": name, "instruments": kit_instruments(data, name)} for name in kit_names(data)]
    shared = os.environ.get("LMM_SHARED_DIR")
    state["render"] = None
    if shared:
        try:
            state["render"] = last_render(os.path.join(shared, "hydrogen.wav"), os.path.join(work_dir, "render.json"), document)
        except ValueError as error:
            state["render"] = {"error": str(error)}
except (RenderError, ValueError) as error:
    report("UnreadableDocument", str(error))
    sys.exit(1)
except Exception as error:
    report(type(error).__name__, str(error))
    sys.exit(1)
print(json.dumps(state))
