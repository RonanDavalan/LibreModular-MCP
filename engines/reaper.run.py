# reaper.run.py — l'amorce du moteur `reaper`, à la suite de `media.page.py`, `sound.measure.py` et
# `display.page.py`. Pourquoi : REAPER ne tourne qu'avec un écran et attend sans fin devant une boîte de
# dialogue. L'amorce lui donne un Xvfb du bac et les réglages que l'opérateur lui réserve, joue le script par
# `reaper.lua`, puis mesure chaque rendu avant de lui donner son nom.
import json
import os
import signal
import subprocess
import sys
import tempfile
import time

compiler, program, server_program, shim_source, driver, resources, script = sys.argv[1:8]
# Le temps laissé à REAPER pour se fermer une fois le script fini.
CLOSING_DELAY = 10
# Aucune recherche de greffon hors de ceux que REAPER livre, aucune recherche de mise à jour, et les fichiers de
# crêtes à côté des réglages plutôt que dans le répertoire d'échange.
SETTINGS = {
    "verchk": "0",
    "linux_audio_mode": "3",
    "renderclosewhendone": "4",
    "vstpath": "",
    "lv2path_linux": "",
    "clap_path_linux-x86_64": "",
}


def configure(path, peaks):
    """Pose les réglages du moteur dans la section `[reaper]` sans toucher au reste du fichier."""
    try:
        with open(path, encoding="utf-8", errors="surrogateescape") as handle:
            lines = handle.read().splitlines()
    except FileNotFoundError:
        lines = []
    if "[reaper]" not in lines:
        lines.append("[reaper]")
    start = lines.index("[reaper]") + 1
    end = next((i for i in range(start, len(lines)) if lines[i].startswith("[")), len(lines))
    kept = [line for line in lines[start:end] if line.split("=", 1)[0] not in SETTINGS]
    settings = dict(SETTINGS, altpeaks="5", altpeakspath=peaks)
    kept = [line for line in kept if line.split("=", 1)[0] not in settings]
    lines[start:end] = ["%s=%s" % item for item in settings.items()] + kept
    with open(path + ".lmm-new", "w", encoding="utf-8", errors="surrogateescape") as out:
        out.write("\n".join(lines) + "\n")
    os.replace(path + ".lmm-new", path)


def read(name):
    try:
        with open(os.path.join(scratch, name), encoding="utf-8", errors="replace") as handle:
            return handle.read()
    except FileNotFoundError:
        return None


def play(environment, connect, log):
    """Lance REAPER et rend son code, ou None quand il a fallu l'arrêter après la fin du script."""
    player = subprocess.Popen(
        [program, "-cfgfile", os.path.join(resources, "reaper.ini"), "-new", "-nosplash", "-ignoreerrors",
         os.path.join(scratch, "lmm.lua")],
        env=environment, pass_fds=(connect.fileno(),), stdin=subprocess.DEVNULL, stdout=log, stderr=log,
    )
    done = os.path.join(scratch, "done")
    while player.poll() is None and not os.path.exists(done):
        time.sleep(0.05)
    try:
        return player.wait(CLOSING_DELAY)
    except subprocess.TimeoutExpired:
        player.kill()
        player.wait()
        return None


signal.signal(signal.SIGPIPE, signal.SIG_DFL)
# Les réglages du REAPER de l'opérateur lancent des scripts hors de tout bac : le moteur n'y écrit pas.
personal = os.path.realpath(os.path.expanduser("~/.config/REAPER"))
if os.path.realpath(resources) == personal:
    fail("`resources` is the settings directory of your own REAPER: declare a directory kept for this engine")
if not os.path.isdir(resources) or not os.access(resources, os.W_OK):
    fail("`resources` must be an existing directory listed in security.extra_write_roots: %s" % resources)
# Ce qu'un script déposerait pour s'exécuter aux appels suivants, sans qu'aucun ne le montre.
planted = [name for name in ("Scripts/__startup.lua", "Scripts/__startup.eel")
           if os.path.lexists(os.path.join(resources, name))]
extensions = os.path.join(resources, "UserPlugins")
if os.path.isdir(extensions):
    planted += ["UserPlugins/" + name for name in sorted(os.listdir(extensions))]
if planted:
    fail("`resources` holds what REAPER would run by itself (%s): the operator looks at it and removes it"
         % ", ".join(planted))
configure(os.path.join(resources, "reaper.ini"), os.path.join(resources, "peaks"))
scratch = tempfile.mkdtemp(prefix="lmm-reaper-")
home = os.path.join(scratch, "home")
os.mkdir(home)
with open(os.path.join(scratch, "lmm.lua"), "w", encoding="utf-8") as out:
    out.write(driver)
environment = dict(os.environ, HOME=home, LD_PRELOAD=build_shim(compiler, shim_source, scratch),
                   LMM_OUT=scratch, LMM_SCRIPT=os.path.abspath(script), LMM_SHARED_DIR=shared())
environment.pop("DISPLAY", None)
server, number, connect = start_display(server_program, environment, scratch)
try:
    with open(os.path.join(scratch, "reaper.log"), "w+", errors="replace") as log:
        code = play(dict(environment, DISPLAY=":" + number, LMM_X_CONNECT=str(connect.fileno())), connect, log)
        log.seek(0)
        said = log.read()
finally:
    server.kill()
    server.wait()

printed, returned = [], None
for line in (read("stdout") or "").splitlines():
    # La convention des autres moteurs : une valeur écrite ainsi est rendue comme le global `result`.
    if line.startswith("LMM_RESULT: "):
        try:
            returned = json.loads(line[len("LMM_RESULT: "):])
            continue
        except ValueError:
            pass
    printed.append(line)
sys.stdout.write("".join(line + "\n" for line in printed))
renders = (read("renders") or "").splitlines()
failure = read("error")
if failure is None and read("done") is None:
    failure = "REAPER ended with code %s before the script did:\n%s" % (code, tail(said))
if failure is not None:
    for path in renders:
        remove_if_there(hidden_path(path))
    fail(failure.strip())
answer = json.loads(read("answer"))
if answer.get("value") is None:
    answer["value"] = returned
measured, warnings = [], []
for path in renders:
    temporary = hidden_path(path)
    try:
        found = measure(temporary)
    except ValueError as error:
        fail(spoken_of(str(error), temporary, path))
    found["path"] = path
    if all(channel["peak_dbfs"] is None for channel in found["channels"]):
        warnings.append("%s is completely silent" % path)
    if any(channel["full_scale_samples"] for channel in found["channels"]):
        warnings.append("%s reaches full scale: it may clip" % path)
    publish(temporary, path)
    measured.append(found)
warnings += ["a media file of the project is missing: %s" % name for name in answer["missing"]]
project = os.path.join(os.environ["LMM_WORK_DIR"], "project.json")
with open(project + ".new", "w", encoding="utf-8") as out:
    json.dump(answer["project"], out)
os.replace(project + ".new", project)
print("LMM_RESULT: " + json.dumps({"value": answer.get("value"), "renders": measured, "warnings": warnings}))
