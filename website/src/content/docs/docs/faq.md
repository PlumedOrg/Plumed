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

Non, d'après le guide européen sur la qualification des logiciels, [MDCG 2019-11 rév. 1](https://health.ec.europa.eu/document/download/b45335c5-1679-4c71-a91c-fc7a4d37f12b_en) (en anglais) : un logiciel de traitement de texte ou de reconnaissance vocale sans finalité médicale propre n'est pas un dispositif médical. Relisez toujours le texte transcrit avant de l'utiliser, en particulier les noms de médicaments, les doses et les chiffres.

## Faut-il une connexion internet ?

Seulement pour télécharger le modèle de reconnaissance vocale, une fois. Ensuite Plumed fonctionne entièrement hors ligne.

## Dans quelles applications puis-je dicter ?

Toutes : le texte est écrit là où se trouve le curseur, que ce soit un logiciel métier, un traitement de texte, une messagerie ou un navigateur. Voir [Dictée](/docs/fonctionnalites/dictee/).

## Quel ordinateur faut-il ?

Windows, macOS (13.4 ou plus récent) ou Linux. La reconnaissance utilise le processeur, sans carte graphique nécessaire. Les dictées courtes sont transcrites en une fraction de seconde sur un ordinateur récent, un peu plus sur une machine ancienne.

## Plumed fonctionne-t-il sur un téléphone (Android, iPhone) ?

Non, Plumed est une application pour ordinateur. Votre téléphone peut en revanche lui servir de micro grâce à [PhoneMic](/docs/fonctionnalites/phonemic/).

