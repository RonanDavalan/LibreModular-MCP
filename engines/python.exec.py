# python.exec.py — l'amorce qui lance un programme du bac après avoir posé les limites.
# Pourquoi : un programme lancé par un script n'hérite d'aucun signal ignoré par Python et ne tourne jamais sans limites : sans elles l'amorce s'arrête.
import os
import signal

# Un programme n'est jamais lancé sans limites.
if resource is None:
    sys.exit("no system limits on this system")
data_only = sys.argv[1] == "--limit-data"
if data_only:
    del sys.argv[1]
program = sys.argv[1]
# Python ignore ces signaux, et un signal ignoré le reste dans le programme lancé.
signal.signal(signal.SIGPIPE, signal.SIG_DFL)
signal.signal(signal.SIGXFSZ, signal.SIG_DFL)
bound(*sys.argv[2:5], data_only=data_only)
os.execv(program, [program] + sys.argv[5:])
