---
title: Déploiement en établissement
description: Pour les administrateurs, des réglages communs appliqués à tous les utilisateurs d'un ordinateur.
---

Cette page s'adresse aux services informatiques qui installent Plumed sur plusieurs postes. Un utilisateur seul n'en a pas besoin.

## Réglages prédéfinis

Un administrateur peut fournir des réglages de départ communs à tous les utilisateurs d'un ordinateur : raccourcis, règles de mise en forme, mots du dictionnaire, modifications des listes de l'onglet Corrections, etc.

1. Sur un poste, réglez Plumed comme vous le souhaitez, puis exportez les réglages dans **Paramètres > Import / export** (fichier `.murmure`). Ne cochez que les catégories à imposer.
2. Copiez ce fichier, renommé `preset.murmure`, dans le dossier de la machine :

| Système | Emplacement |
| --- | --- |
| Windows | `C:\ProgramData\Plumed\preset.murmure` |
| macOS | `/Library/Application Support/Plumed/preset.murmure` |
| Linux | `/etc/plumed/preset.murmure` |

Au lancement suivant, Plumed importe ce fichier pour l'utilisateur, en le fusionnant avec ses réglages (les entrées du fichier remplacent les siennes, ses autres entrées restent). Il ne le fait qu'une fois par version du fichier : l'utilisateur peut ensuite modifier ses réglages, et ils ne sont réimportés que si vous modifiez le fichier.

### Le fichier doit appartenir à l'administrateur

Pour qu'un utilisateur ne puisse pas imposer ses réglages aux autres utilisateurs du même ordinateur, Plumed ignore le fichier (et l'écrit dans son journal) si le fichier ou son dossier :

- sous Windows, n'appartient pas au groupe Administrateurs ou au compte SYSTEM (c'est le cas d'un dossier créé depuis une session administrateur, pas d'un dossier créé par un utilisateur) ;
- sous macOS et Linux, n'appartient pas à `root`, est modifiable par d'autres que lui, ou est un lien symbolique.

Par exemple, sous Linux :

```sh
sudo install -D -o root -g root -m 644 preset.murmure /etc/plumed/preset.murmure
```

Le fichier ne doit pas dépasser 10 Mo.

### Ce qu'un fichier de réglages ne peut pas faire

Un fichier `.murmure` ne contient aucun réglage réseau : il ne peut ni activer les statistiques d'utilisation, ni PhoneMic, ni l'API locale, ni changer un serveur. Les réglages de l'API de transcription locale ne sont jamais exportés.
