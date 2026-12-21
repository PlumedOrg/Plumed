---
title: Dépannage
description: Que faire quand la dictée ne marche pas comme prévu.
---

## Le texte n'apparaît pas

Le raccourci **Coller la dernière transcription** (`Ctrl+Maj+Espace`) recolle la dernière dictée. Pour la retrouver aussi avec `Ctrl+V`, activez **Copier dans le presse-papiers** dans **Paramètres > Avancé** (activé par défaut sous Wayland) : sinon, Plumed remet dans le presse-papiers ce qu'il contenait avant la dictée. Si cela arrive souvent, essayez un autre **Mode d'insertion de texte** dans **Paramètres > Général** (le collage pour terminal convient aux terminaux, mais peut gêner certains logiciels comme LibreOffice).

## Le raccourci ne fait rien

- Un autre logiciel utilise peut-être déjà ce raccourci : changez-le dans **Paramètres > Raccourcis**.
- Sous Wayland (Linux), les raccourcis doivent être créés dans les paramètres de votre bureau : voir [Sous Linux avec Wayland](/docs/fonctionnalites/dictee/#sous-linux-avec-wayland).

## Le microphone n'est pas détecté

Vérifiez le micro choisi dans **Paramètres > Général > Microphone** et qu'il est bien branché. Sous macOS, autorisez Plumed dans **Réglages Système > Confidentialité et sécurité > Microphone**.

## Windows bloque l'installation

L'installateur Windows n'est pas encore signé. Voir les instructions de [l'installation](/docs/installation/) pour passer l'avertissement de SmartScreen.

## La reconnaissance se trompe

- Vérifiez qu'un modèle [UltiMed](https://github.com/UltiMed-Org) est sélectionné dans **Paramètres > Modèle**.
- Parlez distinctement, micro proche, sans bruit de fond.
- Ajoutez les mots mal reconnus au dictionnaire personnel ou en règle de correction : voir la [FAQ](/docs/faq/#plumed-reconnaît-mal-un-mot-que-jutilise-souvent-que-faire-).
- La flèche d'une transcription sur la page **Dicter** montre ce que chaque étape des corrections a changé, pour repérer une règle qui corrige à tort. Avec **Paramètres > Avancé > Détails du décodage**, elle montre aussi ce que le modèle a hésité à écrire, pour voir si l'erreur vient de la reconnaissance ou d'une correction.

## Signaler un problème

:::danger
N'envoyez **jamais de données de patients** : ni nom, ni date de naissance, ni texte dicté concernant un patient, pas même dans une capture d'écran. Les tickets GitHub sont publics, et un e-mail n'est pas un moyen sûr pour des données de santé.
:::

Cliquez sur **Signaler un bug** en bas de la barre latérale. La fenêtre qui s'ouvre affiche des informations de débogage (version, système, principaux réglages, et quels serveurs de Plumed sont joignables depuis votre réseau), sans dictée, audio ni donnée personnelle. Copiez-les dans votre signalement, puis :

- **Ouvrir un ticket GitHub** ouvre le formulaire avec ces informations déjà remplies ;
- ou cliquez sur **E-mail**, qui copie l'adresse où envoyer votre signalement, et collez ces informations dans votre e-mail.

Vous pouvez aussi ouvrir un ticket directement sur [GitHub](https://github.com/PlumedOrg/Plumed/issues/new/choose), ou écrire à l'adresse de contact : `contact` suivi de l'arobase (@) puis `plumed.fr`. Joignez si possible les journaux de l'application : **Paramètres > Avancé > Niveau de log**, puis le bouton qui ouvre le dossier des logs.

:::caution
Au niveau **Trace**, les journaux contiennent le texte de vos dictées, le presse-papiers et votre dictionnaire. Relisez-les avant de les partager, et revenez ensuite au niveau par défaut.
:::
