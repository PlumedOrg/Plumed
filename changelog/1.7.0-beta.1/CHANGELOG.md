# Plumed 1.7.0-beta.1 (2026-11-29)

- **PhoneMic** :
  - le téléphone compresse l'audio en Opus quand son navigateur le permet (Chrome, Edge, Safari récents) : environ 8 fois moins de données envoyées, utile en 4G ou sur un réseau lent. Les autres navigateurs envoient l'audio comme avant, sans compression ; Plumed accepte les deux ;
  - le mode « mains libres » (détection de la voix) est le mode par défaut du téléphone ; le mode « appuyer pour parler » reste disponible sur la page du téléphone ;
  - la page du téléphone passe en version 2. Les versions précédentes de Plumed continuent d'utiliser la leur.
- **Relais PhoneMic** (pour ceux qui hébergent le leur) :
  - le relais note une fois par jour combien de salons ont transporté de l'audio, répartis selon le format audio probable (Opus ou PCM), deviné d'après la taille des paquets chiffrés : aucun identifiant de salon, aucune adresse IP ;
  - `PLUMED_RELAY_MAX_IN_FLIGHT` règle le nombre maximal de requêtes en cours ;
  - `PLUMED_MODELS_SERVE_MODELS` permet de ne plus relayer les fichiers de modèles.
- **Réunion** :
  - sous Linux, la sauvegarde temporaire de la réunion est écrite en mémoire (`/dev/shm`) et non plus sur le disque (`/tmp`) ; une sauvegarde laissée par la version 1.6.0 est toujours proposée au démarrage ;
  - sous Windows, une sauvegarde temporaire non modifiée depuis plus de 24 heures est supprimée au démarrage (Windows ne vide jamais son dossier temporaire) ;
  - pendant une réunion, un raccourci de dictée refusé ne laisse plus l'enregistrement dans un état bloqué ;
  - pendant une réunion, Dicter et le Tutoriel sont grisés dans la barre latérale (une bulle explique qu'il faut d'abord arrêter la réunion), et la transcription d'un fichier audio depuis Dicter est refusée.
- **Tutoriel** : seules les dictées faites sur la page du Tutoriel valident ses étapes ; une dictée faite ailleurs (Dicter, Réunion, une autre application) ne compte plus.
- **Tutoriel** : les conseils de prononciation (par exemple « Prononcez bien « deux » et non « de » ») sont plus visibles, en noir et en gras plutôt qu'en gris.
- **Tutoriel** : une étape est validée quand le texte final écrit par Plumed, après toutes les corrections, contient le texte attendu, et non plus quand la commande a été reconnue : une commande entendue mais mal mise en forme ne valide plus l'étape.
- **Lisibilité** : plus de texte gris dans l'application ni sur plumed.fr (descriptions des réglages, lignes « Défaut : ... », historique, pied de page du site) : tout est écrit dans la couleur normale du texte, plus facile à lire. Seuls les réglages désactivés, les textes d'exemple des champs vides et les mots encore provisoires restent grisés.
- **Sécurité** : mise à jour de plusieurs dépendances (dont `cookie`, `tokio` et `rustix`) qui corrige des failles connues.
