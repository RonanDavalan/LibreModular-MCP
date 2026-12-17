# latex.run.py — l'amorce du moteur `latex`, à la suite de `media.page.py`, `png.page.py` et `latex.page.py`.
# Pourquoi : un document LaTeX est un programme qui lit, écrit et lance des commandes. L'amorce compose avec pdfTeX
# seul, sans commande de l'interpréteur (`-no-shell-escape`) ni fabrication de police ou de métrique par un
# programme (`-no-mktex`), refait les passes que LaTeX demande, cite la première erreur du journal au modèle (le
# programme sort à 1 et sa sortie n'en dit que le début), donne au document le répertoire d'échange sous le nom
# `shared/` et une commande pour écrire sur la sortie standard. `latexmk` n'est pas lancé : il exécute le fichier
# `latexmkrc` du dossier courant, un programme que le document aurait écrit.
import os
import re
import shutil
import signal
import subprocess
import sys

pdftex, ghostscript, script = sys.argv[1], sys.argv[2], sys.argv[3]
work = os.environ["LMM_WORK_DIR"]
directory = shared()
JOB = "document"
WRAPPER = "lmm-wrapper.tex"
PRINTED = "lmm-print.txt"
LINK = "shared"
MOST_PASSES = 4
MOST_PAGES = 30
DPI = 144
LARGEST_FILE = 256 * 1024 * 1024
SCRATCH = re.compile(r"document\.(aux|log|out|toc|lof|lot|nav|snm|vrb|bbl|blg|idx|ind|ilg|xwm|fls|pdf)\Z|"
                     r"lmm-wrapper\.tex\Z|lmm-print\.txt\Z")
RERUN = re.compile(r"Rerun to get|Label\(s\) may have changed|Please \(re\)run|Rerun LaTeX|Please rerun")
# Ce qu'un modèle doit savoir de plus quand le journal dit cela.
HINTS = (
    (re.compile(r"File `[^']+' not found"),
     "That file is not installed on this computer: only the files of the installed TeX Live packages can be used, "
     "and the operator installs a package."),
    (re.compile(r"(?i)shell[- ]escape|\\write18|unavailable or disabled"),
     "A shell escape is never enabled: use a package that does not need one."),
    (re.compile(r"LuaLaTeX|LuaTeX|XeLaTeX|XeTeX"),
     "Only pdfTeX composes: a package that needs LuaLaTeX or XeLaTeX cannot be used."),
    (re.compile(r"not loadable: Metric"),
     "TeX Live has no such font and none is ever made: choose a font of an installed package."),
)


def sweep():
    for name in os.listdir(work):
        path = os.path.join(work, name)
        if SCRATCH.match(name) and os.path.isfile(path):
            remove_if_there(path)
    if os.path.islink(os.path.join(work, LINK)):
        remove_if_there(os.path.join(work, LINK))


def clean(text):
    return text.replace(os.path.basename(script), "document.tex").replace(work + "/", "")


def read(path):
    try:
        with open(path, encoding="utf-8", errors="replace") as handle:
            return handle.read()
    except FileNotFoundError:
        return ""


def first_error(log):
    """Le premier bloc d'erreur du journal, avec ce qui le précède quand TeX l'annonce, et ce que le modèle doit savoir."""
    lines = log.splitlines()
    for number, line in enumerate(lines):
        if not re.match(r"(! |[^\s:]+:\d+: )", line) or "==> Fatal error" in line:
            continue
        start = number
        for back in range(max(0, number - 3), number):
            if lines[back].startswith(("Runaway", "! Paragraph ended", "Incomplete")):
                start = back
                break
        block = []
        for follow in lines[start:start + 16]:
            if follow.startswith(("Here is how much", "Transcript written")):
                break
            block.append(follow.rstrip())
        text = "\n".join(block).strip()
        for pattern, hint in HINTS:
            if pattern.search(text):
                text += "\n" + hint
                break
        return clean(text)
    return clean(tail(log))


def warnings_of(log):
    """Les avertissements d'une composition qui a réussi : de quoi corriger sans relire le journal."""
    found = re.findall(r"^(?:LaTeX Warning: .*|Package \S+ Warning: .*|Missing character: .*|"
                       r"(?:Over|Under)full \\[hv]box .*)$", log, re.M)
    return [clean(line.strip()) for line in found][:MOST_WARNINGS]


def count(pattern, log):
    return len(re.findall(pattern, log, re.M))


def hand_over(source, name, noted=None):
    """Copie un fichier de l'atelier dans le répertoire d'échange sous un nom caché, puis le renomme."""
    path = os.path.join(directory, name)
    temporary = hidden_path(path)
    shutil.copyfile(source, temporary)
    publish(temporary, path, noted)


