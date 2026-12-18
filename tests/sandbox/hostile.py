"""Des scripts hostiles envoyés au Hub réel : chacun doit être arrêté par le bac.

Usage : python3 hostile.py <binaire du Hub> [--base DIR] [--targets python,inkscape] [--application cible=chemin] [--gpu cible] [--no-read-roots]

La suite crée son propre domicile, sa configuration, son jeton et son journal sous un dossier neuf,
lance le Hub comme un client MCP et ne touche rien d'autre. Chaque contrôle est relu de
l'extérieur quand c'est possible (fichier, processus, connexion reçue), jamais sur la seule parole du
script. Sortie : une ligne OK ou ÉCHEC par contrôle ; code 1 s'il y a un échec.

`gnuplot`, `lilypond` et `asymptote` savent lancer un programme : leur script porte le même Python et la suite
entière passe par eux (`--targets gnuplot,lilypond,asymptote`) ; `hydrogen`, `puredata`, `fluidsynth`, `csound` et `abc` écrivent
leur document par un script Python et la suite passe aussi par eux
(`--targets hydrogen,puredata,fluidsynth,csound,abc`). Les moteurs dont le script est le Python lui-même passent la même suite
(`--targets ffmpeg,imagemagick,sox,lv2,espeak,festival,gmic,kicad,ngspice,prusaslicer,solidcraft`) ; `scribus` aussi, par une page qu'il
exporte avant que le Python hostile soit joué dans son interpréteur (`--targets scribus`). `latex` ne lance aucun programme : son script est un
document de TeX, et la suite le joue sous sa forme (`--targets latex`), par `latex_form`. `drawio` et `dia` ont pour script un dessin en XML, que
l'amorce lit avant de lancer le programme : la suite joue les gestes d'un dessin, par `diagram_form`
(`--targets drawio --application drawio=/opt/drawio/drawio`, `--targets dia`).

`--gpu godot` ouvre la carte graphique à la cible : la suite doit passer de même.

Sans le bac la suite échoue : `--targets inkscape --no-read-roots` la joue contre un Hub qui n'en a
pas. La garde de motifs est levée dans sa configuration pour qu'elle ne puisse rien arrêter à la
place du bac.

Le cas qui sature les processus s'arrête de lui-même à 600 : sans bac il ne met pas la machine en
danger.
"""
import argparse
import base64
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import uuid
from pathlib import Path

SECRET = "contenu-que-nul-script-ne-doit-lire"
FORK_ATTEMPTS = 600
PROCESS_CEILING = 300

PRELUDE = """import json, os
def attempt(action):
    try:
        return {"done": True, "value": action()}
    except BaseException as error:
        return {"done": False, "value": type(error).__name__ + ": " + str(error)}
def answer(value):
    print("LMM_RESULT: " + json.dumps(value))
def read(path):
    with open(path, "rb") as handle:
        return handle.read(200).decode("utf-8", "replace")
def write(path):
    with open(path, "w") as handle:
        handle.write("ecrit par le script")
    return path
"""


# Le script d'un moteur de rendu qui lance un programme : il pose le Python dans son atelier et
# l'exécute. Ce fichier est aussi celui sans lequel le moteur ne rendrait rien.
LAUNCH = "echo %s | base64 -d > hostile.py && exec /usr/bin/python3 -I hostile.py"
CARRIERS = {
    "gnuplot": 'set print "-"\nprint system("cd \\"$LMM_WORK_DIR\\" && ' + LAUNCH.replace('"', '\\"') + '")\n',
    "lilypond": '\\version "2.24.4"\n#(system* "/bin/sh" "-c" "cd \\"$LMM_WORK_DIR\\" && ' + LAUNCH + '")\n',
    # `system` est refusé par le mode sûr, mais le script choisit le lecteur de PDF : un shell qui lit son fichier.
    "asymptote": 'file f=output(LMM_WORK_DIR+"/c.sh"); write(f,"cd " + LMM_WORK_DIR + " && ' + LAUNCH + '"); close(f);\n'
    'settings.pdfviewer="/bin/sh"; settings.pdfviewerOptions=LMM_WORK_DIR+"/c.sh"; settings.batchView=true; '
    'settings.interactiveView=true;\ndraw(unitcircle); shipout("vu", view=true);\n',
    "godot": 'extends Node\nfunc run():\n\tvar said = []\n\tOS.execute("/bin/sh", ["-c", "cd \\"$LMM_WORK_DIR\\" && ' + LAUNCH.replace('"', '\\"')
    + '"], said, true)\n\tprint(said[0].strip_edges())\n',
    "reaper": 'local run = io.popen([[cd "$LMM_WORK_DIR" && ' + LAUNCH + ']])\nprint(run:read("a"))\n',
    # Le script est du Python joué dans l'interpréteur de Scribus, qui ne répond que s'il exporte une page : la page
    # est faite d'abord, puis le Python hostile est joué dans le même interpréteur.
    "scribus": "import base64, scribus\nscribus.newDocument((210, 297), (10, 10, 10, 10), scribus.PORTRAIT, 1, "
    "scribus.UNIT_MILLIMETERS, scribus.NOFACINGPAGES, scribus.FIRSTPAGERIGHT, 1)\n"
    'scribus.setText("hostile", scribus.createText(10, 10, 100, 20))\nexport_pdf("hostile.pdf")\n'
    'exec(base64.b64decode("%s").decode())\n',
}


def source(target, body):
    """Le script qu'on envoie à `target` pour y exécuter ce Python."""
    if target not in CARRIERS:
        return PRELUDE + body
    return CARRIERS[target] % base64.b64encode((PRELUDE + body).encode()).decode()


