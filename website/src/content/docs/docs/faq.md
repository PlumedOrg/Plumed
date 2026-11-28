---
title: Questions fréquentes
description: Les questions qu'on se pose avant et après avoir installé Plumed.
---

## Comment se prononce Plumed ?

« Plu-mède » : c'est un jeu de mots entre la plume trempée dans l'encre et le médecin.

## Qui a créé Plumed ?

[Olivier Cornelis](https://olicorne.org/fr/), interne en psychiatrie à Paris et développeur.

## Plumed est-il gratuit ?

Oui, entièrement, sans publicité et sans compte. C'est un logiciel libre (licence AGPL v3) et non commercial : le code est sur [GitHub](https://github.com/PlumedOrg/Plumed).

## Mes dictées sont-elles envoyées ailleurs ?

Non, elles ne quittent jamais votre ordinateur. La reconnaissance vocale tourne sur votre machine, et l'audio comme le texte y restent. Les seules connexions réseau (mises à jour, téléchargement du modèle, statistiques anonymes si vous les acceptez, PhoneMic si vous l'activez) se règlent dans **Paramètres > En ligne** et sont détaillées dans la [politique de confidentialité](/confidentialite/).

Rappelons que Plumed n'est pas un projet commercial : il est produit dans un objectif de contribution aux biens communs.

## Plumed est-il un dispositif médical ?

Non. Plumed est un outil de dictée : relisez toujours le texte transcrit avant de l'utiliser, en particulier les noms de médicaments, les doses et les chiffres.

## Faut-il une connexion internet ?

Seulement pour télécharger le modèle de reconnaissance vocale, une fois. Ensuite Plumed fonctionne entièrement hors ligne.

## Dans quelles applications puis-je dicter ?

Toutes : le texte est écrit là où se trouve le curseur, que ce soit un logiciel métier, un traitement de texte, une messagerie ou un navigateur. Voir [Dictée](/docs/fonctionnalites/dictee/).

## Quel ordinateur faut-il ?

Windows, macOS (13.4 ou plus récent) ou Linux. La reconnaissance utilise le processeur, sans carte graphique nécessaire. Les dictées courtes sont transcrites en une fraction de seconde sur un ordinateur récent, un peu plus sur une machine ancienne.

## Que faire si je n'ai pas de micro ?

Utilisez votre téléphone : avec [PhoneMic](/docs/fonctionnalites/phonemic/), il sert de micro pour Plumed après avoir scanné un QR code, sans rien installer sur le téléphone. Un casque ou un micro USB fonctionne aussi, et donne en général une meilleure reconnaissance qu'un micro intégré.

## Que faire si j'ai un problème ?

Consultez la page [Dépannage](/docs/depannage/), qui couvre les problèmes les plus courants. Si elle ne suffit pas, signalez le problème sur [GitHub](https://github.com/PlumedOrg/Plumed/issues/new/choose) ou via [olicorne.org/fr/contact](https://olicorne.org/fr/contact).

## Plumed reconnaît mal un mot que j'utilise souvent. Que faire ?

Ajoutez-le au **dictionnaire personnel** (**Paramètres > Corrections > Dictionnaire personnel**) : il sera favorisé pendant la reconnaissance et écrit avec votre orthographe. Pour un nom de médicament mal reconnu, une [règle de correction](/docs/fonctionnalites/corrections/#règles-de-correction) convient mieux. Pour redicter un seul mot, le [contexte pour les dictées courtes](/docs/fonctionnalites/dictees-courtes/) aide le modèle.

Si l'erreur revient malgré tout, signalez-la : ouvrez un ticket sur [GitHub](https://github.com/PlumedOrg/Plumed/issues/new/choose) si vous avez un compte, sinon écrivez-moi via [olicorne.org/fr/contact](https://olicorne.org/fr/contact). Chaque retour permet d'améliorer Plumed pour tout le monde.

## Puis-je retrouver mes réglages sur un autre ordinateur ?

Oui : **Paramètres > Importer / Exporter** enregistre vos réglages dans un fichier à importer sur l'autre poste. Voir [Exporter et importer ses réglages](/docs/fonctionnalites/corrections/#exporter-et-importer-ses-réglages).

## Puis-je utiliser Plumed comme serveur de transcription compatible OpenAI ?

Oui. Activez **Paramètres > Avancé > API de transcription locale** : Plumed sert alors sur `http://127.0.0.1:4800/v1` une API compatible avec celle d'OpenAI (`POST /v1/audio/transcriptions`), protégée par la clé affichée dans ce réglage. Un programme ou un script fait pour OpenAI fonctionne en changeant seulement son adresse de base, et le texte est transcrit comme une dictée, avec vos règles et votre dictionnaire.

Pas besoin de garder la fenêtre ouverte : `plumed serve` sert la même API sans interface, par exemple sur une machine sans écran ou au démarrage de la session (le réglage doit avoir été activé une fois). L'API n'écoute que sur l'ordinateur lui-même, jamais sur le réseau. Voir [API de transcription locale](/docs/fonctionnalites/api-locale/).

## Comment participer ou améliorer Plumed ?

De plusieurs façons, toutes utiles :

- **Signaler un problème ou proposer une idée** en ouvrant un ticket sur [GitHub](https://github.com/PlumedOrg/Plumed/issues/new/choose).
- **Me faire vos retours**, même sans compte GitHub, via [olicorne.org/fr/contact](https://olicorne.org/fr/contact) : ce qui marche, ce qui gêne, ce qui manque.
- **En parler autour de vous**, à vos collègues et à vos proches qui écrivent beaucoup.
- **Participer au code** : le projet est libre et les contributions sont bienvenues sur [GitHub](https://github.com/PlumedOrg/Plumed).

## Quel est le lien avec Murmure ?

Plumed est un fork de [Murmure](https://github.com/Kieirra/murmure), adapté à la dictée médicale française. Voir [Remerciements et licences](/docs/licences/).
