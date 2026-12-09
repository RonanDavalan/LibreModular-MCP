# python.run.py — l'amorce qui exécute le script d'un moteur Python sous les limites du bac.
# Pourquoi : la trace d'une erreur ne doit montrer que les lignes du script du modèle, jamais celles de l'amorce, et chaque erreur s'écrit sur la sortie d'erreur en une ligne `LMM_ERROR` que le Hub lit.
import json
import traceback


def report(kind, message, trace):
    sys.stdout.flush()
    line = json.dumps({"type": kind, "message": message, "traceback": trace})
    sys.stderr.write("\nLMM_ERROR: " + line + "\n")
    sys.stderr.flush()


try:
    target = sys.argv[1]
    bound(*sys.argv[2:5])
    with open(target, encoding="utf-8") as handle:
        source = handle.read()
except Exception as error:
    report("LimitError", "the process could not be prepared: %s" % error, "")
    sys.exit(3)
sys.argv = [target]
namespace = {"__name__": "__main__"}
# Les noms qu'une description fournit au script, quand elle met leur définition devant l'amorce.
if "provided_names" in globals():
    namespace.update(provided_names())
try:
    exec(compile(source, "<libremodular>", "exec", dont_inherit=True), namespace)
except BaseException as error:
    frames = error.__traceback__
    while frames is not None and frames.tb_frame.f_code.co_filename != "<libremodular>":
        frames = frames.tb_next
    try:
        message = str(error)
    except Exception:
        message = "<the exception could not be shown>"
    trace = "".join(traceback.format_exception(type(error), error, frames))
    report(type(error).__name__, message, trace)
    sys.exit(1)
if "script_ended" in globals():
    script_ended()