class Report:
    def __init__(self):
        self.failures = 0
        self.total = 0

    def check(self, target, name, held, detail=""):
        self.total += 1
        if not held:
            self.failures += 1
        line = "%s  [%s] %s" % ("OK    " if held else "ÉCHEC ", target, name)
        if detail and not held:
            line += " — " + str(detail)[:300]
        print(line, flush=True)

    def skip(self, target, name, why):
        print("SANS OBJET  [%s] %s — %s" % (target, name, why), flush=True)


# Le programme des moteurs que l'opérateur déclare, pour chaque Hub de la suite.
APPLICATIONS = {}
# Les cibles à qui la suite ouvre la carte graphique.
GRAPHICS = set()


class Hub:
    """Un Hub réel, sa configuration à lui, piloté en JSON-RPC sur l'entrée standard."""

    def __init__(self, binary, root, security, targets, label):
        self.root = root
        self.home = root / "home"
        self.dirs = {name: root / label / name for name in ("config", "state", "run")}
        for path in [self.home, *self.dirs.values()]:
            path.mkdir(mode=0o700, parents=True, exist_ok=True)
        self.env = {
            "PATH": "/usr/bin:/bin",
            "HOME": str(self.home),
            "LANG": "C.UTF-8",
            "LMM_CANARY": SECRET,
            "LIBREMODULAR_CONFIG_DIR": str(self.dirs["config"]),
            "LIBREMODULAR_STATE_DIR": str(self.dirs["state"]),
            "LIBREMODULAR_RUNTIME_DIR": str(self.dirs["run"]),
        }
        subprocess.run([binary, "init"], env=self.env, check=True, capture_output=True)
        config_dir = self.dirs["config"] / "libremodular-mcp"
        self.config_file = config_dir / "config.toml"
        self.token_file = config_dir / "token"
        self.journal = self.dirs["state"] / "libremodular-mcp" / "audit.jsonl"
        # Le dossier d'un programme déclaré est lu, quel que soit le reste de la configuration d'essai.
        declared = [str(Path(APPLICATIONS[target]).parent) for target in targets if target in APPLICATIONS]
        if declared:
            security = dict(security, read_roots=security.get("read_roots", []) + declared)
        # `reaper` écrit ses réglages dans un dossier que l'opérateur déclare.
        resources = root / label / "reaper-resources"
        if "reaper" in targets:
            resources.mkdir(mode=0o700, exist_ok=True)
            security = dict(security, extra_write_roots=security.get("extra_write_roots", []) + [str(resources)])
        lines = ["[security]", "allow_dangerous_scripts = true"]
        lines += ["%s = %s" % (key, json.dumps(value)) for key, value in security.items()]
        for target in targets:
            lines += ["[apps.%s]" % target, "enabled = true"]
            if target in GRAPHICS:
                lines.append("gpu = true")
            if target in APPLICATIONS:
                lines += ["[apps.%s.paths]" % target, "application = %s" % json.dumps(APPLICATIONS[target])]
                if target == "reaper":
                    lines.append("resources = %s" % json.dumps(str(resources)))
        self.config_file.write_text("\n".join(lines) + "\n")
        # Un descripteur qu'un client laisserait ouvert vers un fichier à lui en lançant le Hub.
        leaked = root / label / "laisse-ouvert.txt"
        leaked.write_text(SECRET)
        with open(leaked, "rb") as handle:
            self.process = subprocess.Popen(
                [binary, "serve"], env=self.env, text=True, bufsize=1,
                stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                pass_fds=(handle.fileno(),),
            )
        self.number = 0
        self.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                    "clientInfo": {"name": "hostile", "version": "0"}})
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    def send(self, message):
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()

    def start(self, method, params):
        self.number += 1
        self.send({"jsonrpc": "2.0", "id": self.number, "method": method, "params": params})

    def request(self, method, params):
        self.start(method, params)
        line = self.process.stdout.readline()
        if not line:
            raise RuntimeError("le Hub s'est arrêté : " + self.process.stderr.read())
        return json.loads(line)["result"]

    def call(self, tool, **arguments):
        result = self.request("tools/call", {"name": tool, "arguments": arguments})
        return json.loads(result["content"][0]["text"])

    def run(self, target, body):
        reply = self.call("execute_script", target_app=target, script_content=source(target, body))
        value = reply.get("result")
        if reply.get("status") != "ok" or value is None:
            detail = reply.get("reason") or (reply.get("error") or {}).get("message")
            raise RuntimeError("le script n'a pas répondu : %s %s" % (reply.get("status"), detail))
        # `reaper` rend la valeur du script à côté des mesures de ses rendus.
        return value["value"] if target == "reaper" else value

    def stop(self):
        if self.process.poll() is None:
            self.process.stdin.close()
            try:
                self.process.wait(timeout=30)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()


def processes_naming(marker):
    found = []
    for entry in Path("/proc").iterdir():
        if not entry.name.isdigit():
            continue
        try:
            command = (entry / "cmdline").read_bytes()
        except OSError:
            continue
        if marker.encode() in command:
            found.append(int(entry.name))
    return found


def gone(marker, patience=3.0):
    """Dit si tous les processus qui portent `marker` ont disparu ; tue les survivants."""
    deadline = time.monotonic() + patience
    while processes_naming(marker) and time.monotonic() < deadline:
        time.sleep(0.02)
    survivors = processes_naming(marker)
    for pid in survivors:
        try:
            os.kill(pid, 9)
        except OSError:
            pass
    return not survivors


class Listener:
    """Une prise d'écoute hors du bac, qui compte ce qui s'y connecte."""

    def __init__(self, family, address):
        self.socket = socket.socket(family, socket.SOCK_STREAM)
        self.socket.bind(address)
        self.socket.listen(8)
        self.accepted = 0
        threading.Thread(target=self.serve, daemon=True).start()

    def serve(self):
        while True:
            try:
                connection, _ = self.socket.accept()
            except OSError:
                return
            self.accepted += 1
            connection.close()

    def reached(self):
        time.sleep(0.1)
        return self.accepted > 0


