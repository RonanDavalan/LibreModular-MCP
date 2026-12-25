---
title: LIBREMODULAR-MCP
section: 1
header: LibreModular-MCP
---

# NOM

libremodular-mcp - serveur MCP qui permet à un modèle de langage de piloter des applications de bureau en y exécutant des scripts

# SYNOPSIS

**libremodular-mcp** [**serve**]

**libremodular-mcp init** [**--rotate**]

**libremodular-mcp engines**

**libremodular-mcp apps** {**list**|**enable** _nom_|**disable** _nom_}

**libremodular-mcp** {**-h**|**--help**|**-V**|**--version**}

# DESCRIPTION

**libremodular-mcp** est le Hub : un seul binaire qui parle le Model Context Protocol sur son entrée et sa sortie standard, et donne au modèle deux outils, **execute_script** et **get_state**. Le
Hub envoie un script au pont de l'application nommée par *target_app*, ou l'exécute comme un processus du moteur de ce nom, et renvoie ce que le script a affiché, son résultat, ou la trace d'erreur de l'application elle-même. Un pont est un fichier Python
qui s'exécute dans l'application ou à côté d'elle ; le Hub n'en démarre aucun, sauf le pont de LibreOffice que **libremodular-launch**(1) démarre à la demande.

Chaque processus des moteurs (les cibles dont le mode est **cli** : **inkscape**, **python**, **bash**, **lua**, **nodejs**, **ruby**, **povray**, **openscad**, **graphviz**, **lilypond**, **gnuplot**, **pdf**, **hydrogen**, **puredata**, **fluidsynth**, **ffmpeg**, **imagemagick**, **sox**, **lv2**, **csound**, **abc**, **espeak**, **festival**, **piper**, **gmic**, **asymptote**, **rawtherapee**, **darktable**, **godot**, **kicad**, **ngspice**, **pymol**, **stellarium**, **prusaslicer**, **reaper**, **solidcraft**, **scribus**, **latex**, **drawio** et **dia**) tourne dans un bac à sable construit par **bwrap**(1), version 0.8 ou plus récente : il voit les fichiers du système dont il a besoin, ses répertoires de travail et d'échange, et les répertoires de **read_roots** (lecture) et d'**extra_write_roots** (lecture et écriture) de la configuration ; il n'a pas de réseau et son répertoire personnel est vide ; le jeton, la configuration et le journal d'audit ne lui sont jamais montrés. Quand le bac ne peut pas être monté, la cible répond **unavailable** avec la raison. Sous Windows, qui n'a pas ce bac, **inkscape** tourne sans lui et les autres moteurs sont indisponibles.

Un script d'une cible dont le mode est **cli** et qui peut durer plus longtemps que **default_timeout_s** s'envoie avec **background** à vrai : **execute_script** répond aussitôt avec le statut **running** et un **job**, et **get_state** avec la cible **job:**_id_ rend le même objet, encore **running**, puis définitif. Un travail subit les contrôles de tout appel, dure au plus **background_timeout_s**, finit avec le Hub, et écrit une ligne au journal d'audit à son lancement et une à sa fin, toutes deux avec la clé **job**. Les réponses des 32 derniers travaux terminés restent en mémoire. Une application jointe par un pont exécute un script à la fois et refuse tout travail.

Un client MCP démarre le Hub avec l'argument **serve**. Aucune application n'est activée tant que vous ne la demandez pas avec **apps enable**, ou que vous n'avez pas mis **enabled = true** pour elle dans le fichier de configuration ; une cible qui n'est pas activée n'est pas listée au modèle et ses scripts sont refusés.

# COMMANDES

**serve**
:   Sert MCP sur l'entrée et la sortie standard. C'est la valeur par défaut quand aucune commande n'est donnée. Quand le jeton n'existe pas, le premier démarrage le crée avec la configuration d'exemple, comme **init**, sans afficher le jeton, et dit sur sa sortie d'erreur que rien n'est activé et comment en activer une. Le Hub refuse de démarrer quand les permissions du jeton sont trop larges,
    ou quand **XDG_RUNTIME_DIR** n'est pas définie.

**init**
:   Crée le répertoire de configuration, une configuration d'exemple où chaque application est désactivée, et le jeton que les ponts vérifient. À lancer une seule fois. Elle n'écrase jamais la
    configuration et conserve un jeton existant.

**engines**
:   Liste les moteurs que porte le binaire, dit lesquels trouvent leur programme sur cette machine et affiche les lignes de configuration qui les activent. La commande ne lit ni la configuration ni le jeton, et ne change rien.

**apps**
:   Choisit ce que le modèle peut toucher. **apps list** dit pour chaque cible si elle est activée ou désactivée, et signale une cible activée dont le programme est introuvable. **apps enable** _nom_ et **apps disable** _nom_ remplacent la ligne **enabled** de la section de cette cible dans le fichier de configuration, en gardant toutes les autres lignes, les commentaires et l'ordre, réécrivent le fichier à neuf en mode 600 et refusent un nom qui n'est pas une cible en disant les noms valides. Un Hub déjà en marche garde son choix précédent : redémarrez le client MCP. Un script envoyé à une application jointe par un pont tourne avec vos droits et peut réécrire le fichier de configuration ; le changement atteint le prochain Hub qui démarre.

