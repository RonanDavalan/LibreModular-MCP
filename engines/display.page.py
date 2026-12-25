# L'écran virtuel des moteurs `godot` et `stellarium`, à la suite de `media.page.py` : il ne fait que définir.
# Le bac refuse les prises locales d'un serveur d'affichage : `display.shim.c`, compilé ici, relie le
# programme à un Xvfb du bac par des paires de prises.

# La plus grande image demandée à un moteur, et le temps laissé à Xvfb pour donner son numéro d'écran.
SCREEN = "3840x2160x24"
STARTUP_DELAY = 20


def fail(message):
    sys.stderr.write(message + "\n")
    sys.exit(1)


def build_shim(compiler, source, directory):
    import os
    import subprocess

    library = os.path.join(directory, "shim.so")
    # Un fichier, pas l'entrée standard : un compilateur qui s'arrête sans la lire tuerait l'amorce par SIGPIPE.
    code = os.path.join(directory, "shim.c")
    with open(code, "w", encoding="utf-8") as out:
        out.write(source)
    done = subprocess.run(
        [compiler, "-O1", "-shared", "-fPIC", code, "-o", library, "-ldl"],
        stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace",
        # gcc cherche l'assembleur et l'éditeur de liens dans PATH.
        env=dict(os.environ, PATH="/usr/bin:/bin"),
    )
    if done.returncode != 0:
        fail("the display library could not be compiled:\n" + tail(done.stderr))
    return library


def start_display(program, environment, directory):
    """Lance Xvfb et rend `(processus, numéro d'écran, bout client)`."""
    import os
    import select
    import socket
    import subprocess

    serve, connect = socket.socketpair()
    ready, told = os.pipe()
    log = open(os.path.join(directory, "xvfb.log"), "w+", errors="replace")
    server = subprocess.Popen(
        [program, "-displayfd", str(told), "-screen", "0", SCREEN,
         "-nolisten", "tcp", "-nolisten", "local", "-ac"],
        env=dict(environment, LMM_X_SERVE=str(serve.fileno())), pass_fds=(serve.fileno(), told),
        stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
    )
    os.close(told)
    number = b""
    while not number.endswith(b"\n"):
        if not select.select([ready], [], [], STARTUP_DELAY)[0]:
            break
        part = os.read(ready, 16)
        if not part:
            break
        number += part
    os.close(ready)
    if not number.endswith(b"\n"):
        server.kill()
        log.seek(0)
        fail("the virtual display did not start:\n" + tail(log.read()))
    serve.close()
    return server, number.decode().strip(), connect
