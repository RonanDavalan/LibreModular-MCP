import re
import subprocess
import sys

# Pour un programme dont aucune ligne ne commence par un mot fixe suivi de la version : écrit ce
# mot puis le premier numéro que le programme donne.
label, program = sys.argv[1], sys.argv[2]
said = subprocess.run([program] + sys.argv[3:], capture_output=True, text=True, errors="replace")
found = re.search(r"\d+(?:\.\d+)+", said.stdout + said.stderr)
if said.returncode != 0 or found is None:
    sys.exit(1)
print(label, found.group())
