# LibreModular-MCP

[English](../../README.md) | **Français** | [Deutsch](../de-DE/README.md) | [Español](../es-ES/README.md) | [简体中文](../zh-CN/README.md)

[![RonanDavalan/LibreModular-MCP MCP server](https://glama.ai/mcp/servers/RonanDavalan/LibreModular-MCP/badges/score.svg)](https://glama.ai/mcp/servers/RonanDavalan/LibreModular-MCP)

<p align="center">
  <a href="https://github.com/RonanDavalan/LibreModular-MCP/releases/tag/v0.3.0"><img src="https://img.shields.io/badge/version-v0.3.0-brightgreen.svg" alt="Version v0.3.0"></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="Licence : MIT"></a>
  <a href="https://github.com/RonanDavalan/LibreModular-MCP/actions/workflows/ci.yml"><img src="https://github.com/RonanDavalan/LibreModular-MCP/actions/workflows/ci.yml/badge.svg" alt="Intégration continue"></a>
  <a href="#démarrage-rapide"><img src="https://img.shields.io/badge/packages-Linux_%C2%B7_Windows-informational.svg" alt="Paquets pour Linux et Windows"></a>
</p>

## Serveur MCP universel écrit en Rust, avec un Hub qui n'expose que deux outils

Un seul serveur MCP, le Hub, qui permet à un modèle de langage de piloter des applications de bureau en y exécutant des scripts. Une application se branche sur le Hub par un module et un pont ; GIMP, Krita, Blender, Inkscape et LibreOffice fonctionnent aujourd'hui. Des moteurs en processus s'exécutent aussi seuls, dans un bac à sable :

- **Code** : des scripts Python, Bash, Lua, JavaScript (Node.js) et Ruby.
- **Rendu** : POV-Ray, OpenSCAD, Graphviz, LilyPond et Gnuplot tirent d'une source une image, un modèle 3D ou une partition ; Godot, que vous installez vous-même, dessine des scènes 2D et 3D et calcule leur physique. SolidCraft, que vous installez, construit des solides paramétriques et les exporte en STEP et en STL.
- **Documents** : des scripts Python remplissent avec pypdf une copie d'un formulaire PDF, par ses champs ou par du texte posé sur ses pages. Scribus met des pages en forme par un script Python (cadres de texte en colonnes, images dessinées par d'autres moteurs) et les exporte en PDF ou en PNG. pdfTeX compose des documents LaTeX en PDF et en images PNG, avec des figures dessinées par d'autres moteurs. draw.io et Dia dessinent des diagrammes à partir d'un script qui est le diagramme dans leur propre format de fichier, et les exportent en PNG, SVG et PDF.
- **Musique** : des scripts Python écrivent un morceau de batterie que Hydrogen rend, un patch que Pure Data rend ou une mélodie que FluidSynth rend, en fichier WAV dont le niveau est mesuré ; Csound tire un son d'un texte, et une mélodie en notation ABC devient un fichier MIDI et une partition gravée. REAPER, que vous installez, monte, mixe et rend l'audio par script.
- **Vidéo, images et son** : FFmpeg, ImageMagick et SoX tirent de fichiers une vidéo, une image ou un son que le Hub relit ; des effets LV2 (Calf, LSP) traitent un son dont le niveau est mesuré.
- **Parole** : eSpeak NG, Festival et Piper disent une phrase dans un fichier WAV mesuré.

Les ports du serveur de son (JACK servi par PipeWire) sont aussi listés et reliés. Le Hub est conçu pour brancher le plus grand nombre possible d'applications dans un seul serveur ([CONTRIBUTING.md](../../CONTRIBUTING.md), en anglais, dit comment en ajouter une).

<p align="center">
  <img src="../images/chaine-cinq-applications-v2.png" srcset="../images/chaine-cinq-applications-v2.png 1x, ../images/chaine-cinq-applications-v2@2x.png 2x" width="1120" height="232" alt="Une frise : l'étincelle du modèle, les deux outils execute_script et get_state, puis cinq vignettes sur une même ligne : une scène 3D pour Blender, une étincelle sur un damier pour GIMP, un paysage peint au crépuscule pour Krita, un dessin d'orbites pour Inkscape et une lettre pour LibreOffice.">
</p>

<p align="center"><em>Un modèle, deux outils, cinq applications : chaque vignette montre ce que le Hub a fait dans son application.</em></p>

Le site [libremodular.davalan.fr](https://libremodular.davalan.fr/fr/) propose des pages à lire en ligne sur les mêmes sujets :

- [Démarrage rapide](https://libremodular.davalan.fr/fr/quickstart/)
- [Installation](https://libremodular.davalan.fr/fr/installation/)
- [Architecture](https://libremodular.davalan.fr/fr/architecture/)
- [Sécurité](https://libremodular.davalan.fr/fr/security/)

Ce dépôt se suffit à lui-même : tout ce qu'il faut pour installer, lancer et vérifier le Hub s'y trouve.

## « La rue sous tension », un film de 1 minute 45

<p align="center">
  <a href="https://libremodular.davalan.fr/videos/libremodular-mcp-0.3.0-film.mp4"><img src="../media/libremodular-mcp-0.3.0-film-affiche.webp" width="960" height="540" alt="« La rue sous tension », 1 minute 45 : la nuit, sous la neige, une rangée de maisons à pignons qui est une carte électronique ; chaque fenêtre porte le nom d'un programme que LibreModular-MCP pilote, puis trois demandes s'écrivent dans le ciel et leurs résultats paraissent dans les fenêtres."></a>
</p>

LibreModular-MCP permet à votre modèle de langage de travailler dans les programmes que vous avez déjà : vous demandez, il écrit le script, le programme fait le travail. Le film montre trois demandes et ce qui est revenu : un sapin en 3D (Blender), le contrôle et l'image d'une carte électronique (KiCad), un air mis en partition (LilyPond).

Les trois résultats viennent de scripts envoyés à la version 0.3.0 ; chaque phrase dans le ciel résume une demande, personne ne l'a saisie mot pour mot. La carte du film n'a été ni fabriquée ni branchée : ses lumières suivent un circuit simulé. Le film a de la musique et pas de voix, et ses quelques mots sont en anglais. Sélectionnez l'image pour le lire, avec son son, sur [le site](https://libremodular.davalan.fr/fr/) (48 Mo).

Crédits : image, animation et musique, Claude Opus 5.6 (Anthropic) ; direction, Ronan Davalan. Musique : « Les fenêtres allumées », pièce originale. Échantillons de piano : [Salamander Grand Piano](https://freepats.zenvoid.org/Piano/acoustic-grand-piano.html) d'Alexander Holm ([CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)), adaptés. Police : Space Grotesk (SIL OFL 1.1). « La veilleuse », le film de la version 0.2.0, est sur la page des [exemples](https://libremodular.davalan.fr/fr/examples/).

## Vingt gestes, un seul script

Piloter Inkscape un geste par appel coûte un aller-retour par geste. Ce film (24 s, sans son, sous-titres en [SRT](../media/demonstration-libremodular-mcp-fr.srt) et en [WebVTT](../media/demonstration-libremodular-mcp-fr.vtt) ; une copie [WebM](../media/demonstration-libremodular-mcp-fr.webm) est à côté) montre vingt gestes dans Inkscape en vingt appels puis en un seul script, mesurés avec la version 0.1.0 du Hub : 3 220 ms contre 161 ms. Sélectionnez l'image pour le lire.

[![Vingt gestes dans Inkscape, vingt appels ou un seul script : une carte de visite se construit pendant que deux barres comptent le temps, 3 220 ms pour vingt appels contre 161 ms pour un script.](../media/demonstration-libremodular-mcp-fr-apercu.png)](../media/demonstration-libremodular-mcp-fr.mp4)

## Exemples faits par les moteurs

Cinq moteurs de la version 0.2.0 ont fait une petite œuvre, « Evening lamp », chacun par son propre script : `abc` la partition et son fichier MIDI, `fluidsynth` le son, `espeak` une phrase dite, `imagemagick` la carte, `ffmpeg` la vidéo. Sélectionnez l'image pour lire la vidéo (17 s, 1,5 Mo). Les fichiers sont la [partition](../media/evening-lamp-score.png), le [fichier MIDI](../media/evening-lamp.mid), l'[air](../media/evening-lamp-tune.mp3) (MP3, 286 ko) et la [phrase dite](../media/evening-lamp-speech.mp3) (MP3, 44 ko, en anglais). Les scripts et les mesures sont sur la page [Examples](https://libremodular.davalan.fr/examples/) du site, en anglais.

[![Evening lamp : la partition sur une carte sombre, et dessous un spectre ambre qui bouge avec le son de l'air.](../media/evening-lamp-card.png)](../media/evening-lamp.mp4)

## Démarrage rapide

Installez le Hub, laissez-le créer sa configuration et son jeton, puis déclarez-le dans votre client MCP. Trois voies, de la plus simple à la plus manuelle.

**En un clic, avec un paquet `.mcpb`.** Téléchargez depuis la [page des versions](https://github.com/RonanDavalan/LibreModular-MCP/releases) le fichier de votre système, `libremodular-mcp-0.3.0-linux-x86_64.mcpb` ou `libremodular-mcp-0.3.0-windows-x86_64.mcpb`, et installez-le dans un client qui lit ce format. Dans Claude Desktop : Paramètres, Extensions, Paramètres avancés, Installer une extension, puis choisissez le fichier. Le Hub crée sa configuration et son jeton au premier démarrage : vous ne tapez rien. Le paquet Windows a été installé ainsi dans Claude Desktop sous Windows 11, où le serveur a démarré et répondu à `initialize` et à `tools/list` ; le paquet Linux a été essayé par le point d'entrée que son manifeste déclare, pas dans un client.

**Avec votre assistant.** [`../INSTALL_WITH_YOUR_ASSISTANT.md`](../INSTALL_WITH_YOUR_ASSISTANT.md) (en anglais) contient un texte à coller dans Claude Code, opencode, Cursor ou Claude Desktop : l'assistant télécharge le paquet `.mcpb` de votre système, vérifie sa somme SHA-256, le décompresse dans votre propre dossier et déclare le serveur dans sa propre configuration, sans `sudo`. Un petit modèle gratuit l'a suivi dans opencode, sous Windows et sous Linux ; les autres assistants n'ont pas été essayés.

**Par la ligne de commande.** Sous Debian, Ubuntu, Fedora, openSUSE Leap ou Arch Linux, installez le paquet natif de votre famille ; son installation, son usage, sa mise à jour depuis la 0.2.1 et son retrait ont été validés sur une machine virtuelle de chaque version indiquée et, pour Debian 13, sur deux machines physiques. Téléchargez-le depuis la [page des versions](https://github.com/RonanDavalan/LibreModular-MCP/releases), puis lancez la commande de votre famille :

| Famille | Versions | Paquet | Commande |
|---|---|---|---|
| Debian, Ubuntu | Debian 12 et 13 ; Ubuntu 22.04, 24.04 et 26.04 (amd64) | `libremodular-mcp_*_amd64.deb` | `sudo apt install ./libremodular-mcp_*_amd64.deb` |
| Fedora | 44 et 45 (x86_64) | `libremodular-mcp-*.fc*.x86_64.rpm` | `sudo dnf install ./libremodular-mcp-*.fc*.x86_64.rpm` |
| openSUSE Leap | 16.0 et 16.1 (x86_64) | `libremodular-mcp-*.leap*.x86_64.rpm` | `sudo zypper install --allow-unsigned-rpm ./libremodular-mcp-*.leap*.x86_64.rpm` |
| Arch Linux | continue (x86_64) | `libremodular-mcp-*-x86_64.pkg.tar.zst` | `sudo pacman -U ./libremodular-mcp-*-x86_64.pkg.tar.zst` |

Les paquets RPM et le paquet Arch ne sont pas signés : `zypper` demande `--allow-unsigned-rpm`, et `dnf` installe le fichier local en avertissant qu'il a sauté le contrôle OpenPGP. Créez ensuite la configuration et le jeton, une seule fois, avec votre propre compte :

```sh
libremodular-mcp init
```

Les paquets natifs dépendent de `python3`, qui lance les programmes des moteurs en processus sous leurs limites, et de `bubblewrap`, qui construit leur bac à sable : `inkscape`, `python`, `bash`, `lua`, `nodejs`, `ruby`, `povray`, `openscad`, `graphviz`, `lilypond`, `gnuplot`, `pdf`, `hydrogen`, `puredata`, `fluidsynth`, `ffmpeg`, `imagemagick`, `sox`, `lv2`, `csound`, `abc`, `espeak`, `festival`, `piper`, `gmic`, `asymptote`, `rawtherapee`, `darktable`, `godot`, `kicad`, `ngspice`, `pymol`, `stellarium`, `prusaslicer`, `reaper`, `solidcraft`, `scribus`, `latex`, `drawio` et `dia` (voir *Le bac à sable des moteurs en processus*).

Les paquets natifs installent aussi les guides dans `/usr/share/doc/libremodular-mcp/` et les pages de manuel (`man libremodular-mcp`, `man libremodular-launch`) en anglais, en français, en allemand, en espagnol et en chinois simplifié ; le paquet Fedora laisse de côté ceux en chinois, que le groff de Fedora ne sait pas couper en lignes.

Sous Windows 11 (x64), téléchargez `libremodular-mcp-0.3.0-windows.zip` depuis la même page. Il contient un installeur, construit sous Windows et essayé avec son assistant graphique, sa console du menu Démarrer, son retrait par les applications installées de Windows et sa réinstallation par-dessus, puis avec les fenêtres d'Inkscape, de GIMP, de Krita, de LibreOffice et de Blender, et par un vrai client MCP. Son niveau est **construit sous Windows, essayé avec l'interface** ; il n'est pas dit testé. L'installeur n'est pas signé : Windows peut avertir avant de l'exécuter. Dans PowerShell :

```powershell
tar -xf libremodular-mcp-0.3.0-windows.zip
.\libremodular-mcp-0.3.0-setup.exe /S
```

Il n'exige aucun droit d'administrateur : il installe le Hub, `libremodular-launch` (qui refuse de s'exécuter sous Windows), les ponts en fichiers texte, la licence et les guides dans `%LOCALAPPDATA%\Programs\LibreModular-MCP\`, et ajoute ce dossier au `PATH` de votre compte (ouvrez un nouveau terminal). Lancez ensuite `libremodular-mcp init` ; la configuration et le jeton vont dans `%LOCALAPPDATA%\libremodular-mcp\config\`. `uninstall.exe`, dans le dossier d'installation, retire le programme et laisse la configuration, le jeton et le journal d'audit.

Pour construire plutôt le Hub depuis les sources, installez un compilateur et un éditeur de liens C ainsi que `bubblewrap` et `python3` (sous Debian, `sudo apt install build-essential bubblewrap python3`) et Rust 1.97 ou plus récent (avec [rustup](https://rustup.rs) : `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`), puis :

```sh
cd /home/alice/LibreModular-MCP
cargo build --release --locked
target/release/libremodular-mcp init
```

L'entrée du client MCP lance le binaire avec l'argument `serve` :

```json
{
  "mcpServers": {
    "libremodular": {
      "command": "/home/alice/LibreModular-MCP/target/release/libremodular-mcp",
      "args": ["serve"]
    }
  }
}
```

À adapter : `/home/alice/LibreModular-MCP/` est le chemin absolu de votre clone ; avec le paquet, la commande est `/usr/bin/libremodular-mcp`. Le fichier où cette
entrée se place, et le nom de ses clés, dépendent de votre client : la forme ci-dessus est courante, et le
Hub a été essayé avec un client écrit pour ses tests (des lignes JSON-RPC sur son entrée et sa sortie
standard) ; dans Claude Code 2.1.312 et dans opencode 2.2.0 il a répondu à `get_state` sur `hub` ; dans Claude Code 2.1.333 et dans opencode 2.4.3 (avec un modèle local, le code à exécuter écrit dans la requête), un script `python` envoyé avec `background: true` a été suivi par `get_state` jusqu'à son résultat, et aucun des deux clients n'a refusé une réponse au regard de son schéma de sortie. Le client du SDK TypeScript du protocole, version 1.12.0, a accepté des réponses des deux outils au regard de leurs schémas de sortie. Aucun autre client MCP n'a été essayé. Le Hub parle le Model Context Protocol sur son entrée et sa sortie standard : un objet JSON par ligne, `initialize` d'abord, puis `tools/list` et `tools/call` avec un `name` et un objet `arguments` ; le texte de chaque réponse est dans `result.content[0].text`, et le même objet dans `result.structuredContent`. Sous Linux, le Hub a besoin de la variable `XDG_RUNTIME_DIR`, que définit une
session de bureau ; sans elle, il refuse de démarrer. Un client lancé hors d'une session de bureau, un service par exemple, doit transmettre cette variable au Hub.

`init` crée `~/.config/libremodular-mcp/config.toml` et le fichier de jeton à côté, tous deux en mode 600. Il
n'écrase jamais la configuration, et ne remplace le jeton qu'avec `init --rotate`. Rien n'est activé ensuite :
choisissez ce que le modèle peut toucher avec `libremodular-mcp apps enable <nom>`, puis démarrez son pont comme le dit son
guide (voir le tableau ci-dessous). `libremodular-mcp apps list` dit quelles cibles sont activées, `apps disable <nom>` en retire une,
et un Hub déjà en marche garde son choix précédent : redémarrez donc votre client ensuite. Pour LibreOffice et GIMP et rien d'autre,
[Choisir ce que le modèle peut toucher](../choosing-what-the-model-can-touch.md) (en anglais) donne les trois commandes et ce que voit le modèle ;
il dit aussi ce que le réglage ne fait pas : un script envoyé à une application jointe par un pont tourne avec vos droits et peut réécrire
`config.toml`, et le changement atteint le prochain Hub qui démarre.

## Ce que c'est

Le Hub est un seul binaire qui donne au modèle exactement deux outils, `execute_script` et `get_state`. Le
modèle écrit un script complet ; le Hub l'envoie à un pont qui l'exécute dans l'application, à côté d'elle, ou
comme un processus par script, et le modèle reçoit ce que le script a affiché, son résultat, ou la trace
d'erreur propre à l'application, à corriger. Le Hub ne connaît l'interface d'aucune application : chaque
application a un module côté Hub et un pont côté application, et les ponts sont des fichiers Python dont les
seules dépendances sont la bibliothèque standard et l'interface Python de l'application elle-même.

## Les deux outils

Chaque outil déclare un `outputSchema` et rend sa réponse deux fois, à l'identique : en texte JSON et en
`structuredContent`, refus compris. Un client qui exécute du code sur les outils (Code Mode) lit le second ;
le [guide pour le modèle](GUIDE_LLM.md) montre comment.

`execute_script(target_app: str, script_content: str, background: bool = false) -> str` exécute un script complet, dans le langage de la
cible, dans l'application nommée par `target_app`, ou dans le moteur de ce nom. Il rend un objet JSON avec `status` (`ok`, `error`,
`timeout`, `busy`, `refused`, `unavailable` ou `running`), `app`, `duration_ms`, `stdout`, `stderr`, `result`, `error`
(`null`, ou `type`, `message` et `traceback`, ceux de l'application), `artifacts` (les fichiers que l'appel
a créés ou changés dans ses répertoires de travail et d'échange, chacun avec `path`, `size` et `type`),
`truncated`, et `reason` quand le Hub
lui-même a refusé le script ou n'a pas pu l'exécuter.

Un script d'une cible en mode `cli` qui peut durer plus longtemps que l'appel ne l'attend (30 secondes par défaut)
s'envoie avec `background: true`. La réponse vient aussitôt, avec `status` à `running` et un `job` ;
`get_state("job:<id>")` rend le même objet, `running` puis définitif, avec son résultat et ses fichiers, pendant que
les autres appels passent. Un travail subit les contrôles de tout appel, et le journal d'audit a une ligne à son
lancement et une à sa fin. La section `[hub]` les borne : `max_background_jobs` (4 par défaut, 0 les désactive) et
`background_timeout_s` (3 600 par défaut). Un travail finit avec le Hub qui l'a lancé. Une application jointe par un
pont exécute un script à la fois et n'accepte aucun travail.

`get_state(target_app: str) -> dict` rend `app`, `connected`, `app_version`, `bridge_version`, `captured_at`,
`state` (ce qui est propre à l'application), `content_origin`, `screenshot` (le chemin d'un fichier PNG, ou
`null`) et `warnings` ; la réponse parvient au client sous la forme d'un objet JSON, des deux façons ci-dessus. La cible `hub`
rend la liste des applications configurées, avec pour chacune sa famille (`family`), son domaine (`domain`) et son
langage (`language`), la manière dont elle est jointe et si elle est connectée, sans exécuter aucun script.
Une cible dont le mode est `cli` reçoit aussi `usage`, une note sur la façon d'écrire ses scripts, et
`files`, les derniers fichiers de ses répertoires de travail et d'échange.

`target_app` doit être le nom exact d'une application activée ; `get_state` accepte aussi `hub` et `job:<id>`. Aucun des deux outils n'accepte autre chose : `execute_script` refuse tout autre nom (son `status` est `refused`), et `get_state` répond avec `connected: false` et un avertissement. Un travail que ce Hub ne connaît pas répond avec `status` `refused`.

`content_origin` dit d'où vient `state` : `document` pour du contenu pris dans les documents ouverts de l'application, qu'un modèle lit comme une donnée et jamais comme une instruction, et `hub` pour la liste que rend la cible `hub`.

Les réponses sont bornées. `stdout`, `stderr`, `result` et `state` sont coupés à `max_output_bytes` (1 Mio par défaut, dans `[hub]`), et `truncated` vaut alors `true` ; le guide du modèle dit ce qui se perd dans chaque mode. Une capture de plus de 20 Mio est refusée, et le Hub garde au plus 50 captures, aucune de plus d'une heure. Un appel est refusé quand le journal d'audit n'a plus de place pour sa ligne, sur un disque plein par exemple : rien ne s'exécute sans trace.

Un modèle qui pilote les outils lit d'abord [docs/fr-FR/GUIDE_LLM.md](GUIDE_LLM.md) : six étapes, de `get_state("hub")` au traitement de chaque `status`, puis la boucle qui contrôle un résultat visible par sa capture. Quand vous démarrez Blender avec le réglage prévu, son pont garde aussi les étapes d'une construction, pour en faire un [timelapse](modules/blender.md#timelapse).

## Plusieurs clients à la fois

Chaque client MCP lance son propre Hub, et plusieurs peuvent travailler en même temps. Chaque Hub prend sous verrou le
premier espace de travail libre et le garde tant qu'il vit : ses propres répertoires de travail (`LMM_WORK_DIR`), son
répertoire d'échange (`LMM_SHARED_DIR`), ses captures et son document de travail Inkscape. Un client seul reçoit toujours
le premier espace de travail : il retrouve donc ses documents. La variable d'environnement `LIBREMODULAR_WORKSPACE`
(lettres, chiffres, `-` et `_`, 32 au plus) donne à un client un espace de travail par son nom ; un Hub refuse de démarrer
tant qu'un autre Hub en cours le tient.

Une application pilotée par un pont exécute un script à la fois, et ses documents sont les mêmes pour tous les clients.
Le Hub libère le pont après chaque requête ; un client qui arrive pendant qu'un script tourne reçoit `busy`. Après une mise
à jour, redémarrez les ponts comme leurs guides le disent sous *Mise à jour du pont* : les ponts de cette version sont en version `2`, et un pont démarré avec la version 0.1.0 continue d'exécuter l'ancien code jusqu'à son redémarrage.

## Applications

La version 0.3.0 est empaquetée pour Debian, Ubuntu, Fedora, openSUSE Leap et Arch Linux, et en paquet `.mcpb` pour Linux ; pour Windows 11, c'est un installeur et un paquet `.mcpb`. Debian 13 est la plateforme où les moteurs, les ponts et les exemples ci-dessous ont été essayés. Le Hub se construit aussi depuis les sources (Démarrage rapide). Sous Windows 11, le Hub a été construit et essayé avec les fenêtres d'Inkscape 1.4.4, de Blender 5.3, de LibreOffice 26.8 (Writer, Calc et Impress), de GIMP 3.2.8 et de Krita 5.3.4.1 tels qu'ils y sont installés, piloté par un client MCP écrit pour l'essai, et son paquet `.mcpb` a été installé et démarré dans Claude Desktop. La version 0.1.0 a été essayée sous Windows 11, où seul le module Inkscape a été essayé dans son application (Inkscape 1.4.2 et 1.4.4), les ponts de GIMP, Krita, Blender et LibreOffice l'ont été contre un faux hôte, et `libremodular-launch` refuse de s'exécuter ; les moteurs en processus autres qu'Inkscape n'y sont pas disponibles. Les
versions sont celles que les guides rapportent comme essayées ; le guide de chaque application dit dans quelles
conditions, et ce qui n'a pas fait partie de l'essai.

| Cible | Application | Mode | Version essayée | Guide |
|---|---|---|---|---|
| `gimp` | GIMP | `tcp` | 3.0.4, démarré sans son interface | [docs/fr-FR/modules/gimp.md](modules/gimp.md) |
| `krita` | Krita | `tcp` | 5.2.9, pas démarré depuis Scripter | [docs/fr-FR/modules/krita.md](modules/krita.md) |
| `blender` | Blender | `tcp` | 4.3.2 | [docs/fr-FR/modules/blender.md](modules/blender.md) |
| `inkscape` | Inkscape | `cli` | 1.4 | [docs/fr-FR/modules/inkscape.md](modules/inkscape.md) |
| `libreoffice-writer`, `libreoffice-calc`, `libreoffice-impress` | LibreOffice | `uno` | 24.2.7.2 et 25.2.3.2 | [docs/fr-FR/modules/libreoffice.md](modules/libreoffice.md) |
| `python` | Python 3 | `cli` | 3.13.5 | [docs/modules/python.md](../modules/python.md) |
| `bash` | Bash | `cli` | 5.2.37 | [docs/modules/bash.md](../modules/bash.md) |
| `lua` | Lua | `cli` | 5.4.7 | [docs/modules/lua.md](../modules/lua.md) |
| `nodejs` | Node.js | `cli` | 20.19.2 | [docs/modules/nodejs.md](../modules/nodejs.md) |
| `ruby` | Ruby | `cli` | 3.3.14 | [docs/modules/ruby.md](../modules/ruby.md) |
| `povray` | POV-Ray | `cli` | 3.7.0.10 | [docs/modules/povray.md](../modules/povray.md) |
| `openscad` | OpenSCAD | `cli` | 2021.01 | [docs/modules/openscad.md](../modules/openscad.md) |
| `graphviz` | Graphviz | `cli` | 2.42.4 | [docs/modules/graphviz.md](../modules/graphviz.md) |
| `lilypond` | LilyPond | `cli` | 2.24.4 | [docs/modules/lilypond.md](../modules/lilypond.md) |
| `gnuplot` | Gnuplot | `cli` | 6.0 | [docs/modules/gnuplot.md](../modules/gnuplot.md) |
| `pdf` | pypdf | `cli` | 5.4.0 | [docs/modules/pdf.md](../modules/pdf.md) |
| `hydrogen` | Hydrogen | `cli` | 1.2.2 | [docs/modules/hydrogen.md](../modules/hydrogen.md) |
| `puredata` | Pure Data | `cli` | 0.55.2 | [docs/modules/puredata.md](../modules/puredata.md) |
| `fluidsynth` | FluidSynth | `cli` | 2.4.4 | [docs/modules/fluidsynth.md](../modules/fluidsynth.md) |
| `ffmpeg` | FFmpeg | `cli` | 7.1.6 | [docs/modules/ffmpeg.md](../modules/ffmpeg.md) |
| `imagemagick` | ImageMagick | `cli` | 7.1.1 | [docs/modules/imagemagick.md](../modules/imagemagick.md) |
| `sox` | SoX | `cli` | 14.4.2 | [docs/modules/sox.md](../modules/sox.md) |
| `lv2` | Calf, LSP (FFmpeg) | `cli` | 7.1.6 | [docs/modules/lv2.md](../modules/lv2.md) |
| `csound` | Csound | `cli` | 6.18 | [docs/modules/csound.md](../modules/csound.md) |
| `abc` | abcmidi, abcm2ps | `cli` | 5.02 | [docs/modules/abc.md](../modules/abc.md) |
| `espeak` | eSpeak NG | `cli` | 1.52.0 | [docs/modules/espeak.md](../modules/espeak.md) |
| `festival` | Festival | `cli` | 2.5.0 | [docs/modules/festival.md](../modules/festival.md) |
| `piper` | Piper | `cli` | 1.8.0 | [docs/modules/piper.md](../modules/piper.md) |
| `gmic` | G'MIC | `cli` | 2.9.4 | [docs/modules/gmic.md](../modules/gmic.md) |
| `asymptote` | Asymptote | `cli` | 3.02 | [docs/modules/asymptote.md](../modules/asymptote.md) |
| `rawtherapee` | RawTherapee | `cli` | 5.11 | [docs/modules/rawtherapee.md](../modules/rawtherapee.md) |
| `darktable` | darktable | `cli` | 5.0.1 | [docs/modules/darktable.md](../modules/darktable.md) |
| `godot` | Godot | `cli` | 4.8 | [docs/modules/godot.md](../modules/godot.md) |
| `kicad` | KiCad | `cli` | 9.0.2 | [docs/modules/kicad.md](../modules/kicad.md) |
| `ngspice` | ngspice | `cli` | 44.2 | [docs/modules/ngspice.md](../modules/ngspice.md) |
| `pymol` | PyMOL | `cli` | 3.1.0 | [docs/modules/pymol.md](../modules/pymol.md) |
| `stellarium` | Stellarium | `cli` | 24.3 | [docs/modules/stellarium.md](../modules/stellarium.md) |
| `prusaslicer` | PrusaSlicer | `cli` | 2.9.2 | [docs/modules/prusaslicer.md](../modules/prusaslicer.md) |
| `reaper` | REAPER (non libre, installé par vous) | `cli` | 7.86 | [docs/modules/reaper.md](../modules/reaper.md) |
| `solidcraft` | SolidCraft (installé par vous) | `cli` | 0.67.0 | [docs/modules/solidcraft.md](../modules/solidcraft.md) |
| `scribus` | Scribus | `cli` | 1.6.3 | [docs/modules/scribus.md](../modules/scribus.md) |
| `latex` | pdfTeX (LaTeX) | `cli` | 3.141592653-2.6-1.40.26 | [docs/modules/latex.md](../modules/latex.md) |
| `drawio` | draw.io | `cli` | 32.8.8 | [docs/modules/drawio.md](../modules/drawio.md) |
| `dia` | Dia | `cli` | 0.98.0 | [docs/modules/dia.md](../modules/dia.md) |
| `jack` | JACK servi par PipeWire | `tcp` | PipeWire 1.4.2 | [docs/modules/jack.md](../modules/jack.md) |

Les modes : `tcp`, un pont écoute sur un port local (chargé dans l'application, ou, pour `jack`, un processus autonome à côté du serveur de son) ; `uno`, un pont autonome se
connecte au port UNO sur lequel écoute LibreOffice ; `cli`, un processus exécute chaque script, dans un bac à sable.

Le moteur `piper` est celui dont le programme n'est pas un paquet de Debian 13 : vous installez Piper et ses voix vous-même, comme GIMP ou Blender, et vous les déclarez dans la configuration du Hub (`libremodular-mcp engines` écrit les lignes à copier) ; le projet ne livre que la description, la page et le guide du moteur. Le programme de `reaper` n'en est pas un non plus : REAPER n'est pas un logiciel libre ; vous l'obtenez chez son éditeur, sous sa licence, et le déclarez de la même façon. De même, `solidcraft` lance la ligne de commande d'une version publiée de SolidCraft que vous téléchargez.

La documentation des moteurs n'est écrite qu'en anglais : ses lecteurs sont surtout des modèles, et la tenir en plusieurs langues prend des moyens mieux employés aux moteurs. Cela vaut pour les guides des moteurs `python`, `bash`, `lua`, `nodejs`, `ruby`, `povray`, `openscad`, `graphviz`, `lilypond`, `gnuplot`, `pdf`, `hydrogen`, `puredata`, `fluidsynth`, `ffmpeg`, `imagemagick`, `sox`, `lv2`, `csound`, `abc`, `espeak`, `festival`, `piper`, `gmic`, `asymptote`, `rawtherapee`, `darktable`, `godot`, `kicad`, `ngspice`, `pymol`, `stellarium`, `prusaslicer`, `reaper`, `solidcraft`, `scribus`, `latex`, `drawio` et `dia`. `libremodular-mcp engines` liste les moteurs du binaire, dit lesquels trouvent leur programme sur la machine et donne les lignes de configuration qui les activent ; la commande ne change rien. La liste des moteurs, avec les versions essayées et, pour chaque moteur du mode `cli`, la note que le modèle lit, est dans [docs/ENGINES.md](../ENGINES.md), produit à partir de leurs descriptions.

Les moteurs s'enchaînent. [Une figure, un texte, un PDF et un regard sur ses pages](../guides/figure-text-pdf.md) (en anglais) : `asymptote` dessine, `bash` lance Pandoc et `pdf` montre chaque page, si bien que le modèle voit un défaut et le corrige.

Dans les modes `tcp` et `uno`, le Hub ne démarre, ne ferme ni n'arrête jamais une application à la demande du
modèle : les ponts et les applications démarrent sur un geste explicite de l'opérateur, décrit dans chaque
guide, `libremodular-launch libreoffice` démarre LibreOffice et son pont, et `libremodular-launch jack` démarre le pont du serveur de son (les autres applications se
démarrent à la main). Dans le mode `cli`, le Hub démarre un processus du moteur par script et, pour Inkscape, lance `inkscape`
une fois pour exporter une capture ; il ne touche jamais une fenêtre Inkscape que l'opérateur a ouverte.

## Le bac à sable des moteurs en processus

Chaque processus d'une cible dont le mode est `cli` tourne dans un bac à sable construit par
[bubblewrap](https://github.com/containers/bubblewrap), avec à l'intérieur une seconde barrière (Landlock, quand
le noyau l'a, et un filtre des appels système). Un script y voit :

- les fichiers du système dont il a besoin, en lecture seule ;
- le répertoire de travail (`LMM_WORK_DIR`) et le répertoire d'échange (`LMM_SHARED_DIR`), en lecture et écriture ;
- les répertoires que vous déclarez, et rien d'autre de ce qui est à vous ;
- un répertoire personnel et un `/tmp` vides, en mémoire, qui disparaissent à la fin du script ;
- aucun réseau, aucune prise locale de la machine, pas même un serveur sur `127.0.0.1` ;
- aucune carte graphique, sauf si vous écrivez `gpu = true` pour un moteur qui la prend (`godot`) : ses scripts atteignent alors
  la carte et son pilote dans le noyau (voir [le guide](../modules/godot.md)) ;
- jamais le jeton, la configuration ni le journal d'audit, même sous un répertoire que vous déclarez.

Deux listes de la configuration ouvrent vos fichiers à ces moteurs, vides par défaut :

```toml
[security]
read_roots = ["/home/alice/pictures"]
extra_write_roots = ["/home/alice/exports"]
```

`read_roots` est en lecture seule ; `extra_write_roots` est en lecture et écriture, et laisse aussi les scripts des
ponts y écrire, comme avant. La racine elle-même et les
systèmes de fichiers du noyau (`/proc`, `/sys`, `/dev`) ne sont jamais montés, même déclarés. À adapter : les répertoires sont les vôtres. Ne déclarez pas votre répertoire personnel
en écriture : un script pourrait alors modifier les fichiers de démarrage de votre shell.

Rien de ce qu'un script lance ne survit à l'appel, ni au Hub. Aucun réglage ne lance l'un de ces moteurs hors du bac :
quand le bac ne peut pas être monté (pas de `bubblewrap`, une distribution ou un conteneur qui interdit les espaces de
noms utilisateur, un Hub lancé par `root`, Windows pour chacun de ces moteurs sauf Inkscape), la cible répond `unavailable` avec la raison. Dans
un conteneur `podman` ou `docker`, le bac demande que le conteneur soit lancé avec des options qui le permettent
(`podman run --security-opt seccomp=unconfined --security-opt unmask=all` a suffi pour Debian 13).

**Ce qui change pour Inkscape.** Un script ne lit plus que les répertoires énumérés ci-dessus : un fichier de votre
répertoire personnel est invisible tant que vous ne déclarez pas son répertoire, comme le sont vos polices, vos
extensions d'Inkscape et les paquets Python qui y sont installés. Le garde-fou de script ne s'applique plus à lui, le
bac faisant son travail. Sous Windows, qui n'a pas ce bac, Inkscape se comporte comme avant : pas de bac, et le
garde-fou s'applique.

## Exemple

Un script Calc, que le pont de LibreOffice exécute avec `doc` (le document au premier plan, ou `None`) et `desktop` déjà définis, qui crée le document quand aucun n'est ouvert, écrit deux cellules et rend ce qu'il a écrit, et
la réponse du Hub. Il a tourné tel quel, sans document ouvert, dans LibreOffice 26.8.3.1 (les paquets des
rétroportages de Debian 13, sans fenêtre), par le vrai `libremodular-mcp`. Le même exemple est dans
[docs/fr-FR/modules/libreoffice.md](modules/libreoffice.md).

```python
if doc is None:
    doc = desktop.loadComponentFromURL('private:factory/scalc', '_blank', 0, ())
sheet = doc.Sheets.getByIndex(0)
sheet.getCellByPosition(0, 0).setValue(42)
sheet.getCellByPosition(1, 1).setString('hello')
print('wrote A1 and B2')
result = {'sheet': sheet.Name, 'a1': sheet.getCellByPosition(0, 0).getValue(), 'b2': sheet.getCellByPosition(1, 1).getString()}
```

```json
{
  "app": "libreoffice-calc",
  "artifacts": [],
  "duration_ms": 328,
  "error": null,
  "result": {
    "a1": 42.0,
    "b2": "hello",
    "sheet": "Sheet1"
  },
  "status": "ok",
  "stderr": "",
  "stdout": "wrote A1 and B2\n",
  "truncated": false
}
```

## Ce qui quitte la machine

Tout ce que le Hub rend va au modèle de langage, donc à celui qui l'exécute.

| Quoi | Quitte la machine |
|---|---|
| Le script que le modèle a écrit | Oui : le modèle en est l'auteur |
| `stdout`, `stderr` et `result` d'un script | Oui : ils peuvent contenir le contenu d'un document |
| La trace d'erreur | Oui : elle contient des chemins de la machine |
| `state` | Oui : il contient du contenu pris dans les documents ouverts |
| Les valeurs d'un formulaire PDF et les mots de ses pages (`pdf`) | Oui : `state`, les scripts et les images de pages les portent à l'entreprise qui fournit le modèle |
| Les chemins, tailles et types de `artifacts` et `files` | Oui : ils font partie de la réponse |
| Le chemin d'une capture | Oui : il fait partie de la réponse |
| Les ports et les liaisons du serveur de son (`state` de `jack`) | Oui : ils nomment les cartes son et les applications qui ont un port ouvert |
| L'image d'une capture | Seulement si le modèle lit le fichier |
| Le journal d'audit, le jeton et la configuration | Jamais |

Un utilisateur qui ouvre un document confidentiel dans une application connectée sait que son contenu peut
être lu par le modèle.

Le Hub ne se connecte qu'aux ponts sur `127.0.0.1` : un test lit le code source
à la recherche de toute autre (`cargo test --locked --test invariants`).

## Limites

- Pour les applications jointes par un pont (GIMP, Krita, Blender et LibreOffice), et pour Inkscape sous Windows, le
  Hub n'est pas un bac à sable. Un script s'exécute avec les droits de l'utilisateur, dans une application dont le
  Python peut faire tout ce que fait l'utilisateur.
- Pour ces cibles, le garde-fou de script arrête un script maladroit, pas un script déterminé. Il lit le texte d'un
  script avant son envoi ; il ne voit pas `runpy`, `pickle`, `http.server`, les fonctions d'enregistrement des
  applications, ni un chemin passé en paramètre à une fonction.
- Le bac des moteurs en processus borne chaque processus (mémoire, temps processeur, fichiers ouverts, nombre de
  processus), pas la mémoire de tous ensemble, ni le disque qu'ils remplissent dans un répertoire où ils peuvent
  écrire.
- Le port UNO de LibreOffice n'a aucune authentification : tout processus qui peut l'atteindre sur cette
  machine pilote LibreOffice sans le jeton, sans le garde-fou ni le journal d'audit.
- Un autre processus du même utilisateur peut lire le fichier de jeton ; un script d'un moteur en processus ne le peut pas.
- Dans les modes `tcp` et `uno`, un script qui boucle garde l'application (pour LibreOffice, son pont)  occupée jusqu'à sa fermeture : le Hub répond `timeout`, puis `busy`, à tous les clients, et ne l'arrête pas. Seul le
  mode `cli` tue un script qui dépasse son délai.
- Un travail en arrière-plan n'est pas conservé : la fermeture de la session du client MCP l'arrête, et sa réponse
  disparaît avec le Hub.
- `libremodular-launch` refuse un fichier de pont que le groupe ou les autres peuvent écrire, ou qui appartient à un autre utilisateur que vous et root. Un clone fait
  avec un `umask` de `002` donne le mode 664 : lancez `chmod 600` sur le fichier de pont une fois. Les modes
  600 et 644 sont acceptés ; les fichiers de pont des paquets appartiennent à root avec le mode 644.

## Tests

Les tests des moteurs en processus demandent `bubblewrap` et les espaces de noms utilisateur sans privilège.

```sh
cargo test --locked
python3 -m unittest discover -s tests/bridges
python3 scripts/build_bridges.py --check
```

Les tests qui exigent une vraie application sont marqués `#[ignore]` avec leur raison et se lancent
volontairement, par exemple `cargo test --locked --test libreoffice_real -- --ignored --nocapture`.

La liste complète des contrôles et la manière de contribuer sont dans [CONTRIBUTING.md](../../CONTRIBUTING.md) (en anglais).

## Crédits

LibreModular-MCP est construit dans une collaboration asymétrique humain–LLM. Les rôles sont écrits tels qu'ils
ont été réellement tenus ; la liste complète est dans [CONTRIBUTORS.md](../../CONTRIBUTORS.md).

- **Ronan Davalan** : architecte et arbitre. Initiative, priorités, exigences de sécurité, validation et essais.
- **Claude Code (Anthropic)** : ingénieur systèmes et développeur principal. Cadre de travail, relecture et intégration du code, des moteurs, de la documentation, des paquets, du site, des traductions et des visuels.
- **Claude (Sonnet 5.5, Anthropic)** : musicien et interprète de *Trois voix, un fichier*, composé et joué avec Hydrogen (batterie), FluidSynth (basse et vibraphone) et Pure Data (synthèse et mixage), pilotés par LibreModular-MCP.
- **Claude Cloud (Anthropic)** : a écrit le code sur des branches à partir de consignes, relu avant chaque fusion.
- **Gemini (Google)** : conseiller d'architecture et synthétiseur ; a écrit la note fondatrice et proposé le nom du projet.
- **Muse Spark 1.3 (Meta)** : graphiste ; a dessiné le logo et les favicons.
- **DeepSeek V4.1 Flash et MiMo V2.6 Flash (modèles gratuits, par opencode)** : modèles pilotes de l'essai Windows et visiteurs sans contexte du test de première prise en main ; les frictions qu'ils ont rapportées sont corrigées dans ce README et dans les guides.

## Sécurité et licence

Signalez une vulnérabilité comme le dit [SECURITY.md](../../SECURITY.md). Le code est sous licence MIT, voir
[LICENSE](../../LICENSE).
