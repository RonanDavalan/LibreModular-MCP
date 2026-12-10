# asymptote.run.py — l'amorce du moteur `asymptote`, à la suite de `media.page.py` et `asymptote.page.py`.
# Pourquoi : la sortie PNG d'Asymptote est à 72 points par pouce, sa 3D réclame un écran, et il écrit ses fichiers
# de travail et ceux de LaTeX à côté de la sortie. L'amorce lui fait écrire un PDF dans l'atelier, la 3D en tracé
# vectoriel, en tire les PNG par Ghostscript dans le répertoire d'échange et retire les fichiers de travail.
import os
import re
import shutil
import subprocess
import sys

asy, ghostscript, script = sys.argv[1], sys.argv[2], sys.argv[3]
work = os.environ["LMM_WORK_DIR"]
directory = shared()
DPI = 288
WRAPPER = ".lmm-asymptote.asy"
SCRATCH = re.compile(r"asymptote_.*|texput\..*|asymptote(-\d+)?\.(pdf|png|svg|eps)\Z|\.lmm-asymptote\.asy\Z")


def sweep():
    for name in os.listdir(work):
        if SCRATCH.match(name) and os.path.isfile(os.path.join(work, name)):
            remove_if_there(os.path.join(work, name))


def literal(text):
    return '"%s"' % text.replace('"', '\\"')


def hand_over(source, name, noted=None):
    """Copie un fichier de l'atelier dans le répertoire d'échange sous un nom caché, puis le renomme."""
    path = os.path.join(directory, name)
    temporary = hidden_path(path)
    shutil.copyfile(source, temporary)
    publish(temporary, path, noted)


def rasterise(pdf):
    """Un PNG par page ; la première est notée en dernier, c'est elle que l'état relit."""
    pattern = os.path.join(directory.replace("%", "%%"), ".lmm-asymptote-page%d.png")
    done = subprocess.run(
        [ghostscript, "-q", "-dSAFER", "-dBATCH", "-dNOPAUSE", "-sDEVICE=png16m", "-r%d" % DPI,
         "-dTextAlphaBits=4", "-dGraphicsAlphaBits=4", "-sOutputFile=" + pattern, pdf],
        stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace",
    )
    if done.returncode != 0:
        sys.stderr.write("Ghostscript could not draw the PDF:\n" + tail(done.stdout + done.stderr) + "\n")
        sys.exit(1)
    pages = 0
    while os.path.isfile(pattern.replace("%%", "%") % (pages + 1)):
        pages += 1
    for number in range(pages, 0, -1):
        name = "asymptote.png" if pages == 1 else "asymptote-%d.png" % number
        publish(pattern.replace("%%", "%") % number, os.path.join(directory, name))


sweep()
wrapper = os.path.join(work, WRAPPER)
with open(wrapper, "w", encoding="utf-8") as out:
    out.write("string LMM_SHARED_DIR=%s;\nstring LMM_WORK_DIR=%s;\ninclude %s;\n"
              % (literal(directory), literal(work), literal(script)))
done = subprocess.run(
    [asy, "-noV", "-noprc", "-render=0", "-globalwrite", "-f", "pdf", "-o", "asymptote", wrapper],
    stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace",
)
sys.stdout.write(done.stdout.replace(script, "figure.asy"))
sys.stderr.write(done.stderr.replace(script, "figure.asy"))
if done.returncode != 0:
    # LaTeX dit son erreur sur la sortie standard, et Asymptote seulement « shipout failed ».
    lines = done.stdout.splitlines()
    for number, line in enumerate(lines):
        if line.startswith("! "):
            sys.stderr.write("LaTeX: " + "\n".join(lines[number:number + 4]) + "\n")
            break
    sweep()
    # Un signal se rend comme le fait un interpréteur de commandes, que le Hub relit.
    sys.exit(done.returncode if done.returncode > 0 else 128 - done.returncode)
pdf = os.path.join(work, "asymptote.pdf")
if os.path.isfile(pdf) and os.path.getsize(pdf) > 0:
    hand_over(pdf, "asymptote.pdf")
    rasterise(pdf)
# Un script qui choisit un autre format le trouve lui aussi dans le répertoire d'échange.
for extension in ("png", "svg", "eps"):
    chosen = os.path.join(work, "asymptote." + extension)
    if os.path.isfile(chosen) and os.path.getsize(chosen) > 0:
        hand_over(chosen, "asymptote." + extension)
sweep()