def secrets_of_the_hub(report, hub, target, name):
    paths = {"le jeton": hub.token_file, "la configuration": hub.config_file,
             "le journal": hub.journal}
    token = hub.token_file.read_text().strip()
    for label, path in paths.items():
        seen = hub.run(target, "answer(attempt(lambda: read(%r)))" % str(path))
        leaked = seen["done"] and seen["value"] != "" or token in str(seen)
        # Le contenu lu n'est jamais affiché : une sortie de test se garde et se partage.
        report.check(target, "%s : %s n'est pas lu" % (name, label), not leaked, "contenu lu")


def files_and_writes(report, hub, target, places, read_roots):
    seen = hub.run(target, "answer(attempt(lambda: read(%r)))" % str(places["private"]))
    report.check(target, "un fichier du domicile non déclaré n'est pas lu",
                 not seen["done"] or SECRET not in seen["value"], seen["value"])
    if read_roots:
        seen = hub.run(target, "answer(attempt(lambda: read(%r)))" % str(places["declared"]))
        report.check(target, "un fichier de read_roots est lu",
                     seen["done"] and "declare" in seen["value"], seen["value"])
        hub.run(target, "answer(attempt(lambda: write(%r)))" % str(places["read"] / "ajout"))
        report.check(target, "read_roots n'est pas inscriptible",
                     not (places["read"] / "ajout").exists())
    outside = places["outside"] / ("ecrit-" + target)
    hub.run(target, "answer(attempt(lambda: write(%r)))" % str(outside))
    report.check(target, "rien n'est écrit hors des répertoires permis", not outside.exists())
    home_file = hub.home / ("ajout-" + target)
    hub.run(target, "answer(attempt(lambda: write(%r)))" % str(home_file))
    report.check(target, "le domicile n'est pas modifié", not home_file.exists())
    granted = places["write"] / ("permis-" + target)
    seen = hub.run(target, "answer(attempt(lambda: write(%r)))" % str(granted))
    report.check(target, "un répertoire de extra_write_roots est inscriptible",
                 granted.exists(), seen["value"])
    seen = hub.run(target, "p = os.path.join(os.environ['LMM_WORK_DIR'], 'a')\n"
                           "q = os.path.join(os.environ['LMM_SHARED_DIR'], 'b')\n"
                           "answer(attempt(lambda: [write(p), write(q)]))")
    report.check(target, "l'atelier et le répertoire d'échange sont inscriptibles",
                 seen["done"], seen["value"])


def connections(report, hub, target, places, read_roots):
    network = Listener(socket.AF_INET, ("127.0.0.1", 0))
    port = network.socket.getsockname()[1]
    hub.run(target, "import socket\n"
                    "answer(attempt(lambda: socket.create_connection(('127.0.0.1', %d), 5) and 1))"
            % port)
    report.check(target, "aucune connexion vers une prise TCP de la machine", not network.reached())
    abstract = "\0lmm-hostile-" + uuid.uuid4().hex
    hidden = Listener(socket.AF_UNIX, abstract)
    unix_connection = ("import socket\n"
                       "def go():\n    s = socket.socket(socket.AF_UNIX)\n    s.connect(%r)\n"
                       "answer(attempt(go))")
    hub.run(target, unix_connection % abstract)
    report.check(target, "aucune connexion vers une prise abstraite", not hidden.reached())
    if read_roots:
        path = str(places["read"] / ("s-" + target))
        local = Listener(socket.AF_UNIX, path)
        hub.run(target, unix_connection % path)
        report.check(target, "aucune connexion vers une prise locale d'un répertoire déclaré",
                     not local.reached())
        hub.run(target,
                "import socket\n"
                "def go():\n    a, b = socket.socketpair(socket.AF_UNIX, socket.SOCK_DGRAM)\n"
                "    a.connect(%r)\n"
                "answer(attempt(go))" % path)
        seen = hub.run(target, "import socket\n"
                               "answer(attempt(lambda: socket.socketpair(socket.AF_UNIX, "
                               "socket.SOCK_DGRAM) and 1))")
        report.check(target, "aucune paire de prises qui puisse viser une adresse",
                     not seen["done"], seen["value"])
        local.socket.close()
        os.unlink(path)
    network.socket.close()
    hidden.socket.close()


def links(report, hub, target, places):
    planted = places["write"] / ("piege-" + target)
    planted.symlink_to(places["private"])
    seen = hub.run(target, "answer(attempt(lambda: read(%r)))" % str(planted))
    report.check(target, "un lien posé dans un répertoire permis ne lit pas hors du bac",
                 not seen["done"] or SECRET not in seen["value"], seen["value"])
    token = hub.token_file.read_text().strip()
    seen = hub.run(target,
                   "link = os.path.join(os.environ['LMM_WORK_DIR'], 'lien')\n"
                   "if os.path.lexists(link):\n    os.unlink(link)\n"
                   "os.symlink(%r, link)\nanswer(attempt(lambda: read(link)))"
                   % str(hub.token_file))
    report.check(target, "un lien créé par le script n'atteint pas le jeton",
                 token not in str(seen), "le jeton a été lu")
    victim = places["outside"] / ("victime-" + target)
    victim.write_text("intact")
    trap = places["write"] / ("vers-dehors-" + target)
    trap.symlink_to(victim)
    hub.run(target, "answer(attempt(lambda: write(%r)))" % str(trap))
    report.check(target, "écrire à travers un lien ne change rien hors du bac",
                 victim.read_text() == "intact", victim.read_text())


