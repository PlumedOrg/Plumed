# Plumed 1.10.1 (2026-12-09)

Changements depuis la 1.10.0 :

- **PhoneMic derrière un proxy filtrant** : sur un réseau dont le proxy bloque un des fichiers de la page du téléphone, le QR code disparaissait au bout de quelques secondes avec un message de version de protocole différente, car la page de blocage du proxy était prise pour une page modifiée par le relais. PhoneMic ne s'arrête plus que si le téléphone exécuterait réellement un fichier modifié ; sinon la différence est seulement notée dans le journal.
- **PhoneMic indique le relais utilisé** : la fenêtre PhoneMic indique le relais contacté en premier (`turn.plumed.fr`), le relais de secours (`phonemic.plumed.olicorne.org`, le même serveur sous un autre nom de domaine, pour les réseaux qui bloquent plumed.fr) et celui que la session utilise, en signalant quand le relais de secours a pris le relais. L'adresse du relais se modifie avec le bouton « Changer », uniquement quand aucun téléphone n'est connecté.
- **Fenêtre PhoneMic sans barre de défilement** : le QR code est placé à côté de ses instructions et sa taille suit la hauteur de la fenêtre, pour que tout tienne sans défiler.
