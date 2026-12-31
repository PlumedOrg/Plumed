---
title: Dictée
description: Dicter dans n'importe quelle application avec un raccourci clavier.
sidebar:
  order: 1
---

Plumed écrit le texte dicté là où se trouve le curseur, dans n'importe quelle application. Les raccourcis se changent dans **Paramètres > Raccourcis**.

## Depuis la page Dicter

Sous le spectrogramme, choisissez la source :

- **Microphone** : le gros bouton micro lance une dictée sans raccourci, un second clic l'arrête. Le texte n'est pas collé : il est copié dans le presse-papiers et ajouté à l'historique.
- **PhoneMic** : dicter depuis le téléphone (voir PhoneMic).
- **Fichier audio** : **Choisir un fichier audio** (WAV, MP3, M4A, FLAC, OGG) le transcrit avec les mêmes corrections qu'une dictée, puis copie le texte dans le presse-papiers et l'ajoute à l'historique.

| Action | Raccourci par défaut |
| --- | --- |
| Dicter | `Ctrl+Espace` |
| Coller la dernière transcription | `Ctrl+Maj+Espace` |
| Annuler l'enregistrement en cours | `C` |

Sous Windows, un raccourci enregistré distingue les touches de gauche et de droite : `Alt droit+X` ne se déclenche pas avec `Alt gauche+X`. Les raccourcis par défaut et ceux enregistrés avec une version plus ancienne marchent avec les deux côtés. La touche `Alt Gr` s'enregistre comme `Ctrl gauche+Alt droit`.

## Mode d'enregistrement

Dans **Paramètres > Général > Mode d'enregistrement** :

- **Appuyer pour parler** (par défaut) : maintenez le raccourci pendant que vous parlez, relâchez pour transcrire. Pour annuler, appuyez sur `C` sans relâcher le raccourci.
- **Appuyer pour démarrer/arrêter** : un appui démarre l'enregistrement, un second l'arrête.

Pendant l'enregistrement, un indicateur affiche le niveau du micro et un aperçu du texte (**Paramètres > Indicateur** pour sa taille, sa position et quand l'afficher).

## Insertion du texte

**Paramètres > Général > Mode d'insertion de texte** choisit comment le texte arrive dans l'application : collage standard (`Ctrl+V`), collage pour terminal (`Ctrl+Maj+V`) ou saisie directe. Si le texte ne s'affiche pas, le raccourci **Coller la dernière transcription** le recolle ; avec **Copier dans le presse-papiers** (Paramètres > Avancé, activé par défaut sous Wayland), il reste aussi dans le presse-papiers pour `Ctrl+V`.

## Sous Linux avec Wayland

Sous Linux, avec Wayland (l'affichage par défaut des versions récentes d'Ubuntu, de Fedora ou de Debian), une application ne peut pas écouter le clavier globalement : les raccourcis se créent dans les paramètres de votre bureau, qui lancent une commande Plumed. L'application affiche les étapes pour votre bureau (GNOME, KDE, ...). Le mode « Appuyer pour démarrer/arrêter » est alors le seul possible.

```sh
plumed --transcription   # démarre ou arrête une dictée
plumed --paste-last      # colle la dernière transcription
plumed --cancel          # annule l'enregistrement en cours
```

Toutes les commandes : [Ligne de commande](/docs/fonctionnalites/ligne-de-commande/).

Avec l'AppImage, remplacez `plumed` par le chemin complet de votre fichier dans chaque commande, par exemple `/home/alice/Downloads/Plumed_amd64.AppImage --transcription`. Ce chemin est un exemple fictif : adaptez-le à l'emplacement de votre AppImage.

Sous Wayland, le collage standard (`Ctrl+V`), le collage pour terminal (`Ctrl+Maj+V`) et la saisie directe utilisent tous `/dev/uinput` pour injecter les touches. Plumed propose d'installer la règle udev si l'accès manque. Sans cet accès, la dictée reste disponible dans l'historique de Dicter, mais le collage automatique échoue.

## Longues pauses

Quand vous vous arrêtez de parler plus d'une seconde au milieu d'une dictée (pour réfléchir, relire...), Plumed raccourcit ce silence à une seconde avant la transcription, sans toucher au début ni à la fin des mots. Le silence au début et à la fin de l'enregistrement est aussi raccourci. Cela vaut pour le microphone, PhoneMic, les fichiers audio et la page Réunion (dont les horodatages restent ceux de l'enregistrement d'origine). Désactivable dans **Paramètres > Audio > Raccourcir les longues pauses**.

## Historique

La page **Dicter** garde les dernières transcriptions. La flèche d'une transcription montre le texte complet et ce que chaque étape des [corrections](/docs/fonctionnalites/corrections/) a changé.

Pour comprendre une erreur de reconnaissance, activez **Paramètres > Avancé > Détails du décodage** (désactivé par défaut) : la flèche montre alors d'abord ce que le modèle a décodé, morceau de mot par morceau de mot, colorés selon la confiance du modèle et encadrés quand la liste de phrases médicales les a favorisés. Un clic sur un morceau affiche ses alternatives, leurs scores et les hypothèses que le modèle gardait à cet instant. La transcription est un peu plus lente avec cette option, et rien n'est enregistré au-delà de 3 minutes de dictée. Ces détails restent en mémoire et disparaissent avec leur transcription.

L'historique et les enregistrements audio conservés sont effacés au bout d'une heure, ainsi qu'à la fermeture et au démarrage de Plumed, même avec « Persistance de l'historique » ou « Conserver les enregistrements audio ». Voir la [politique de confidentialité](/confidentialite/).
