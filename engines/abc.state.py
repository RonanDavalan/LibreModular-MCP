# abc.state.py — l'état du moteur `abc` : le morceau du document, relu sans le lancer, et son dernier rendu.
# Pourquoi : un modèle lit ce que le Hub comprend de son document avant de le rendre ; l'amorce le lit sous les limites d'un script et ne rend que du JSON.
import json
import os


def report(kind, message):
    line = json.dumps({"type": kind, "message": message, "traceback": ""})
    sys.stderr.write("\nLMM_ERROR: " + line + "\n")
    sys.stderr.flush()


try:
    document = sys.argv[1]
    bound(*sys.argv[2:5])
    work_dir = sys.argv[5]
except Exception as error:
    report("LimitError", "the process could not be prepared: %s" % error)
    sys.exit(3)
try:
    empty = os.path.isfile(document) and os.path.getsize(document) == 0
    state = described_tune("" if empty else document_text(document))
    shared = os.environ.get("LMM_SHARED_DIR")
    state["render"] = last_output(document, shared, work_dir) if shared else None
except (RenderError, ValueError) as error:
    report("UnreadableDocument", str(error))
    sys.exit(1)
except Exception as error:
    report(type(error).__name__, str(error))
    sys.exit(1)
print(json.dumps(state))
