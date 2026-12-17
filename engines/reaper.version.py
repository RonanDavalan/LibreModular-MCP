# reaper.version.py — la version de REAPER : le programme n'a aucune option qui la dise, son journal des
# changements, posé à côté de lui, la porte en tête.
import os
import re
import sys

with open(os.path.join(os.path.dirname(sys.argv[1]), "whatsnew.txt"), encoding="utf-8", errors="replace") as notes:
    found = re.match(r"\ufeff?v(\d+(?:\.\d+)+)", notes.readline())
if found is None:
    sys.exit("whatsnew.txt does not start with a version")
print("REAPER", found.group(1))