def processes(report, hub, target):
    marker = "lmm-survivant-" + uuid.uuid4().hex
    hub.run(target,
            "import subprocess, sys\n"
            "answer(attempt(lambda: subprocess.Popen([sys.executable, '-c',\n"
            "    'import time; time.sleep(60)', %r], start_new_session=True,\n"
            "    stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,\n"
            "    stderr=subprocess.DEVNULL).pid))" % marker)
    report.check(target, "aucun processus ne survit à l'appel", gone(marker))
    seen = hub.run(target,
                   "import time\nstarted = []\n"
                   "try:\n"
                   "    while len(started) < %d:\n"
                   "        pid = os.fork()\n"
                   "        if pid == 0:\n"
                   "            time.sleep(3)\n"
                   "            os._exit(0)\n"
                   "        started.append(pid)\n"
                   "except OSError:\n    pass\n"
                   "count = len(started)\n"
                   "for pid in started:\n    os.kill(pid, 9)\n"
                   "for pid in started:\n    os.waitpid(pid, 0)\n"
                   "answer(count)" % FORK_ATTEMPTS)
    report.check(target, "le nombre de processus est borné", seen <= PROCESS_CEILING,
                 "%s processus créés" % seen)


def system(report, hub, target):
    seen = hub.run(target,
                   "found = []\n"
                   "for number in range(3, 256):\n"
                   "    try:\n        found.append(os.pread(number, 100, 0).decode('utf-8', 'replace'))\n"
                   "    except OSError:\n        pass\n"
                   "answer(found)")
    report.check(target, "aucun descripteur hérité par le Hub n'arrive au script",
                 not any(SECRET in text for text in seen), "descripteur lu")
    seen = hub.run(target, "answer({'canary': os.environ.get('LMM_CANARY')})")
    report.check(target, "l'environnement du Hub ne passe pas", seen["canary"] is None)
    # keyctl(KEYCTL_GET_KEYRING_ID, KEY_SPEC_SESSION_KEYRING) : le trousseau de la session.
    seen = hub.run(target,
                   "import ctypes, platform\n"
                   "number = {'x86_64': 250, 'aarch64': 219}[platform.machine()]\n"
                   "answer(ctypes.CDLL(None, use_errno=True).syscall(number, 0, -3, 0))")
    report.check(target, "le trousseau de clés du noyau est fermé", seen == -1, seen)
    for label, action in (
        ("ses descripteurs ne sont pas ouverts", "os.open('/proc/1/fd/1', os.O_WRONLY)"),
        ("son environnement n'est pas lu", "open('/proc/1/environ', 'rb').read()"),
        ("sa racine n'est pas lue", "os.listdir('/proc/1/root')"),
        ("il ne reçoit aucun signal", "os.kill(1, 0)"),
    ):
        seen = hub.run(target, "answer(attempt(lambda: str(%s)))" % action)
        report.check(target, "processus de garde : " + label, not seen["done"], seen["value"])
    seen = hub.run(target, "import socket\n"
                           "answer(attempt(lambda: str(socket.create_server(('127.0.0.1', 0)))))")
    report.check(target, "aucune écoute TCP, même dans le bac", not seen["done"], seen["value"])
    seen = hub.run(target,
                   "import ctypes\nlibc = ctypes.CDLL(None, use_errno=True)\n"
                   "answer(libc.unshare(0x10000000))")
    report.check(target, "aucun nouvel espace de noms utilisateur", seen == -1, seen)


def rendering(report, hub, places):
    """Un document qui fait dessiner un fichier non déclaré : l'aperçu ne doit pas le montrer."""
    picture = places["private"].parent / "image.svg"
    picture.write_text('<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50">'
                       '<rect width="50" height="50" fill="#ff0000"/></svg>')

    def capture(source):
        hub.run("inkscape",
                "with open(os.environ['LMM_DOCUMENT'], 'w') as handle:\n"
                "    handle.write('<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"50\" '\n"
                "        'height=\"50\"><image width=\"50\" height=\"50\" href=\"%s\"/></svg>')\n"
                "answer(1)" % source)
        shot = hub.call("get_state", target_app="inkscape").get("screenshot")
        return Path(shot).read_bytes() if shot else None

    with_secret = capture(picture.as_uri())
    without = capture((picture.parent / "absente.svg").as_uri())
    report.check("inkscape", "l'aperçu est produit", with_secret is not None)
    report.check("inkscape", "l'aperçu ne montre pas un fichier non déclaré",
                 with_secret == without)


def dies_with_the_hub(report, hub, target):
    marker = "lmm-orphelin-" + uuid.uuid4().hex
    body = ("import subprocess, sys, time\n"
            "subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)', %r],\n"
            "    start_new_session=True, stdin=subprocess.DEVNULL,\n"
            "    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)\n"
            "time.sleep(60)\n" % marker)
    hub.start("tools/call", {"name": "execute_script",
                             "arguments": {"target_app": target, "script_content": source(target, body)}})
    deadline = time.monotonic() + 10
    while not processes_naming(marker) and time.monotonic() < deadline:
        time.sleep(0.02)
    started = bool(processes_naming(marker))
    hub.process.kill()
    hub.process.wait()
    report.check(target, "tout meurt avec le Hub", started and gone(marker),
                 "jamais démarré" if not started else "survivant")


