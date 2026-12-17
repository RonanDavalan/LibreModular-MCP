# scribus.run.py — l'amorce du moteur `scribus`, à la suite de `media.page.py`, `png.page.py` et `scribus.page.py`.
# Pourquoi : Scribus lance un script Python dans son propre interpréteur, sans fenêtre avec `-platform offscreen`, mais il
# sort à 0 après une exception et jette ce que le script imprime. L'amorce lui donne un domicile neuf, joue le script
# par l'enveloppe de `scribus.inside.py` et relit son code de sortie, sa sortie et ses erreurs. Le relevé des polices
# prend 13 s sur un poste qui en a 3 000 : il est gardé dans l'atelier d'un appel à l'autre, comme Scribus le garde dans
# le domicile de l'opérateur.
import os
import re
import shutil
import subprocess
import sys
import tempfile

program, inside, script = sys.argv[1:4]
# Ce que Scribus écrit à chaque démarrage et à chaque export, depuis son code C++ : jamais utile au modèle.
NOISE = re.compile(
    r"^(This plugin does not support |embed list:|subset list:|outline list:|pdf font \"|\"/Fo\d+\" uses method )")
scratch = tempfile.mkdtemp(prefix="lmm-scribus-")
home, out, err = os.path.join(scratch, "home"), os.path.join(scratch, "out.txt"), os.path.join(scratch, "err.txt")
os.mkdir(home)
os.mkdir(os.path.join(scratch, "run"), 0o700)
# Le relevé des polices que Scribus écrit dans son dossier de réglages et relit au démarrage suivant.
FONTS = os.path.join(".config", "scribus", "checkfonts150.xml")
kept = os.path.join(os.environ["LMM_WORK_DIR"], ".lmm-scribus")
cache = os.path.join(kept, "checkfonts150.xml")
if os.path.isfile(cache):
    os.makedirs(os.path.dirname(os.path.join(home, FONTS)))
    shutil.copyfile(cache, os.path.join(home, FONTS))
wrapper = os.path.join(scratch, "wrapper.py")
with open(wrapper, "w", encoding="utf-8") as handle:
    handle.write(inside + "\nplay(%r, %r, %r)\n" % (script, out, err))
environment = {key: value for key, value in os.environ.items()
               if key not in ("DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY")}
environment["HOME"] = home
environment["XDG_RUNTIME_DIR"] = os.path.join(scratch, "run")
try:
    done = subprocess.run(
        [program, "-platform", "offscreen", "-g", "-ns", "-l", "en", "-py", wrapper], env=environment,
        stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace",
    )

    def read(path):
        try:
            with open(path, encoding="utf-8", errors="replace") as handle:
                return handle.read()
        except FileNotFoundError:
            return None

    said, wrong = read(out), read(err)
    noise = "\n".join(line for line in done.stdout.splitlines() if line.strip() and not NOISE.match(line))
    scanned = os.path.join(home, FONTS)
    if not os.path.isfile(cache) and os.path.isfile(scanned):
        os.makedirs(kept, exist_ok=True)
        shutil.copyfile(scanned, hidden_path(cache))
        os.replace(hidden_path(cache), cache)
finally:
    shutil.rmtree(scratch, ignore_errors=True)
if said is None or wrong is None or done.returncode not in (0, 1):
    message = "Scribus ended with code %d before the script finished:\n%s" % (done.returncode, tail(noise))
    sys.stderr.write(message + "\n")
    sys.exit(1)
sys.stdout.write(said)
if noise:
    sys.stderr.write(noise + "\n")
sys.stderr.write(wrong)
sys.exit(done.returncode)
