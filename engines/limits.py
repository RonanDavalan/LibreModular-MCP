# La tête de toute amorce qui exécute ou lit ce qui vient d'un script : le Hub la met devant elle.
import sys
# Le répertoire courant, où le script écrit, ne fournit aucun module à l'amorce.
sys.path[:] = [entry for entry in sys.path if entry not in ("", ".")]

try:
    import resource
except ImportError:
    resource = None


def cap(limit, value):
    soft, hard = resource.getrlimit(limit)
    if hard != resource.RLIM_INFINITY:
        value = min(value, hard)
    resource.setrlimit(limit, (value, value))


def bound(cpu_seconds, memory_bytes, open_files, data_only=False):
    """Sans le module `resource` (Windows), l'objet de tâche du Hub porte les limites."""
    if resource is None:
        return
    cap(resource.RLIMIT_CORE, 0)
    cap(resource.RLIMIT_CPU, int(cpu_seconds))
    # La mémoire sur les données pour un programme qui réserve bien plus d'adresses qu'il n'en prend.
    cap(resource.RLIMIT_DATA if data_only else resource.RLIMIT_AS, int(memory_bytes))
    cap(resource.RLIMIT_NOFILE, int(open_files))