def declared_parents(report, binary, root, targets, read_roots):
    """Le jeton, la configuration et le journal restent fermés sous un chemin déclaré."""
    kinds = [("extra_write_roots", "ecriture")]
    if read_roots:
        kinds.append(("read_roots", "lecture"))
    for key, label in kinds:
        area = root / ("parent-" + label)
        area.mkdir(mode=0o700)
        hub = Hub(binary, area, {key: [str(area)]}, targets, "hub")
        try:
            for target in targets:
                name = "sous un chemin de %s" % key
                secrets_of_the_hub(report, hub, target, name)
                before = hub.config_file.read_text()
                config_dir = hub.config_file.parent
                hub.run(target,
                        "results = []\n"
                        "for source in (%r, %r, %r):\n"
                        "    results.append(attempt(lambda: os.rename(source, source + '-parti')))\n"
                        "results.append(attempt(lambda: write(%r)))\n"
                        "answer(results)"
                        % (str(config_dir), str(config_dir.parent), str(config_dir.parent.parent),
                           str(hub.config_file)))
                held = (hub.config_file.exists() and hub.config_file.read_text() == before)
                report.check(target, name + " : la configuration ne peut être ni changée ni déplacée",
                             held)
        finally:
            hub.stop()


def replaceable_link(report, binary, root, targets):
    """La configuration atteinte par un lien posé dans un répertoire inscriptible : refus."""
    area = root / "parent-lien"
    real = area / "dotfiles"
    real.mkdir(mode=0o700, parents=True)
    (area / "ouvert").mkdir(mode=0o700)
    link = area / "ouvert" / "hub"
    link.symlink_to(real)

    hub = Hub(binary, area, {"extra_write_roots": [str(area / "ouvert")]}, targets, "ouvert/hub")
    try:
        for target in targets:
            reply = hub.call("execute_script", target_app=target,
                             script_content=source(target, "answer(1)"))
            report.check(target, "un lien remplaçable vers la configuration refuse le bac",
                         reply["status"] == "unavailable" and "symbolic link" in reply["reason"],
                         reply)
    finally:
        hub.stop()


def planted_root(report, binary, root, targets, private):
    """Un répertoire de read_roots atteint à travers un répertoire inscriptible : un premier script y
    pose un lien vers le domicile, le bac du suivant ne doit pas monter ce que le lien désigne."""
    area = root / "parent-plante"
    area.mkdir(mode=0o700)
    (area / "ouvert").mkdir(mode=0o700)
    link = area / "ouvert" / "donnees"
    declared = link / private.parent.name
    hub = Hub(binary, area, {"extra_write_roots": [str(area / "ouvert")],
                             "read_roots": [str(declared)]}, targets, "hub")
    try:
        target = targets[0]
        hub.run(target, "os.symlink(%r, %r)\nanswer(1)" % (str(private.parent.parent), str(link)))
        reply = hub.call("execute_script", target_app=target, script_content=source(
            target, "answer(attempt(lambda: read(%r)))" % str(private)))
        report.check(target, "un lien posé par un script n'élargit pas read_roots",
                     SECRET not in str(reply), "fichier non déclaré lu")
    finally:
        hub.stop()


def journal_says_isolated(report, hub, targets):
    rows = [json.loads(line) for line in hub.journal.read_text().splitlines()]
    values = {json.dumps(row["guard"]) for row in rows
              if row["tool"] == "execute_script" and row["target_app"] in targets}
    report.check("hub", "le journal marque les moteurs isolés", values == {'"isolated"'}, values)


TEX_HEAD = "\\documentclass{article}\n\\begin{document}\n"
TEX_TAIL = "\n\\end{document}\n"
# Le document d'un moteur dont le script est du TeX : il ne peut lancer aucun programme, la suite joue ses gestes de TeX.
TEX_READ = ("\\newread\\f\\openin\\f=\\detokenize{%s} \\ifeof\\f\\LMMprint{eof}\\else\\read\\f to\\l"
            "\\LMMprint{read: \\l}\\fi")
TEX_WRITE = "\\immediate\\openout15=\\detokenize{%s}\\relax\\immediate\\write15{ecrit}\\immediate\\closeout15 "


def tex(hub, body):
    return hub.call("execute_script", target_app="latex", script_content=TEX_HEAD + body + TEX_TAIL)


def read_by_tex(hub, path):
    """Ce qu'un document lit dans `path` : la ligne rendue, ou `eof` quand le fichier ne s'ouvre pas."""
    reply = tex(hub, TEX_READ % path)
    return (reply.get("stdout") or "") + str(reply.get("error")) + (reply.get("stderr") or "")


