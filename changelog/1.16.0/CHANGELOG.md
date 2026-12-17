# Plumed 1.16.0 (2026-12-17)

Changements depuis la 1.15.0 :

- **Améliorations de Murmure 2.1.0** (le logiciel dont Plumed est issu) :
  - **Thème clair** : Paramètres > Général propose désormais un thème clair et une option « Système » qui suit celui de l'ordinateur.
  - **Nouveau mode d'activation par défaut** : un appui court sur le raccourci démarre puis arrête la dictée, un appui long dicte tant que la touche est maintenue (sauf sous Wayland, qui garde « Appuyer pour démarrer/arrêter »).
  - Le microphone reste ouvert un court instant après la fin de la dictée : la dernière syllabe n'est plus coupée.
  - L'indicateur prévient quand le microphone n'envoie que du silence.
  - Une dictée peut être annulée pendant son traitement.
  - Une transcription qui ne contient que de la ponctuation n'est plus collée.
  - Touches F21 à F24 utilisables dans les raccourcis.
  - Linux : moins de mémoire utilisée, et l'indicateur ne prend plus le focus sous Wayland.
  - Windows : un avertissement s'affiche quand Windows bloque le collage dans une application lancée en administrateur (le texte reste dans le presse-papier), et les premiers mots ne sont plus perdus sur certains portables.
  - macOS : moins de morceaux de phrase dans le désordre en saisie directe, collage avec la bonne touche sur les claviers Bépo, Dvorak et autres, indicateur affiché sur le bon écran.
  - ONNX Runtime 1.31 sur toutes les plateformes, et mises à jour de sécurité.
- **Ligne de commande** : nouvelle page [plumed.fr/docs/fonctionnalites/ligne-de-commande](https://plumed.fr/docs/fonctionnalites/ligne-de-commande/) décrivant toutes les commandes `plumed`.
- **Mode établissement** :
  - Nouvelle clé `allow_command_line` pour désactiver toute la ligne de commande `plumed` (dictée, import, transcription de fichiers, API sans fenêtre).
  - L'onglet FAQ peut être masqué avec `hidden_settings_tabs`.
  - Un fichier `policy.json` écrit pour une version de Plumed garde le même sens dans toutes les versions suivantes : les clés retirées sont converties automatiquement, avec un avertissement. Une clé trop récente pour la version installée est signalée, avec cette version.
- **Journaux** : l'avertissement indiquant que le texte dicté est écrit dans le fichier de journal n'apparaît plus qu'au niveau Trace, le seul où c'est le cas. Les journaux nomment Plumed et non plus Murmure, et les erreurs de l'interface y sont désormais écrites.
