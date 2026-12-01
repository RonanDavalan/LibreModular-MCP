# Module Inkscape

**Statut : essayé dans Inkscape 1.4 (paquet Debian 13), piloté par le Hub via MCP sur stdio.**
Avec `/usr/bin/python3` (3.13.5) et `/usr/share/inkscape/extensions` sur `PYTHONPATH`, l'exemple ci-dessous a tourné et
rendu `{"layers": ["Layer 1", "Notes"]}` en 141 ms ; `get_state` a ensuite listé les deux calques et une capture PNG
(RGBA, mode 600) ; un script qui a levé une exception a rendu sa trace d'erreur avec la bonne ligne ; un second script a
retrouvé le document tel que le premier l'avait laissé. Un défaut est apparu lors de cet essai et il est corrigé : `import inkex`
importe numpy, et sur une machine à nombreux cœurs sa bibliothèque BLAS lançait un fil d'exécution par cœur, qui ne
finissait jamais de démarrer sous la limite de 2 Gio d'espace d'adressage (l'appel se terminait en `timeout` après 30 s).
Le module définit désormais `OPENBLAS_NUM_THREADS=1` et `OMP_NUM_THREADS=1`.

Sous Linux chaque processus de ce module tourne dans un bac à sable. Essayé sous Debian 13 avec bubblewrap
0.12.0 : la capture d'un document à deux polices est identique octet pour octet à celle que le même Inkscape fait
hors du bac ; les 157 extensions du système sont listées, `inkex` s'importe depuis le système, une extension du
système et la commande `inkscape` tournent depuis un script ; polices, extensions et modules Python du répertoire
personnel n'apparaissent que si leur répertoire est déclaré.

## Ce que fait le module

Le Hub joint Inkscape en mode `cli` : il n'y a ni pont ni processus de longue durée. Chaque `execute_script` lance un
processus Python qui exécute le script puis s'achève ; chaque `get_state` lance un processus Python qui lit le document de
travail, puis exécute `inkscape` une fois pour exporter une capture. Sous Linux chacun de ces processus tourne dans un bac à sable (voir
*Le bac à sable*).

Le document de travail est `current.svg`, dans le répertoire de travail privé que le Hub réserve à Inkscape,
Pour un client seul, c'est `<runtime>/libremodular-mcp/work/inkscape/` ; quand plusieurs clients tournent à la fois,
chacun a le sien, sous `<runtime>/libremodular-mcp/workspaces/<name>/work/inkscape/` (voir *Plusieurs clients à la fois*
dans le README). Le premier script le crée, privé (mode 600), sous la forme d'un SVG vide avec
un calque nommé `Layer 1`. Chaque script part de ce fichier tel que le script précédent l'a laissé : rien d'autre ne
persiste d'un script à l'autre. Si `current.svg` est un lien symbolique, appartient à un autre utilisateur ou est accessible au groupe ou aux autres, le Hub refuse de l'utiliser et répond `unavailable`.

## Configuration

```toml
[apps.inkscape]
enabled = true
mode = "cli"
```

```toml
[security]
read_roots = ["/home/alice/drawings"]
extra_write_roots = ["/home/alice/exports"]
```

Les deux listes sont vides par défaut et ouvrent des répertoires au script ; à adapter : les chemins sont les vôtres.

Il n'y a pas de port. Les programmes que le module lance sont déterminés au démarrage du Hub, et ni un script ni la
configuration ne peuvent les changer :

| Programme | Chemin |
|---|---|
| Interpréteur Python | `/usr/bin/python3` |
| Extensions d'Inkscape, placées sur `PYTHONPATH` pour que `import inkex` fonctionne | `/usr/share/inkscape/extensions` |
| Inkscape, pour sa version et pour les captures | `/usr/bin/inkscape` |
| bubblewrap, qui construit le bac à sable (version 0.8 ou plus récente) | `/usr/bin/bwrap` |

Sur une Debian 13 vierge, le paquet `inkscape` n'installe pas `python3-tinycss2`, dont `import inkex` a besoin : installez les deux par `sudo apt install inkscape python3-tinycss2`. Sans lui, un script qui importe `inkex` se termine par `ModuleNotFoundError: No module named 'tinycss2'`.

## Ce que voit un script

Le script est écrit dans un fichier privé du répertoire de travail, jamais passé sur la ligne de commande, et supprimé
quand le processus s'est achevé. La commande est une liste d'arguments, sans shell : `python3 -c <fixed bootstrap> <script file> <limits>`.
Le programme d'amorçage applique les limites ci-dessous, puis compile le script sous le nom `<libremodular>` : les numéros
de ligne d'une trace d'erreur sont donc ceux du script.

Le processus démarre dans le répertoire de travail, dans le bac à sable, avec exactement cet environnement et
rien d'autre venant du Hub (en particulier jamais le jeton) :

| Variable | Valeur |
|---|---|
| `PATH`, `HOME`, `LANG`, `LC_ALL` | Les valeurs du Hub, quand le Hub les a ; `HOME` est un répertoire vide à ce chemin |
| `PYTHONPATH` | `/usr/share/inkscape/extensions` |
| `LMM_DOCUMENT` | Le chemin de `current.svg` |
| `LMM_WORK_DIR` | Le répertoire de travail |
| `LMM_SHARED_DIR` | Le répertoire commun aux applications d'un même client, pour passer un fichier de l'une à l'autre |
| `OPENBLAS_NUM_THREADS`, `OMP_NUM_THREADS` | `1` : numpy, que `inkex` importe, lancerait sinon un fil d'exécution par cœur |

Les fichiers que le script crée suivent le masque de création du Hub, `077` : ils sont privés. Un script qui remplace
`current.svg` par un nouveau fichier laisse donc un fichier privé que le script suivant peut utiliser ; celui qui écrit un
fichier lisible par d'autres oblige le Hub à le refuser.

## Le bac à sable

[bubblewrap](https://github.com/containers/bubblewrap) construit un espace de noms où seuls ceux-ci existent ;
Landlock (quand le noyau l'a) et un filtre des appels système sont ajoutés à l'intérieur.

| Contenu | Script | État et capture |
|---|---|---|
| `/usr`, la configuration et le cache des polices, quelques fichiers de `/etc` | Lecture | Lecture |
| Le répertoire de travail | Lecture et écriture | Lecture et écriture |
| Le répertoire d'échange | Lecture et écriture | Lecture |
| `read_roots` | Lecture | Lecture |
| `extra_write_roots` | Lecture et écriture | Lecture |
| Le répertoire personnel et `/tmp` | Vides, en mémoire, 256 Mio chacun | Les mêmes |
| Le jeton, la configuration et le journal d'audit | Rien, même sous un répertoire déclaré | Rien |
| Le réseau et les prises locales | Rien | Rien |

La capture reçoit aussi le seul fichier qu'elle écrit. Rien d'autre n'existe : un fichier de votre répertoire personnel,
vos polices (`~/.local/share/fonts`), vos extensions d'Inkscape (`~/.config/inkscape/extensions`) et les paquets Python
de `~/.local` sont invisibles tant que leur répertoire n'est pas déclaré ; les extensions de votre répertoire personnel
sont importables une fois déclarées, mais le Hub ne les ajoute pas à `PYTHONPATH`. La racine elle-même et les systèmes de fichiers
du noyau (`/proc`, `/sys`, `/dev`) ne sont jamais montés, même déclarés. Les préférences de votre Inkscape ne
sont pas lues. Un fichier monté garde son chemin réel.

Le garde-fou de script du Hub ne s'applique pas à un script en bac à sable : le journal d'audit écrit
`"guard": "isolated"`.

Si le bac ne peut pas être monté (`bwrap` absent ou plus ancien que 0.8, espaces de noms utilisateur interdits par la
distribution ou un conteneur, Hub lancé par `root`, ou répertoire d'écriture déclaré qui contient un lien symbolique
sur le chemin d'un autre répertoire déclaré ou de la configuration du Hub), la réponse est `unavailable` avec la raison et rien ne s'exécute. Aucun
réglage ne lance Inkscape hors du bac.

Sous Windows, qui n'a pas ce bac, rien de cela ne s'applique : Inkscape tourne avec les droits de l'utilisateur, sous
les limites d'un objet de tâche, et le garde-fou de script s'applique.

## Résultat et erreurs

- La réponse liste dans `artifacts` les fichiers que l'appel a créés ou changés dans les répertoires de travail
  et d'échange, le document de travail compris, chacun avec `path`, `size` et `type`.
- Pour rendre une valeur, un script affiche `LMM_RESULT: ` suivi d'un JSON, en **dernière ligne** de sa sortie standard.
  Le Hub retire cette ligne de `stdout` et rend la valeur comme `result`. Sans cette ligne, ou quand son JSON est invalide
  (la ligne reste alors dans `stdout`), `result` vaut `null`. Si la sortie dépasse `max_output_bytes`, la fin de la sortie
  est perdue, et la ligne de résultat avec elle ; la réponse porte `"truncated": true`.
- Quand le script lève une exception (`SystemExit` comprise), le programme d'amorçage écrit `LMM_ERROR: ` suivi de
  `{"type", "message", "traceback"}` en dernière ligne de l'erreur standard. Le Hub retire cette ligne de `stderr` et la
  rend comme `error`, avec la trace d'erreur de Python.
- Un processus qui s'achève avec un code non nul, ou par un signal, sans cette ligne (tué par une limite, par exemple)
  donne `error.type` égal à `ProcessError` et un message qui porte le code de sortie ou le signal ; il n'y a pas de trace
  d'erreur.

## Limites

| Limite | Valeur |
|---|---|
| Durée réelle | `default_timeout_s` du Hub (30 s par défaut). Une fois écoulée, tous les processus du bac, enfants compris, sont tués par `SIGKILL`, et la réponse est `timeout`. Un travail en arrière-plan dure au plus `background_timeout_s` (3 600 s par défaut). |
| `RLIMIT_CPU` | Le même nombre de secondes ; pour un travail en arrière-plan, ses secondes multipliées par le nombre de processeurs |
| `RLIMIT_AS` (espace d'adressage) | 2 Gio : une allocation plus grande échoue avec `MemoryError` ou met fin au processus |
| `RLIMIT_NOFILE` | 256 fichiers ouverts |
| `RLIMIT_CORE` | 0 : aucun vidage mémoire |
| Processus et fils d'exécution à la fois | 256 (Inkscape 1.4 a employé jusqu'à 38 fils pour exporter sur 32 processeurs) |
| Sortie | `max_output_bytes` par flux ; le reste est lu puis abandonné, si bien que le processus ne reste jamais bloqué sur un tube plein |

La capture que prend `get_state` rend le document sous les mêmes limites d'espace d'adressage, de fichiers ouverts
et de vidage mémoire, et s'arrête au bout de 30 secondes.

Quand un processus s'achève, tout ce qui tourne encore dans son bac est tué avec lui, un processus qui a quitté son groupe (avec `setsid`, par exemple) compris, et de même quand le Hub meurt. Un seul script tourne à la fois : une seconde requête
pendant ce temps reçoit `busy`.

## État

`get_state("inkscape")` lit `current.svg` dans un processus Python lancé avec le même environnement et les mêmes limites,
et rend, sous `state` :

| Clé | Contenu |
|---|---|
| `width`, `height` | Les attributs de l'élément racine, tels qu'ils sont écrits (par exemple `210mm`), ou `null` |
| `element_count` | Le nombre d'éléments, racine comprise |
| `layers` | Chaque élément `g` dont `inkscape:groupmode` vaut `layer`, à toute profondeur : `id`, `label` (`inkscape:label`) |

Tant que `current.svg` n'existe pas, `state` vaut `{}` et un avertissement dit que le document n'existe pas encore ;
consulter l'état ne le crée jamais. Un `current.svg` qui existe est lu, qu'un script ait tourné ou non depuis le démarrage du
Hub : un document laissé par une exécution antérieure du Hub est donc décrit. Un document qui déclare des entités est
refusé : `state` vaut `{}` et un avertissement le dit. Rien dans le document n'est résolu ni récupéré, et un `DOCTYPE` sans
déclaration d'entité est lu sans que sa DTD soit récupérée. Le Hub lui-même n'analyse aucun XML.

Les noms de calques sont du contenu du document : ils sont rendus tels quels et ne sont jamais interprétés, quoi qu'ils
disent. Un calque créé avec `inkex.Layer.new` n'a pas de `id` tant que le script n'en définit pas un, et il est listé avec
`id: null`.

La réponse de `get_state("inkscape")` porte aussi `usage`, une note sur la façon d'écrire ses scripts, et
`files`, les derniers fichiers des répertoires de travail et d'échange.

## Capture

`inkscape --export-type=png --export-filename=<path chosen by the Hub> current.svg`, avec le même environnement, dans
le même genre de bac, et 30 secondes pour s'achever, sous les limites des scripts. Une image à laquelle le document
renvoie n'est dessinée que si son répertoire est visible dans le bac. Si Inkscape est absent ou échoue, `screenshot`
vaut `null` et un avertissement en donne la raison. Le
Hub vérifie ensuite le fichier avant d'en rendre le chemin.

## Connexion et version

`get_state("hub")` montre Inkscape comme connecté quand `/usr/bin/python3` existe et que `inkscape --version` répond en
moins de 5 secondes ; la version est le mot qui suit `Inkscape` dans cette réponse (par exemple `1.2.2`). Le module ne
garde aucun processus : le libérer ne fait rien, et une fenêtre Inkscape que l'opérateur a ouverte n'est jamais touchée.

## Exemple

Un script qui ajoute un calque contenant un rectangle par `inkex`, enregistre le document et rend les noms des calques.
Exécuté tel quel sur un document neuf, il rend `{"layers": ["Layer 1", "Notes"]}`.

```python
import json
import os

import inkex

document = inkex.load_svg(os.environ["LMM_DOCUMENT"])
svg = document.getroot()
layer = svg.add(inkex.Layer.new("Notes"))
layer.add(inkex.Rectangle.new(10, 10, 80, 40))
document.write(os.environ["LMM_DOCUMENT"])
labels = [node.label for node in svg.descendants().filter(inkex.Layer)]
print("LMM_RESULT: " + json.dumps({"layers": labels}))
```

## `inkex` 1.4 : pièges qui ne lèvent aucune erreur

Observé dans Inkscape 1.4.

- `inkex.Circle.new(a, b)` et `inkex.Ellipse.new(a, b)` prennent deux arguments, et le second n'est pas le centre :
  `inkex.Circle.new(64, 64)` donne `cx="64.0" cy="0.0" r="64.0"`, un cercle collé au bord supérieur du document. Un
  troisième argument lève une `TypeError`. Créez l'élément, puis définissez `cx` et `cy` explicitement.
- `inkex.Path` n'a aucune méthode de segment (`M`, `L`, `C`, `Z`, `moveTo`, `lineTo`). Définissez plutôt l'attribut `d` d'un
  élément `path`, par exemple avec `lxml.etree.SubElement` et `.set("d", ...)`.
- Le document est conservé d'un script à l'autre : ce qu'un script a ajouté est encore là pour le suivant. Un script qui
  reconstruit tout le dessin commence par retirer les enfants de la racine (`for child in list(svg): svg.remove(child)`).

## Limites de la protection

- Le bac borne ce qu'un script atteint, pas ce qu'il fait de ce qu'il atteint : un script peut écraser ou supprimer
  tout ce qui est dans un répertoire d'`extra_write_roots`.
- Les limites sont par processus : ni la mémoire de tous les processus ensemble, ni le disque qu'un script remplit dans
  un répertoire où il peut écrire.
- Sous Windows un script s'exécute avec les droits de l'utilisateur ; le garde-fou y est un filet de sécurité contre les
  accidents, pas un bac à sable.
