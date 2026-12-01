import sys
sys.path[:] = [entry for entry in sys.path if entry not in ("", ".")]
import os
import resource
import signal


def cap(limit, value):
    soft, hard = resource.getrlimit(limit)
    if hard != resource.RLIM_INFINITY:
        value = min(value, hard)
    resource.setrlimit(limit, (value, value))


memory = resource.RLIMIT_AS
if sys.argv[1] == "--limit-data":
    # Pour un programme qui réserve bien plus d'adresses qu'il ne prend de mémoire.
    memory = resource.RLIMIT_DATA
    del sys.argv[1]
program = sys.argv[1]
# Python ignore ces signaux, et un signal ignoré le reste dans le programme lancé.
signal.signal(signal.SIGPIPE, signal.SIG_DFL)
signal.signal(signal.SIGXFSZ, signal.SIG_DFL)
cap(resource.RLIMIT_CORE, 0)
cap(resource.RLIMIT_CPU, int(sys.argv[2]))
cap(memory, int(sys.argv[3]))
cap(resource.RLIMIT_NOFILE, int(sys.argv[4]))
os.execv(program, [program] + sys.argv[5:])
