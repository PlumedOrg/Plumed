---
title: PhoneMic
description: Dicter depuis son téléphone, même sans micro sur l'ordinateur, chiffré de bout en bout, même hors du réseau de l'ordinateur.
sidebar:
  order: 6
---

:::caution[Expérimental]
Cette fonctionnalité est une préversion : attendez-vous à des bugs, et évitez d'y faire passer des contenus sensibles.
:::

PhoneMic permet d'utiliser Plumed même si votre ordinateur n'a pas de micro : le téléphone sert de micro, même s'il n'est pas sur le même réseau que l'ordinateur (4G, Wi-Fi invité d'un établissement). Sans micro, la source Microphone de Dicter et de Réunion est grisée : choisissez PhoneMic.

PhoneMic est désactivé par défaut. Pour l'utiliser, choisissez la source **PhoneMic** sur la page **Dicter** (ou sur la page Réunion) : la première fois, Plumed demande quel relais utiliser, puis une fenêtre PhoneMic s'ouvre. Revenir à la source **Microphone** (page Dicter ou Réunion) désactive PhoneMic. Ensuite :

1. Cliquer sur **Connecter un téléphone** : un QR code s'affiche.
2. Le scanner avec l'appareil photo du téléphone. La page PhoneMic de Plumed s'ouvre (en français, ou en anglais), sans rien installer.
3. L'ordinateur demande « Un téléphone a scanné le QR code. Le connecter ? » : cliquer sur **Connecter**.
4. Dicter sur le téléphone : le texte transcrit est collé dans l'application active de l'ordinateur, comme pour une dictée normale. En mode mains libres, le téléphone écoute en continu et n'envoie que la parole, jamais les silences.

## Chiffrement

L'audio passe par un serveur relais (`https://turn.plumed.fr` par défaut, ou le même serveur sous le nom `https://phonemic.plumed.olicorne.org` si votre réseau bloque plumed.fr ; modifiable avec « Changer » dans la fenêtre PhoneMic, qui indique toujours le relais utilisé), mais il est chiffré de bout en bout entre le téléphone et Plumed : le relais ne peut pas l'écouter. L'échange de clés combine une méthode classique (courbe elliptique P-384) et une méthode post-quantique (ML-KEM-1024), pour que l'audio enregistré aujourd'hui reste protégé même face à un futur ordinateur quantique. Les clés sont renouvelées toutes les 5 minutes : une clé dérobée plus tard ne permet pas de relire l'audio plus ancien. Le QR code contient un secret d'appairage que le relais ne voit jamais : il ne peut donc ni se faire passer pour le téléphone ni s'intercaler.

Cette garantie suppose que le relais sert une page téléphone non modifiée (la page et son code de chiffrement viennent du relais). Plumed vérifie une fois par session que la page servie est identique à celle qu'il embarque, ce qui décourage une modification de masse mais pas une attaque ciblée : n'utilisez qu'un relais de confiance, ou hébergez le vôtre. Le relais voit en revanche les adresses IP et la taille des paquets chiffrés.

## Coupures et délais

- Le téléphone se reconnecte tout seul après une coupure réseau et renvoie les paquets perdus en route.
- Une fois appairé, il garde sa session 12 h : recharger la page ne demande pas de scanner à nouveau le QR code.
- Pour ne pas coller du texte dans une fenêtre que vous avez quittée entre-temps, une transcription prête plus de 20 secondes après la fin de l'enregistrement est seulement conservée dans l'historique, sans être collée, et un enregistrement en attente depuis plus de 30 secondes est abandonné.
- Une fois connecté, le bouton « Appairer un autre téléphone » réaffiche le QR code pour changer de téléphone.

Seul le relais HTTPS est utilisé (pas de WebRTC, souvent bloqué sur les réseaux d'établissement), et le proxy système est respecté (sous Windows, y compris un proxy d'entreprise qui demande une identification par la session Windows).
