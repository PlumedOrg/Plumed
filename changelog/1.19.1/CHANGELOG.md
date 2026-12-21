# Plumed 1.19.1 (2026-12-21)

Changements depuis la 1.19.0 :

- **Connexion aux serveurs de Plumed plus robuste** : quand la résolution d'un nom (`plumed.fr`, `olicorne.org`) échoue, par exemple à cause d'un serveur DNS en panne ou lent, Plumed retente directement à l'adresse fixe du serveur (`37.59.96.139`), en vérifiant toujours son certificat HTTPS. Cela concerne les téléchargements de modèles, les mises à jour, les règles, PhoneMic et les statistiques d'utilisation. Le rapport de bug indique si cette adresse a servi.
