# Plumed 1.7.0 (2026-11-29)

- **PhoneMic** :
  - le téléphone compresse l'audio en Opus quand son navigateur le permet (Chrome, Edge, Safari récents) : environ 8 fois moins de données envoyées, utile en 4G ou sur un réseau lent. Les autres navigateurs envoient l'audio comme avant, sans compression ; Plumed accepte les deux ;
  - le mode « mains libres » (détection de la voix) est le mode par défaut du téléphone ; le mode « appuyer pour parler » reste disponible sur la page du téléphone ;
  - la page du téléphone passe en version 2. Les versions précédentes de Plumed continuent d'utiliser la leur.
- **Relais PhoneMic** (pour ceux qui hébergent le leur) :
  - le relais note une fois par jour combien de salons ont transporté de l'audio, répartis selon le format audio probable (Opus ou PCM), deviné d'après la taille des paquets chiffrés : aucun identifiant de salon, aucune adresse IP ;
  - `PLUMED_RELAY_MAX_IN_FLIGHT` règle le nombre maximal de requêtes en cours ;
  - `PLUMED_MODELS_SERVE_MODELS` permet de ne plus relayer les fichiers de modèles.
- **Sécurité** : mise à jour de plusieurs dépendances (dont `cookie`, `tokio` et `rustix`) qui corrige des failles connues.