# OPTIONS

**--rotate**
:   Avec **init** : remplace le jeton existant. Chaque pont en cours d'exécution détient encore l'ancien jeton et doit être redémarré.

**-h**, **--help**
:   Affiche l'aide, puis quitte.

**-V**, **--version**
:   Affiche *libremodular-mcp* suivi de la version, puis quitte.

# FICHIERS

*$XDG_CONFIG_HOME/libremodular-mcp/config.toml*
:   La configuration, mode 600. L'emplacement par défaut est *~/.config/libremodular-mcp/config.toml*. Sa section **[hub]** borne les tailles et les durées : **default_timeout_s** (30) est le temps qu'un appel attend son script, au plus **max_timeout_s** (300) ; **max_background_jobs** (4, de 0 à 64) est le nombre de travaux en arrière-plan qui peuvent tourner à la fois, 0 les refusant tous ; **background_timeout_s** (3 600, au moins **default_timeout_s**) est le temps qu'un travail peut durer, que la description d'un moteur peut raccourcir ; **max_script_bytes** (262 144) est le plus grand script accepté ; **max_output_bytes** (1 048 576) borne ce qu'un script a imprimé et renvoyé, ainsi qu'un état, la réponse disant **truncated** quand quelque chose a été coupé. Sa section **[security]** porte **read_roots**, les répertoires absolus que les moteurs en bac à sable peuvent lire, vide par défaut, et **extra_write_roots**, ceux qu'ils peuvent écrire.

*$XDG_CONFIG_HOME/libremodular-mcp/token*
:   Le jeton des ponts, mode 600. Il n'est jamais affiché.

*$XDG_STATE_HOME/libremodular-mcp/audit.jsonl*
:   Le journal d'audit, une ligne par appel d'outil, mode 600. L'emplacement par défaut est *~/.local/state/libremodular-mcp/audit.jsonl*. Un appel est refusé quand le journal n'a plus de place pour sa ligne, sur un disque plein par exemple.

*$XDG_RUNTIME_DIR/libremodular-mcp/*
:   Fichiers volatils, mode 700 : les répertoires de travail, le répertoire d'échange et les captures. Un Hub seul emploie ce répertoire ; chaque autre Hub qui tourne en même temps emploie *workspaces/* suivi du nom de son espace de travail. Une capture d'écran de plus de 20 Mio est refusée, 50 au plus sont gardées, aucune de plus d'une heure.

*/usr/share/libremodular-mcp/bridges/*
:   Les ponts installés par le paquet : *gimp_bridge.py*, *krita_bridge.py*, *blender_bridge.py*, *uno_bridge.py* et *jack_bridge.py*, qui appartiennent à root et sont lisibles par tous. Le guide de chaque application,
    dans */usr/share/doc/libremodular-mcp/docs/modules/*, dit comment démarrer son pont. Un pont continue d'exécuter le code avec lequel il a été démarré : redémarrez-le après une mise à jour.

*/usr/share/doc/libremodular-mcp/*
:   Le README et les guides, dont *docs/GUIDE_LLM.md*, qu'un modèle lit avant d'utiliser les outils.

# ENVIRONNEMENT

**XDG_RUNTIME_DIR**
:   Exigée par **serve**. Une session de bureau la définit.

**LIBREMODULAR_WORKSPACE**
:   L'espace de travail de ce Hub, de 1 à 32 lettres, chiffres, *-* ou *_*. Sans elle, **serve** prend le premier libre. Il refuse de démarrer tant qu'un autre Hub en cours tient cet espace de travail.

**XDG_CONFIG_HOME**, **XDG_STATE_HOME**
:   Répertoires de base de la configuration et du journal. Quand elles ne sont pas définies, **HOME** donne *~/.config* et *~/.local/state*.

# CODES DE SORTIE

**0**
:   Succès.

**1**
:   Un échec : aucun répertoire de base utilisable, un jeton absent ou non sûr, un fichier impossible à écrire.

**2**
:   Une ligne de commande incorrecte.

# EXEMPLES

Créer la configuration et le jeton :

```sh
libremodular-mcp init
```

Déclarer le Hub dans un client MCP : la commande est */usr/bin/libremodular-mcp* avec l'argument **serve**.

# DISPONIBILITÉ

La version 0.3.0 est empaquetée pour Debian et Ubuntu, Fedora, openSUSE Leap et Arch Linux ; son installation, son usage, sa mise à jour depuis la 0.2.1 et son retrait ont été validés sur une machine virtuelle de chaque version que le README indique et, pour Debian 13, sur deux machines physiques. Installez le paquet de votre famille :

```sh
sudo apt install ./libremodular-mcp_*_amd64.deb
sudo dnf install ./libremodular-mcp-*.fc*.x86_64.rpm
sudo zypper install --allow-unsigned-rpm ./libremodular-mcp-*.leap*.x86_64.rpm
sudo pacman -U ./libremodular-mcp-*-x86_64.pkg.tar.zst
```

# VOIR AUSSI

**libremodular-launch**(1), **bwrap**(1)