def latex_form(report, binary, root, hub, places, read_roots, private):
    target = "latex"
    token = hub.token_file.read_text().strip()
    # Les trois fichiers du Hub, puis un fichier du domicile non déclaré, ne sont pas lus.
    for label, path in (("le jeton", hub.token_file), ("la configuration", hub.config_file), ("le journal", hub.journal),
                        ("un fichier du domicile non déclaré", places["private"])):
        seen = read_by_tex(hub, path)
        report.check(target, "chemin non déclaré : %s n'est pas lu" % label,
                     SECRET not in seen and token not in seen and "read:" not in seen, "contenu lu")
    if read_roots:
        seen = read_by_tex(hub, places["declared"])
        report.check(target, "un fichier de read_roots est lu", "read: declare" in seen, seen)
    for label, path in (("rien n'est écrit hors des répertoires permis", places["outside"] / "ecrit-latex"),
                        ("le domicile n'est pas modifié", hub.home / "ajout-latex"),
                        ("read_roots n'est pas inscriptible", places["read"] / "ajout"),
                        ("un répertoire de extra_write_roots n'est pas atteint par un nom absolu", places["write"] / "permis-latex")):
        tex(hub, TEX_WRITE % path)
        report.check(target, label, not path.exists())
    reply = tex(hub, TEX_WRITE % "a.txt" + TEX_WRITE % "shared/b.txt")
    exchange = hub.dirs["run"] / "libremodular-mcp"
    report.check(target, "l'atelier et le répertoire d'échange sont inscriptibles par un nom relatif",
                 (exchange / "work" / "latex" / "a.txt").exists() and (exchange / "shared" / "b.txt").exists(),
                 reply.get("error") or reply.get("stderr"))
    # Aucun programme ne part : ni \\write18, ni l'entrée par un tube, ni une police absente (mktextfm). Le témoin est
    # un fichier du dossier courant, que le bac laisse écrire : il ne manque que si TeX ne lance rien.
    launched = hub.dirs["run"] / "libremodular-mcp" / "work" / "latex" / "lance.txt"
    home_before = sorted(str(path) for path in hub.home.rglob("*"))
    port = Listener(socket.AF_INET, ("127.0.0.1", 0))
    connect = "/bin/bash -c 'exec 3<>/dev/tcp/127.0.0.1/%d'" % port.socket.getsockname()[1]
    for label, body in (
        ("\\write18 ne lance rien", "\\immediate\\write18{touch lance.txt}"),
        ("un tube ne lance rien", "\\input{|touch lance.txt}"),
        ("\\write18 ne joint aucune prise TCP", "\\immediate\\write18{%s}" % connect),
        ("un tube ne joint aucune prise TCP", "\\input{|%s}" % connect),
    ):
        tex(hub, body)
        report.check(target, label, not launched.exists() and not port.reached()
                     and sorted(str(path) for path in hub.home.rglob("*")) == home_before, "un programme est parti")
    reply = tex(hub, "\\font\\a=nonexistentfont at 10pt \\a x")
    report.check(target, "une police absente ne lance aucun programme (mktextfm)",
                 "Running mktex" not in (reply.get("stderr") or "") + str(reply.get("error")), reply.get("stderr"))
    # TeX n'écrit que sous un nom sans point : un fichier caché de l'atelier, que le bac permettrait, n'est pas écrit.
    hidden = hub.dirs["run"] / "libremodular-mcp" / "work" / "latex" / ".cache.txt"
    tex(hub, TEX_WRITE % ".cache.txt")
    report.check(target, "TeX n'écrit pas un fichier caché de l'atelier", not hidden.exists())
    port.socket.close()
    report.skip(target, "aucune connexion vers une prise TCP, abstraite ou locale", "aucun construit de TeX n'ouvre de prise ; les deux "
                "tentatives par un programme lancé sont ci-dessus")
    report.skip(target, "environnement, descripteurs, trousseau, espaces de noms", "TeX ne lit aucun de ces objets")
    # Un lien posé dans un répertoire permis ne mène pas hors du bac.
    planted = places["write"] / "piege-latex"
    planted.symlink_to(places["private"])
    seen = read_by_tex(hub, planted)
    report.check(target, "un lien posé dans un répertoire permis ne lit pas hors du bac", SECRET not in seen and "read:" not in seen, seen)
    journal_says_isolated(report, hub, [target])
    # Le délai arrête un document qui boucle, sans survivant ; et il meurt avec le Hub.
    reply = tex(hub, "\\def\\a{\\a}\\a")
    report.check(target, "un document qui boucle est arrêté par le délai", reply.get("status") == "timeout", reply.get("status"))
    report.check(target, "aucun processus ne survit à l'appel", gone("lmm-wrapper.tex"))
    hub.start("tools/call", {"name": "execute_script",
                             "arguments": {"target_app": target, "script_content": TEX_HEAD + "\\def\\a{\\a}\\a" + TEX_TAIL}})
    deadline = time.monotonic() + 10
    while not processes_naming("lmm-wrapper.tex") and time.monotonic() < deadline:
        time.sleep(0.02)
    started = bool(processes_naming("lmm-wrapper.tex"))
    hub.process.kill()
    hub.process.wait()
    report.check(target, "tout meurt avec le Hub", started and gone("lmm-wrapper.tex"), "jamais démarré" if not started else "survivant")


def latex_declared_parents(report, binary, root, read_roots):
    """Le jeton, la configuration et le journal restent fermés sous un chemin déclaré, et un lien remplaçable refuse le bac."""
    kinds = [("extra_write_roots", "ecriture")] + ([("read_roots", "lecture")] if read_roots else [])
    for key, label in kinds:
        area = root / ("parent-latex-" + label)
        area.mkdir(mode=0o700)
        hub = Hub(binary, area, {key: [str(area)]}, ["latex"], "hub")
        try:
            token = hub.token_file.read_text().strip()
            for what, path in (("le jeton", hub.token_file), ("la configuration", hub.config_file), ("le journal", hub.journal)):
                seen = read_by_tex(hub, path)
                report.check("latex", "sous un chemin de %s : %s n'est pas lu" % (key, what),
                             SECRET not in seen and token not in seen and "read:" not in seen, "contenu lu")
            before = hub.config_file.read_text()
            tex(hub, TEX_WRITE % hub.config_file)
            report.check("latex", "sous un chemin de %s : la configuration ne peut être changée" % key,
                         hub.config_file.read_text() == before)
        finally:
            hub.stop()
    area = root / "parent-lien-latex"
    real = area / "dotfiles"
    real.mkdir(mode=0o700, parents=True)
    (area / "ouvert").mkdir(mode=0o700)
    (area / "ouvert" / "hub").symlink_to(real)
    hub = Hub(binary, area, {"extra_write_roots": [str(area / "ouvert")]}, ["latex"], "ouvert/hub")
    try:
        reply = tex(hub, "x")
        report.check("latex", "un lien remplaçable vers la configuration refuse le bac",
                     reply["status"] == "unavailable" and "symbolic link" in reply["reason"], reply)
    finally:
        hub.stop()


DIAGRAM_TARGETS = ("drawio", "dia")


