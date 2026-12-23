# Module Blender

**Statut : essayé dans Blender 4.3.2 (paquet Debian 13), des deux façons de le démarrer.** Le pont a été écrit d'après
l'API Python publique de Blender (`bpy`). Il a tourné dans Blender 4.3.2 démarré sans son interface
(`blender --background --python <boot file>`, le fichier de démarrage exécutant le pont puis lui confiant le fil
principal, voir « Démarrage du pont ») et avec son interface sur un affichage X virtuel
(`xvfb-run blender --python <bridge file>`), le Hub le pilotant par MCP sur stdio. Dans les deux cas,
`get_state("hub")` a listé `blender` comme connecté en version `4.3.2` ; `get_state("blender")` a rendu la scène par
défaut (`Cube`, `Light`, `Camera`, images d'animation 1 à 250, moteur `BLENDER_EEVEE_NEXT`, `Cube` sélectionné) ;
l'exemple ci-dessous a rendu `{"object": "Generated triangle", "objects": 4}`, après quoi la liste des objets comptait
quatre entrées ; un script qui a levé une exception a rendu sa trace d'erreur avec la bonne ligne ; un script qui a
construit un cube et l'a rendu en 128 par 128 avec `bpy.ops.render.render` a rendu `ok` et écrit le PNG (0,7 s sans
interface, 27 s avec l'interface sur un affichage virtuel, où EEVEE calcule le rendu par logiciel). Un appel qui ne fait
que lire ou modifier la scène a pris 1 ms sans interface et environ 70 ms avec elle (le minuteur regarde toutes les
50 ms). N'ont pas fait partie de ces essais : un pont démarré depuis la console de l'espace de travail *Scripting*
d'une interface ouverte par l'opérateur, et une session sans affichage avec l'interface.

## Ce que fait le module

Le Hub joint Blender en mode `tcp`. Un pont tourne dans le Python de Blender, n'écoute que sur `127.0.0.1` et exécute
les scripts que le Hub envoie :

- `execute_script` exécute dans Blender un script Python complet et rend ce qu'il a affiché, la valeur de sa variable
  `result` et, s'il a échoué, la trace d'erreur de Python.
- `get_state` rend la scène active, ses objets, les objets sélectionnés, les images de début et de fin de l'animation et
  le moteur de rendu, avec un rendu de la scène pour capture (voir « Capture »).

Le pont est le fichier généré `bridges/generated/blender_bridge.py` : le cœur commun (`bridges/_core.py`) suivi de
l'adaptateur Blender (`bridges/adapters/blender.py`), assemblés par `python3 scripts/build_bridges.py`. Il n'emploie que
la bibliothèque standard de Python et se charge avec Python 3.9 ou plus récent. Il ne détient aucun jeton : il lit le
fichier de jeton au démarrage.

Le paquet installe le même fichier sous `/usr/share/libremodular-mcp/bridges/blender_bridge.py`. Les commandes ci-dessous nomment le fichier du pont d'un clone, puis celui du paquet.

## Démarrage du pont

Le pont ne démarre jamais seul : l'opérateur le démarre à la main, à chaque fois.

1. Créez le jeton une fois, s'il n'existe pas encore :

   ```sh
   libremodular-mcp init
   ```

2. Activez Blender dans la configuration du Hub, `~/.config/libremodular-mcp/config.toml` :

   ```toml
   [apps.blender]
   enabled = true
   mode = "tcp"
   port = 9303
   ```

3. Démarrez Blender avec le pont. Pour se connecter, le pont lit deux variables d'environnement :

   | Variable | Valeur par défaut |
   |---|---|
   | `LIBREMODULAR_BRIDGE_PORT` | `9303` |
   | `LIBREMODULAR_TOKEN_PATH` | `$XDG_CONFIG_HOME/libremodular-mcp/token`, ou `~/.config/libremodular-mcp/token` quand `XDG_CONFIG_HOME` n'est pas définie ou n'est pas un chemin absolu |

   Avec les valeurs par défaut de `init` et de la configuration ci-dessus, il n'y a rien à définir. Faites exécuter le
   fichier par Blender au démarrage, avec son interface :

   ```sh
   LIBREMODULAR_BRIDGE_PORT=9303 \
   LIBREMODULAR_TOKEN_PATH=/home/alice/.config/libremodular-mcp/token \
   blender --python /home/alice/LibreModular-MCP/bridges/generated/blender_bridge.py
   ```

   Depuis le paquet installé :

   ```sh
   LIBREMODULAR_BRIDGE_PORT=9303 \
   LIBREMODULAR_TOKEN_PATH=/home/alice/.config/libremodular-mcp/token \
   blender --python /usr/share/libremodular-mcp/bridges/blender_bridge.py
   ```

   ou, dans un Blender déjà ouvert, exécutez-le depuis la console Python de l'espace de travail *Scripting* :

   ```python
   exec(open("/home/alice/LibreModular-MCP/bridges/generated/blender_bridge.py", encoding="utf-8").read())
   ```

   Depuis le paquet installé :

   ```python
   exec(open("/usr/share/libremodular-mcp/bridges/blender_bridge.py", encoding="utf-8").read())
   ```

   Les variables peuvent aussi être définies dans cette console, avant la ligne ci-dessus, par `os.environ` : le pont les
   lit quand son fichier s'exécute.

4. Le pont écrit une ligne sur le flux d'erreur de Blender (le terminal depuis lequel Blender a été lancé) et, quand la
   console redirige ce flux, dans la console :

   ```text
   LMM bridge listening on 127.0.0.1:9303
   ```

   Le pont refuse de démarrer si le fichier de jeton est un lien symbolique, appartient à un autre utilisateur, est lisible
   ou modifiable par le groupe ou par les autres, n'est pas un fichier ordinaire, ou ne contient pas un jeton créé par
   `libremodular-mcp init`. Pour l'arrêter, exécutez `stop()` dans la console où le fichier a été exécuté, ou quittez
   Blender.

Démarré sans interface (`blender --background --python ...`), Blender quitte dès que le fichier a fini de s'exécuter, ce
qui met fin au pont. Pour le garder en vie, exécutez le fichier du pont depuis un fichier de démarrage qui donne ensuite le
fil principal au pont en appelant `serve_main_thread()` :

```python
import runpy

runpy.run_path("/home/alice/LibreModular-MCP/bridges/generated/blender_bridge.py")[
    "serve_main_thread"
]()
```

Depuis le paquet installé :

```python
import runpy

runpy.run_path("/usr/share/libremodular-mcp/bridges/blender_bridge.py")[
    "serve_main_thread"
]()
```

`serve_main_thread()` rend la main quand le pont s'arrête (`stop()`), au bout de `seconds` si vous passez
`serve_main_thread(seconds=600)`, ou sur Ctrl+C ; Blender quitte alors. Dans ce mode aucun minuteur ne tourne : c'est cet
appel qui exécute les scripts, dans le fil principal, comme le fait la ligne de commande de Blender elle-même. Un fichier
de démarrage qui attend au lieu de l'appeler garde le pont en vie mais exécute les scripts dans le fil réseau du pont, où
`bpy.ops.render.render` peut se bloquer (voir « Rendu »).

Pour vérifier la connexion du côté du modèle, appelez `get_state` avec la cible `hub` : Blender y figure avec
`connected: true` et la version que Blender a indiquée.

## Mise à jour du pont

Blender exécute le pont qu'il a chargé quand vous l'avez démarré : mettre à jour le clone ou le paquet ne change pas un pont
en cours. `get_state` sur `hub` montre `bridge_version` ; le pont décrit ici est en version `2`. Le Hub pilote encore un
pont de version `1`, mais pendant que ce pont sert un client, un autre reçoit `unavailable` au lieu de `busy`, et ses
scripts ne reçoivent pas `LMM_SHARED_DIR`. Après une mise à jour :

1. Quittez Blender, ce qui arrête le pont en cours.
2. Si vous avez copié `blender_bridge.py` ailleurs, remplacez la copie par le nouveau fichier. Un clone le tient dans
   `bridges/generated/`, un paquet l'installe dans `/usr/share/libremodular-mcp/bridges/`.
3. Démarrez Blender et le pont de nouveau, comme dans « Démarrage du pont ».
4. Appelez `get_state` sur `hub` et vérifiez que `bridge_version` vaut `2`.

## Ce que voit un script

Chaque script s'exécute dans un espace de noms neuf qui contient :

| Nom | Ce que c'est |
|---|---|
| `bpy` | Le module Python de Blender |
| `LMM_WORK_DIR` | Le répertoire privé que le Hub a préparé pour les fichiers de cette application |
| `LMM_SHARED_DIR` | Le répertoire commun aux applications d'un même client, pour passer un fichier de l'une à l'autre |

- Le script est compilé sous le nom `<libremodular>` : les numéros de ligne d'une trace d'erreur sont ceux du script.
- Tout ce que le script affiche revient dans `stdout` et `stderr`. Pour renvoyer une valeur, affectez à `result` une
  valeur que JSON sait représenter ; toute autre valeur donne `null`, avec un avertissement ajouté à `stderr`.
- Les fichiers créés pendant l'exécution du script sont privés (masque de création `077`).
- `bpy` doit être employé depuis le fil principal de Blender. Quand le fichier du pont s'exécute dans le fil principal de
  Blender avec l'interface, l'adaptateur y enregistre un minuteur persistant (`bpy.app.timers.register`), qui cherche
  toutes les 50 millisecondes les scripts en file d'attente et les exécute ; le fil de connexion attend le résultat. En
  mode arrière-plan, les scripts s'exécutent dans le fil principal tant qu'il est dans `serve_main_thread()` (voir
  « Démarrage du pont »). Dans les autres cas (le paquet `bpy` autonome, un pont démarré depuis un autre fil, ou un fichier
  de démarrage qui n'appelle jamais `serve_main_thread()`), rien n'exécuterait jamais un script en file d'attente : les
  scripts sont donc appelés directement dans le fil du pont. Les deux chemins ont tourné dans Blender 4.3.2 (voir le
  statut ci-dessus).
- Un script qui ne rend jamais la main bloque le fil principal de Blender ; le Hub répond `timeout`, puis `busy` jusqu'à
  la fin du script, et n'envoie aucun second script entre-temps.
- Les opérateurs (`bpy.ops`) dépendent du contexte où ils s'exécutent ; depuis un minuteur, il n'y a pas de zone active.
  `bpy.ops.mesh.primitive_cube_add` et `bpy.ops.render.render` ont tourné en mode arrière-plan (voir « Rendu ») ;
  `bpy.ops.render.render` a aussi tourné avec l'interface sur un affichage virtuel. Tout autre opérateur est non essayé : l'API de données (`bpy.data`) ne dépend pas du contexte.
- Sans interface, `bpy.context.object` a levé `AttributeError` dans un script (Blender 4.3.2) : lisez
  `bpy.context.view_layer.objects.active`.

## Version

`app_version` est le premier mot de `bpy.app.version_string`, par exemple `4.3.2` ; une version à support long nommée
`4.2.3 LTS` se lit `4.2.3`. Sans `bpy`, elle vaut `unknown`.

## État

`get_state("blender")` rend, sous `state` :

| Clé | Contenu |
|---|---|
| `scene` | Le nom de la scène active (`bpy.context.scene`), ou `null` s'il n'y en a pas |
| `objects` | Chaque objet de la scène : `name`, `type` (par exemple `MESH`, `CAMERA`, `LIGHT`) |
| `selected_objects` | Les noms des objets sélectionnés ; un objet hors du calque de vue actif compte comme non sélectionné |
| `frame_range` | Les images d'animation `start` et `end` de la scène, ou `null` sans scène |
| `render_engine` | Le moteur de rendu de la scène, par exemple `CYCLES`, ou `null` sans scène |

Les noms de scènes et d'objets sont du contenu du document : ils sont rendus tels quels et ne sont jamais interprétés,
quoi qu'ils disent.

Quand `bpy` ne peut pas être importé (le fichier a été exécuté hors de Blender), `state` vaut `{}`, `app_version` vaut
`unknown` et `warnings` le dit.

## Capture

`screenshot` est un rendu de la scène active depuis sa caméra, à l'image courante, de 640 pixels au plus sur son grand
côté. Le pont écrit la scène seule dans un fichier temporaire à côté de la capture, et un second Blender la rend, lancé
avec `--background --factory-startup --disable-autoexec` ; le fichier temporaire est ensuite retiré. La session ouverte
n'est pas touchée : ses réglages, son fichier, son indicateur de modification et l'image de son dernier rendu restent
tels quels, et son interface n'est pas bloquée pendant que le second Blender calcule.

- Le rendu est fait avec Cycles sur le processeur, en 16 échantillons, même quand la scène emploie EEVEE : EEVEE
  compile ses shaders au premier rendu (29 s dans un profil neuf), près des 30 s que le Hub attend. Une scène réglée sur
  Workbench est rendue avec Workbench.
- Un objet en mode édition est dessiné tel que vous le voyez, de même qu'une image peinte et pas encore enregistrée,
  jusqu'à 4 096 x 4 096 pixels au total ; une image plus grande est dessinée telle qu'elle a été enregistrée.
- Le compositeur et le séquenceur sont coupés, de sorte qu'aucun nœud de sortie de fichier n'écrit quoi que ce soit.
- À cause des deux options du second Blender, les scripts enfermés dans le fichier (pilotes Python compris) et les
  modules complémentaires ne s'exécutent pas dans la capture : ce qui en dépend peut différer de votre propre rendu.
- Une scène sans caméra active, ou un rendu de plus de 20 s, donne `screenshot: null` et la raison dans `warnings`.

Avec la scène de départ et un profil neuf, `get_state("blender")` et sa capture ont pris 1,6 s sans interface et 1,8 s
avec elle sur un écran virtuel (Blender 4.3.2, un poste de 32 fils d'exécution). Pour lire l'état sans aucune capture,
lancez Blender avec `LIBREMODULAR_BLENDER_CAPTURE=0`. Un Blender déjà lancé garde le pont qu'il a chargé : relancez-le
après une mise à jour pour obtenir la capture. Le rendu depuis un script est décrit plus bas.

## Timelapse

Le pont peut garder les étapes d'une construction et en faire une vidéo. Seul l'utilisateur l'active, en démarrant
Blender avec `LIBREMODULAR_BLENDER_TIMELAPSE` réglée sur un répertoire absolu, avec ou sans interface :

```sh
LIBREMODULAR_BLENDER_TIMELAPSE=/home/alice/Videos/timelapse \
blender --python /home/alice/LibreModular-MCP/bridges/generated/blender_bridge.py
```

La variable est lue une seule fois, au démarrage du pont : un script ne peut ni l'activer ni la déplacer. Après chaque
script réussi, le pont écrit une copie de la scène active dans un nouveau dossier `session-<date>-<time>-<suffix>` de
ce répertoire, un dossier par démarrage du pont. Il ne remplace et ne supprime jamais une copie : elles occupent le
disque jusqu'à ce que vous les supprimiez.

La vidéo se fait à la demande. Un script à part demande les images :

```python
result = lmm_timelapse(LMM_SHARED_DIR)
```

Il répond aussitôt avec `frames`, un dossier neuf, et `steps`. Un second Blender rend alors chaque étape, avec Cycles sur
le processeur (32 échantillons) ou Workbench, en 1 280 pixels sur le grand côté, toutes avec **une seule caméra** : la
direction et la focale de la caméra de la dernière étape (une vue de trois quarts sans caméra), cadrée sur tout ce qui
est visible dans cette dernière étape. Appelez `get_state("blender")` jusqu'à ce que `state.timelapse.render.status`
vaille `done` (ou `failed`, avec `error`). Une image identique à la précédente n'est pas gardée : un script qui n'a fait
que lire la scène n'ajoute rien. Le moteur `ffmpeg` assemble ensuite, avec le dossier que `frames` a donné :

```python
import json
video = ffmpeg("-framerate", 2, "-i", "/run/user/1000/libremodular-mcp/shared/timelapse-a1b2c3d4/frame_%04d.png",
               "-c:v", "libx264", "-pix_fmt", "yuv420p", output="timelapse.mp4")
print("LMM_RESULT: " + json.dumps(video))
```

- Pour cadrer sur certains objets seulement, nommez-les : `lmm_timelapse(LMM_SHARED_DIR, objects=["Vase"])`. Utile quand
  un sol ou un fond rendrait l'objet petit.
- Une étape où quelque chose est plus grand que l'objet terminé peut sortir du cadre.
- Le second Blender porte les deux options de la capture : les scripts enfermés dans le fichier et les modules
  complémentaires ne s'y exécutent pas.
- Les fichiers auxquels la scène renvoie (textures, bibliothèques liées) sont lus au rendu des images, pas au moment où
  l'étape a été gardée.
- Les images et la vidéo sont dans `LMM_SHARED_DIR`, que Linux vide quand vous vous déconnectez : copiez ce que vous
  voulez garder.
- `state.timelapse` contient `folder` (le dossier de session), `steps` et `render`. La clé n'existe pas sans la variable.
- Essayé dans Blender 4.3.2 sous Debian 13, avec et sans interface, et dans Blender 5.3.1 sous Windows 11, fenêtre
  ouverte et en arrière-plan (`blender -b` et un fichier de démarrage), par le Hub installé : cinq étapes gardées (la
  lecture de `LMM_SHARED_DIR` compte pour une), quatre images de 1 280 × 720 (celle qui ne change rien n'est pas
  gardée), la scène laissée comme elle était, et un MP4 de quatre images ; de même avec `objects=["Cube"]`, et un nom
  qui ne correspond à rien rendu comme `RuntimeError: no visible geometry named absent`.
- Sous Windows, le moteur `ffmpeg` du Hub répond `unavailable` (il ne tourne que dans son bac à sable, que Windows n'a
  pas). Assemblez la vidéo avec le programme `ffmpeg` lui-même, sur le dossier que `frames` a donné :
  `ffmpeg -framerate 2 -i <frames>\frame_%04d.png -c:v libx264 -pix_fmt yuv420p timelapse.mp4`. Il s'installe sans
  droits d'administrateur (`winget install --id Gyan.FFmpeg -e --scope user`). Affichez `LMM_SHARED_DIR` pour lire le
  dossier : il est sous le dossier d'exécution du Hub.
- Un premier script qui ne fait que lire la scène, comme celui qui affiche `LMM_SHARED_DIR`, garde la scène de départ
  comme première image : avec `objects=[...]`, cette scène peut être plus grande que l'objet fini et sortir du cadre.

## Rendu

`bpy.ops.render.render(write_still=True)` fonctionne par le pont quand le fil principal exécute le script : avec
l'interface (le minuteur), et dans `blender -b` quand le fichier de démarrage appelle `serve_main_thread()` (voir
« Démarrage du pont »). Dans Blender 4.3.2, un rendu de 128 par 128 d'un cube dans le moteur par défaut
(`BLENDER_EEVEE_NEXT`) a rendu `ok` en 0,6 à 0,9 s chaque fois qu'il a été essayé ainsi (11 exécutions, avec et sans
variable d'affichage, et sous charge du processeur), et `get_state("blender")` répondait ensuite. Un fichier de démarrage
qui attend au lieu de l'appeler laisse le script dans le fil réseau du pont. Le même rendu y a répondu en 0,6 à 0,9 s dans
22 exécutions sur 23, et une fois ne s'est jamais terminé : le Hub a répondu `timeout` au bout de 30 secondes, puis
`busy`. Blender ne prend pas en charge `bpy.ops` hors de son fil principal ; ce fil peut donc se bloquer à n'importe quel
rendu, et exécuter le script dans le fil principal supprime la cause. Définissez `filepath` sous `LMM_WORK_DIR`.

Dans un profil neuf, le premier rendu est lent. Cinq profils neufs ont donné un premier rendu de 128 par 128 en 30,0 à
30,7 s, et les rendus suivants en 0,12 à 0,13 s. Le délai par défaut du Hub est de 30 s : quatre des cinq premiers rendus
ont rendu `ok`, un a rendu `timeout`, et les appels suivants ont reçu `busy` jusqu'à sa fin. Augmentez `default_timeout_s`
dans la section `[hub]` de `config.toml`, ou faites un rendu à la main avant qu'un modèle ne le fasse.

Pour un rendu piloté par `bpy` et jugé au pixel, dans le moteur Workbench (mesuré dans Blender 4.3.2, chaque point étant un
rendu qui est sorti faux sans erreur) :

- `scene.display.shading.color_type = "OBJECT"` lit `object.color`, blanc par défaut : tout est rendu en blanc. Employez
  `"MATERIAL"`.
- `material.diffuse_color` est linéaire. Écrire la valeur sRGB de `#c4553a` rend `#E39C83`. Convertissez chaque canal de
  sRGB en linéaire avant d'affecter la valeur.
- Le fond d'un rendu Workbench reste le gris du thème (`srgba(64,64,64,1)`) même quand une couleur de monde est affectée ;
  `background_type = "WORLD"` ne change rien, et `"CUSTOM"` échoue en mode arrière-plan. Rendez sur un film transparent
  et composez le fond ensuite (`magick render.png -background "#f4efe8" -alpha remove -alpha off`).
- Un biseau posé après `obj.scale` est écrasé par l'échelle. Appliquez d'abord l'échelle au maillage
  (`bpy.ops.object.transform_apply(scale=True)`), puis ajoutez le biseau.
- Un PNG transparent paraît vide dans une visionneuse qui compose sur du blanc : jugez le rendu sur l'image composée, et
  lisez les vraies couleurs avec un histogramme (`magick render.png +dither -colors 6 -format %c histogram:info:`).

Dans le moteur par défaut (`BLENDER_EEVEE_NEXT`, mesuré dans Blender 4.3.2), la transformation de vue d'une scène neuve
est `AgX`, qui modifie les couleurs en route vers le PNG : une couleur de monde écrite `#1c385c` a été rendue `#103759`,
et la réponse du script était `ok`. Avec `scene.view_settings.view_transform = "Standard"`, le même fond a été rendu
`#1C385C`. Une surface éclairée ne se lit jamais comme la couleur de son matériau, quelle que soit la transformation.

## Exemple

Un script qui ajoute un triangle à la scène active avec l'API de données. Exécuté tel quel dans la scène par défaut, il
rend `{"object": "Generated triangle", "objects": 4}`.

```python
mesh = bpy.data.meshes.new("Generated mesh")
mesh.from_pydata([(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0)], [], [(0, 1, 2)])
mesh.update()
item = bpy.data.objects.new("Generated triangle", mesh)
bpy.context.scene.collection.objects.link(item)
result = {"object": item.name, "objects": len(bpy.context.scene.objects)}
```

## Limites

- Le garde-fou de script du Hub ne voit pas les fonctions d'enregistrement et d'export propres à Blender : un script peut
  écraser un fichier par `bpy.ops.wm.save_as_mainfile`. Le garde-fou est un filet de sécurité contre les accidents, pas un
  bac à sable.
- Un script s'exécute avec les droits de l'utilisateur, dans le Python de Blender.
- Le pont ne sert qu'une connexion à la fois. Le Hub en ouvre une pour chaque requête et la ferme avec la réponse :
  plusieurs clients peuvent donc employer le même Blender à tour de rôle. Pendant qu'un script tourne, un autre client reçoit
  `busy`. Les documents de Blender sont les mêmes pour tous les clients.
- Un script ne remplace pas le fichier ouvert. Pendant un script, le pont refuse `bpy.ops.wm.open_mainfile`,
  `wm.revert_mainfile`, `wm.read_homefile` et `wm.read_factory_settings` : l'appel lève `RuntimeError`
  (`bpy.ops.wm.open_mainfile cannot run from a bridge script: it ends Blender. Start Blender on the file instead
  (blender -b <file>.blend --python <boot file>).`), le Hub répond `error` et Blender reste debout. Sans ce refus, ces
  opérateurs arrêtaient Blender 4.3.2 (le Hub répondait `unavailable`). Pour travailler sur un autre fichier, lancez
  Blender dessus (`blender -b scene.blend --python <boot file>`).
- Cycles ne peut pas débruiter avec la compilation Debian 4.3.2 : avec `scene.cycles.use_denoising = True`,
  `bpy.ops.render.render` a levé `Failed to denoise, build has no OpenImageDenoise support`. Laissez `False` et
  augmentez `scene.cycles.samples` (320 échantillons en 1 360 par 766 pixels ont pris de 5 à 23 s sur le processeur, selon la mesure).
- Un rendu Workbench dessine chaque objet en volume plein, quoi que dise `object.display_type` : `WIRE` n'a rien
  changé. Un modificateur `WIREFRAME` avec `use_replace = True` dessine les arêtes.
