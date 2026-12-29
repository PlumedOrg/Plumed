# Plumed 1.19.6 (2026-12-29)

Changements depuis la 1.19.5 :

- **macOS 13** : Plumed ne se ferme plus au lancement sur les Mac Intel sous macOS 13. La bibliothèque de reconnaissance vocale utilise de nouveau une version compatible avec macOS 13.4, et les builds macOS vérifient maintenant automatiquement cette compatibilité. Si la 1.19.5 ne démarre pas sur votre Mac, téléchargez et installez cette version depuis son DMG : la mise à jour automatique ne peut pas prendre le relais.
- **Réunion, chronologie** : les pauses réelles entre deux enregistrements sont conservées dans la transcription et ses horodatages, au lieu d'être comprimées. Une pause de plus de 3 secondes entre deux mots d'un même intervenant commence aussi une nouvelle ligne.
- **Réunion, intervenants** : les lettres des intervenants sont conservées lors d'une pause et après une reprise sur sauvegarde, tant que le modèle de diarisation n'a pas changé.
- **Réunion, découpage audio** : les mots à cheval sur une coupure sont repris depuis le fragment qui les a entendus en entier, et la fin d'un fragment n'attend plus le suivant pour être transcrite.
- **PhoneMic, connexion** : après validation du relais, l'application se connecte directement et affiche le QR code, sans demander une seconde fois de connecter le téléphone. L'affichage des relais est raccourci à leurs noms d'hôte.
- **PhoneMic, relais et mode institution** : l'avertissement précise que le relais par défaut n'est pas HDS et disparaît quand l'administrateur impose un relais. Le bouton de confirmation dit simplement « OK », et l'icône PhoneMic est masquée quand l'administrateur l'interdit.
- **Sans micro branché** : le conseil n'apparaît que lorsqu'on tente un enregistrement, par le bouton ou le raccourci, au lieu de rester affiché en permanence. Il propose de brancher un micro ou d'utiliser PhoneMic, sauf si le mode institution l'interdit.
- **Dictée** : un résultat de règles qui ne contient que de la ponctuation, par exemple « . » après avoir dicté « point », est maintenant collé au lieu d'être ignoré comme un texte vide.
- **Linux** : les icônes de la zone de notification sont plus grandes et plus nettes sur les panneaux sombres.

Merci à l'équipe de [Murmure](https://github.com/Kieirra/murmure), d'où viennent les corrections de ponctuation et des icônes Linux.