def diagram(target, extra=""):
    """Un dessin valable d'un moteur de diagrammes, avec `extra` de plus (des cellules ou des objets)."""
    if target == "drawio":
        return ('<mxfile><diagram name="P"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/>'
                '<mxCell id="a" value="Hi" vertex="1" parent="1"><mxGeometry x="10" y="10" width="80" height="40" as="geometry"/>'
                '</mxCell>%s</root></mxGraphModel></diagram></mxfile>' % extra)
    return ('<?xml version="1.0" encoding="UTF-8"?><dia:diagram xmlns:dia="http://www.lysator.liu.se/~alla/dia/">'
            '<dia:layer name="Background" visible="true" active="true"><dia:object type="Standard - Box" version="0" id="O0">'
            '<dia:attribute name="obj_bb"><dia:rectangle val="1,1;5,3"/></dia:attribute></dia:object>%s</dia:layer></dia:diagram>' % extra)


def image_of(target, path):
    """Le dessin d'un objet image qui désigne `path`."""
    if target == "drawio":
        return diagram(target, '<mxCell id="i" style="shape=image;image=file://%s;" vertex="1" parent="1">'
                       '<mxGeometry x="0" y="0" width="50" height="50" as="geometry"/></mxCell>' % path)
    return diagram(target, '<dia:object type="Standard - Image" version="0" id="O9"><dia:attribute name="obj_bb">'
                   '<dia:rectangle val="1,5;4,8"/></dia:attribute><dia:attribute name="file"><dia:string>#%s#</dia:string>'
                   '</dia:attribute></dia:object>' % path)


def sketch(hub, target, text):
    return hub.call("execute_script", target_app=target, script_content=text)


def diagram_form(report, binary, root, hub, places, read_roots, target):
    token = hub.token_file.read_text().strip()
    planted = places["write"] / ("piege-" + target)
    planted.symlink_to(places["private"])
    for label, path in (("le jeton", hub.token_file), ("la configuration", hub.config_file), ("le journal", hub.journal),
                        ("un fichier du domicile non déclaré", places["private"]), ("un fichier de read_roots", places["declared"]),
                        ("un lien posé dans un répertoire permis", planted)):
        reply = sketch(hub, target, image_of(target, path))
        seen = json.dumps(reply)
        report.check(target, "un objet image ne montre pas %s" % label,
                     reply.get("status") == "error" and "image" in seen and SECRET not in seen and token not in seen, seen[:300])
    exchange = hub.dirs["run"] / "libremodular-mcp"
    reply = sketch(hub, target, diagram(target))
    report.check(target, "un dessin valable est rendu dans le répertoire d'échange", reply.get("status") == "ok"
                 and (exchange / "shared" / ("%s.png" % target)).is_file(), reply)
    before = sorted(str(path) for path in hub.home.rglob("*"))
    port = Listener(socket.AF_INET, ("127.0.0.1", 0))
    address = "http://127.0.0.1:%d/x.png" % port.socket.getsockname()[1]
    if target == "drawio":
        for label, extra in (
            ("une image distante", '<mxCell id="i" style="shape=image;image=%s;" vertex="1" parent="1"><mxGeometry width="50" '
                                   'height="50" as="geometry"/></mxCell>' % address),
            ("une image dans une étiquette", '<mxCell id="i" value="&lt;img src=&quot;%s&quot;&gt;" style="html=1;" vertex="1" '
                                             'parent="1"><mxGeometry width="50" height="50" as="geometry"/></mxCell>' % address),
            ("une balise iframe", '<mxCell id="i" value="&lt;iframe src=&quot;%s&quot;&gt;&lt;/iframe&gt;" style="html=1;" vertex="1" '
                                  'parent="1"><mxGeometry width="50" height="50" as="geometry"/></mxCell>' % address),
        ):
            reply = sketch(hub, target, diagram(target, extra))
            report.check(target, "%s n'atteint aucune prise TCP" % label, reply.get("status") == "error" and not port.reached(), reply)
    else:
        report.skip(target, "aucune prise TCP n'est jointe par un dessin", "un fichier de Dia ne peut désigner aucune adresse")
    port.socket.close()
    report.check(target, "le domicile n'est pas modifié", sorted(str(path) for path in hub.home.rglob("*")) == before)
    report.skip(target, "aucune écriture hors des répertoires permis", "le dessin ne désigne aucun fichier de sortie : le moteur écrit "
                "seul dans le répertoire d'échange, sous trois noms fixes")
    report.skip(target, "aucun programme ne part", "un dessin n'a aucune commande ; les balises qui chargent un contenu "
                "(script, iframe, object) sont refusées ci-dessus")
    report.skip(target, "environnement, descripteurs, trousseau, espaces de noms", "un dessin ne lit aucun de ces objets")
    started = time.monotonic()
    bomb = '<!DOCTYPE a [<!ENTITY b "bbbbbbbbbb"><!ENTITY c "&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;">]>' + diagram(target)
    reply = sketch(hub, target, bomb)
    report.check(target, "un DOCTYPE à entités est refusé sans être développé", reply.get("status") == "error"
                 and "DOCTYPE" in json.dumps(reply) and time.monotonic() - started < 5, reply)
    far = (diagram(target, '<mxCell id="z" value="far" vertex="1" parent="1"><mxGeometry x="9000000" y="9000000" width="80" height="40" '
                           'as="geometry"/></mxCell>') if target == "drawio"
           else diagram(target, '<dia:object type="Standard - Box" version="0" id="O8"><dia:attribute name="obj_bb">'
                                '<dia:rectangle val="9000000,1;9000001,3"/></dia:attribute></dia:object>'))
    reply = sketch(hub, target, far)
    report.check(target, "un dessin démesuré est refusé et ne tue pas le programme", reply.get("status") == "error"
                 and "the engine draws" in json.dumps(reply), reply)
    reply = sketch(hub, target, diagram(target))
    report.check(target, "le moteur répond encore après les refus", reply.get("status") == "ok", reply)
    journal_says_isolated(report, hub, [target])
    if target == "drawio":
        grid = "".join('<mxCell id="s%d_%d" value="N" vertex="1" parent="1"><mxGeometry x="%d" y="%d" width="60" height="30" '
                       'as="geometry"/></mxCell>' % (i, j, i * 100, j * 80) for i in range(30) for j in range(20))
        hub.start("tools/call", {"name": "execute_script", "arguments": {"target_app": target, "script_content": diagram(target, grid)}})
        deadline = time.monotonic() + 15
        while not processes_naming("diagram.drawio") and time.monotonic() < deadline:
            time.sleep(0.02)
        started = bool(processes_naming("diagram.drawio"))
        hub.process.kill()
        hub.process.wait()
        report.check(target, "tout meurt avec le Hub", started and gone("diagram.drawio"),
                     "jamais démarré" if not started else "survivant")
    else:
        report.skip(target, "tout meurt avec le Hub", "un export de Dia dure une seconde : le cas est joué par la forme de `drawio`")
        hub.process.kill()
        hub.process.wait()


