import re
import subprocess
import sys

# Piper n'a pas d'option de version : la version est celle du paquet Python `piper-tts`, lue par
# l'interpréteur que l'exécutable nomme sur sa première ligne.
with open(sys.argv[1], "rb") as handle:
    first = handle.readline().decode("utf-8", "replace").strip()
if not first.startswith("#!"):
    sys.exit(1)
interpreter = first[2:].split()[0]
said = subprocess.run(
    [interpreter, "-I", "-c", "import importlib.metadata as m; print(m.version('piper-tts'))"],
    capture_output=True, text=True, errors="replace")
found = re.search(r"\d+(?:\.\d+)+", said.stdout)
if said.returncode != 0 or found is None:
    sys.exit(1)
print("Piper", found.group())