def rasterise(pdf):
    """Un PNG par page, les premières seulement ; une seule page donne `latex.png`."""
    pattern = os.path.join(directory.replace("%", "%%"), ".lmm-latex-page%d.png")
    done = subprocess.run(
        [ghostscript, "-q", "-dSAFER", "-dBATCH", "-dNOPAUSE", "-sDEVICE=png16m", "-r%d" % DPI,
         "-dTextAlphaBits=4", "-dGraphicsAlphaBits=4", "-dLastPage=%d" % MOST_PAGES,
         "-sOutputFile=" + pattern, pdf],
        stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace",
    )
    if done.returncode != 0:
        sys.stderr.write("Ghostscript could not draw the PDF:\n" + tail(done.stdout + done.stderr) + "\n")
        sys.exit(1)
    pages = 0
    while os.path.isfile(pattern.replace("%%", "%") % (pages + 1)):
        pages += 1
    for old in os.listdir(directory):
        if re.fullmatch(r"latex(-\d+)?\.png", old):
            remove_if_there(os.path.join(directory, old))
    for number in range(pages, 0, -1):
        name = "latex.png" if pages == 1 else "latex-%d.png" % number
        publish(pattern.replace("%%", "%") % number, os.path.join(directory, name))


def refuse(message):
    sys.stderr.write(message + "\n")
    sys.exit(1)


def say_what_was_printed():
    sys.stdout.write(read(os.path.join(work, PRINTED)))


cap(resource.RLIMIT_FSIZE, LARGEST_FILE)
sweep()
if directory != work and not os.path.isdir(directory):
    refuse("The exchange directory %s does not exist." % directory)
if os.path.lexists(os.path.join(work, LINK)):
    refuse("A file named %s is in the work directory: the exchange directory is given that name." % LINK)
os.symlink(directory, os.path.join(work, LINK))
with open(os.path.join(work, WRAPPER), "w", encoding="utf-8") as out:
    out.write("\\pdfobjcompresslevel=0\n"
              "\\newwrite\\lmmprintfile\n\\immediate\\openout\\lmmprintfile=%s\n"
              "\\newcommand*\\LMMprint[1]{\\immediate\\write\\lmmprintfile{#1}}\n"
              "\\input{%s}\n" % (PRINTED, os.path.basename(script)))
environment = {"HOME": os.environ.get("HOME", work), "PATH": "/usr/bin:/bin", "LC_ALL": "C.UTF-8"}
for key, value in os.environ.items():
    if key in ("openout_any", "max_print_line"):
        environment[key] = value
command = [pdftex, "-no-shell-escape", "-no-mktex=tfm", "-no-mktex=pk", "-no-mktex=tex", "-halt-on-error",
           "-interaction=nonstopmode", "-file-line-error", "-jobname=" + JOB, WRAPPER]
passes = 0
while True:
    passes += 1
    done = subprocess.run(command, cwd=work, env=environment, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                          stderr=subprocess.PIPE, text=True, errors="replace")
    log = read(os.path.join(work, JOB + ".log"))
    if done.returncode != 0:
        say_what_was_printed()
        if done.returncode < 0:
            sys.stderr.write("pdfTeX was ended by %s (pass %d).\n" % (signal.Signals(-done.returncode).name, passes))
        else:
            sys.stderr.write("pdfTeX could not compose the document (pass %d):\n%s\n" % (passes, first_error(log)))
        if done.stderr.strip():
            sys.stderr.write(clean(tail(done.stderr)) + "\n")
        sweep()
        # Un signal se rend comme le fait un interpréteur de commandes, que le Hub relit.
        sys.exit(done.returncode if done.returncode > 0 else 128 - done.returncode)
    if passes >= MOST_PASSES or not RERUN.search(log):
        break
say_what_was_printed()
pdf = os.path.join(work, JOB + ".pdf")
if not os.path.isfile(pdf) or os.path.getsize(pdf) == 0:
    sweep()
    refuse("pdfTeX wrote no page: the document puts nothing on a page.")
pages = re.search(r"Output written on \S+ \((\d+) pages?", log)
noted = {"pages": int(pages.group(1)) if pages else None, "passes": passes, "warnings": warnings_of(log)}
counts = {"overfull": count(r"^Overfull \\[hv]box", log), "underfull": count(r"^Underfull \\[hv]box", log),
          "undefined": count(r"^LaTeX Warning: (?:Reference|Citation) .* undefined", log)}
rasterise(pdf)
hand_over(os.path.join(work, JOB + ".log"), "latex.log")
hand_over(pdf, "latex.pdf", noted)
if noted["warnings"]:
    summary = ", ".join("%d %s" % (n, k) for k, n in counts.items() if n)
    sys.stderr.write("Composed in %d pass%s with warnings%s:\n%s\n" % (
        passes, "" if passes == 1 else "es", " (%s)" % summary if summary else "", "\n".join(noted["warnings"])))
sweep()
