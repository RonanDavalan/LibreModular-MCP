# godot.run.py — l'amorce du moteur `godot`, à la suite de `media.page.py` : un écran virtuel et Godot, dans le bac.
# Pourquoi : `--headless` ne dessine rien, et le bac refuse les prises locales dont un serveur d'affichage a
# besoin. L'amorce compile `godot.shim.c`, qui relie Godot à un Xvfb du bac par des paires de prises.
import os
import select
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading

compiler, program, server_program, shim_source, main_source, script = sys.argv[1:7]
SCREEN = "3840x2160x24"
# Le temps laissé à Godot pour écrire la pile d'une erreur avant d'être arrêté.
TRACE_DELAY = 0.5
STARTUP_DELAY = 20
PROJECT = """config_version=5

[application]
config/name="lmm"

[display]
window/size/viewport_width=1280
window/size/viewport_height=720
"""


def fail(message):
    sys.stderr.write(message + "\n")
    sys.exit(1)


def build(directory):
    library = os.path.join(directory, "shim.so")
    done = subprocess.run(
        [compiler, "-O1", "-shared", "-fPIC", "-x", "c", "-", "-o", library, "-ldl"],
        input=shim_source, capture_output=True, text=True, errors="replace",
        # gcc cherche l'assembleur et l'éditeur de liens dans PATH.
        env=dict(os.environ, PATH="/usr/bin:/bin"),
    )
    if done.returncode != 0:
        fail("the display library could not be compiled:\n" + tail(done.stderr))
    return library


def start_display(environment, directory):
    """Lance Xvfb et rend `(processus, numéro d'écran, bout client)`."""
    serve, connect = socket.socketpair()
    ready, told = os.pipe()
    log = open(os.path.join(directory, "xvfb.log"), "w+", errors="replace")
    server = subprocess.Popen(
        [server_program, "-displayfd", str(told), "-screen", "0", SCREEN,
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


def play(environment, number, connect, project, capture):
    """Joue le projet et rend le code de sortie ; la première erreur de script arrête Godot."""
    player = subprocess.Popen(
        [program, "--display-driver", "x11", "--rendering-driver", "opengl3",
         "--rendering-method", "gl_compatibility", "--audio-driver", "Dummy",
         "--fixed-fps", "60", "--no-header", "--path", project, "--script", "res://main.gd"],
        env=dict(environment, DISPLAY=":" + number, LMM_X_CONNECT=str(connect.fileno()), LMM_CAPTURE=capture),
        pass_fds=(connect.fileno(),), stdin=subprocess.DEVNULL, stderr=subprocess.PIPE,
    )
    failed = None
    muted = False
    for line in player.stderr:
        # L'écran virtuel n'a pas de synchronisation verticale : Godot le signale à chaque lancement.
        if line.startswith(b"WARNING: Could not set V-Sync mode"):
            muted = True
            continue
        if muted:
            muted = False
            continue
        sys.stderr.buffer.write(line)
        sys.stderr.flush()
        if failed is None and line.startswith(b"SCRIPT ERROR:"):
            failed = threading.Timer(TRACE_DELAY, player.kill)
            failed.start()
    code = player.wait()
    if failed is not None:
        failed.cancel()
        return 1
    return code if code >= 0 else 128 - code


signal.signal(signal.SIGPIPE, signal.SIG_DFL)
capture = hidden_path(shared("godot.png"))
remove_if_there(capture)
scratch = tempfile.mkdtemp(prefix="lmm-godot-")
project = os.path.join(scratch, "project")
os.mkdir(project)
with open(os.path.join(project, "project.godot"), "w", encoding="utf-8") as out:
    out.write(PROJECT)
with open(os.path.join(project, "main.gd"), "w", encoding="utf-8") as out:
    out.write(main_source)
shutil.copyfile(script, os.path.join(project, "script.gd"))
environment = dict(os.environ, LD_PRELOAD=build(scratch), LIBGL_ALWAYS_SOFTWARE="1")
environment.pop("DISPLAY", None)
server, number, connect = start_display(environment, scratch)
try:
    code = play(environment, number, connect, project, capture)
finally:
    server.kill()
    server.wait()
if code == 0 and os.path.isfile(capture):
    publish(capture, shared("godot.png"))
else:
    remove_if_there(capture)
sys.exit(code)
