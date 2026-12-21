# Plumed 1.19.1 (2026-12-22)

Changements depuis la 1.19.0 :

- **Connexion aux serveurs de Plumed plus robuste** : quand la résolution d'un nom (`plumed.fr`, `olicorne.org`) échoue, par exemple à cause d'un serveur DNS en panne ou lent, Plumed retente directement à l'adresse fixe du serveur (`37.59.96.139`), en vérifiant toujours son certificat HTTPS. Cela concerne les téléchargements de modèles, les mises à jour, les règles, PhoneMic et les statistiques d'utilisation. Le rapport de bug indique si cette adresse a servi.
- **Micro retrouvé après le branchement d'écouteurs** : brancher un casque (surtout Bluetooth) pendant ou juste avant une dictée pouvait couper le micro, et la dictée ressortait vide. Plumed rouvre désormais le micro automatiquement (jusqu'à 3 tentatives), et si le micro reste perdu, l'indicateur affiche « Micro perdu, réessayez » au lieu de « aucune parole entendue ». Le bip de début et de fin de dictée se rétablit aussi tout seul.
- **Mac : fin de la demande d'accès à l'accessibilité en boucle** : Plumed ne redemande plus l'autorisation à chaque dictée ou collage, seulement une fois au démarrage s'il ne l'a pas. Le message affiché explique quoi faire si Plumed est déjà coché dans Réglages Système (le retirer avec −, le rajouter avec +, puis relancer Plumed) : c'est le cas quand l'autorisation avait été donnée à une ancienne version.
