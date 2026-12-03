---
title: Réunion
description: Transcrire une réunion jusqu'à 4 heures en distinguant les intervenants, sur l'ordinateur.
sidebar:
  order: 9
---

:::caution[Expérimental]
Cette fonctionnalité est une préversion, disponible à partir de Plumed 1.4 : attendez-vous à des bugs.
:::

La page **Réunion** (barre latérale) transcrit une réunion de 4 heures au plus et distingue jusqu'à 4 intervenants. Tout se passe sur l'ordinateur : l'audio n'est envoyé nulle part.

## Démarrer

1. Les modèles de distinction des intervenants et de reconnaissance des voix (environ 134 Mo) sont téléchargés dès le premier démarrage, en même temps que le modèle de reconnaissance vocale, dans une fenêtre qui affiche leur progression. S'ils manquent encore (par exemple sans connexion), cliquer sur **Télécharger**.
2. Choisir la source :
   - **Microphone** ;
   - **Son de l'ordinateur + micro**, pour une visioconférence : ce que joue l'ordinateur est enregistré avec votre micro. Mettez un casque, sinon les autres participants sont entendus deux fois (par les haut-parleurs puis par le micro). Sous Linux, cela utilise `parec` (paquet `pulseaudio-utils`) ; sous macOS, il faut macOS 14.6 ou plus récent, et autoriser l'enregistrement audio du système la première fois ;
   - **PhoneMic** : une fenêtre s'ouvre pour connecter le téléphone (bouton **Connecter un téléphone** pour la rouvrir) ; chaque enregistrement fait sur le téléphone s'ajoute à la réunion ;
   - **Fichier audio** (WAV, MP3, M4A, FLAC, OGG ; une barre montre l'avancement).
3. Cliquer sur **Démarrer la réunion**. Les lignes apparaissent environ 30 secondes après avoir été prononcées, le temps de reconnaître l'intervenant.

**Arrêter** puis relancer continue la même réunion (après une coupure, par exemple). **Nouvelle réunion** efface la transcription (cliquer deux fois). Sans sauvegarde, la transcription est aussi effacée une heure après la fin du dernier enregistrement, et à la fermeture de Plumed.

Pendant une réunion, l'ordinateur ne se met pas en veille tout seul, et la dictée habituelle est refusée (l'indicateur l'affiche).

## Transcription

Chaque ligne a la forme `- Paul: bonjour à tous`. Les intervenants s'appellent A, B, C... : leurs noms se modifient au-dessus de la transcription. Plumed reconnaît les voix : un intervenant qui reprend la parole après un long silence, ou qu'il avait d'abord pris pour deux personnes, retrouve sa lettre, et les lignes déjà écrites sont corrigées. Les horodatages sont facultatifs. Par défaut, ils donnent l'heure réelle à laquelle chaque ligne a été dite pour le microphone (avec ou sans le son de l'ordinateur), et le temps écoulé depuis le début pour un fichier ou PhoneMic. On peut aussi indiquer une heure de début (par exemple `14:00`), et un décalage en secondes si besoin. La transcription défile dans son propre cadre, et une barre en bas de la page indique si l'enregistrement est en cours, avec sa durée et un bouton Arrêter. Le bouton de copie copie toute la transcription.

Seules les corrections orthographiques médicales s'appliquent (si elles sont activées), pas les autres corrections de la dictée.

## Sauvegarde

Désactivée par défaut. Dans les **Réglages de la réunion** (ouverts à l'arrivée sur la page, refermés quand la réunion démarre), on peut choisir de sauvegarder au fil de l'eau l'**audio**, la **transcription** et les **informations de la réunion** (heure de début, durée transcrite, dernière sauvegarde), dans un dossier temporaire (en mémoire sous Linux, perdue au redémarrage ou en cas de coupure de courant ; sur le disque sous Windows et macOS, supprimée sous Windows après 24 heures sans modification) ou, avec **Garder la sauvegarde dans le dossier de l'application**, dans le dossier de données de Plumed. Le réglage s'applique à la réunion suivante.

Si Plumed se ferme en pleine réunion (plantage, coupure de courant), il propose au démarrage de **Reprendre** la réunion ou de **Supprimer** la sauvegarde. Avec la transcription sauvegardée, la réunion reprend là où elle s'était arrêtée (si l'audio est sauvegardé depuis le début, les intervenants sont reconnus à leur voix et gardent leur lettre) ; avec l'audio seul, il est transcrit à nouveau. **Nouvelle réunion** supprime la sauvegarde. Voir la [politique de confidentialité](/confidentialite/).