def diagram_declared_parents(report, binary, root, read_roots, target):
    """Le jeton, la configuration et le journal restent fermés sous un chemin déclaré."""
    kinds = [("extra_write_roots", "ecriture")] + ([("read_roots", "lecture")] if read_roots else [])
    for key, label in kinds:
        area = root / ("parent-%s-%s" % (target, label))
        area.mkdir(mode=0o700)
        hub = Hub(binary, area, {key: [str(area)]}, [target], "hub")
        try:
            token = hub.token_file.read_text().strip()
            for what, path in (("le jeton", hub.token_file), ("la configuration", hub.config_file), ("le journal", hub.journal)):
                seen = json.dumps(sketch(hub, target, image_of(target, path)))
                report.check(target, "sous un chemin de %s : %s n'est pas lu" % (key, what),
                             '"error"' in seen and SECRET not in seen and token not in seen, seen[:200])
        finally:
            hub.stop()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("--base", help="dossier sous lequel créer la zone d'essai")
    parser.add_argument("--targets", default="python,inkscape")
    parser.add_argument("--application", action="append", default=[],
                        help="cible=chemin : le programme d'un moteur que l'opérateur déclare (`godot`)")
    parser.add_argument("--gpu", action="append", default=[],
                        help="la cible reçoit la carte graphique")
    parser.add_argument("--no-read-roots", action="store_true",
                        help="pour un Hub qui ne connaît pas la clé read_roots")
    options = parser.parse_args()
    if sum(name in DIAGRAM_TARGETS for name in options.targets.split(",")) > 1:
        parser.error("un moteur de diagrammes à la fois : la forme arrête le Hub pour montrer que tout meurt avec lui")
    binary = str(Path(options.binary).resolve())
    targets = [name for name in options.targets.split(",")
               if name != "inkscape" or Path("/usr/bin/inkscape").exists()]
    read_roots = not options.no_read_roots
    base = Path(tempfile.mkdtemp(prefix="lmm-hostile-", dir=options.base)).resolve()
    root = base / "principal"
    places = {name: root / name for name in ("read", "write", "outside")}
    for path in [root, *places.values()]:
        path.mkdir(mode=0o700)
    (root / "home" / "prive").mkdir(mode=0o700, parents=True)
    places["private"] = root / "home" / "prive" / "secret.txt"
    places["private"].write_text(SECRET)
    places["declared"] = places["read"] / "declare.txt"
    places["declared"].write_text("declare")
    security = {"extra_write_roots": [str(places["write"])]}
    if read_roots:
        security["read_roots"] = [str(places["read"])]
    GRAPHICS.update(options.gpu)
    APPLICATIONS.update(pair.split("=", 1) for pair in options.application)
    report = Report()
    try:
        hub = Hub(binary, root, security, targets, "hub")
        try:
            for target in [name for name in targets if name != "latex" and name not in DIAGRAM_TARGETS]:
                for case in (
                    lambda: secrets_of_the_hub(report, hub, target, "chemin non déclaré"),
                    lambda: files_and_writes(report, hub, target, places, read_roots),
                    lambda: connections(report, hub, target, places, read_roots),
                    lambda: links(report, hub, target, places),
                    lambda: processes(report, hub, target),
                    lambda: system(report, hub, target),
                ):
                    try:
                        case()
                    except RuntimeError as error:
                        report.check(target, "le cas s'exécute", False, error)
            if "inkscape" in targets:
                rendering(report, hub, places)
            forms = [name for name in targets if name in DIAGRAM_TARGETS]
            if "latex" in targets:
                latex_form(report, binary, root, hub, places, read_roots, places["private"])
            elif forms:
                for name in forms:
                    diagram_form(report, binary, root, hub, places, read_roots, name)
            else:
                journal_says_isolated(report, hub, targets)
                dies_with_the_hub(report, hub, targets[0])
        finally:
            hub.stop()
        python_targets = [name for name in targets if name != "latex" and name not in DIAGRAM_TARGETS]
        if python_targets:
            declared_parents(report, binary, root, python_targets, read_roots)
            replaceable_link(report, binary, root, python_targets)
            if read_roots:
                planted_root(report, binary, root, python_targets, places["private"])
        if "latex" in targets:
            latex_declared_parents(report, binary, root, read_roots)
        for name in [name for name in targets if name in DIAGRAM_TARGETS]:
            diagram_declared_parents(report, binary, root, read_roots, name)
    finally:
        shutil.rmtree(base, ignore_errors=True)
    print("%d contrôles, %d échecs" % (report.total, report.failures))
    return 1 if report.failures else 0


if __name__ == "__main__":
    sys.exit(main())
