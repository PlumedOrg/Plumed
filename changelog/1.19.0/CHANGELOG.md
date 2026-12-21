# Plumed 1.19.0 (2026-12-21)

Changements depuis la 1.18.0 :

- **Vérifications de mises à jour hors ligne** : sans connexion réseau, Plumed ne tente plus les vérifications automatiques (application et règles) et attend qu'une connexion revienne (au plus une journée). Pour le savoir, il demande seulement au système s'il existe une route vers internet, sans rien envoyer.
- **Échec des vérifications** : quand les vérifications automatiques échouent, une seule notification courte l'indique (par exemple « Les vérifications de mises à jour ont toutes échoué. ») au lieu d'un long message en rouge. Le bouton « Plus d'infos » affiche le détail des erreurs et la mise à jour hors ligne.
