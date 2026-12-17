---
title: Ligne de commande
description: Piloter Plumed depuis un terminal, un raccourci du bureau ou un script.
sidebar:
  order: 8
---

La commande `plumed` démarre ou arrête une dictée, importe des réglages, transcrit un fichier audio ou sert l'API locale, sans passer par la fenêtre. Elle sert surtout aux raccourcis clavier sous Wayland et aux scripts.

## Où se trouve la commande

- **Linux** (paquets `.deb`, `.rpm`, Arch) : `plumed`, déjà dans le `PATH`. Avec l'AppImage, lancez le fichier AppImage lui-même suivi des options.
- **Windows** : `%LOCALAPPDATA%\Plumed\plumed.exe` pour l'installateur `-setup.exe` habituel.
- **macOS** : `/Applications/Plumed.app/Contents/MacOS/plumed`.

`plumed --help` affiche toutes les options, `plumed --version` la version installée.

## Piloter la dictée

Si Plumed est déjà ouvert, la commande agit sur lui ; sinon, elle le démarre puis agit.

```sh
plumed --transcription   # démarre ou arrête une dictée
plumed --paste-last      # colle la dernière transcription
plumed --cancel          # annule l'enregistrement en cours
plumed --quit            # ferme Plumed
plumed --hidden          # démarre Plumed sans afficher la fenêtre
```

Sous Wayland, ces commandes remplacent les raccourcis clavier globaux : voir [Dictée](/docs/fonctionnalites/dictee/#sous-linux-avec-wayland).

## Importer des réglages

```sh
plumed import reglages.murmure              # remplace les réglages par ceux du fichier
plumed import reglages.murmure -s merge     # les fusionne avec les réglages actuels
```

Le fichier est un export de **Paramètres > Import / export**. Comme l'import depuis la fenêtre, il ne peut jamais activer une fonctionnalité réseau. Si Plumed est ouvert, il applique l'import aussitôt ; sinon, la commande importe puis s'arrête.

Refusé par défaut : désactivez d'abord **Paramètres > Avancé > Bloquer l'import en ligne de commande**. Ce blocage empêche un autre programme de remplacer vos réglages à votre insu.

## Transcrire un fichier

```sh
plumed transcribe consultation.wav > consultation.txt
```

Transcrit un fichier WAV comme une dictée (vocabulaire médical, dictionnaire personnel, règles de correction et de formatage, grammaire, textes types), écrit le texte sur la sortie standard, puis s'arrête. Rien n'est ajouté à l'historique. Le code de sortie vaut 1 en cas d'erreur ou si aucun texte n'a été reconnu.

- `-v` : affiche tout le journal sur la sortie d'erreur (par défaut, seulement les erreurs).
- `--no-dictionary` : sans votre dictionnaire personnel, pour comparer.
- `--dictionary-file mots.txt` : utilise ce dictionnaire (un mot par ligne) à la place du vôtre.

Cette commande fonctionne aussi pendant que Plumed est ouvert.

## Servir l'API locale

```sh
plumed serve --port 4800
```

Sert l'[API de transcription locale](/docs/fonctionnalites/api-locale/#sans-fenêtre) sans ouvrir l'application, jusqu'à Ctrl-C. Refusé tant que **Paramètres > Avancé > API de transcription locale** est désactivé.

## En établissement

Un administrateur peut couper toute la ligne de commande avec `"allow_command_line": false` dans sa politique (voir [Déploiement](/docs/deploiement/)) : chaque commande ci-dessus est alors refusée, et `--help`, `--version` et le lancement normal de Plumed restent possibles. `"allow_cli_import": false` ne coupe que `plumed import`.