Si vous pensez qu'une version pour téléphone serait utile et pouvez expliquer pourquoi (dans quelle situation vous l'utiliseriez, ce que PhoneMic ne permet pas), [écrivez-moi](https://olicorne.org/fr/contact).

## Puis-je utiliser Plumed dans une autre langue que le français ?

En partie. Le modèle d'origine est [Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) de NVIDIA, qui reconnaît 25 langues européennes. Je l'ai ré-entraîné sur mon jeu de données [UltiMed](https://github.com/UltiMed-Org) pour améliorer le français médical, puis Plumed a reçu de nombreuses optimisations pour le français médical, dont des règles de correction écrites en dur.

Pendant ce ré-entraînement, des enregistrements non médicaux en français et en anglais étaient mélangés aux données médicales pour que le modèle n'oublie pas le français et l'anglais courants. Cela a plutôt bien marché, mais le résultat dépend de la version du modèle choisie dans Paramètres > Modèle : la v1 (par défaut) garde un meilleur français courant, la v2.1 un meilleur anglais. Taux d'erreur sur les mots (WER) mesuré sur le jeu public FLEURS, avant et après ré-entraînement :

| Langue | Parakeet v3 d'origine | UltiMed v1 | UltiMed v2.1 |
| --- | --- | --- | --- |
| Français | 4,5 % | 4,9 % | 5,6 % |
| Anglais | 5,4 % | 7,3 % | 5,5 % |
| Allemand | 4,7 % | 6,9 % | 5,6 % |
| Italien | 2,1 % | 2,8 % | 2,6 % |
| Espagnol | 3,1 % | 3,6 % | 3,2 % |

Plumed sait donc écrire de l'anglais courant (surtout avec la v2.1) et reste fiable dans quelques autres langues. En revanche, les règles ajoutées pour améliorer l'écriture médicale française peuvent gêner dans une autre langue, et Plumed ne sait pas encore écrire, par exemple, de l'anglais médical.

## Que faire si je n'ai pas de micro ?

Utilisez votre téléphone : avec [PhoneMic](/docs/fonctionnalites/phonemic/), il sert de micro pour Plumed après avoir scanné un QR code, sans rien installer sur le téléphone. Un casque ou un micro USB fonctionne aussi, et donne en général une meilleure reconnaissance qu'un micro intégré.

## Que faire si j'ai un problème ?

Consultez la page [Dépannage](/docs/depannage/), qui couvre les problèmes les plus courants. Si elle ne suffit pas, signalez le problème sur [GitHub](https://github.com/PlumedOrg/Plumed/issues/new/choose) ou par e-mail : `contact` suivi de l'arobase (@) puis `plumed.fr`.

## Plumed reconnaît mal un mot que j'utilise souvent. Que faire ?

Ajoutez-le au **dictionnaire personnel** (**Paramètres > Corrections > Dictionnaire personnel**) : il sera favorisé pendant la reconnaissance et écrit avec votre orthographe. Pour un nom de médicament mal reconnu, une [règle de correction](/docs/fonctionnalites/corrections/#règles-de-correction) convient mieux. Pour redicter un seul mot, le [contexte pour les dictées courtes](/docs/fonctionnalites/dictees-courtes/) aide le modèle.

Si l'erreur revient malgré tout, signalez-la : ouvrez un ticket sur [GitHub](https://github.com/PlumedOrg/Plumed/issues/new/choose) si vous avez un compte, sinon écrivez-moi à `contact` suivi de l'arobase (@) puis `plumed.fr`. Chaque retour permet d'améliorer Plumed pour tout le monde.

## Puis-je retrouver mes réglages sur un autre ordinateur ?

Oui : **Paramètres > Importer / Exporter** enregistre vos réglages dans un fichier à importer sur l'autre poste. Voir [Exporter et importer ses réglages](/docs/fonctionnalites/corrections/#exporter-et-importer-ses-réglages).

## Puis-je utiliser Plumed comme serveur de transcription compatible OpenAI ?

Oui. Activez **Paramètres > Avancé > API de transcription locale** : Plumed sert alors sur `http://127.0.0.1:4800/v1` une API compatible avec celle d'OpenAI (`POST /v1/audio/transcriptions`), protégée par la clé affichée dans ce réglage. Un programme ou un script fait pour OpenAI fonctionne en changeant seulement son adresse de base, et le texte est transcrit comme une dictée, avec vos règles et votre dictionnaire.

Pas besoin de garder la fenêtre ouverte : `plumed serve` sert la même API sans interface, par exemple sur une machine sans écran ou au démarrage de la session (le réglage doit avoir été activé une fois). L'API n'écoute que sur l'ordinateur lui-même, jamais sur le réseau. Voir [API de transcription locale](/docs/fonctionnalites/api-locale/).

## Les installateurs de Plumed sont-ils reproductibles ?

Pas encore. Une compilation reproductible permet à n'importe qui de recompiler le code source et d'obtenir exactement le même fichier que l'installateur publié, octet par octet, ce qui prouve que l'installateur correspond bien au code. Plumed est construit avec [Tauri](https://tauri.app/), qui ne prend pas encore en charge les compilations reproductibles : deux compilations du même code donnent des fichiers légèrement différents (dates de compilation, ordre des fichiers intégrés).

En attendant, le [code source](https://github.com/PlumedOrg/Plumed) est public et les installateurs sont compilés depuis ce code par GitHub Actions, dont les journaux de compilation sont publics.

## Comment participer ou améliorer Plumed ?

De plusieurs façons, toutes utiles :

- **Signaler un problème ou proposer une idée** en ouvrant un ticket sur [GitHub](https://github.com/PlumedOrg/Plumed/issues/new/choose).
- **Me faire vos retours**, même sans compte GitHub, via [olicorne.org/fr/contact](https://olicorne.org/fr/contact) : ce qui marche, ce qui gêne, ce qui manque.
- **En parler autour de vous**, à vos collègues et à vos proches qui écrivent beaucoup.
- **Participer au code** : le projet est libre et les contributions sont bienvenues sur [GitHub](https://github.com/PlumedOrg/Plumed).

## Quel est le lien avec Murmure ?

Plumed est un fork de [Murmure](https://github.com/Kieirra/murmure), adapté à la dictée médicale française. Voir [Remerciements et licences](/docs/licences/).

## Quel est le lien avec InterHop ?

Je développe Plumed : je suis [Olivier Cornelis](https://olicorne.org/fr), interne en psychiatrie et développeur, et je fais aussi partie d'[InterHop.org](https://interhop.org/).

Plumed est au départ une initiative personnelle, qui devient progressivement un commun numérique d'InterHop. Grâce à son statut d'association loi 1901, InterHop soutient Plumed, notamment en menant en son nom les démarches de signature de l'application : Plumed est notarisé par Apple grâce à InterHop, et la signature Windows suivra, pour faciliter l'installation.

À terme, nous envisageons aussi d'héberger le relais [PhoneMic](/docs/fonctionnalites/phonemic/) ou le serveur de statistiques d'usage sur les serveurs HDS (hébergement de données de santé) d'InterHop, et peut-être d'intégrer leurs LLM hébergés sur ces serveurs HDS pour la correction des dictées.
