# L'état des moteurs qui produisent un fichier par appel : la mesure du dernier, que la description définit par
# `measure_output`, et ce que `more_state` ajoute. Il n'y a pas de document à relire.
import json


def report(kind, message):
    line = json.dumps({"type": kind, "message": message, "traceback": ""})
    sys.stderr.write("\nLMM_ERROR: " + line + "\n")
    sys.stderr.flush()


try:
    bound(*sys.argv[1:4])
    work_dir = sys.argv[4]
except Exception as error:
    report("LimitError", "the process could not be prepared: %s" % error)
    sys.exit(3)
try:
    state = {"render": last_output(work_dir, measure_output)}
    # Ce qu'un moteur ajoute à son état, quand sa description met sa définition devant ce texte.
    if "more_state" in globals():
        more_state(state, work_dir)
except Exception as error:
    report(type(error).__name__, str(error))
    sys.exit(1)
print(json.dumps(state))
