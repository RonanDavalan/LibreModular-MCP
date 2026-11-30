import sys
sys.path[:] = [entry for entry in sys.path if entry not in ("", ".")]
import json
import traceback

try:
    import resource
except ImportError:
    resource = None


def report(kind, message, trace):
    sys.stdout.flush()
    line = json.dumps({"type": kind, "message": message, "traceback": trace})
    sys.stderr.write("\nLMM_ERROR: " + line + "\n")
    sys.stderr.flush()


def cap(limit, value):
    if resource is None:
        return
    soft, hard = resource.getrlimit(limit)
    if hard != resource.RLIM_INFINITY:
        value = min(value, hard)
    resource.setrlimit(limit, (value, value))


try:
    target = sys.argv[1]
    if resource is not None:
        cap(resource.RLIMIT_CORE, 0)
        cap(resource.RLIMIT_CPU, int(sys.argv[2]))
        cap(resource.RLIMIT_AS, int(sys.argv[3]))
        cap(resource.RLIMIT_NOFILE, int(sys.argv[4]))
    with open(target, encoding="utf-8") as handle:
        source = handle.read()
except Exception as error:
    report("LimitError", "the process could not be prepared: %s" % error, "")
    sys.exit(3)
sys.argv = [target]
namespace = {"__name__": "__main__"}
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
