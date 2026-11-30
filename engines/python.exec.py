import sys
sys.path[:] = [entry for entry in sys.path if entry not in ("", ".")]
import os
import resource


def cap(limit, value):
    soft, hard = resource.getrlimit(limit)
    if hard != resource.RLIM_INFINITY:
        value = min(value, hard)
    resource.setrlimit(limit, (value, value))


program = sys.argv[1]
cap(resource.RLIMIT_CORE, 0)
cap(resource.RLIMIT_CPU, int(sys.argv[2]))
cap(resource.RLIMIT_AS, int(sys.argv[3]))
cap(resource.RLIMIT_NOFILE, int(sys.argv[4]))
os.execv(program, [program] + sys.argv[5:])
