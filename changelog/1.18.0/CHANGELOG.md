# Plumed 1.18.0 (2026-12-21)

Changements depuis la 1.17.0 :

- **Détails du décodage** (Réglages > Avancé, désactivé par défaut) : pour comprendre une erreur de transcription, la première étape du détail d'une dictée dans l'historique montre chaque morceau de mot reconnu, avec sa confiance, le bonus apporté par le vocabulaire médical, les autres mots envisagés par le modèle et les hypothèses qu'il comparait à ce moment. La transcription est un peu plus lente quand il est activé. Ces détails restent uniquement en mémoire, disparaissent avec la dictée, et ne sont jamais enregistrés au-delà de 3 min d'audio, ni pour Réunion, l'API locale ou la ligne de commande. Les administrateurs peuvent l'interdire avec la clé `allow_decoding_details`.
- **Mise à jour** : le bouton « Mise à jour disponible » en bas à gauche ouvre la fenêtre de mise à jour (nouveautés, Installer, Plus tard) au lieu de lancer directement le téléchargement.
