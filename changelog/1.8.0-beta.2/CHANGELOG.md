# Plumed 1.8.0-beta.2 (2026-12-01)

Changements depuis la 1.8.0-beta.1 :

- **Réseaux qui bloquent plumed.fr** : certains réseaux (notamment hospitaliers) bloquent les domaines récents comme plumed.fr. Plumed essaie désormais le même serveur sous un second nom, sans réglage à faire :
  - le téléchargement des modèles et la vérification des mises à jour passent par `models.plumed.olicorne.org` quand `models.plumed.fr` est inaccessible ;
  - PhoneMic passe par `phonemic.plumed.olicorne.org` quand `turn.plumed.fr` ne répond pas (uniquement avec le relais par défaut : un relais que vous avez choisi n'est jamais remplacé).
