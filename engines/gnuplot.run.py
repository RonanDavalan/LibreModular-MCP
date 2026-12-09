# gnuplot.run.py — l'amorce du moteur `gnuplot` : lance gnuplot avec une sortie PNG préréglée.
# Pourquoi : un script de gnuplot n'écrit pas toujours sa sortie ; l'amorce lui en donne une dans le répertoire d'échange et ne garde que l'image réellement écrite.
import os
import subprocess
import sys

program, script = sys.argv[1], sys.argv[2]
shared = os.environ["LMM_SHARED_DIR"]
# Gnuplot crée le fichier de sortie dès `set output` : la sortie préréglée prend son nom après coup,
# pour qu'un script qui en choisit une autre ne laisse ni fichier vide ni image précédente écrasée.
PENDING = ".lmm-gnuplot.png"
preset = "; ".join(
    [
        "%s = system('printf %%s \"$%s\"')" % (name, name)
        for name in ("LMM_WORK_DIR", "LMM_SHARED_DIR")
    ]
    + [
        "set terminal pngcairo size 960,600",
        "set output LMM_SHARED_DIR.'/%s'" % PENDING,
    ]
)
code = subprocess.run([program, "-d", "-e", preset, script]).returncode
pending = os.path.join(shared, PENDING)
if os.path.isfile(pending):
    if os.path.getsize(pending) > 0:
        os.replace(pending, os.path.join(shared, "gnuplot.png"))
    else:
        os.remove(pending)
# Un signal se rend comme le fait un interpréteur de commandes, que le Hub relit.
sys.exit(code if code >= 0 else 128 - code)
